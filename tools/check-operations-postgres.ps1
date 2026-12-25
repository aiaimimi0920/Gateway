[CmdletBinding()]
param()

# Only the deploy schema is mounted, read-only. Never accept an existing database or container.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$ddl = Join-Path $repo 'deploy/postgres/initdb'
$run = [guid]::NewGuid().ToString('N')
$fixture = 'gateway_operations_fixture'
$password = [guid]::NewGuid().ToString('N')
$savedUrl = $env:GATEWAY_OPERATIONS_TEST_DATABASE_URL
$savedRun = $env:GATEWAY_OPERATIONS_TEST_RUN_ID
$container = $null
Push-Location -LiteralPath $repo
try {
    $endpoint = & docker context inspect --format '{{.Endpoints.docker.Host}}'
    if ($LASTEXITCODE -ne 0 -or $endpoint -notmatch '^(npipe|unix)://' -or $env:DOCKER_HOST) {
        throw 'Select a local Docker context without a DOCKER_HOST override.'
    }
    $id = & docker run --detach --rm --pull never --name "gateway-operations-pg-$run" `
        --label "gateway.operations.run=$run" --tmpfs /var/lib/postgresql/data `
        -e "POSTGRES_DB=$fixture" -e "POSTGRES_PASSWORD=$password" -p '127.0.0.1::5432' `
        --mount "type=bind,source=$ddl,target=/docker-entrypoint-initdb.d,readonly" postgres:16-alpine
    if ($LASTEXITCODE -ne 0 -or $id -notmatch '^[0-9a-f]{64}$') { throw 'Could not start isolated PostgreSQL' }
    $container = $id
    $binding = & docker port $container 5432/tcp
    if ($LASTEXITCODE -ne 0 -or $binding -notmatch '^127\.0\.0\.1:(\d+)$') { throw 'Expected loopback only' }
    $port = $Matches[1]
    $deadline = [datetime]::UtcNow.AddSeconds(60)
    do {
        & docker exec $container pg_isready -h 127.0.0.1 -U postgres -d $fixture *> $null
        if ($LASTEXITCODE -eq 0) { break }
        if ([datetime]::UtcNow -ge $deadline) { throw 'PostgreSQL fixture did not become ready' }
        Start-Sleep -Milliseconds 500
    } while ($true)
    & docker exec $container psql -U postgres -d $fixture -v ON_ERROR_STOP=1 -c `
        "CREATE TABLE operations_fixture_guard(run_id text NOT NULL); INSERT INTO operations_fixture_guard VALUES ('$run');"
    if ($LASTEXITCODE -ne 0) { throw 'Could not bind fixture run identity' }
    $env:GATEWAY_OPERATIONS_TEST_DATABASE_URL = "postgres://postgres:${password}@127.0.0.1:$port/$fixture"
    $env:GATEWAY_OPERATIONS_TEST_RUN_ID = $run
    & cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults `
        --run-ignored only --no-tests fail --no-fail-fast -E 'test(pipeline::stage_auth::tests::postgres_operations::)'
    if ($LASTEXITCODE -ne 0) {
        & docker logs $container 2>&1 | Select-String 'violates foreign key constraint'
        throw 'Gateway operations PostgreSQL regression failed'
    }
} finally {
    $env:GATEWAY_OPERATIONS_TEST_DATABASE_URL = $savedUrl
    $env:GATEWAY_OPERATIONS_TEST_RUN_ID = $savedRun
    Pop-Location
    if ($container) {
        $labels = & docker inspect --format '{{json .Config.Labels}}' $container
        if ($LASTEXITCODE -ne 0 -or ($labels | ConvertFrom-Json).'gateway.operations.run' -ne $run) {
            throw 'Fixture ownership changed; not stopping container'
        }
        & docker stop --time 10 $container
        if ($LASTEXITCODE -ne 0) { throw 'Could not stop owned PostgreSQL fixture' }
    }
}
