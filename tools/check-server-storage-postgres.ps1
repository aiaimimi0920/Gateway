[CmdletBinding()]
param()

# Isolated loopback PostgreSQL + Redis verification for unified Server-mode storage authority.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$ddl = Join-Path $repo 'deploy/postgres/initdb'
$run = [guid]::NewGuid().ToString('N')
$fixture = 'gateway_server_storage_fixture'
$password = [guid]::NewGuid().ToString('N')
$savedDbUrl = $env:GATEWAY_SERVER_STORAGE_TEST_DATABASE_URL
$savedRedisUrl = $env:GATEWAY_SERVER_STORAGE_TEST_REDIS_URL
$savedNoProxy = $env:NO_PROXY
$pgContainer = $null
$redisContainer = $null
Push-Location -LiteralPath $repo
try {
    $pgId = & docker run --detach --rm --pull never --name "gateway-srv-pg-$run" `
        --label "gateway.server_storage.run=$run" --tmpfs /var/lib/postgresql/data `
        -e "POSTGRES_DB=$fixture" -e "POSTGRES_PASSWORD=$password" -p '127.0.0.1::5432' `
        --mount "type=bind,source=$ddl,target=/docker-entrypoint-initdb.d,readonly" postgres:16-alpine
    if ($LASTEXITCODE -ne 0 -or $pgId -notmatch '^[0-9a-f]{64}$') { throw 'Could not start isolated PostgreSQL' }
    $pgContainer = $pgId

    $redisId = & docker run --detach --rm --pull never --name "gateway-srv-redis-$run" `
        --label "gateway.server_storage.run=$run" -p '127.0.0.1::6379' redis:7-alpine
    if ($LASTEXITCODE -ne 0 -or $redisId -notmatch '^[0-9a-f]{64}$') { throw 'Could not start isolated Redis' }
    $redisContainer = $redisId

    $pgBinding = & docker port $pgContainer 5432/tcp
    if ($LASTEXITCODE -ne 0 -or $pgBinding -notmatch '^127\.0\.0\.1:(\d+)$') { throw 'Expected PG loopback port' }
    $pgPort = $Matches[1]

    $redisBinding = & docker port $redisContainer 6379/tcp
    if ($LASTEXITCODE -ne 0 -or $redisBinding -notmatch '^127\.0\.0\.1:(\d+)$') { throw 'Expected Redis loopback port' }
    $redisPort = $Matches[1]

    $deadline = [datetime]::UtcNow.AddSeconds(60)
    do {
        & docker exec $pgContainer pg_isready -h 127.0.0.1 -U postgres -d $fixture *> $null
        if ($LASTEXITCODE -eq 0) { break }
        if ([datetime]::UtcNow -ge $deadline) { throw 'PostgreSQL fixture did not become ready' }
        Start-Sleep -Milliseconds 500
    } while ($true)

    do {
        $pong = & docker exec $redisContainer redis-cli ping 2>$null
        if ($LASTEXITCODE -eq 0 -and $pong -match 'PONG') { break }
        if ([datetime]::UtcNow -ge $deadline) { throw 'Redis fixture did not become ready' }
        Start-Sleep -Milliseconds 250
    } while ($true)

    $env:GATEWAY_SERVER_STORAGE_TEST_DATABASE_URL = "postgres://postgres:${password}@127.0.0.1:$pgPort/$fixture"
    $env:GATEWAY_SERVER_STORAGE_TEST_REDIS_URL = "redis://127.0.0.1:$redisPort/0"
    $env:NO_PROXY = "127.0.0.1,localhost,::1"

    & cargo nextest run --locked --offline --test suite_runtime_and_storage `
        --no-default-features --features runtime-defaults `
        --run-ignored only --no-tests fail --no-fail-fast --test-threads 1 `
        -E 'test(server_storage_authority_contract::) | test(server_storage_reconcile_contract::) | test(server_storage_diagnostics_contract::)'
    if ($LASTEXITCODE -ne 0) {
        throw 'Server storage PostgreSQL+Redis integration suite failed'
    }
} finally {
    $env:GATEWAY_SERVER_STORAGE_TEST_DATABASE_URL = $savedDbUrl
    $env:GATEWAY_SERVER_STORAGE_TEST_REDIS_URL = $savedRedisUrl
    $env:NO_PROXY = $savedNoProxy
    Pop-Location
    if ($pgContainer) { & docker stop --time 5 $pgContainer *> $null }
    if ($redisContainer) { & docker stop --time 5 $redisContainer *> $null }
}
