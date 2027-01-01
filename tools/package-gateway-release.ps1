[CmdletBinding()]
param(
    [string]$SourceRoot = "",
    [string]$VersionId = "",
    [string]$ReleaseRoot = "",
    [switch]$StageOnly,
    [switch]$SkipBuild,
    [switch]$UseExampleRoutes,
    [switch]$AllowCustomReleaseRoot,
    [ValidateSet("api", "web", "desktop")][string]$Edition = "desktop",
    [ValidateSet("release", "devtest")][string]$BuildKind = "release",
    [ValidateRange(0, 32)][int]$Jobs = 0,
    [Alias("CleanStage", "CleanStaging")]
    [switch]$Clean
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "package-release/artifact-copy.ps1")
. (Join-Path $PSScriptRoot "package-release/source-provenance.ps1")
. (Join-Path $PSScriptRoot "package-release/chatgpt-browser-runtime.ps1")
. (Join-Path $PSScriptRoot "release-editions.ps1")

function Resolve-FullPath {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [switch]$RequireExisting
    )

    $fullPath = [System.IO.Path]::GetFullPath($Path)
    if ($RequireExisting -and -not (Test-Path -LiteralPath $fullPath)) {
        throw "Path does not exist: $fullPath"
    }
    return $fullPath
}

function Resolve-GatewayRoot {
    param([Parameter(Mandatory = $true)][string]$Path)

    $candidate = Resolve-FullPath -Path $Path -RequireExisting
    $item = Get-Item -LiteralPath $candidate
    if (-not $item.PSIsContainer) {
        throw "SourceRoot must be a directory: $candidate"
    }

    $nestedGateway = Join-Path $candidate "Gateway"
    if ((Test-Path -LiteralPath (Join-Path $candidate "Cargo.toml") -PathType Leaf) -or
        (Test-Path -LiteralPath (Join-Path $candidate "target") -PathType Container)) {
        return $candidate
    }
    if (Test-Path -LiteralPath (Join-Path $nestedGateway "Cargo.toml") -PathType Leaf) {
        return (Resolve-FullPath -Path $nestedGateway -RequireExisting)
    }

    # Fixture and dry-run callers may provide a reduced Gateway tree without
    # Cargo metadata; in that case the supplied directory is the source root.
    return $candidate
}

function Assert-VersionId {
    param([Parameter(Mandatory = $true)][string]$Value)

    if ([string]::IsNullOrWhiteSpace($Value)) {
        throw "VersionId must not be empty."
    }
    if ($Value -notmatch "^[A-Za-z0-9][A-Za-z0-9._-]*$") {
        throw "VersionId contains unsupported path characters: $Value"
    }
}

