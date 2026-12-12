[CmdletBinding()]
param(
    [switch]$DryRun,
    [ValidateSet("api", "web", "desktop", "all")][string]$Edition = "desktop",
    [switch]$UseInstalledDependencies,
    # 0 = resource-assessed default; an explicit value (1..32) overrides it for this build only.
    [ValidateRange(0, 32)][int]$Jobs = 0
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
if ($env:GATEWAY_DEVTEST_ISOLATED -eq "1") { throw "Unset GATEWAY_DEVTEST_ISOLATED before a formal release build." }
if ($env:GATEWAY_BUILD_KIND -eq "devtest") { throw "Unset GATEWAY_BUILD_KIND before a formal release build." }

$repoRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$desktopRoot = Join-Path $repoRoot "apps\\desktop"
$maxNpmCiAttempts = 3
# Release builds stay non-incremental; parallelism is resource-assessed instead of fixed at 1.
# With one job Cargo's jobserver also serialises rustc's LLVM codegen units, which made the
# backend crate alone take ~45 minutes on a 12-thread / 32 GB workstation.
$maxDefaultCargoBuildJobs = 6
$scriptsRoot = Join-Path $repoRoot "scripts"
$minimumNodeVersion = [version]"22.22.0"

. (Join-Path $PSScriptRoot "release-editions.ps1")
. (Join-Path $PSScriptRoot "package-release/source-provenance.ps1")
$editions = if ($Edition -eq "all") { @("api", "web", "desktop") } else { @($Edition) }

if ($DryRun) {
    foreach ($selectedEdition in $editions) { Get-GatewayEditionBuildPlan -Edition $selectedEdition }
    exit 0
}
if ($Edition -eq "all") {
    # Shared Cargo/frontend output has one coordinator and is never built in parallel.
    foreach ($selectedEdition in $editions) {
        & $PSCommandPath -Edition $selectedEdition -UseInstalledDependencies:$UseInstalledDependencies -Jobs $Jobs
    }
    return
}
$layout = Get-GatewayEditionLayout -Root $repoRoot -Edition $Edition

function Test-RetryableNpmCiFailure {
    param([string]$Output)

    return ($Output -match "EPERM|EBUSY|ENOTEMPTY")
}

function Get-GatewayReleaseBuildJobs {
    param([int]$Requested = 0)

    if ($Requested -gt 0) { return $Requested }
    # Never inherit the caller's CARGO_BUILD_JOBS: assess this machine instead.
    $logical = [Math]::Max(1, [Environment]::ProcessorCount)
    $selected = [Math]::Min($maxDefaultCargoBuildJobs, $logical)
    if ($env:GITHUB_ACTIONS -eq "true") {
        # Dedicated hosted VMs have no concurrent repos; use all available vCPUs up to cap.
        return [Math]::Max(1, $selected)
    }
    try {
        $os = Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
        $freeGb = [double]$os.FreePhysicalMemory / 1MB
        $otherRustc = @(Get-CimInstance Win32_Process -Filter "Name = 'rustc.exe'" -ErrorAction SilentlyContinue)
        # opt-level 3 codegen units need more memory than devtest; back off before swapping.
        if ($freeGb -lt 6.0) {
            $selected = 1
        } elseif ($freeGb -lt 12.0 -or $otherRustc.Count -gt 0) {
            $selected = [Math]::Min(3, $selected)
        }
    } catch {
        $selected = [Math]::Min(3, $selected)
    }
    return [Math]::Max(1, $selected)
}

function Initialize-GatewayBuildThrottle {
    param([int]$RequestedJobs = $Jobs)

    $selectedJobs = Get-GatewayReleaseBuildJobs -Requested $RequestedJobs
    $env:CARGO_BUILD_JOBS = [string]$selectedJobs
    $env:CARGO_INCREMENTAL = "0"
    if ([string]::IsNullOrWhiteSpace($env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER)) {
        $lldCandidates = @(
            (Get-Command "lld-link.exe" -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source),
            (Join-Path $env:ProgramFiles "LLVM\bin\lld-link.exe")
        ) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) -and (Test-Path -LiteralPath $_ -PathType Leaf) }
        if (@($lldCandidates).Count -gt 0) {
            $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = $lldCandidates[0]
        }
    }
    Write-Output "[gateway-release] using CARGO_BUILD_JOBS=$selectedJobs CARGO_INCREMENTAL=0 (resource-assessed; override with -Jobs)"
    return $selectedJobs
}

