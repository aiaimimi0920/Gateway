# No credential files are accepted. Node validates the opt-in runtime manifest and source/hash bindings.
function Copy-AistudioHttpRuntime([string]$ScriptsRoot, [string]$PackageScripts, [string]$BuildKind) {
    $validator = Join-Path $PSScriptRoot "aistudio-runtime.mjs"
    if (Get-Command rtk -ErrorAction SilentlyContinue) {
        & rtk proxy node $validator $ScriptsRoot $PackageScripts $BuildKind
    } else {
        & node $validator $ScriptsRoot $PackageScripts $BuildKind
    }
    if ($LASTEXITCODE -ne 0) { throw "AI Studio native runtime package validation failed." }
}

function Assert-AistudioDevtestRuntime([string]$ScriptsRoot, [string]$RuntimeDir, [switch]$Bundled) {
    if ([string]::IsNullOrWhiteSpace($RuntimeDir)) {
        throw "AI Studio Web: missing aistudio-proof.exe. Configure GATEWAY_AISTUDIO_BUILD_ROOT or a verified GATEWAY_AISTUDIO_RUNTIME_DIR on the build host."
    }
    $validator = Join-Path $PSScriptRoot "aistudio-runtime.mjs"
    $mode = if ($Bundled) { "--verify-bundle" } else { "--verify-devtest" }
    & node $validator $mode $ScriptsRoot $RuntimeDir
    if ($LASTEXITCODE -ne 0) { throw "AI Studio native runtime devtest validation failed." }
}

# The desktop package is the only published artifact. A build host can supply
# local build inputs instead of maintaining a separately packaged binary.
function Resolve-AistudioDevtestRuntime([string]$GatewayRoot, [int]$Jobs, [switch]$DryRun) {
    $build = $env:GATEWAY_AISTUDIO_BUILD_ROOT
    if (-not $build) {
        Assert-AistudioDevtestRuntime (Join-Path $GatewayRoot "scripts") $env:GATEWAY_AISTUDIO_RUNTIME_DIR | Out-Host
        return $env:GATEWAY_AISTUDIO_RUNTIME_DIR
    }
    if ($env:GATEWAY_AISTUDIO_RUNTIME_DIR) { throw "Select only one AI Studio build source." }
    if ($build -notmatch '^[A-Za-z]:[\\/]') { throw "AI Studio build inputs require an absolute local path." }
    foreach ($name in @("reference", "spidermonkey", "llvm/bin", "licenses")) {
        $dir = Join-Path $build $name
        Assert-UnlinkedPackagePath $dir
        if (-not (Test-Path -LiteralPath $dir -PathType Container)) { throw "Missing AI Studio build input: $name" }
    }
    if ($DryRun) {
        Write-Host "[gateway-devtest] plan: build and verify AI Studio Web inside the Gateway package"
        return
    }
    $parameters = @{
        ReferenceRoot = Join-Path $build "reference"
        SpiderMonkeyRoot = Join-Path $build "spidermonkey"
        LlvmBin = Join-Path $build "llvm/bin"
        RuntimeLicenses = Join-Path $build "licenses"
        WorkRoot = Join-Path $GatewayRoot "target/aistudio-native"
        Jobs = [Math]::Min(4, $Jobs)
    }
    $result = & (Join-Path $GatewayRoot "tools/build-aistudio-proof.ps1") @parameters
    $receipt = ($result -join [Environment]::NewLine) | ConvertFrom-Json
    if (-not $receipt.runtimeDir) { throw "AI Studio Web build did not produce a verified runtime." }
    return $receipt.runtimeDir
}

# Used only for a fresh local build. Never turn a discovered executable or an
# arbitrary receipt file into a runtime. Only the allowlisted files leave Work.
function New-AistudioDevtestRuntime([string]$Work, [string]$RuntimeLicenses, [hashtable]$Receipt) {
    $runtime = Join-Path $Work "runtime"
    Assert-UnlinkedPackagePath $runtime
    New-Item -ItemType Directory -Path $runtime -ErrorAction Stop | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $runtime "licenses") -ErrorAction Stop | Out-Null
    $inputs = [ordered]@{
        "aistudio-proof.exe" = Join-Path $Work "aistudio-proof.exe"
        "licenses/AIStudio2API-LICENSE.txt" = Join-Path $Work "AIStudio2API-LICENSE"
        "licenses/MPL-2.0.txt" = Join-Path $RuntimeLicenses "MPL-2.0.txt"
        "licenses/NOTICE.txt" = Join-Path $RuntimeLicenses "NOTICE.txt"
    }
    $remaining = 128MB
    $files = foreach ($entry in $inputs.GetEnumerator()) {
        Assert-UnlinkedPackagePath $entry.Value
        $file = Get-Item -LiteralPath $entry.Value -ErrorAction Stop
        if ($file.PSIsContainer -or $file.Length -le 0 -or $file.Length -gt $remaining) {
            throw "AI Studio runtime input has invalid size: $($entry.Key)"
        }
        $remaining -= $file.Length
        $target = Join-Path $runtime $entry.Key
        [IO.File]::Copy($file.FullName, $target, $false)
        $sha = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
        if ($entry.Key -eq "aistudio-proof.exe" -and $sha -ne $Receipt.sha256) {
            throw "AI Studio native executable changed after build."
        }
        @{ path=$entry.Key; bytes=$file.Length; sha256=$sha }
    }
    $manifest = @{
        schemaVersion=1; buildKind=$Receipt.buildKind; sourceRevision=$Receipt.sourceRevision
        helperSourceFiles=$Receipt.sourceFiles; files=@($files)
    }
    $encoded = [Text.UTF8Encoding]::new($false).GetBytes(($manifest | ConvertTo-Json -Depth 6))
    $stream = [IO.File]::Open((Join-Path $runtime "runtime-manifest.json"), [IO.FileMode]::CreateNew)
    try { $stream.Write($encoded, 0, $encoded.Length) } finally { $stream.Dispose() }
    Assert-AistudioDevtestRuntime (Join-Path $PSScriptRoot "../../scripts") $runtime | Out-Null
    return $runtime
}
