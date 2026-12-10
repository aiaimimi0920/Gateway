[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet("preflight", "fetch", "test", "package")][string]$Action,
    [string]$Root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot "../..")),
    [ValidateSet("api", "web", "desktop")][string]$Edition = "desktop",
    [ValidateRange(1, 6)][int]$Jobs = 3,
    [string]$Filter = "test(dots)",
    [string]$VersionId = "gateway-devtest-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
if ($PSVersionTable.PSVersion.Major -lt 7) { throw "Run with the project-private pwsh.exe (PowerShell 7)." }
. (Join-Path $PSScriptRoot "environment.ps1")
$rootPath = Resolve-RemoteBuildWorkspace $Root
$tools = Join-Path $rootPath ".build-tools"
$null = Resolve-RemoteBuildWorkspace $tools
if ((Test-Path -LiteralPath "$tools/build.lock") -and
    ((Get-Item -LiteralPath "$tools/build.lock").Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw "Linked build lock rejected."
}
$lock = [IO.File]::Open((Join-Path $tools "build.lock"), [IO.FileMode]::OpenOrCreate,
    [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
$started = [DateTimeOffset]::UtcNow
$receipt = [ordered]@{
    schemaVersion = 1; host = [Environment]::MachineName; action = $Action; edition = $Edition
    jobs = $Jobs; startedAt = $started.ToString("o"); commands = @(); source = $null
    success = $false; failure = $null; artifacts = @()
}
function Invoke-Checked([string]$Command, [string[]]$Arguments) {
    $receipt.commands += @(@{ command = $Command; arguments = $Arguments })
    Write-Host "[remote-build] $Command $($Arguments -join ' ')"
    & $Command @Arguments
    if ($LASTEXITCODE -ne 0) { throw "Command failed ($LASTEXITCODE): $Command" }
}
function Read-SourceProof {
    $result = & $env:PYTHON "$PSScriptRoot/verify.py" --root $rootPath
    if ($LASTEXITCODE -ne 0) { throw "Frozen source verification failed." }
    return ($result | ConvertFrom-Json)
}
function Read-Version([string]$Command, [string[]]$Arguments) {
    $result = & $Command @Arguments
    if ($LASTEXITCODE -ne 0) { throw "Tool preflight failed ($LASTEXITCODE): $Command" }
    return ($result | Out-String).Trim()
}
Push-Location -LiteralPath $rootPath
try {
    $null = Initialize-RemoteBuildEnvironment -Root $rootPath -Jobs $Jobs
    $receipt.versions = [ordered]@{
        rustc = Read-Version "rustc" @("--version")
        cargo = Read-Version "cargo" @("--version")
        git = Read-Version "git" @("--version")
        node = Read-Version "node" @("--version")
        npm = Read-Version "npm" @("--version")
        nextest = Read-Version "cargo-nextest" @("nextest", "--version")
        python = Read-Version $env:PYTHON @("--version")
        cmake = Read-Version "cmake" @("--version")
        nasm = Read-Version "nasm" @("-v")
    }
    if ($Action -eq "preflight") {
        $receipt.versions | ConvertTo-Json
    } else {
        $receipt.source = Read-SourceProof
        switch ($Action) {
            "fetch" {
                Invoke-Checked "cargo" @("fetch", "--locked", "--target", "x86_64-pc-windows-msvc")
                Invoke-Checked "npm" @("ci", "--prefix", "scripts", "--no-audit", "--no-fund")
                if ($Edition -ne "api") {
                    Invoke-Checked "cargo" @("fetch", "--locked", "--target", "x86_64-pc-windows-msvc",
                        "--manifest-path", "apps/desktop/src-tauri/Cargo.toml")
                    Invoke-Checked "npm" @("ci", "--prefix", "apps/desktop", "--no-audit", "--no-fund")
                }
            }
            "test" {
                Invoke-Checked "cargo" @("nextest", "run", "--locked", "--offline", "--lib",
                    "--no-default-features", "--features", "runtime-defaults", "--jobs", "$Jobs",
                    "-E", $Filter)
            }
            "package" {
                Invoke-Checked "pwsh" @("-NoProfile", "-File", "tools/package-gateway-devtest.ps1",
                    "-Edition", $Edition, "-Jobs", "$Jobs", "-VersionId", $VersionId,
                    "-ReleaseRoot", "$tools/packages")
                $package = Join-Path "$tools/packages" $VersionId
                $receipt.artifacts = @(Get-ChildItem -LiteralPath $package -File -Recurse |
                    ForEach-Object { @{
                        path = [IO.Path]::GetRelativePath($rootPath, $_.FullName).Replace('\', '/')
                        bytes = $_.Length; sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
                    } })
            }
        }
        $after = Read-SourceProof
        if ($receipt.source.sourceReceiptSha256 -ne $after.sourceReceiptSha256) {
            throw "Source receipt changed during remote action."
        }
    }
    $receipt.success = $true
} catch {
    $receipt.failure = $_.Exception.Message
    throw
} finally {
    $receipt.finishedAt = [DateTimeOffset]::UtcNow.ToString("o")
    $name = "$Action-$($started.ToString('yyyyMMddTHHmmssfffZ')).json"
    $path = Join-Path "$tools/receipts" $name
    [IO.File]::WriteAllText($path, ($receipt | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
    Write-Host "[remote-build] receipt=$path success=$($receipt.success)"
    Pop-Location
    $lock.Dispose()
}