function Invoke-GatewayReleaseStep {
    param(
        [string]$Name,
        [scriptblock]$Action
    )

    $startedAt = Get-Date
    Write-Output "[gateway-release] BEGIN $Name"
    try {
        & $Action
        $elapsed = (Get-Date) - $startedAt
        Write-Output "[gateway-release] END $Name ($([Math]::Round($elapsed.TotalSeconds, 2))s)"
    } catch {
        $elapsed = (Get-Date) - $startedAt
        Write-Output "[gateway-release] FAIL $Name ($([Math]::Round($elapsed.TotalSeconds, 2))s)"
        throw
    }
}

function Resolve-NativeExecutable {
    param([Parameter(Mandatory = $true)][string]$Command)

    if (Test-Path -LiteralPath $Command -PathType Leaf) {
        return [System.IO.Path]::GetFullPath($Command)
    }

    $resolved = @(Get-Command $Command -All -ErrorAction SilentlyContinue |
        Where-Object { $_.CommandType -eq "Application" } |
        Select-Object -First 1)
    if ($resolved.Count -eq 0) {
        $resolved = @(Get-Command $Command -ErrorAction SilentlyContinue | Select-Object -First 1)
    }
    if ($resolved.Count -eq 0) {
        throw "Native command was not found: $Command"
    }
    return $resolved[0].Source
}

function Write-NewCaptureLines {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][ref]$LastLineIndex,
        [switch]$FlushPartial
    )

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return @()
    }

    $rawText = ""
    try {
        $stream = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete))
        try {
            $offset = [int64]$LastLineIndex.Value
            if ($offset -ge $stream.Length) { return @() }
            $null = $stream.Seek($offset, [System.IO.SeekOrigin]::Begin)
            $remaining = [int]($stream.Length - $offset)
            $buffer = New-Object byte[] $remaining
            $read = $stream.Read($buffer, 0, $remaining)
            if ($read -le 0) { return @() }
            $endByte = $read
            if (-not $FlushPartial) {
                $lastLf = [Array]::LastIndexOf($buffer, [byte]10, $read - 1)
                if ($lastLf -lt 0) { return @() }
                $endByte = $lastLf + 1
            }
            $LastLineIndex.Value = $offset + $endByte
            $rawText = [System.Text.Encoding]::UTF8.GetString($buffer, 0, $endByte)
            if ($offset -eq 0 -and $rawText.Length -gt 0 -and [int]$rawText[0] -eq 0xFEFF) {
                $rawText = $rawText.Substring(1)
            }
        } finally {
            $stream.Dispose()
        }
    } catch {
        return @()
    }

    if ($rawText.Length -eq 0) { return @() }
    $trimmed = $rawText -replace "\r?\n\z", ""
    $newLines = @($trimmed -split "\r?\n")
    foreach ($line in $newLines) {
        [Console]::Out.WriteLine($line)
    }
    [Console]::Out.Flush()
    return $newLines
}

