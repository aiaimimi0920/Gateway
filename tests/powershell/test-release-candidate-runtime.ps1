param([Parameter(Mandatory = $true)][string]$FixtureRoot)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
$GatewayRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$LogRoot = $FixtureRoot
. (Join-Path $GatewayRoot "tools/verify-gateway-release-candidate.runtime.ps1")

$ReleaseBinary = Join-Path $FixtureRoot "not-an-executable"
[System.IO.File]::WriteAllText($ReleaseBinary, "fixture")
$secret = "synthetic-release-smoke-password"
$redis = "redis://:$secret@127.0.0.1:6399"
$env:GATEWAY_REDIS_URL = $redis
$env:GATEWAY_BIND_HOST = "192.0.2.1"
$env:GATEWAY_RUNTIME_ROLE = "worker"
$script:launch = $null
$script:result = $null

function Write-ProgressLine { param([string]$Text) }
function Add-StepResult {
  param($Name, $Status, $CommandText, $LogPath, $ExitCode, $DurationSeconds, $Reason)
  $script:result = @{ name = $Name; status = $Status; command = $CommandText; reason = $Reason }
}
function Start-GatewaySmokeProcess {
  param($Binary, $WorkingDirectory, $StdoutPath, $StderrPath)
  $script:launch = @{
    bindHost = $env:GATEWAY_BIND_HOST
    role = $env:GATEWAY_RUNTIME_ROLE
    redisPassedToChild = ($env:GATEWAY_REDIS_URL -eq $redis)
  }
  # Refuse to start any process or touch Redis; exercise the fixture's failure path.
  throw "synthetic launch failure"
}

$failure = $null
try { Invoke-GatewayRuntimeSmoke } catch { $failure = $_.Exception.Message }
if ($null -eq $script:launch -or $null -eq $script:result -or
    $script:result.status -ne "fail" -or $failure -notlike "*synthetic launch failure*") {
  throw "Smoke did not reach the expected launch failure."
}
$log = [System.IO.File]::ReadAllText((Join-Path $LogRoot "runtime-smoke.log"))
@{
  bindHost = $script:launch.bindHost
  role = $script:launch.role
  redisPassedToChild = $script:launch.redisPassedToChild
  environmentRestored = ($env:GATEWAY_BIND_HOST -eq "192.0.2.1" -and
    $env:GATEWAY_RUNTIME_ROLE -eq "worker" -and $env:GATEWAY_REDIS_URL -eq $redis)
  redisSourceReported = $log.Contains("redisSource=environment")
  redisPasswordLogged = ($log.Contains($secret) -or $failure.Contains($secret) -or
    (($script:result | ConvertTo-Json -Compress).Contains($secret)))
} | ConvertTo-Json -Compress
