[CmdletBinding()]
param(
  [ValidateSet("desktop-chromium", "mobile-chromium")]
  [string] $Project = "desktop-chromium",

  [ValidateSet("dev", "devtest")]
  [string] $CargoProfile = "dev",

  [switch] $UseBuiltGateway,

  [switch] $InstallBrowsers,

  [switch] $AsJson
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$UiRoot = Join-Path $RepoRoot "apps\desktop"
$RuntimeRoot = Join-Path $RepoRoot ".runtime\console-live-e2e"
$RunId = "$((Get-Date).ToString('yyyyMMdd-HHmmss'))-$([guid]::NewGuid().ToString('N').Substring(0,8))"
$SessionRoot = Join-Path $RuntimeRoot $RunId
$LogsRoot = Join-Path $SessionRoot "logs"
$GatewayStateRoot = Join-Path $SessionRoot "gateway-state"
$RoutesPath = Join-Path $SessionRoot "routes.yaml"
$ResultsRoot = Join-Path $SessionRoot "test-results"
$ArtifactsRoot = Join-Path $SessionRoot "artifacts"
$GatewayBinaryRelative = if ($CargoProfile -eq "dev") { "target\debug\gateway.exe" } else { "target\devtest\gateway.exe" }
$GatewayBinary = Join-Path $RepoRoot $GatewayBinaryRelative
$LiveSpecPath = "e2e/console.live.spec.ts"
$RefreshSpecPath = "e2e/console.refresh.live.spec.ts"
$RedisImage = "redis:7-alpine"
$RedisNamespace = "default"

. (Join-Path $PSScriptRoot "console-live-e2e\runtime.ps1")
. (Join-Path $PSScriptRoot "console-live-e2e\redis.ps1")
. (Join-Path $PSScriptRoot "console-live-e2e\upstream.ps1")

if (-not (Test-Path -LiteralPath $UiRoot -PathType Container)) {
  throw "UI workspace is missing: $UiRoot"
}

# The server-mode binary otherwise loads an ancestor .env at startup.
for ($ancestor = [System.IO.DirectoryInfo]::new($SessionRoot); $null -ne $ancestor; $ancestor = $ancestor.Parent) {
  if (Test-Path -LiteralPath (Join-Path $ancestor.FullName ".env")) {
    throw "Run the disposable console fixture from a checkout without an ancestor .env: $($ancestor.FullName)"
  }
}

$null = Ensure-Directory -Path $RuntimeRoot
$null = Ensure-Directory -Path $SessionRoot
$null = Ensure-Directory -Path $LogsRoot
$null = Ensure-Directory -Path $GatewayStateRoot
$null = Ensure-Directory -Path $ResultsRoot
$null = Ensure-Directory -Path $ArtifactsRoot

$buildLog = Join-Path $LogsRoot "build.log"
$playwrightLog = Join-Path $LogsRoot "playwright.log"
$gatewayStdout = Join-Path $LogsRoot "gateway.stdout.log"
$gatewayStderr = Join-Path $LogsRoot "gateway.stderr.log"
$upstreamScript = Join-Path $SessionRoot "openai-compatible-upstream.mjs"
$upstreamRequests = Join-Path $LogsRoot "openai-compatible-upstream.requests.jsonl"
$upstreamStdout = Join-Path $LogsRoot "openai-compatible-upstream.stdout.log"
$upstreamStderr = Join-Path $LogsRoot "openai-compatible-upstream.stderr.log"

$routesYaml = @'
providers:
  - id: managed-provider
    preset: openai
    base_url: "https://api.primary.example.com"
    api_key: "sk-test"
    supported_models: [gpt-5.4]
model_routes:
  - pattern: "gpt-5.4"
    provider_ids: [managed-provider]
    priority: 10
aliases:
  answer: gpt-5.4
'@

[System.IO.File]::WriteAllText(
  $RoutesPath,
  $routesYaml.Replace("`r`n", "`n") + "`n",
  [System.Text.UTF8Encoding]::new($false)
)

if ($InstallBrowsers) {
  Invoke-LoggedCommand -LogPath $buildLog -Command @(
    "npx.cmd",
    "--prefix",
    $UiRoot,
    "playwright",
    "install",
    "chromium"
  )
}

if ($UseBuiltGateway) {
  Write-LiveLog "skipping build by request; reusing $GatewayBinaryRelative"
} else {
  Invoke-LoggedCommand -LogPath $buildLog -Command @(
    "npm.cmd", "run", "build:web", "--prefix", $UiRoot
  )
  $previousPrebuilt = [Environment]::GetEnvironmentVariable("GATEWAY_PREBUILT_WEB_UI", "Process")
  try {
    [Environment]::SetEnvironmentVariable("GATEWAY_PREBUILT_WEB_UI", "1", "Process")
    Invoke-LoggedCommand -LogPath $buildLog -Command @(
      "cargo", "build", "--locked", "--profile", $CargoProfile, "--bin", "gateway"
    )
  } finally {
    [Environment]::SetEnvironmentVariable("GATEWAY_PREBUILT_WEB_UI", $previousPrebuilt, "Process")
  }
}

if (-not (Test-Path -LiteralPath $GatewayBinary -PathType Leaf)) {
  throw "Expected Gateway binary was not produced: $GatewayBinary"
}

$dockerExecutable = (Get-Command docker -ErrorAction Stop | Select-Object -First 1).Source
$temporaryRedis = $null
$gatewayProcess = $null
$upstreamProcess = $null
$previousEnvironment = @{}
$environmentKeys = @(
  "GATEWAY_RUNTIME_ROLE",
  "GATEWAY_STORAGE_MODE",
  "GATEWAY_DESKTOP_MANAGED",
  "GATEWAY_BIND_HOST",
  "PORT",
  "GATEWAY_REDIS_URL",
  "GATEWAY_DATABASE_URL",
  "DATABASE_URL",
  "GATEWAY_API_KEY",
  "GATEWAY_API_KEY_SECRET",
  "GATEWAY_MANAGEMENT_TOKEN",
  "GATEWAY_PUBLIC_BASE_URL",
  "GATEWAY_ROUTES_FILE",
  "GATEWAY_CONSOLE_REDIS_NAMESPACE",
  "GATEWAY_STATE_DIR",
  "RUST_LOG",
  "GATEWAY_UI_BASE_URL",
  "PLAYWRIGHT_SKIP_WEBSERVER",
  "GATEWAY_LIVE_DISPOSABLE_FIXTURE",
  "GATEWAY_LIVE_MANAGEMENT_TOKEN",
  "GATEWAY_LIVE_API_BASE_URL",
  "GATEWAY_LIVE_API_TOKEN",
  "GATEWAY_LIVE_EXPECT_PROVIDER_ID",
  "GATEWAY_LIVE_EXPECT_MODEL",
  "GATEWAY_LIVE_EXPECT_ADDED_PROVIDER_ID",
  "GATEWAY_LIVE_UPSTREAM_BASE_URL",
  "GATEWAY_LIVE_UPSTREAM_TOKEN",
  "GATEWAY_LIVE_CHAT_MODEL",
  "GATEWAY_LIVE_CHAT_EXPECT_TEXT",
  "PLAYWRIGHT_HTML_OUTPUT_DIR"
)
foreach ($key in $environmentKeys) {
  $previousEnvironment[$key] = [System.Environment]::GetEnvironmentVariable($key, "Process")
}

try {
  $temporaryRedis = Start-TemporaryRedis -DockerExecutable $dockerExecutable -StartupTimeoutSeconds 30
  Write-LiveLog "started disposable Redis container=$($temporaryRedis.ContainerName) hostPort=$($temporaryRedis.HostPort)"

  $port = Get-FreeTcpPort
  $baseUrl = "http://127.0.0.1:$port"
  $managementToken = "gateway-live-management-$([guid]::NewGuid().ToString('N'))"
  $apiToken = "gateway-live-api-$([guid]::NewGuid().ToString('N'))"
  $apiHeaders = @{ Authorization = "Bearer $apiToken" }
  $chatModel = "gpt-live-e2e"
  $chatExpectedText = "live upstream ok: $chatModel"
  [System.Environment]::SetEnvironmentVariable(
    "GATEWAY_LIVE_UPSTREAM_TOKEN", "gateway-live-upstream-$([guid]::NewGuid().ToString('N'))", "Process")

  $upstreamPort = Get-FreeTcpPort
  $upstreamFixture = Start-LiveOpenAiCompatibleUpstream `
    -Port $upstreamPort `
    -ScriptPath $upstreamScript `
    -RequestLogPath $upstreamRequests `
    -StdoutPath $upstreamStdout `
    -StderrPath $upstreamStderr
  $upstreamProcess = $upstreamFixture.Process
  Wait-ForLiveOpenAiCompatibleUpstream `
    -Process $upstreamProcess `
    -BaseUrl $upstreamFixture.BaseUrl `
    -StderrPath $upstreamStderr
  Write-LiveLog "started deterministic OpenAI-compatible upstream pid=$($upstreamProcess.Id) baseUrl=$($upstreamFixture.BaseUrl)"

  [System.Environment]::SetEnvironmentVariable("GATEWAY_RUNTIME_ROLE", "standalone", "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_STORAGE_MODE", "server", "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_DESKTOP_MANAGED", "0", "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_BIND_HOST", "127.0.0.1", "Process")
  [System.Environment]::SetEnvironmentVariable("PORT", [string]$port, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_REDIS_URL", $temporaryRedis.Url, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_DATABASE_URL", $null, "Process")
  [System.Environment]::SetEnvironmentVariable("DATABASE_URL", $null, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_API_KEY", $apiToken, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_API_KEY_SECRET", "gateway-live-secret-$([guid]::NewGuid().ToString('N'))", "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_MANAGEMENT_TOKEN", $managementToken, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_PUBLIC_BASE_URL", $baseUrl, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_ROUTES_FILE", $RoutesPath, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_CONSOLE_REDIS_NAMESPACE", $RedisNamespace, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_STATE_DIR", $GatewayStateRoot, "Process")
  [System.Environment]::SetEnvironmentVariable("RUST_LOG", "info", "Process")

  $gatewayProcess = Start-LiveGatewayProcess `
    -BinaryPath $GatewayBinary `
    -WorkingDirectory $SessionRoot `
    -StdoutPath $gatewayStdout `
    -StderrPath $gatewayStderr
  Write-LiveLog "started Gateway pid=$($gatewayProcess.Id) port=$port"

  Wait-ForGatewayReady -Process $gatewayProcess -BaseUrl $baseUrl -StderrPath $gatewayStderr

  $uiShellResponse = Invoke-SmokeHttpRequest -Method "GET" -Uri "$baseUrl/ui/" -RetryCount 3
  Assert-StatusCode -Name "/ui/" -Expected 200 -Response $uiShellResponse
  if ($uiShellResponse.Content -notmatch "Neuro Gateway") {
    throw "Gateway /ui/ did not return the embedded browser console shell."
  }

  $models = Invoke-SmokeHttpRequest -Method "GET" -Uri "$baseUrl/v1/models" -Headers $apiHeaders -RetryCount 3
  Assert-StatusCode -Name "/v1/models" -Expected 200 -Response $models
  if ($models.Content -notmatch "gpt-5\.4") {
    throw "/v1/models did not contain the expected gpt-5.4 entry."
  }

  $routeConfigUri = "$baseUrl/v1/internal/gateway/console/route-config"
  $managementHeaders = @{ "x-management-token" = $managementToken }
  $routeConfigResponse = Invoke-SmokeHttpRequest -Method "GET" -Uri $routeConfigUri `
    -Headers $managementHeaders -RetryCount 3
  Assert-StatusCode -Name "/console/route-config" -Expected 200 -Response $routeConfigResponse
  $baseline = ($routeConfigResponse.Content | ConvertFrom-Json).routeConfig
  $initialRevision = [string]$baseline.revision.id
  if ([string]::IsNullOrWhiteSpace($initialRevision)) {
    throw "Live console route-config response did not include an active revision id."
  }

  # Let the Gateway create its own revision archive and Redis state. A fixture
  # must not duplicate the production serialization or persistence protocol.
  $baselineBody = @{
    expectedRevision = $initialRevision
    document = $baseline.document
    message = "Disposable browser fixture baseline"
    secretPatches = @($baseline.secrets | Where-Object { $_.configured } |
      ForEach-Object { @{ path = $_.path; operation = "keep" } })
  } | ConvertTo-Json -Depth 100 -Compress
  $baselineCommit = Invoke-SmokeHttpRequest -Method "PUT" -Uri $routeConfigUri `
    -Headers $managementHeaders -Body $baselineBody
  Assert-StatusCode -Name "/console/route-config baseline commit" -Expected 200 -Response $baselineCommit
  $committed = $baselineCommit.Content | ConvertFrom-Json
  $revisionId = [string]$committed.routeConfig.revision.id
  if (-not $committed.committed -or [string]::IsNullOrWhiteSpace($revisionId) -or $revisionId -eq $initialRevision) {
    throw "Gateway did not create a new baseline revision."
  }

  Stop-Process -Id $gatewayProcess.Id -Force -ErrorAction SilentlyContinue
  $gatewayProcess.WaitForExit(5000) | Out-Null
  $gatewayProcess = Start-LiveGatewayProcess `
    -BinaryPath $GatewayBinary `
    -WorkingDirectory $SessionRoot `
    -StdoutPath $gatewayStdout `
    -StderrPath $gatewayStderr
  Write-LiveLog "restarted Gateway pid=$($gatewayProcess.Id) after baseline commit"
  Wait-ForGatewayReady -Process $gatewayProcess -BaseUrl $baseUrl -StderrPath $gatewayStderr

  $redisBackedRouteConfig = Invoke-SmokeHttpRequest -Method "GET" -Uri $routeConfigUri `
    -Headers $managementHeaders -RetryCount 3
  Assert-StatusCode -Name "/console/route-config after Redis seed" -Expected 200 -Response $redisBackedRouteConfig
  $redisBackedPayload = $redisBackedRouteConfig.Content | ConvertFrom-Json
  if ([string]$redisBackedPayload.routeConfig.source -ne "redis" -or `
      [string]$redisBackedPayload.routeConfig.revision.id -ne $revisionId) {
    throw "Gateway did not recover the committed Redis revision after restart."
  }

  [System.Environment]::SetEnvironmentVariable("GATEWAY_UI_BASE_URL", "$baseUrl/ui/", "Process")
  [System.Environment]::SetEnvironmentVariable("PLAYWRIGHT_SKIP_WEBSERVER", "1", "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_DISPOSABLE_FIXTURE", "1", "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_MANAGEMENT_TOKEN", $managementToken, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_API_BASE_URL", $baseUrl, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_API_TOKEN", $apiToken, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_EXPECT_PROVIDER_ID", "managed-provider", "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_EXPECT_MODEL", "gpt-5.4", "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_EXPECT_ADDED_PROVIDER_ID", "backup-provider", "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_UPSTREAM_BASE_URL", $upstreamFixture.BaseUrl, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_CHAT_MODEL", $chatModel, "Process")
  [System.Environment]::SetEnvironmentVariable("GATEWAY_LIVE_CHAT_EXPECT_TEXT", $chatExpectedText, "Process")
  [System.Environment]::SetEnvironmentVariable("PLAYWRIGHT_HTML_OUTPUT_DIR", $ArtifactsRoot, "Process")

  Invoke-LoggedCommand -LogPath $playwrightLog -Command @(
    "npm.cmd",
    "run",
    "e2e",
    "--prefix",
    $UiRoot,
    "--",
    "--project=$Project",
    "--workers=1",
    "--retries=0",
    "--output",
    $ResultsRoot,
    $LiveSpecPath,
    $RefreshSpecPath
  )

  if (-not (Test-Path -LiteralPath $upstreamRequests -PathType Leaf)) {
    throw "OpenAI-compatible fixture upstream did not record any chat completion requests."
  }
  $matchingPosts = @(Get-Content -LiteralPath $upstreamRequests -Encoding UTF8 |
    ForEach-Object { ConvertFrom-Json $_ } |
    Where-Object { $_.method -eq "POST" -and $_.path -eq "/v1/chat/completions" -and $_.model -eq $chatModel })
  if ($matchingPosts.Count -ne 1 -or -not $matchingPosts[0].authorized) {
    throw "Expected exactly one authenticated fixture upstream request for $chatModel."
  }

  $payload = [pscustomobject]@{
    status = "pass"
    project = $Project
    runtimeRoot = $SessionRoot
    gatewayBaseUrl = $baseUrl
    redisUrl = $temporaryRedis.Url
    routesPath = $RoutesPath
    gatewayBinary = $GatewayBinaryRelative
    playwrightSpec = $LiveSpecPath
    playwrightRefreshSpec = $RefreshSpecPath
    resultsRoot = $ResultsRoot
    artifactsRoot = $ArtifactsRoot
    logs = [pscustomobject]@{
      build = $buildLog
      playwright = $playwrightLog
      stdout = $gatewayStdout
      stderr = $gatewayStderr
      upstreamStdout = $upstreamStdout
      upstreamStderr = $upstreamStderr
      upstreamRequests = $upstreamRequests
    }
  }

  if ($AsJson) {
    $payload | ConvertTo-Json -Depth 5
  } else {
    Write-LiveLog "status=pass project=$Project"
    Write-LiveLog "runtimeRoot=$SessionRoot"
  }
} finally {
  if ($null -ne $gatewayProcess -and -not $gatewayProcess.HasExited) {
    Stop-Process -Id $gatewayProcess.Id -Force -ErrorAction SilentlyContinue
    $gatewayProcess.WaitForExit(5000) | Out-Null
  }
  if ($null -ne $upstreamProcess -and -not $upstreamProcess.HasExited) {
    Stop-Process -Id $upstreamProcess.Id -Force -ErrorAction SilentlyContinue
    $upstreamProcess.WaitForExit(5000) | Out-Null
  }
  if ($null -ne $temporaryRedis) {
    Stop-TemporaryRedis -DockerExecutable $dockerExecutable -ContainerName $temporaryRedis.ContainerName
  }
  foreach ($key in $environmentKeys) {
    [System.Environment]::SetEnvironmentVariable($key, $previousEnvironment[$key], "Process")
  }
}
