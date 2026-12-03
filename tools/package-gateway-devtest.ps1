[CmdletBinding()]
param(
    [ValidateSet("api", "web", "desktop")][string]$Edition = "desktop",
    [ValidateRange(1, 32)][int]$Jobs = [Math]::Max(1, [Math]::Min(6, [Environment]::ProcessorCount)),
    [string]$VersionId = "gateway-devtest-$(Get-Date -Format 'yyyyMMdd-HHmmss')",
    [string]$ReleaseRoot = "",
    [switch]$Isolated,
    [switch]$DryRun
)
# All disposable staging stays in linshi; published packages land in canonical release/Gateway unless overridden.
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$gatewayRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$scratch = "C:\Users\Public\nas_home\AI\GameEditor\linshi\gateway-devtest-packages"
$release = if ([string]::IsNullOrWhiteSpace($ReleaseRoot)) {
    Join-Path $gatewayRoot "release\Gateway"
} else {
    [IO.Path]::GetFullPath($ReleaseRoot)
}
if ($VersionId -notmatch '^gateway-devtest-[A-Za-z0-9][A-Za-z0-9._-]*$') { throw "Invalid devtest VersionId" }
$destination = Join-Path $release $VersionId
if (Test-Path -LiteralPath $destination) { throw "Destination already exists: $destination" }
if ($DryRun) {
    & "$PSScriptRoot/build-gateway-devtest.ps1" -Edition $Edition -Jobs $Jobs -Isolated:$Isolated -DryRun
    "package buildKind=devtest staging=$scratch destination=$destination"
    return
}
& "$PSScriptRoot/build-gateway-devtest.ps1" -Edition $Edition -Jobs $Jobs -Isolated:$Isolated
& "$PSScriptRoot/package-gateway-release.ps1" -Edition $Edition -BuildKind devtest -VersionId $VersionId `
    -SkipBuild -UseExampleRoutes -ReleaseRoot $scratch -AllowCustomReleaseRoot
$package = Join-Path $scratch $VersionId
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
