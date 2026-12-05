[CmdletBinding()]
param(
    [string]$ImageName = "ghcr.io/aiaimimi0920/gateway",
    [string]$ImageTag = "local-verify",
    [string]$SourceImage = "",
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedPlatformManifest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedImageConfig,
    [switch]$BuildImage,
    [ValidateSet("named", "local")]
    [string]$Mode = "named",
    [string]$BindHost = "127.0.0.1",
    [int]$GatewayPort = 4252,
    [int]$StartupTimeoutSeconds = 300
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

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

function Write-Utf8NoBomLines {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][AllowEmptyString()][AllowEmptyCollection()][string[]]$Lines
    )

    $parent = Split-Path -Parent $Path
    if (-not [string]::IsNullOrWhiteSpace($parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    [System.IO.File]::WriteAllLines($Path, $Lines, [System.Text.UTF8Encoding]::new($false))
}

function Invoke-DockerCommand {
    param([Parameter(Mandatory = $true)][string[]]$Arguments)

    Get-Command docker -ErrorAction Stop | Out-Null
    $previousPreference = $ErrorActionPreference
    try {
        # Windows PowerShell promotes native stderr under Stop, including build progress.
        $ErrorActionPreference = "Continue"
        & docker @Arguments 2>&1 | ForEach-Object { $_.ToString() }
        $exitCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previousPreference
    }
    if ($exitCode -ne 0) {
        throw "docker $($Arguments[0]) failed with exit code $exitCode."
    }
}

function Invoke-DockerCompose {
    param(
        [Parameter(Mandatory = $true)][string]$ComposeFile,
        [Parameter(Mandatory = $true)][string]$EnvFilePath,
        [Parameter(Mandatory = $true)][string[]]$Arguments
    )

    $composeArguments = @("compose", "--env-file", $EnvFilePath, "-f", $ComposeFile) + $Arguments
    Invoke-DockerCommand -Arguments $composeArguments
}

function Wait-GatewayEndpoint {
    param(
        [Parameter(Mandatory = $true)][string]$Uri,
        [Parameter(Mandatory = $true)][datetime]$Deadline
    )

    do {
        try {
            return Invoke-RestMethod -Uri $Uri -TimeoutSec 5
        } catch {
            Start-Sleep -Seconds 5
        }
    } while ((Get-Date) -lt $Deadline)

    throw "Timed out waiting for $Uri"
}

function Assert-GatewayContainerImage {
    param([string]$ComposeFile, [string]$EnvFilePath)

    $ids = @(Invoke-DockerCompose -ComposeFile $ComposeFile -EnvFilePath $EnvFilePath -Arguments @("ps", "-q", "gateway"))
    if ($ids.Count -ne 1 -or $ids[0] -cnotmatch '^[0-9a-f]{64}$') {
        throw "Expected one Gateway container for image verification."
    }

    # Full JSON permits field detection on engines that lack the descriptor.
    $inspected = ConvertFrom-Json -InputObject ((Invoke-DockerCommand -Arguments @("container", "inspect", $ids[0])) -join "`n")
    $containers = @($inspected)
    if ($containers.Count -ne 1 -or $containers[0].Id -cne $ids[0] -or $containers[0].State.Running -ne $true) {
        throw "Expected inspect data from the running Gateway container."
    }
    $running = $containers[0]
    if ($ExpectedImageConfig -and $running.Image -cne $ExpectedImageConfig) {
        throw "Gateway stack config ID '$($running.Image)' does not match '$ExpectedImageConfig'."
    }

    $property = $running.PSObject.Properties["ImageManifestDescriptor"]
    if ($null -ne $property -and $null -ne $property.Value) {
        $digest = $property.Value.PSObject.Properties["Digest"]
        if ($null -eq $digest -or $digest.Value -cne $ExpectedPlatformManifest) {
            throw "Gateway stack manifest descriptor does not match '$ExpectedPlatformManifest'."
        }
    } elseif (-not $ExpectedImageConfig) {
        throw "Gateway stack has no manifest descriptor; expected '$ExpectedPlatformManifest'."
    }
}

if ($ExpectedImageConfig -and -not $ExpectedPlatformManifest) {
    throw "A classic-store config ID requires a verified platform manifest."
}

$gatewayRoot = Resolve-FullPath -Path (Join-Path $PSScriptRoot "..") -RequireExisting
$deployDir = Resolve-FullPath -Path (Join-Path $gatewayRoot "deploy") -RequireExisting
$composeFileName = if ($Mode -eq "local") { "docker-compose.local.yml" } else { "docker-compose.yml" }
$composeFile = Resolve-FullPath -Path (Join-Path $deployDir $composeFileName) -RequireExisting
$projectName = "gatewayverify-" + [guid]::NewGuid().ToString("N").Substring(0, 12)
$composeEnvFile = Join-Path $deployDir ".env"
$composeEnvBackupPath = Join-Path ([System.IO.Path]::GetTempPath()) ("gateway-docker-verify-backup-{0}.env" -f [guid]::NewGuid().ToString("N"))
$createdComposeEnvFile = $false
$composeEnvPrepared = $false
$targetImage = ("{0}:{1}" -f $ImageName, $ImageTag)

try {
    if (Test-Path -LiteralPath $composeEnvFile -PathType Leaf) {
        Copy-Item -LiteralPath $composeEnvFile -Destination $composeEnvBackupPath -Force
    } else {
        $createdComposeEnvFile = $true
    }

    if ($BuildImage) {
        $auditNonce = [guid]::NewGuid().ToString("N")
        $buildArguments = @(
            "build",
            "--build-arg",
            "GATEWAY_AUDIT_NONCE=$auditNonce",
            "-t",
            $targetImage,
            "-f",
            (Join-Path $gatewayRoot "Dockerfile"),
            $gatewayRoot
        )
        Invoke-DockerCommand -Arguments $buildArguments
    } elseif (-not [string]::IsNullOrWhiteSpace($SourceImage) -and
        -not [string]::Equals($SourceImage, $targetImage, [System.StringComparison]::OrdinalIgnoreCase)) {
        Invoke-DockerCommand -Arguments @("tag", $SourceImage, $targetImage)
    }

    $envLines = @(
        "COMPOSE_PROJECT_NAME=$projectName",
        "IMAGE_TAG=$ImageTag",
        "GATEWAY_BIND_HOST=$BindHost",
        "GATEWAY_PORT=$GatewayPort",
        "RUST_LOG=info",
        "GATEWAY_RUNTIME_ROLE=standalone",
        "GATEWAY_REDIS_URL=redis://redis:6379/0",
        "GATEWAY_ROUTES_FILE=/data/routes.yaml",
        "GATEWAY_STATE_DIR=/data/state",
        "GATEWAY_CONSOLE_REMOTE_ACCESS=false",
        "GATEWAY_ENV_FILE=.env"
    )
    Write-Utf8NoBomLines -Path $composeEnvFile -Lines $envLines
    $composeEnvPrepared = $true

    if ($Mode -eq "local") {
        New-Item -ItemType Directory -Path (Join-Path $deployDir "gateway_data") -Force | Out-Null
        New-Item -ItemType Directory -Path (Join-Path $deployDir "redis_data") -Force | Out-Null
    }

    Invoke-DockerCompose -ComposeFile $composeFile -EnvFilePath $composeEnvFile -Arguments @("up", "-d")
    Invoke-DockerCompose -ComposeFile $composeFile -EnvFilePath $composeEnvFile -Arguments @("ps")

    if ($ExpectedPlatformManifest) {
        Assert-GatewayContainerImage -ComposeFile $composeFile -EnvFilePath $composeEnvFile
    }

    $deadline = (Get-Date).AddSeconds($StartupTimeoutSeconds)
    $health = Wait-GatewayEndpoint -Uri ("http://{0}:{1}/healthz" -f $BindHost, $GatewayPort) -Deadline $deadline
    $ready = Wait-GatewayEndpoint -Uri ("http://{0}:{1}/readyz" -f $BindHost, $GatewayPort) -Deadline $deadline

    [pscustomobject]@{
        image = $targetImage
        mode = $Mode
        port = $GatewayPort
        health = $health
        ready = $ready
    } | ConvertTo-Json -Depth 8
}
catch {
    Write-Warning $_
    if ($composeEnvPrepared) {
        try {
            Invoke-DockerCompose -ComposeFile $composeFile -EnvFilePath $composeEnvFile -Arguments @("logs", "--no-color", "--tail", "200")
        }
        catch {
            Write-Warning $_
        }
    }
    throw
}
finally {
    if ($composeEnvPrepared -and (Test-Path -LiteralPath $composeEnvFile -PathType Leaf)) {
        try {
            Invoke-DockerCompose -ComposeFile $composeFile -EnvFilePath $composeEnvFile -Arguments @("down", "-v")
        }
        catch {
            Write-Warning $_
        }
    }

    if (Test-Path -LiteralPath $composeEnvBackupPath -PathType Leaf) {
        Move-Item -LiteralPath $composeEnvBackupPath -Destination $composeEnvFile -Force
    } elseif ($createdComposeEnvFile -and (Test-Path -LiteralPath $composeEnvFile -PathType Leaf)) {
        Remove-Item -LiteralPath $composeEnvFile -Force
    }
}
