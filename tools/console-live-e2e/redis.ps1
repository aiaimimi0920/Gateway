function Invoke-Docker {
  param(
    [Parameter(Mandatory = $true)][string] $DockerExecutable,
    [Parameter(Mandatory = $true)][string[]] $Arguments,
    [Parameter(Mandatory = $true)][string] $Operation,
    [switch] $AllowFailure
  )

  $previousErrorActionPreference = $ErrorActionPreference
  try {
    $ErrorActionPreference = "Continue"
    $output = & $DockerExecutable @Arguments 2>&1
    $exitCode = $LASTEXITCODE
  } finally {
    $ErrorActionPreference = $previousErrorActionPreference
  }
  if ($exitCode -ne 0 -and -not $AllowFailure) {
    $details = (($output | ForEach-Object { [string]$_ }) -join "`n").Trim()
    if ([string]::IsNullOrWhiteSpace($details)) {
      throw "$Operation failed with exit code $exitCode."
    }
    throw "$Operation failed with exit code ${exitCode}: $details"
  }

  return [pscustomobject]@{
    ExitCode = $exitCode
    Text = (($output | ForEach-Object { [string]$_ }) -join "`n").Trim()
  }
}

function Stop-TemporaryRedis {
  param(
    [Parameter(Mandatory = $true)][string] $DockerExecutable,
    [Parameter(Mandatory = $true)][string] $ContainerName
  )

  $null = Invoke-Docker `
    -DockerExecutable $DockerExecutable `
    -Arguments @("rm", "--force", $ContainerName) `
    -Operation "remove disposable Redis container" `
    -AllowFailure
}

function Start-TemporaryRedis {
  param(
    [Parameter(Mandatory = $true)][string] $DockerExecutable,
    [Parameter(Mandatory = $true)][int] $StartupTimeoutSeconds
  )

  $containerName = "gateway-console-live-e2e-$([guid]::NewGuid().ToString('N').Substring(0, 12))"
  $containerStarted = $false
  try {
    $run = Invoke-Docker `
      -DockerExecutable $DockerExecutable `
      -Arguments @(
        "run",
        "--detach",
        "--rm",
        "--name",
        $containerName,
        "--publish",
        "127.0.0.1::6379",
        $RedisImage
      ) `
      -Operation "start disposable Redis container"
    if ([string]::IsNullOrWhiteSpace($run.Text)) {
      throw "docker run did not return a container id."
    }
    $containerStarted = $true

    $deadline = [DateTimeOffset]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    $hostPort = 0
    while ([DateTimeOffset]::UtcNow -lt $deadline) {
      $port = Invoke-Docker `
        -DockerExecutable $DockerExecutable `
        -Arguments @("port", $containerName, "6379/tcp") `
        -Operation "resolve disposable Redis host port" `
        -AllowFailure
      if ($port.ExitCode -eq 0 -and $port.Text -match ":(?<port>[0-9]+)\s*$") {
        $hostPort = [int]$Matches["port"]
        if ($hostPort -gt 0) {
          break
        }
      }
      Start-Sleep -Milliseconds 200
    }
    if ($hostPort -le 0) {
      throw "Disposable Redis did not publish a host port before the timeout."
    }

    while ([DateTimeOffset]::UtcNow -lt $deadline) {
      $ping = Invoke-Docker `
        -DockerExecutable $DockerExecutable `
        -Arguments @("exec", $containerName, "redis-cli", "PING") `
        -Operation "ping disposable Redis" `
        -AllowFailure
      if ($ping.ExitCode -eq 0 -and $ping.Text.Trim() -eq "PONG") {
        return [pscustomobject]@{
          ContainerName = $containerName
          HostPort = $hostPort
          Url = "redis://127.0.0.1:$hostPort/0"
        }
      }
      Start-Sleep -Milliseconds 200
    }

    throw "Disposable Redis did not become ready before the timeout."
  } catch {
    if ($containerStarted) {
      Stop-TemporaryRedis -DockerExecutable $DockerExecutable -ContainerName $containerName
    }
    throw
  }
}
