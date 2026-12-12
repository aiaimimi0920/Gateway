[CmdletBinding()]
param(
    [ValidateSet("api", "web", "desktop")][string]$Edition = "desktop",
    [ValidateRange(1, 32)][int]$Jobs = [Math]::Max(1, [Math]::Min(6, [Environment]::ProcessorCount)),
    [string]$VersionId = "gateway-devtest-$(Get-Date -Format 'yyyyMMdd-HHmmss')",
    [string]$ReleaseRoot = "",
    [switch]$Isolated,
    [switch]$WithAistudioWeb,
    [switch]$DryRun
)
# Stage locally; publish to the sibling Release tree unless overridden.
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "package-release/artifact-copy.ps1")
. (Join-Path $PSScriptRoot "package-release/aistudio-runtime.ps1")
$gatewayRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$scratch = Join-Path $gatewayRoot ".tmp\gateway-devtest-packages"
$release = if ([string]::IsNullOrWhiteSpace($ReleaseRoot)) {
    [IO.Path]::GetFullPath((Join-Path $gatewayRoot "..\Release\Gateway"))
} else {
    [IO.Path]::GetFullPath($ReleaseRoot)
}
if ($VersionId -notmatch '^gateway-devtest-[A-Za-z0-9][A-Za-z0-9._-]*$') { throw "Invalid devtest VersionId" }
$destination = Join-Path $release $VersionId
$package = Join-Path $scratch $VersionId
Assert-UnlinkedPackagePath $package
Assert-UnlinkedPackagePath $destination
if (Test-Path -LiteralPath $destination) { throw "Destination already exists: $destination" }
$includeStudio = $WithAistudioWeb -or $env:GATEWAY_AISTUDIO_BUILD_ROOT -or $env:GATEWAY_AISTUDIO_RUNTIME_DIR
if ($includeStudio) {
    $runtime = Resolve-AistudioDevtestRuntime $gatewayRoot $Jobs -DryRun:$DryRun
}
if ($DryRun) {
    & "$PSScriptRoot/build-gateway-devtest.ps1" -Edition $Edition -Jobs $Jobs -Isolated:$Isolated -DryRun
    "package buildKind=devtest staging=$scratch destination=$destination"
    return
}
& "$PSScriptRoot/build-gateway-devtest.ps1" -Edition $Edition -Jobs $Jobs -Isolated:$Isolated
$previousRuntime = $env:GATEWAY_AISTUDIO_RUNTIME_DIR
try {
    if ($includeStudio) { $env:GATEWAY_AISTUDIO_RUNTIME_DIR = $runtime }
    & "$PSScriptRoot/package-gateway-release.ps1" -Edition $Edition -BuildKind devtest -VersionId $VersionId `
        -SkipBuild -UseExampleRoutes -ReleaseRoot $scratch -AllowCustomReleaseRoot
} finally {
    $env:GATEWAY_AISTUDIO_RUNTIME_DIR = $previousRuntime
}
Assert-UnlinkedPackagePath $package
Assert-UnlinkedPackagePath $destination
if ($includeStudio) {
    Assert-AistudioDevtestRuntime (Join-Path $gatewayRoot "scripts") (Join-Path $package "scripts/aistudio-http/runtime") -Bundled
}
New-Item -ItemType Directory -Path $release -Force | Out-Null
# Atomic same-volume move avoids re-copying ~6,000 staged files while failing closed on destination races.
$sameVolume = [string]::Equals([IO.Path]::GetPathRoot($package), [IO.Path]::GetPathRoot($destination), [StringComparison]::OrdinalIgnoreCase)
if ($sameVolume) {
    [System.IO.Directory]::Move($package, $destination)
} else {
    New-Item -ItemType Directory -Path $destination -ErrorAction Stop | Out-Null
    Get-ChildItem -LiteralPath $package -Force | Copy-Item -Destination $destination -Recurse
}
& "$PSScriptRoot/smoke-gateway-ui-release.ps1" -ReleaseDir $destination
Write-Host "[gateway-devtest] published $destination"
