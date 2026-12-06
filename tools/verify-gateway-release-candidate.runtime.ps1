function Invoke-SmokeHttpRequest {
  param(
    [string]$Method,
    [string]$Uri,
    [string]$Body,
    [string]$ContentType,
    [hashtable]$Headers
  )

  $curl = if (Get-Command "curl.exe" -ErrorAction SilentlyContinue) { "curl.exe" } else { "curl" }
  $requestId = [guid]::NewGuid().ToString("N")
  $bodyPath = Join-Path $LogRoot "runtime-smoke.$requestId.body"
  $headersPath = Join-Path $LogRoot "runtime-smoke.$requestId.headers"
  $stderrPath = Join-Path $LogRoot "runtime-smoke.$requestId.curl.stderr"
  $curlArgs = @(
    "--silent",
    "--show-error",
    "--noproxy",
    "*",
    "--max-time",
    "10",
    "--dump-header",
    $headersPath,
    "--output",
    $bodyPath,
    "--write-out",
    "%{http_code}"
  )
  if ([string]::Equals($Method, "HEAD", [System.StringComparison]::OrdinalIgnoreCase)) {
    $curlArgs += "--head"
  } elseif (-not [string]::Equals($Method, "GET", [System.StringComparison]::OrdinalIgnoreCase)) {
    $curlArgs += "--request"
    $curlArgs += $Method
  }
  if (-not [string]::IsNullOrWhiteSpace($ContentType)) {
    $curlArgs += "--header"
    $curlArgs += "Content-Type: $ContentType"
  }
  if ($null -ne $Headers) {
    foreach ($key in $Headers.Keys) {
      $curlArgs += "--header"
      $curlArgs += "${key}: $($Headers[$key])"
    }
  }
  if ($PSBoundParameters.ContainsKey("Body")) {
    $curlArgs += "--data-binary"
    $curlArgs += $Body
  }
  $curlArgs += $Uri

  $previousErrorActionPreference = $ErrorActionPreference
  try {
    $ErrorActionPreference = "Continue"
    $statusText = & $curl @curlArgs 2> $stderrPath
    $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
  } finally {
    $ErrorActionPreference = $previousErrorActionPreference
  }
  if ($exitCode -ne 0) {
    $curlError = if (Test-Path -LiteralPath $stderrPath) {
      (Get-Content -LiteralPath $stderrPath -Raw -Encoding UTF8).Trim()
    } else {
      ""
    }
    throw "curl smoke request failed: method=$Method uri=$Uri exit=$exitCode stderr=$curlError"
  }

  $statusCandidate = (($statusText | Out-String).Trim() -split "\s+")[-1]
  if (-not ($statusCandidate -match '^\d{3}$')) {
    throw "curl smoke request did not return an HTTP status: method=$Method uri=$Uri output=$statusText"
  }
  $headerMap = @{}
  if (Test-Path -LiteralPath $headersPath) {
    foreach ($line in Get-Content -LiteralPath $headersPath -Encoding UTF8) {
      $separator = $line.IndexOf(":")
      if ($separator -gt 0) {
        $key = $line.Substring(0, $separator).Trim()
        $value = $line.Substring($separator + 1).Trim()
        $headerMap[$key] = $value
      }
    }
  }
  $content = if (Test-Path -LiteralPath $bodyPath) {
    Get-Content -LiteralPath $bodyPath -Raw -Encoding UTF8
  } else {
    ""
  }

  [pscustomobject]@{
    statusCode = [int]$statusCandidate
    content = $content
    headers = $headerMap
  }
}

function Assert-SmokeStatus {
  param(
    [string]$Name,
    [int]$Expected,
    [object]$Response,
    [System.Collections.Generic.List[string]]$Lines
  )

  if ($Response.statusCode -ne $Expected) {
    throw "$Name expected HTTP $Expected, got HTTP $($Response.statusCode)"
  }
  $Lines.Add("PASS $Name HTTP $($Response.statusCode)") | Out-Null
}

function Assert-SmokeStatusRange {
  param(
    [string]$Name,
    [int]$Minimum,
    [int]$Maximum,
    [object]$Response,
    [System.Collections.Generic.List[string]]$Lines
  )

  if ($Response.statusCode -lt $Minimum -or $Response.statusCode -gt $Maximum) {
    throw "$Name expected HTTP $Minimum..$Maximum, got HTTP $($Response.statusCode)"
  }
  $Lines.Add("PASS $Name HTTP $($Response.statusCode)") | Out-Null
}

function Assert-SmokeContains {
  param(
    [string]$Name,
    [string]$Text,
    [string]$Needle,
    [System.Collections.Generic.List[string]]$Lines
  )

  if ($null -eq $Text -or $Text.IndexOf($Needle, [System.StringComparison]::OrdinalIgnoreCase) -lt 0) {
    throw "$Name missing expected text: $Needle"
  }
  $Lines.Add("PASS $Name contains $Needle") | Out-Null
}

