param(
    [Parameter(Mandatory)][string]$ReferenceRoot,
    [Parameter(Mandatory)][string]$SpiderMonkeyRoot,
    [Parameter(Mandatory)][string]$LlvmBin,
    [Parameter(Mandatory)][string]$WorkRoot,
    [ValidateRange(1,4)][int]$Jobs = 2,
    [string]$RuntimeLicenses
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot "package-release/artifact-copy.ps1")
. (Join-Path $PSScriptRoot "package-release/aistudio-runtime.ps1")
$revision = '9b694a6b7c6439db1767a577994dfcc87a3cf588'
foreach ($path in @($ReferenceRoot,$SpiderMonkeyRoot,$LlvmBin,$WorkRoot)) {
    if ($path -notmatch '^[A-Za-z]:[\\/]') { throw 'Explicit absolute non-UNC paths required.' }
}
$head = & git -C $ReferenceRoot rev-parse HEAD
if ($LASTEXITCODE -ne 0 -or $head.Trim() -ne $revision) { throw 'AIStudio2API source revision mismatch.' }
& git -C $ReferenceRoot diff --quiet HEAD -- internal/waa LICENSE
if ($LASTEXITCODE -ne 0) { throw 'AIStudio2API sources or license have local changes.' }
if ($PSBoundParameters.ContainsKey('RuntimeLicenses')) {
    if ($RuntimeLicenses -notmatch '^[A-Za-z]:[\\/]') { throw 'RuntimeLicenses must be an absolute local path.' }
    $extras = & git -C $ReferenceRoot ls-files --others -- internal/waa
    if ($LASTEXITCODE -ne 0 -or $extras) { throw 'AIStudio2API build tree must contain only tracked inputs.' }
    Assert-UnlinkedPackagePath $WorkRoot
    Assert-UnlinkedPackagePath (Join-Path $ReferenceRoot 'LICENSE')
    foreach ($notice in @('NOTICE.txt', 'MPL-2.0.txt')) {
        $path = Join-Path $RuntimeLicenses $notice
        Assert-UnlinkedPackagePath $path
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing runtime license: $notice" }
    }
}
$work = Join-Path $WorkRoot ('aistudio-proof-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path (Join-Path $work 'internal') -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $work 'cmd\gateway-proof') -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $ReferenceRoot 'internal\waa') -Destination (Join-Path $work 'internal') -Recurse
Copy-Item -LiteralPath (Join-Path $ReferenceRoot 'LICENSE') -Destination (Join-Path $work 'AIStudio2API-LICENSE')
$sources = Join-Path $PSScriptRoot 'aistudio-proof'
Copy-Item -Path (Join-Path $sources '*.go') -Destination (Join-Path $work 'cmd\gateway-proof')
Copy-Item -LiteralPath (Join-Path $sources 'go.mod'),(Join-Path $sources 'go.sum') -Destination $work
# Bind the receipt to the staged build inputs, not a later checkout snapshot.
$sourceFiles = @(Get-ChildItem -LiteralPath (Join-Path $work 'cmd\gateway-proof') -File -Filter '*.go')
$sourceFiles += @(Get-Item -LiteralPath (Join-Path $work 'go.mod'),(Join-Path $work 'go.sum'))
$sourceInventory = @($sourceFiles | ForEach-Object {
    @{name=$_.Name;sha256=(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash}
})
$settings = @{
    CC = Join-Path $LlvmBin 'x86_64-w64-mingw32-clang.exe'
    CXX = Join-Path $LlvmBin 'x86_64-w64-mingw32-clang++.exe'
    CGO_CXXFLAGS = "-I$SpiderMonkeyRoot\include"
    CGO_LDFLAGS = "-L$SpiderMonkeyRoot\lib"
    CGO_ENABLED = '1'; GOTOOLCHAIN = 'go1.27.5'; GOMAXPROCS = "$Jobs"
    GOCACHE = Join-Path $WorkRoot 'go-cache'
    GOMODCACHE = Join-Path $WorkRoot 'go-mod-cache'
    GOTMPDIR = Join-Path $WorkRoot 'go-tmp'
}
New-Item -ItemType Directory -Path $settings.GOTMPDIR -Force | Out-Null
$saved = @{}
try {
    foreach ($name in $settings.Keys) {
        $saved[$name] = [Environment]::GetEnvironmentVariable($name,'Process')
        [Environment]::SetEnvironmentVariable($name,$settings[$name],'Process')
    }
    Push-Location $work
    try {
        & go build -mod=readonly -p $Jobs -o (Join-Path $work 'aistudio-proof.exe') ./cmd/gateway-proof
        if ($LASTEXITCODE -ne 0) { throw 'AI Studio native proof build failed.' }
    } finally { Pop-Location }
    $exe = Join-Path $work 'aistudio-proof.exe'
    $receipt = @{ buildKind='devtest'; dependencyKind='aistudio-native-proof'; browserRequired=$false;
        sourceRevision=$revision; executable=$exe; sha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash;
        toolchain=$settings.GOTOOLCHAIN; sourceFiles=$sourceInventory }
    if ($PSBoundParameters.ContainsKey('RuntimeLicenses')) {
        $receipt.runtimeDir = New-AistudioDevtestRuntime $work $RuntimeLicenses $receipt
    }
    [IO.File]::WriteAllText((Join-Path $work 'build-receipt.json'),($receipt | ConvertTo-Json -Depth 6),[Text.UTF8Encoding]::new($false))
    $receipt | ConvertTo-Json -Depth 6
} finally {
    foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable($name,$saved[$name],'Process') }
}
