param(
  [Parameter(Mandatory = $true)][string] $ModuleRoot,
  [Parameter(Mandatory = $true)][string] $WorkRoot
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
foreach ($name in @("runtime", "upstream")) {
  . (Join-Path $ModuleRoot "$name.ps1")
}
$null = Ensure-Directory -Path $WorkRoot

$fixture = $null
$previousToken = [Environment]::GetEnvironmentVariable("GATEWAY_LIVE_UPSTREAM_TOKEN", "Process")
try {
  [Environment]::SetEnvironmentVariable("GATEWAY_LIVE_UPSTREAM_TOKEN", "fixture-only", "Process")
  $fixture = Start-LiveOpenAiCompatibleUpstream -Port (Get-FreeTcpPort) `
    -ScriptPath (Join-Path $WorkRoot "fixture.mjs") -RequestLogPath (Join-Path $WorkRoot "requests.jsonl") `
    -StdoutPath (Join-Path $WorkRoot "stdout.log") -StderrPath (Join-Path $WorkRoot "stderr.log")
  Wait-ForLiveOpenAiCompatibleUpstream -Process $fixture.Process -BaseUrl $fixture.BaseUrl -StderrPath $fixture.StderrPath
  $response = Invoke-SmokeHttpRequest -Method POST -Uri "$($fixture.BaseUrl)/v1/chat/completions" `
    -Headers @{ Authorization = "Bearer fixture-only" } -Body '{"model":"fixture-model","messages":[]}'
  Assert-StatusCode -Name "fixture completion" -Expected 200 -Response $response
  $body = $response.Content | ConvertFrom-Json
  if ($body.choices[0].message.content -cne "live upstream ok: fixture-model") { throw "Completion mismatch" }
  $denied = Invoke-SmokeHttpRequest -Method POST -Uri "$($fixture.BaseUrl)/v1/chat/completions" `
    -Headers @{ Authorization = "Bearer different-fixture-value" } -Body '{"model":"fixture-model","messages":[]}'
  Assert-StatusCode -Name "fixture completion without matching key" -Expected 401 -Response $denied
  $records = @(Get-Content -LiteralPath $fixture.RequestLogPath | ForEach-Object { ConvertFrom-Json $_ })
  if ($records.Count -ne 2 -or -not $records[0].authorized -or $records[1].authorized -or
      $records[0].model -cne "fixture-model" -or $records[0].path -cne "/v1/chat/completions") {
    throw "Request log mismatch"
  }
} finally {
  [Environment]::SetEnvironmentVariable("GATEWAY_LIVE_UPSTREAM_TOKEN", $previousToken, "Process")
  if ($null -ne $fixture) {
    if (-not $fixture.Process.HasExited) {
      Stop-Process -Id $fixture.Process.Id -Force
      if (-not $fixture.Process.WaitForExit(5000)) { throw "Owned fixture process did not exit" }
    }
    $fixture.Process.Dispose()
  }
}
Write-Output "console-live-functions: pass"