function Invoke-NativeCommandCapture {
    param(
        [Parameter(Mandatory = $true)][string]$Command,
        [string[]]$Arguments = @(),
        [Parameter(Mandatory = $true)][string]$WorkingDirectory
    )

    $resolvedCommand = Resolve-NativeExecutable -Command $Command
    $captureRoot = Join-Path ([System.IO.Path]::GetTempPath()) (
        "gateway-release-{0}" -f [guid]::NewGuid().ToString("N")
    )
    $stdoutPath = Join-Path $captureRoot "stdout.log"
    $stderrPath = Join-Path $captureRoot "stderr.log"
    $stdoutLineIndex = 0L
    $stderrLineIndex = 0L
    New-Item -ItemType Directory -Path $captureRoot -Force | Out-Null

    try {
        $startInfo = @{
            FilePath = $resolvedCommand
            ArgumentList = $Arguments
            WorkingDirectory = $WorkingDirectory
            RedirectStandardOutput = $stdoutPath
            RedirectStandardError = $stderrPath
            PassThru = $true
            WindowStyle = "Hidden"
        }
        $process = Start-Process @startInfo
        # Retain the Windows process handle before polling HasExited. Otherwise
        # PowerShell can lose ExitCode and [int]$null would falsely report success.
        $null = $process.Handle
        $stdoutLines = [System.Collections.Generic.List[string]]::new()
        $stderrLines = [System.Collections.Generic.List[string]]::new()
        while (-not $process.HasExited) {
            foreach ($l in @(Write-NewCaptureLines -Path $stdoutPath -LastLineIndex ([ref]$stdoutLineIndex))) { $stdoutLines.Add([string]$l) }
            foreach ($l in @(Write-NewCaptureLines -Path $stderrPath -LastLineIndex ([ref]$stderrLineIndex))) { $stderrLines.Add([string]$l) }
            Start-Sleep -Milliseconds 200
        }
        $process.WaitForExit()
        if ($null -eq $process.ExitCode) {
            throw "Native build command completed without an exit code: $Command"
        }
        foreach ($l in @(Write-NewCaptureLines -Path $stdoutPath -LastLineIndex ([ref]$stdoutLineIndex) -FlushPartial)) { $stdoutLines.Add([string]$l) }
        foreach ($l in @(Write-NewCaptureLines -Path $stderrPath -LastLineIndex ([ref]$stderrLineIndex) -FlushPartial)) { $stderrLines.Add([string]$l) }

        return [pscustomobject]@{
            ExitCode = [int]$process.ExitCode
            Output = @($stdoutLines.ToArray() + $stderrLines.ToArray())
        }
    } finally {
        if (Test-Path -LiteralPath $captureRoot) {
            Remove-Item -LiteralPath $captureRoot -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

function Invoke-NpmCiWithRetry {
    param(
        [Parameter(Mandatory = $true)][string]$WorkingDirectory,
        [Parameter(Mandatory = $true)][string]$ComponentName,
        [int]$MaxAttempts = $maxNpmCiAttempts
    )

    if ($UseInstalledDependencies) {
        $installed = Invoke-NativeCommandCapture -Command "npm" `
            -Arguments @("ls", "--depth=0") -WorkingDirectory $WorkingDirectory
        if ($installed.ExitCode -ne 0) { throw "Installed dependencies are invalid for $ComponentName" }
        return
    }

    for ($attempt = 1; $attempt -le $MaxAttempts; $attempt++) {
        Write-Output "[gateway-release] npm ci for $ComponentName attempt $attempt/$MaxAttempts"

        $npmResult = Invoke-NativeCommandCapture `
            -Command "npm" `
            -Arguments @("ci", "--no-audit", "--no-fund") `
            -WorkingDirectory $WorkingDirectory
        $npmOutput = @($npmResult.Output)
        $npmExitCode = [int]$npmResult.ExitCode

        if ($npmExitCode -eq 0) {
            return
        }

        $combinedOutput = ($npmOutput | ForEach-Object { $_.ToString() }) -join "`n"
        if (($attempt -lt $MaxAttempts) -and (Test-RetryableNpmCiFailure -Output $combinedOutput)) {
            $delaySeconds = [Math]::Min(10, 2 * $attempt)
            Write-Warning "npm ci failed with a transient Windows file-lock style error; retrying in $delaySeconds second(s)."
            Start-Sleep -Seconds $delaySeconds
            continue
        }

        throw "npm ci failed for $ComponentName after $attempt attempt(s)"
    }
}

function Invoke-NpmProductionAudit {
    param(
        [Parameter(Mandatory = $true)][string]$WorkingDirectory,
        [Parameter(Mandatory = $true)][string]$ComponentName
    )

    $auditResult = Invoke-NativeCommandCapture `
        -Command "npm" `
        -Arguments @("run", "audit:prod") `
        -WorkingDirectory $WorkingDirectory
    $auditOutput = @($auditResult.Output)
    $auditExitCode = [int]$auditResult.ExitCode
    if ($auditExitCode -ne 0) {
        throw "npm production dependency audit failed for $ComponentName"
    }
}

function Assert-MinimumNodeVersion {
    param([version]$MinimumVersion = $minimumNodeVersion)

    $nodeResult = Invoke-NativeCommandCapture `
        -Command "node" `
        -Arguments @("-p", "process.versions.node") `
        -WorkingDirectory $repoRoot
    $nodeOutput = @($nodeResult.Output)
    if ([int]$nodeResult.ExitCode -ne 0) {
        throw "Unable to determine the installed Node.js version. Gateway release builds require Node.js >= $MinimumVersion."
    }

    $nodeVersionText = @($nodeOutput | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Select-Object -First 1)
    if ($nodeVersionText.Count -ne 1) {
        throw "Node.js did not report a version. Gateway release builds require Node.js >= $MinimumVersion."
    }

    try {
        $nodeVersion = [version]$nodeVersionText[0].Trim()
    } catch {
        throw "Unable to parse Node.js version '$($nodeVersionText[0])'. Gateway release builds require Node.js >= $MinimumVersion."
    }

    if ($nodeVersion -lt $MinimumVersion) {
        throw "Node.js >= $MinimumVersion is required for Gateway release builds; found $nodeVersion."
    }
    Write-Output "[gateway-release] using Node.js $nodeVersion (minimum $MinimumVersion)"
}

function Write-ArtifactHashSummary {
    param([string[]]$Paths)

    foreach ($path in $Paths) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw "Missing build artifact: $path"
        }

        $item = Get-Item -LiteralPath $path
        $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        Write-Output "[gateway-release] artifact $($item.Name) bytes=$($item.Length) sha256=$hash"
    }
}

function Get-RelativeUnixPath {
    param(
        [Parameter(Mandatory = $true)][string]$BasePath,
        [Parameter(Mandatory = $true)][string]$Path
    )

    $baseRoot = [System.IO.Path]::GetFullPath($BasePath).TrimEnd("\", "/")
    $pathFull = [System.IO.Path]::GetFullPath($Path)
    if ([string]::Equals($baseRoot, $pathFull.TrimEnd("\", "/"), [System.StringComparison]::OrdinalIgnoreCase)) {
        return "."
    }
    $baseFull = $baseRoot + [System.IO.Path]::DirectorySeparatorChar
    $baseUri = New-Object System.Uri($baseFull)
    $pathUri = New-Object System.Uri($pathFull)
    return [System.Uri]::UnescapeDataString($baseUri.MakeRelativeUri($pathUri).ToString()).Replace("\", "/")
}

function Write-BuildProvenance {
    param(
        [Parameter(Mandatory = $true)][string]$GatewayRoot,
        [Parameter(Mandatory = $true)][object]$SourceTreeState,
        [Parameter(Mandatory = $true)][string[]]$ArtifactPaths
    )

    $records = @()
    foreach ($path in $ArtifactPaths) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw "Missing build artifact while writing provenance: $path"
        }
        $item = Get-Item -LiteralPath $path
        $records += [ordered]@{
            path = Get-RelativeUnixPath -BasePath $GatewayRoot -Path $path
            bytes = [int64]$item.Length
            sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }

    $payload = [ordered]@{
        schemaVersion = 1
        app = "Gateway"
        edition = $Edition
        capabilities = [ordered]@{ managementUi = $layout.WebUi; desktopUi = $layout.DesktopUi }
        builtAt = [DateTimeOffset]::UtcNow.ToString("o")
        sourceTreeFingerprint = $SourceTreeState.fingerprint
        sourceTreeDirty = $SourceTreeState.dirty
        sourceTree = [ordered]@{
            algorithm = $SourceTreeState.algorithm
            fingerprint = $SourceTreeState.fingerprint
            fileCount = $SourceTreeState.fileCount
            dirty = $SourceTreeState.dirty
        }
        artifacts = @($records)
    }
    $provenancePath = $layout.ProvenancePath
    $parent = Split-Path -Parent $provenancePath
    New-Item -ItemType Directory -Path $parent -Force | Out-Null
    [System.IO.File]::WriteAllText(
        $provenancePath,
        (($payload | ConvertTo-Json -Depth 10) + [Environment]::NewLine),
        [System.Text.UTF8Encoding]::new($false)
    )
    Write-Output "[gateway-release] build provenance $provenancePath sourceTreeFingerprint=$($SourceTreeState.fingerprint)"
}

$previousCargoBuildJobs = $env:CARGO_BUILD_JOBS
$previousCargoIncremental = $env:CARGO_INCREMENTAL
$previousMsvcLinker = $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER

Push-Location -LiteralPath $repoRoot
try {
    Assert-MinimumNodeVersion
    Initialize-GatewayBuildThrottle | Out-Null
    $beforeBuild = Get-SourceTreeState -Root $repoRoot

    Invoke-GatewayReleaseStep -Name "install browser worker dependencies" -Action {
        Invoke-NpmCiWithRetry `
            -WorkingDirectory $scriptsRoot `
            -ComponentName "Gateway browser workers" `
            -MaxAttempts $maxNpmCiAttempts
    }

    Invoke-GatewayReleaseStep -Name "audit production browser worker dependencies" -Action {
        Invoke-NpmProductionAudit `
            -WorkingDirectory $scriptsRoot `
            -ComponentName "Gateway browser workers"
    }

    if ($layout.WebUi) {
    Push-Location -LiteralPath $desktopRoot
    try {
        Invoke-GatewayReleaseStep -Name "install desktop dependencies" -Action {
            Invoke-NpmCiWithRetry `
                -WorkingDirectory $desktopRoot `
                -ComponentName "Gateway desktop UI" `
                -MaxAttempts $maxNpmCiAttempts
        }

        Invoke-GatewayReleaseStep -Name "audit production desktop dependencies" -Action {
            Invoke-NpmProductionAudit `
                -WorkingDirectory $desktopRoot `
                -ComponentName "Gateway desktop UI"
        }

        Invoke-GatewayReleaseStep -Name "typecheck desktop UI" -Action {
            $typecheckResult = Invoke-NativeCommandCapture `
                -Command "npm" `
                -Arguments @("run", "typecheck") `
                -WorkingDirectory $desktopRoot
            $typecheckOutput = @($typecheckResult.Output)
            $typecheckExitCode = [int]$typecheckResult.ExitCode
            if ($typecheckExitCode -ne 0) {
                throw "npm typecheck failed for Gateway desktop UI"
            }
        }

        Invoke-GatewayReleaseStep -Name "build browser console web assets" -Action {
            $webBuildResult = Invoke-NativeCommandCapture `
                -Command "npm" `
                -Arguments @("run", "build:web") `
                -WorkingDirectory $desktopRoot
            $webBuildOutput = @($webBuildResult.Output)
            $webBuildExitCode = [int]$webBuildResult.ExitCode
            if ($webBuildExitCode -ne 0) {
                throw "npm build:web failed for Gateway browser console"
            }
        }

    } finally { Pop-Location }
    }

        Invoke-GatewayReleaseStep -Name "build headless gateway" -Action {
            $previousPrebuiltWebUi = $env:GATEWAY_PREBUILT_WEB_UI
            try {
                $env:GATEWAY_PREBUILT_WEB_UI = if ($layout.WebUi) { "1" } else { "0" }
                # Parallelize dependency and backend LLVM CGUs across Cargo's jobserver while ThinLTO still optimizes cross-unit.
                $cargoArguments = @(
                    "build", "--locked", "--release", "--bin", "gateway",
                    "--config", "profile.release.codegen-units=16",
                    "--config", "profile.release.package.gateway.codegen-units=16"
                )
                if (-not $layout.WebUi) {
                    $cargoArguments += @("--no-default-features", "--features", "runtime-defaults")
                }
                $cargoResult = Invoke-NativeCommandCapture `
                    -Command "cargo" `
                    -Arguments $cargoArguments `
                    -WorkingDirectory $repoRoot
                $cargoOutput = @($cargoResult.Output)
                $cargoExitCode = [int]$cargoResult.ExitCode
                if ($cargoExitCode -ne 0) {
                    throw "cargo build failed for gateway"
                }
            } finally {
                if ([string]::IsNullOrEmpty($previousPrebuiltWebUi)) {
                    Remove-Item Env:GATEWAY_PREBUILT_WEB_UI -ErrorAction SilentlyContinue
                } else {
                    $env:GATEWAY_PREBUILT_WEB_UI = $previousPrebuiltWebUi
                }
            }
        }

    if ($layout.DesktopUi) {
        Invoke-GatewayReleaseStep -Name "build desktop Tauri shell" -Action {
            $previousReleaseCgu = $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS
            try {
                $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "16"
                $tauriResult = Invoke-NativeCommandCapture `
                    -Command "npm" `
                    -Arguments @("run", "tauri", "--", "build", "--no-bundle") `
                    -WorkingDirectory $desktopRoot
                $tauriOutput = @($tauriResult.Output)
                $tauriExitCode = [int]$tauriResult.ExitCode
                if ($tauriExitCode -ne 0) {
                    throw "tauri build failed for Gateway desktop UI"
                }
            } finally {
                if ([string]::IsNullOrEmpty($previousReleaseCgu)) {
                    Remove-Item Env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS -ErrorAction SilentlyContinue
                } else {
                    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = $previousReleaseCgu
                }
            }
        }
    }

    $headlessExe = Join-Path $repoRoot "target\\release\\gateway.exe"
    $uiExe = Join-Path $repoRoot "apps\\desktop\\src-tauri\\target\\release\\gateway-ui.exe"

    if (-not (Test-Path -LiteralPath $headlessExe -PathType Leaf)) {
        throw "Missing headless build artifact: $headlessExe"
    }
    if ($layout.DesktopUi -and -not (Test-Path -LiteralPath $uiExe -PathType Leaf)) {
        throw "Missing UI build artifact: $uiExe"
    }

    if (-not $layout.DesktopUi) {
        New-Item -ItemType Directory -Path (Split-Path -Parent $layout.GatewayPath) -Force | Out-Null
        Copy-Item -LiteralPath $headlessExe -Destination $layout.GatewayPath
    }
    Write-ArtifactHashSummary -Paths $layout.ArtifactPaths
    $sourceTreeState = Get-SourceTreeState -Root $repoRoot
    if ($beforeBuild.algorithm -ne $sourceTreeState.algorithm -or $beforeBuild.fingerprint -ne $sourceTreeState.fingerprint) {
        throw "Gateway source tree changed during build. Rebuild before publishing release provenance."
    }
    Write-BuildProvenance `
        -GatewayRoot $repoRoot `
        -SourceTreeState $sourceTreeState `
        -ArtifactPaths $layout.ArtifactPaths
} finally {
    Pop-Location
    if ($null -eq $previousCargoBuildJobs) {
        Remove-Item Env:CARGO_BUILD_JOBS -ErrorAction SilentlyContinue
    } else {
        $env:CARGO_BUILD_JOBS = $previousCargoBuildJobs
    }
    if ($null -eq $previousCargoIncremental) {
        Remove-Item Env:CARGO_INCREMENTAL -ErrorAction SilentlyContinue
    } else {
        $env:CARGO_INCREMENTAL = $previousCargoIncremental
    }
    if ($null -eq $previousMsvcLinker) {
        Remove-Item Env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER -ErrorAction SilentlyContinue
    } else {
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = $previousMsvcLinker
    }
}