function Assert-PathUnderRoot {
    param(
        [Parameter(Mandatory = $true)][string]$Root,
        [Parameter(Mandatory = $true)][string]$Path
    )

    $rootFull = (Resolve-FullPath -Path $Root).TrimEnd("\", "/") + [System.IO.Path]::DirectorySeparatorChar
    $pathFull = Resolve-FullPath -Path $Path
    if (-not $pathFull.StartsWith($rootFull, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Refusing to write outside the release root. Root=[$Root] Path=[$Path]"
    }
}

function Assert-CanonicalReleaseRoot {
    param(
        [Parameter(Mandatory = $true)][string]$GatewayRoot,
        [Parameter(Mandatory = $true)][string]$ReleaseRoot,
        [switch]$AllowCustom
    )

    $canonical = Resolve-FullPath -Path (Join-Path $GatewayRoot "..\Release\Gateway")
    $requested = Resolve-FullPath -Path $ReleaseRoot
    if (-not [string]::Equals($requested, $canonical, [System.StringComparison]::OrdinalIgnoreCase) -and
        -not $AllowCustom) {
        throw "ReleaseRoot must be $canonical. Use -AllowCustomReleaseRoot only for isolated test/development staging."
    }
    return $requested
}

function Remove-NewlyPublishedRelease {
    param(
        [Parameter(Mandatory = $true)][string]$Destination,
        [Parameter(Mandatory = $true)][string]$ReleaseRoot
    )

    Assert-PathUnderRoot -Root $ReleaseRoot -Path $Destination
    if (-not (Test-Path -LiteralPath $Destination -PathType Container)) {
        return
    }

    Remove-Item -LiteralPath $Destination -Recurse -Force -ErrorAction Stop
    if (Test-Path -LiteralPath $Destination) {
        throw "Newly published release still exists after rollback: $Destination"
    }
}

function Get-RelativeUnixPath {
    param(
        [Parameter(Mandatory = $true)][string]$BasePath,
        [Parameter(Mandatory = $true)][string]$Path
    )

    $baseRoot = (Resolve-FullPath -Path $BasePath).TrimEnd("\", "/")
    $pathFull = Resolve-FullPath -Path $Path
    if ([string]::Equals($baseRoot, $pathFull.TrimEnd("\", "/"), [System.StringComparison]::OrdinalIgnoreCase)) {
        return "."
    }
    $baseFull = $baseRoot + [System.IO.Path]::DirectorySeparatorChar
    $baseUri = New-Object System.Uri($baseFull)
    $pathUri = New-Object System.Uri($pathFull)
    return [System.Uri]::UnescapeDataString($baseUri.MakeRelativeUri($pathUri).ToString()).Replace("\", "/")
}

function Write-Utf8NoBom {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Value
    )

    $parent = Split-Path -Parent $Path
    New-Item -ItemType Directory -Path $parent -Force | Out-Null
    [System.IO.File]::WriteAllText($Path, $Value, [System.Text.UTF8Encoding]::new($false))
}

function Write-Ascii {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Value
    )

    $parent = Split-Path -Parent $Path
    New-Item -ItemType Directory -Path $parent -Force | Out-Null
    [System.IO.File]::WriteAllText($Path, $Value, [System.Text.ASCIIEncoding]::new())
}

function Resolve-PowerShellExecutable {
    $pwsh = Get-Command "pwsh" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -ne $pwsh) {
        return $pwsh.Source
    }

    $powershell = Get-Command "powershell" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -ne $powershell) {
        return $powershell.Source
    }

    throw "Neither pwsh nor powershell is available to invoke the Gateway build script."
}

if ([string]::IsNullOrWhiteSpace($SourceRoot)) {
    $SourceRoot = Join-Path $PSScriptRoot ".."
}
if ([string]::IsNullOrWhiteSpace($VersionId)) {
    $VersionId = "gateway-$BuildKind-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
}
if ($BuildKind -eq "devtest" -and $VersionId -notlike "gateway-devtest-*") {
    throw "Fast manual-test package VersionId must start with gateway-devtest-."
}

Assert-VersionId -Value $VersionId
$gatewayRoot = Resolve-GatewayRoot -Path $SourceRoot
$layout = Get-GatewayEditionLayout -Root $gatewayRoot -Edition $Edition -BuildKind $BuildKind
if ([string]::IsNullOrWhiteSpace($ReleaseRoot)) {
    $ReleaseRoot = Join-Path $gatewayRoot "..\Release\Gateway"
}
$releaseRootFull = Assert-CanonicalReleaseRoot `
    -GatewayRoot $gatewayRoot `
    -ReleaseRoot $ReleaseRoot `
    -AllowCustom:$AllowCustomReleaseRoot
$destination = Resolve-FullPath -Path (Join-Path $releaseRootFull $VersionId)
Assert-PathUnderRoot -Root $releaseRootFull -Path $destination
Assert-UnlinkedPackagePath $destination
$evidenceVersionRoot = Resolve-FullPath -Path (Join-Path $gatewayRoot "target\release-evidence\$VersionId")
$evidenceProvenancePath = Resolve-FullPath -Path (Join-Path $evidenceVersionRoot "gateway-build-provenance.json")
Assert-ArtifactPathWithoutLinks -Root $gatewayRoot -Path $evidenceProvenancePath

if (Test-Path -LiteralPath $destination) {
    throw "Release destination already exists and is immutable: $destination. Choose a new VersionId."
}
if (Test-Path -LiteralPath $evidenceVersionRoot -PathType Leaf) {
    throw "Release evidence destination must be a directory: $evidenceVersionRoot"
}
if (Test-Path -LiteralPath $evidenceProvenancePath) {
    throw "Evidence build provenance already exists and is immutable: $evidenceProvenancePath. Choose a new VersionId."
}

$buildSkipped = $StageOnly -or $SkipBuild
if (-not $buildSkipped) {
    $buildScript = Join-Path $gatewayRoot "tools\build-gateway-release.ps1"
    if ($BuildKind -eq "devtest") { $buildScript = Join-Path $gatewayRoot "tools\build-gateway-devtest.ps1" }
    if (-not (Test-Path -LiteralPath $buildScript -PathType Leaf)) {
        throw "Gateway build script is missing: $buildScript. Use -StageOnly or -SkipBuild for existing artifacts."
    }

    $powershellExecutable = Resolve-PowerShellExecutable
    Write-Output "[gateway-package] building Gateway binaries"
    $buildArgs = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $buildScript, "-Edition", $Edition)
    if ($Jobs -gt 0) { $buildArgs += @("-Jobs", "$Jobs") }
    & $powershellExecutable @buildArgs
    if ($LASTEXITCODE -ne 0) {
        throw "Gateway build failed with exit code $LASTEXITCODE"
    }
}

$headlessSource = $layout.GatewayPath
$uiSource = $layout.UiPath
foreach ($requiredBinary in $layout.ArtifactPaths) {
    if (-not (Test-Path -LiteralPath $requiredBinary -PathType Leaf)) {
        throw "Required Gateway build artifact is missing: $requiredBinary"
    }
}

# Uploaded candidates must opt into example configuration without rewriting
# developer routes or changing the default behavior of local packaging.
$routesSourceName = if ($UseExampleRoutes) { "routes.example.yaml" } else { "routes.yaml" }
$routesSource = Join-Path $gatewayRoot $routesSourceName
if (-not (Test-Path -LiteralPath $routesSource -PathType Leaf)) {
    throw "Required Gateway route configuration is missing: $routesSource"
}
$environmentTemplateSource = Join-Path $gatewayRoot ".env.example"
if (-not (Test-Path -LiteralPath $environmentTemplateSource -PathType Leaf)) {
    throw "Required Gateway environment template is missing: $environmentTemplateSource"
}
$buildProvenanceSource = $layout.ProvenancePath

$manifestsSource = Join-Path $gatewayRoot "manifests"
$scriptsSource = Join-Path $gatewayRoot "scripts"
$deploySource = Join-Path $gatewayRoot "deploy"
$toolsSource = Join-Path $gatewayRoot "tools"
# The backend in every edition embeds WAA. Reuse the complete license texts
# already in source control; never ship a build cache or an entire docs tree.
$documentationPayload = [ordered]@{
    "docs/licenses/aistudio-waa/AIStudio2API-MIT.txt" = "crates/gateway-aistudio-waa/assets/AIStudio2API-LICENSE"
    "docs/licenses/aistudio-waa/MPL-2.0.txt" = "docs/third-party/symphonia/MPL-2.0.txt"
}
foreach ($document in @(
    "docs/licenses/aistudio-waa/NOTICE.md",
    "docs/key-cash-billing.md",
    "docs/server-storage-authority.md",
    "docs/provider-accio-db-refresh.md",
    "docs/providers/commandcode-server-probe-audit-contract.md"
)) {
    $documentationPayload[$document] = $document
}
if ($layout.DesktopUi) {
    $trayLicense = "docs/licenses/loom-tray-MIT.txt"
    $documentationPayload[$trayLicense] = $trayLicense
}
$deployPayloadRelativePaths = @(
    ".env.example",
    "README.md",
    "docker-compose.local.yml",
    "docker-compose.yml",
    "springbok.vps.json",
    "springbok.ssh.json",
    "docker-deploy.sh",
    "docker-entrypoint.sh",
    # The compose files provision their own PostgreSQL and seed it from these
    # files on first boot; without the schema the console's live concurrency,
    # cost and success-rate panels answer 503 "PostgreSQL 尚未配置", and without
    # the bootstrap rows every relay request fails with
    # 404 "AI gateway project 不存在".
    "postgres\initdb\001-gateway-schema.sql",
    "postgres\initdb\002-gateway-bootstrap.sql",
    "postgres\initdb\003-gateway-standalone-constraints.sql",
    "postgres\initdb\004-gateway-key-cash.sql",
    "postgres\initdb\005-gateway-refresh-authority.sql",
    "postgres\initdb\006-gateway-luma-mcp-creation.sql",
    "postgres\initdb\007-gateway-internal-model-probe-audits.sql",
    "postgres\initdb\008-gateway-sap-response-receipts.sql",
    "postgres\initdb\009-gateway-sap-response-mutations.sql",
    "postgres\initdb\010-gateway-sap-response-route-pins.sql",
    "postgres\initdb\011-gateway-sap-response-recovery.sql",
    "postgres\initdb\012-gateway-sap-probe-evidence.sql",
    "postgres\initdb\013-gateway-server-route-authority.sql"
)
foreach ($requiredDirectory in @($manifestsSource, $scriptsSource, $deploySource, $toolsSource)) {
    if (-not (Test-Path -LiteralPath $requiredDirectory -PathType Container)) {
        throw "Required Gateway support directory is missing: $requiredDirectory"
    }
}

$artifactRelativePaths = $layout.ArtifactRelativePaths
$sourceTreeState = Get-SourceTreeState -Root $gatewayRoot
$buildProvenance = Assert-BuildProvenance `
    -GatewayRoot $gatewayRoot `
    -SourceTreeState $sourceTreeState `
    -ArtifactRelativePaths $artifactRelativePaths `
    -Edition $Edition -BuildKind $BuildKind -ProvenanceRelativePath $layout.ProvenanceRelativePath
$receiptHash = Get-FastFileSha256Hex -LiteralPath $buildProvenanceSource

$routesExampleSource = Join-Path $gatewayRoot "routes.example.yaml"
$routeSources = [System.Collections.Generic.List[object]]::new()
$routeSources.Add([pscustomobject]@{
    source = $routesSource
    destination = "routes.yaml"
}) | Out-Null
if (Test-Path -LiteralPath $routesExampleSource -PathType Leaf) {
    $routeSources.Add([pscustomobject]@{
        source = $routesExampleSource
        destination = "routes.example.yaml"
    }) | Out-Null
}

# Repeat the immutable destination checks after build/provenance validation to
# close the window where another process could claim the version id.
if (Test-Path -LiteralPath $destination) {
    throw "Release destination already exists and is immutable: $destination. Choose a new VersionId."
}
if (Test-Path -LiteralPath $evidenceProvenancePath) {
    throw "Evidence build provenance already exists and is immutable: $evidenceProvenancePath. Choose a new VersionId."
}
Assert-UnlinkedPackagePath $destination
New-Item -ItemType Directory -Path $releaseRootFull -Force | Out-Null
Assert-PathUnderRoot -Root $releaseRootFull -Path $destination
$staging = Join-Path $releaseRootFull (".{0}.staging-{1}" -f $VersionId, [guid]::NewGuid().ToString("N"))
Assert-PathUnderRoot -Root $releaseRootFull -Path $staging
$published = $false

try {
    New-Item -ItemType Directory -Path $staging -Force | Out-Null
    Assert-PathUnderRoot -Root $releaseRootFull -Path $staging

    $exeRecords = [System.Collections.Generic.List[object]]::new()
    $supportRecords = [System.Collections.Generic.List[object]]::new()

    $headlessDestination = Copy-PayloadFile `
        -Source $headlessSource `
        -PackageRoot $staging `
        -DestinationRelativePath "gateway.exe"
    $exeRecords.Add((New-ArtifactRecord -PackageRoot $staging -Path $headlessDestination -Kind "exe"))

    if ($layout.DesktopUi) {
    $uiDestination = Copy-PayloadFile `
        -Source $uiSource `
        -PackageRoot $staging `
        -DestinationRelativePath "gateway-ui.exe"
    $exeRecords.Add((New-ArtifactRecord -PackageRoot $staging -Path $uiDestination -Kind "exe"))
    }

    $startupExample = Join-Path $gatewayRoot "gateway.example.json"
    if (Test-Path -LiteralPath $startupExample -PathType Leaf) {
        $exampleDestination = Copy-PayloadFile -Source $startupExample -PackageRoot $staging `
            -DestinationRelativePath "gateway.example.json"
        $supportRecords.Add((New-ArtifactRecord -PackageRoot $staging -Path $exampleDestination -Kind "startup-config-example"))
    }

    $environmentTemplateDestination = Copy-PayloadFile `
        -Source $environmentTemplateSource `
        -PackageRoot $staging `
        -DestinationRelativePath ".env.example"
    $supportRecords.Add((New-ArtifactRecord `
        -PackageRoot $staging `
        -Path $environmentTemplateDestination `
        -Kind "environment-template"))

    $buildProvenanceDestination = Copy-PayloadFile `
        -Source $buildProvenanceSource `
        -PackageRoot $staging `
        -DestinationRelativePath "gateway-build-provenance.json"
    $receiptRecord = New-ArtifactRecord `
        -PackageRoot $staging `
        -Path $buildProvenanceDestination `
        -Kind "build-provenance"
    if ($receiptRecord.sha256 -ne $receiptHash) { throw "Gateway build provenance changed during staging." }
    $supportRecords.Add($receiptRecord)
    foreach ($exe in $exeRecords) {
        $relative = $artifactRelativePaths | Where-Object { [IO.Path]::GetFileName($_) -eq $exe.name }
        $built = $buildProvenance.artifacts | Where-Object { $_.path -eq $relative }
        if ($exe.sha256 -ne $built.sha256 -or $exe.bytes -ne $built.bytes) {
            throw "Staged Gateway executable does not match build provenance: $($exe.name)"
        }
    }

    foreach ($routeSource in $routeSources) {
        $routeFile = Get-Item -LiteralPath $routeSource.source
        $routeDestination = Copy-PayloadFile `
            -Source $routeFile.FullName `
            -PackageRoot $staging `
            -DestinationRelativePath $routeSource.destination
        $supportRecords.Add((New-ArtifactRecord -PackageRoot $staging -Path $routeDestination -Kind "route-config"))
    }

    Copy-FilteredTree -Source $manifestsSource -Destination (Join-Path $staging "manifests")
    $manifestFiles = @(Get-ChildItem -LiteralPath (Join-Path $staging "manifests") -Recurse -File | Sort-Object FullName)
    foreach ($manifestFile in $manifestFiles) {
        $supportRecords.Add((New-ArtifactRecord -PackageRoot $staging -Path $manifestFile.FullName -Kind "gateway-manifest"))
    }

    Copy-FilteredTree -Source $scriptsSource -Destination (Join-Path $staging "scripts")
    Copy-ChatgptBrowserRuntime -ScriptsRoot $scriptsSource -PackageScripts (Join-Path $staging "scripts")
    $scriptFiles = @(Get-ChildItem -LiteralPath (Join-Path $staging "scripts") -Recurse -File | Sort-Object FullName)
    foreach ($scriptFile in $scriptFiles) {
        $supportRecords.Add((New-ArtifactRecord -PackageRoot $staging -Path $scriptFile.FullName -Kind "script"))
    }

    foreach ($deployRelativePath in $deployPayloadRelativePaths) {
        $deployDestination = Copy-PayloadFile `
            -Source (Join-Path $deploySource $deployRelativePath) `
            -PackageRoot $staging `
            -DestinationRelativePath (Join-Path "deploy" $deployRelativePath)
        $supportRecords.Add((New-ArtifactRecord `
            -PackageRoot $staging `
            -Path $deployDestination `
            -Kind "docker-deploy"))
    }
    foreach ($relativePath in $documentationPayload.Keys) {
        $documentSource = Join-Path $gatewayRoot $documentationPayload[$relativePath]
        Assert-ArtifactPathWithoutLinks -Root $gatewayRoot -Path $documentSource
        $document = Copy-PayloadFile `
            -Source $documentSource `
            -PackageRoot $staging `
            -DestinationRelativePath $relativePath
        $supportRecords.Add((New-ArtifactRecord -PackageRoot $staging -Path $document -Kind "documentation"))
    }

    Copy-FilteredTree `
        -Source $toolsSource `
        -Destination (Join-Path $staging "tools") `
        -ExcludedRootDirectories @("line-evidence", "cursor_sdk_operator", "remote-build") `
        -ExcludedFileNames @("run-gateway-line-evidence.ps1", "run-python-tests-fast.py", "probe-cursor-sdk-account.py", "workspace-scratch.mjs")
    $toolFiles = @(Get-ChildItem -LiteralPath (Join-Path $staging "tools") -Recurse -File | Sort-Object FullName)
    foreach ($toolFile in $toolFiles) {
        $supportRecords.Add((New-ArtifactRecord -PackageRoot $staging -Path $toolFile.FullName -Kind "tool"))
    }

    $payloadRecords = @($exeRecords.ToArray() + $supportRecords.ToArray())
    $routePaths = @($supportRecords | Where-Object { $_.kind -eq "route-config" } | ForEach-Object { $_.path })
    $sourceRevision = Get-GitValue -Root $gatewayRoot -GitArguments @("rev-parse", "HEAD")
    if ([string]::IsNullOrWhiteSpace($sourceRevision)) {
        $sourceRevision = "unknown"
    }
    $manifest = [ordered]@{
        schemaVersion = 1
        app = "Gateway"
        edition = $Edition
        buildKind = $BuildKind
        capabilities = [ordered]@{ managementUi = $layout.WebUi; desktopUi = $layout.DesktopUi }
        sourceProject = "Gateway"
        versionId = $VersionId
        sourceRevision = $sourceRevision
        sourceTreeFingerprint = $sourceTreeState.fingerprint
        sourceTreeDirty = $sourceTreeState.dirty
        sourceTree = [ordered]@{
            algorithm = $sourceTreeState.algorithm
            fingerprint = $sourceTreeState.fingerprint
            fileCount = $sourceTreeState.fileCount
            dirty = $sourceTreeState.dirty
        }
        buildTimestamp = Get-DeterministicBuildTimestamp -Root $gatewayRoot
        packagerVersion = "gateway-package/v3"
        target = "windows-x64"
        layout = [ordered]@{
            executables = @($layout.ExecutableNames)
            environmentTemplate = ".env.example"
            buildProvenance = "gateway-build-provenance.json"
            routes = @($routePaths)
            manifests = "manifests/"
            scripts = "scripts/"
            deploy = "deploy/"
            tools = "tools/"
        }
        exes = @($exeRecords.ToArray())
        supportFiles = @($supportRecords.ToArray())
        files = @($payloadRecords)
        checksums = "checksums.sha256"
    }

    if ($BuildKind -eq "devtest") {
        $publishSourceTreeState = Get-SourceTreeState -Root $gatewayRoot
        $manifest.sourceDrift = Get-DevtestSourceDrift $buildProvenance $sourceTreeState $publishSourceTreeState
    }
    $manifestPath = Join-Path $staging "manifest.json"
    Write-Utf8NoBom -Path $manifestPath -Value (($manifest | ConvertTo-Json -Depth 12) + [Environment]::NewLine)

    $checksumPath = Join-Path $staging "checksums.sha256"
    $knownHashes = [System.Collections.Generic.Dictionary[string, string]]::new([System.StringComparer]::Ordinal)
    foreach ($rec in $payloadRecords) {
        $knownHashes[[string]$rec.path] = [string]$rec.sha256
    }
    # Hash every file already selected into the payload, reusing known SHA-256 digests and hashing manifest.json once.
    $checksumFiles = @(Get-ChildItem -LiteralPath $staging -Recurse -File -Force |
        Where-Object { $_.FullName -ne (Resolve-FullPath -Path $checksumPath) } |
        Sort-Object FullName)
    $checksumLines = [System.Collections.Generic.List[string]]::new($checksumFiles.Count)
    foreach ($checksumFile in $checksumFiles) {
        $relative = Get-RelativeUnixPath -BasePath $staging -Path $checksumFile.FullName
        $hash = $null
        if (-not $knownHashes.TryGetValue($relative, [ref]$hash)) {
            $hash = Get-FastFileSha256Hex -LiteralPath $checksumFile.FullName
        }
        $checksumLines.Add("$hash  $relative")
    }
    Write-Ascii -Path $checksumPath -Value (($checksumLines.ToArray() -join "`r`n") + "`r`n")

    if ($BuildKind -ne "devtest") {
        $publishSourceTreeState = Get-SourceTreeState -Root $gatewayRoot
        if ($publishSourceTreeState.fingerprint -ne $sourceTreeState.fingerprint) {
            throw "Gateway source tree changed during packaging. Rebuild before publishing a new VersionId."
        }
    }
    if ((Get-FastFileSha256Hex -LiteralPath $buildProvenanceSource) -ne $receiptHash) {
        throw "Gateway build provenance changed during packaging."
    }
    Assert-BuildProvenance `
        -GatewayRoot $gatewayRoot `
        -SourceTreeState $publishSourceTreeState `
        -ArtifactRelativePaths $artifactRelativePaths `
        -Edition $Edition -BuildKind $BuildKind -ProvenanceRelativePath $layout.ProvenanceRelativePath | Out-Null

    # Directory.Move is a same-volume atomic publish. It fails when another
    # process won the destination race, preserving the prior release.
    [System.IO.Directory]::Move($staging, $destination)
    $published = $true
    try {
        $evidenceProvenanceSnapshot = Copy-ImmutableEvidenceFile `
            -Source (Join-Path $destination "gateway-build-provenance.json") `
            -Destination $evidenceProvenancePath `
            -TrustedRoot $gatewayRoot
    } catch {
        $evidencePublicationError = $_
        try {
            Remove-NewlyPublishedRelease -Destination $destination `
                -ReleaseRoot $releaseRootFull
            $published = $false
        } catch {
            throw "Evidence provenance publication failed, and release rollback also failed. Evidence error: $($evidencePublicationError.Exception.Message) Rollback error: $($_.Exception.Message)"
        }
        throw "Evidence provenance publication failed; the new release was rolled back. $($evidencePublicationError.Exception.Message)"
    }
    Write-Output "[gateway-package] published $destination"
    Write-Output "[gateway-package] files=$($checksumFiles.Count) checksums=$(Join-Path $destination 'checksums.sha256')"
    Write-Output "[gateway-package] evidence provenance $evidenceProvenanceSnapshot"
} finally {
    if (-not $published -and (Test-Path -LiteralPath $staging)) {
        Remove-Item -LiteralPath $staging -Recurse -Force -ErrorAction SilentlyContinue
    }
}