function Assert-SmokeHeader {
  param(
    [string]$Name,
    [object]$Headers,
    [string]$HeaderName,
    [System.Collections.Generic.List[string]]$Lines
  )

  $found = $false
  foreach ($key in $Headers.Keys) {
    if ([string]::Equals([string]$key, $HeaderName, [System.StringComparison]::OrdinalIgnoreCase)) {
      $found = $true
      break
    }
  }
  if (-not $found) {
    throw "$Name missing expected header: $HeaderName"
  }
  $Lines.Add("PASS $Name has header $HeaderName") | Out-Null
}

function Start-GatewaySmokeProcess {
  param(
    [string]$Binary,
    [string]$WorkingDirectory,
    [string]$StdoutPath,
    [string]$StderrPath
  )

  $args = @{
    FilePath = $Binary
    WorkingDirectory = $WorkingDirectory
    RedirectStandardOutput = $StdoutPath
    RedirectStandardError = $StderrPath
    PassThru = $true
  }
  if ([System.Runtime.InteropServices.RuntimeInformation]::IsOSPlatform([System.Runtime.InteropServices.OSPlatform]::Windows)) {
    $args.WindowStyle = "Hidden"
  }

  Start-Process @args
}

function Invoke-GatewayRuntimeSmoke {
  $name = "runtime-smoke"
  $logPath = Join-Path $LogRoot "$name.log"
  $stdoutPath = Join-Path $LogRoot "$name.gateway.stdout.log"
  $stderrPath = Join-Path $LogRoot "$name.gateway.stderr.log"
  $started = Get-Date
  $process = $null
  $lines = [System.Collections.Generic.List[string]]::new()
  $previousGatewayBin = $env:GATEWAY_BIN
  $previousRuntimeRole = $env:GATEWAY_RUNTIME_ROLE
  $previousBindHost = $env:GATEWAY_BIND_HOST
  $previousPort = $env:PORT
  $previousRedisUrl = $env:GATEWAY_REDIS_URL
  $previousRustLog = $env:RUST_LOG
  $previousGatewayApiKey = $env:GATEWAY_API_KEY

  try {
    if (-not (Test-Path -LiteralPath $ReleaseBinary)) {
      throw "release binary not found: $ReleaseBinary"
    }

    $runtimePort = if ([string]::IsNullOrWhiteSpace($env:PORT)) { "7777" } else { $env:PORT }
    $redisUrl = if ([string]::IsNullOrWhiteSpace($env:GATEWAY_REDIS_URL)) { "redis://localhost:6379" } else { $env:GATEWAY_REDIS_URL }
    $baseUrl = "http://127.0.0.1:$runtimePort"
    $smokeGatewayApiKey = "release-candidate-smoke-key"
    $authHeaders = @{ "Authorization" = "Bearer $smokeGatewayApiKey" }
    $commandText = "$ReleaseBinary smoke $baseUrl"

    Write-ProgressLine ">>> [$name] $commandText"
    $lines.Add("runtime-smoke baseUrl=$baseUrl") | Out-Null
    $redisSource = if ([string]::IsNullOrWhiteSpace($previousRedisUrl)) { "local default" } else { "environment" }
    $lines.Add("runtime-smoke redisSource=$redisSource") | Out-Null
    $lines.Add("runtime-smoke binary=$ReleaseBinary") | Out-Null
    $lines.Add("runtime-smoke gatewayApiKey=temporary-local") | Out-Null

    $env:GATEWAY_BIN = $ReleaseBinary
    $env:GATEWAY_RUNTIME_ROLE = "standalone"
    $env:GATEWAY_BIND_HOST = "127.0.0.1"
    $env:PORT = $runtimePort
    $env:GATEWAY_REDIS_URL = $redisUrl
    $env:GATEWAY_API_KEY = $smokeGatewayApiKey
    if ([string]::IsNullOrWhiteSpace($env:RUST_LOG)) {
      $env:RUST_LOG = "info"
    }

    $process = Start-GatewaySmokeProcess `
      -Binary $ReleaseBinary `
      -WorkingDirectory $GatewayRoot `
      -StdoutPath $stdoutPath `
      -StderrPath $stderrPath
    $lines.Add("gateway pid=$($process.Id)") | Out-Null

    $health = $null
    for ($attempt = 1; $attempt -le 120; $attempt++) {
      if ($process.HasExited) {
        $stderrTail = if (Test-Path -LiteralPath $stderrPath) {
          (Get-Content -LiteralPath $stderrPath -Tail 40 -Encoding UTF8) -join "`n"
        } else {
          ""
        }
        throw "gateway exited before healthz became ready; exit=$($process.ExitCode); stderrTail=$stderrTail"
      }
      try {
        $health = Invoke-SmokeHttpRequest -Method "GET" -Uri "$baseUrl/healthz"
        if ($health.statusCode -eq 200) {
          break
        }
      } catch {
        Start-Sleep -Milliseconds 500
      }
      Start-Sleep -Milliseconds 500
    }
    if ($null -eq $health -or $health.statusCode -ne 200) {
      $netstat = (netstat -ano | Select-String ":$runtimePort" | Out-String).Trim()
      if (-not [string]::IsNullOrWhiteSpace($netstat)) {
        $lines.Add("netstat for port ${runtimePort}:") | Out-Null
        $lines.Add($netstat) | Out-Null
      }
      if (Test-Path -LiteralPath $stdoutPath) {
        $stdoutTail = (Get-Content -LiteralPath $stdoutPath -Tail 60 -Encoding UTF8) -join "`n"
        if (-not [string]::IsNullOrWhiteSpace($stdoutTail)) {
          $lines.Add("gateway stdout tail:") | Out-Null
          $lines.Add($stdoutTail) | Out-Null
        }
      }
      if (Test-Path -LiteralPath $stderrPath) {
        $stderrTail = (Get-Content -LiteralPath $stderrPath -Tail 60 -Encoding UTF8) -join "`n"
        if (-not [string]::IsNullOrWhiteSpace($stderrTail)) {
          $lines.Add("gateway stderr tail:") | Out-Null
          $lines.Add($stderrTail) | Out-Null
        }
      }
      throw "gateway did not return HTTP 200 from /healthz"
    }

    Assert-SmokeStatus -Name "/healthz" -Expected 200 -Response $health -Lines $lines
    Assert-SmokeContains -Name "/healthz body" -Text $health.content -Needle "status" -Lines $lines

    $models = Invoke-SmokeHttpRequest -Method "GET" -Uri "$baseUrl/v1/models" -Headers $authHeaders
    Assert-SmokeStatus -Name "/v1/models" -Expected 200 -Response $models -Lines $lines
    Assert-SmokeContains -Name "/v1/models body" -Text $models.content -Needle "data" -Lines $lines

    $head = Invoke-SmokeHttpRequest -Method "HEAD" -Uri "$baseUrl/healthz"
    Assert-SmokeStatus -Name "HEAD /healthz" -Expected 200 -Response $head -Lines $lines
    Assert-SmokeHeader -Name "HEAD /healthz" -Headers $head.headers -HeaderName "x-request-id" -Lines $lines

    $chat = Invoke-SmokeHttpRequest -Method "POST" -Uri "$baseUrl/v1/chat/completions" -Body "{}" -ContentType "application/json" -Headers $authHeaders
    Assert-SmokeStatus -Name "POST /v1/chat/completions empty body" -Expected 400 -Response $chat -Lines $lines
    Assert-SmokeContains -Name "chat error body" -Text $chat.content -Needle "error" -Lines $lines

    $messages = Invoke-SmokeHttpRequest -Method "POST" -Uri "$baseUrl/v1/messages" -Body "{}" -ContentType "application/json" -Headers $authHeaders
    Assert-SmokeStatus -Name "POST /v1/messages empty body" -Expected 400 -Response $messages -Lines $lines
    Assert-SmokeContains -Name "messages error body" -Text $messages.content -Needle "error" -Lines $lines

    $responses = Invoke-SmokeHttpRequest -Method "POST" -Uri "$baseUrl/v1/responses" -Body "{}" -ContentType "application/json" -Headers $authHeaders
    Assert-SmokeStatus -Name "POST /v1/responses empty body" -Expected 400 -Response $responses -Lines $lines

    $raw = Invoke-SmokeHttpRequest -Method "POST" -Uri "$baseUrl/v1/chat/completions" -Body "raw text" -Headers $authHeaders
    Assert-SmokeStatusRange -Name "POST /v1/chat/completions raw body" -Minimum 400 -Maximum 499 -Response $raw -Lines $lines

    $missing = Invoke-SmokeHttpRequest -Method "GET" -Uri "$baseUrl/v1/nonexistent"
    Assert-SmokeStatus -Name "GET /v1/nonexistent" -Expected 404 -Response $missing -Lines $lines

    $duration = ((Get-Date) - $started).TotalSeconds
    $lines | Set-Content -LiteralPath $logPath -Encoding UTF8
    Add-StepResult -Name $name -Status "pass" -CommandText $commandText -LogPath $logPath -ExitCode 0 -DurationSeconds $duration -Reason $null
  } catch {
    $duration = ((Get-Date) - $started).TotalSeconds
    $lines.Add("FAIL $($_.Exception.Message)") | Out-Null
    $lines | Set-Content -LiteralPath $logPath -Encoding UTF8
    Add-StepResult -Name $name -Status "fail" -CommandText "native runtime smoke" -LogPath $logPath -ExitCode 1 -DurationSeconds $duration -Reason $_.Exception.Message
    throw "Release candidate step failed: $name log=$logPath error=$($_.Exception.Message)"
  } finally {
    if ($null -ne $process -and -not $process.HasExited) {
      Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
      $process.WaitForExit(5000) | Out-Null
    }
    $env:GATEWAY_BIN = $previousGatewayBin
    $env:GATEWAY_RUNTIME_ROLE = $previousRuntimeRole
    $env:GATEWAY_BIND_HOST = $previousBindHost
    $env:PORT = $previousPort
    $env:GATEWAY_REDIS_URL = $previousRedisUrl
    $env:RUST_LOG = $previousRustLog
    $env:GATEWAY_API_KEY = $previousGatewayApiKey
  }
}
