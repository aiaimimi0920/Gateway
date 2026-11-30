[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [ValidateSet("check", "test", "unit", "retest", "crate", "suite", "tier")]
    [string]$Mode = "check",

    [Parameter(Position = 1, ValueFromRemainingArguments = $true)]
    [string[]]$Rest = @()
)
# Fast inner-loop helper for Gateway development:
# - check  : isolated target/nightly-check with +nightly -Z threads parallel frontend.
# - test   : process-isolated cargo nextest (--lib) with incremental=1 and adaptive jobs.
# - unit   : incremental libtest build sharing target/debug cache + single-process filtered run.
# - retest : zero-Cargo ~0.1s direct execution of the newest compiled neuro_gateway test binary.
# - crate  : fast sub-crate nextest (-p gateway-core / gateway-provider-kit / gateway-local-data)
#            without compiling or linking the 248 MB neuro_gateway binary.
# - suite  : targeted consolidated integration binary (smoke, suite_*, prebuilt_web_ui_build_contract).
# - tier   : diff-driven local test tier ('skip', 'slim', or 'full') via tools/plan-gateway-ci-tier.py.
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))

function Get-MachineState {
    $logical = [Math]::Max(1, [Environment]::ProcessorCount)
    $freeGb = 16.0
    $contended = $false
    try {
        $os = Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
        $freeGb = [double]$os.FreePhysicalMemory / 1MB
        $otherRustc = @(Get-CimInstance Win32_Process -Filter "Name = 'rustc.exe'" -ErrorAction SilentlyContinue |
            Where-Object {
                $cmd = [string]$_.CommandLine
                -not [string]::IsNullOrWhiteSpace($cmd) -and
                $cmd.IndexOf($repoRoot, [StringComparison]::OrdinalIgnoreCase) -lt 0
            })
        $contended = ($otherRustc.Count -gt 0) -or ($freeGb -lt 6.0)
    } catch {
    }
    $buildJobs = [Math]::Min(6, $logical)
    if ($contended) {
        $buildJobs = [Math]::Max(2, [Math]::Min(3, $buildJobs))
    }
    $testThreads = [Math]::Min(12, $logical)
    if ($contended -or $freeGb -lt 8.0) {
        $testThreads = [Math]::Max(2, [Math]::Min(6, $logical))
    }
    return [pscustomobject]@{
        BuildJobs = $buildJobs
        TestThreads = $testThreads
    }
}

function Find-NewestLibTestBinary {
    $depsDir = Join-Path $repoRoot "target\debug\deps"
    if (-not (Test-Path -LiteralPath $depsDir -PathType Container)) {
        throw "No compiled test artifacts under target/debug/deps. Run 'test' or 'unit' mode once first."
    }
    $binary = Get-ChildItem -LiteralPath $depsDir -Filter "neuro_gateway-*.exe" -File |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
    if ($null -eq $binary) {
        throw "No compiled neuro_gateway-*.exe test binary found in target/debug/deps."
    }
    return $binary
}

function Warn-IfTestBinaryStale([IO.FileInfo]$Binary) {
    $cutoff = $Binary.LastWriteTimeUtc
    foreach ($sub in @("src", "crates")) {
        $dir = Join-Path $repoRoot $sub
        if (-not (Test-Path -LiteralPath $dir -PathType Container)) { continue }
        $newer = Get-ChildItem -LiteralPath $dir -Recurse -File -Include "*.rs", "Cargo.toml" -ErrorAction SilentlyContinue |
            Where-Object { $_.LastWriteTimeUtc -gt $cutoff } |
            Select-Object -First 1
        if ($null -ne $newer) {
            Write-Warning "[gateway-fast-dev] $($newer.FullName.Substring($repoRoot.Length + 1)) is newer than $($Binary.Name); run 'test:rust:unit' or 'test:rust:fast' to recompile."
            return
        }
    }
}

function Initialize-RuntimeTestEnv([int]$Jobs) {
    [Environment]::SetEnvironmentVariable("CARGO_TERM_COLOR", "never", "Process")
    [Environment]::SetEnvironmentVariable("CARGO_INCREMENTAL", "1", "Process")
    [Environment]::SetEnvironmentVariable("CARGO_BUILD_JOBS", "$Jobs", "Process")
    if ([string]::IsNullOrWhiteSpace($env:RUST_MIN_STACK)) {
        $env:RUST_MIN_STACK = "8388608"
    }
    if ([string]::IsNullOrWhiteSpace($env:NO_PROXY) -and [string]::IsNullOrWhiteSpace($env:no_proxy)) {
        $env:NO_PROXY = "127.0.0.1,localhost,::1"
    }
    if ([string]::IsNullOrWhiteSpace($env:GATEWAY_PREBUILT_WEB_UI) -and
        (Test-Path -LiteralPath (Join-Path $repoRoot "apps\desktop\dist\.gateway-web-ready") -PathType Leaf)) {
        [Environment]::SetEnvironmentVariable("GATEWAY_PREBUILT_WEB_UI", "1", "Process")
    }
}

Push-Location -LiteralPath $repoRoot
$savedEnv = @{
    CARGO_TARGET_DIR = [Environment]::GetEnvironmentVariable("CARGO_TARGET_DIR", "Process")
    RUSTFLAGS = [Environment]::GetEnvironmentVariable("RUSTFLAGS", "Process")
    CARGO_TERM_COLOR = [Environment]::GetEnvironmentVariable("CARGO_TERM_COLOR", "Process")
    CARGO_INCREMENTAL = [Environment]::GetEnvironmentVariable("CARGO_INCREMENTAL", "Process")
    CARGO_BUILD_JOBS = [Environment]::GetEnvironmentVariable("CARGO_BUILD_JOBS", "Process")
    GATEWAY_PREBUILT_WEB_UI = [Environment]::GetEnvironmentVariable("GATEWAY_PREBUILT_WEB_UI", "Process")
}
try {
    $state = Get-MachineState
    $jobs = $state.BuildJobs
    $testThreads = $state.TestThreads
    switch ($Mode) {
        "check" {
            [Environment]::SetEnvironmentVariable("CARGO_TARGET_DIR", (Join-Path $repoRoot "target\nightly-check"), "Process")
            [Environment]::SetEnvironmentVariable("RUSTFLAGS", "-Z threads=$jobs", "Process")
            [Environment]::SetEnvironmentVariable("CARGO_TERM_COLOR", "never", "Process")
            [Environment]::SetEnvironmentVariable("CARGO_INCREMENTAL", "1", "Process")
            [Environment]::SetEnvironmentVariable("CARGO_BUILD_JOBS", "$jobs", "Process")
            $cargoArgs = @(
                "+nightly", "check", "--locked", "--offline", "--lib",
                "--no-default-features", "--features", "runtime-defaults",
                "--jobs", "$jobs"
            )
            if ($Rest.Count -gt 0) { $cargoArgs += $Rest }
            Write-Host "[gateway-fast-dev] cargo $($cargoArgs -join ' ') (RUSTFLAGS=-Z threads=$jobs incremental=1)"
            & cargo @cargoArgs
            exit $LASTEXITCODE
        }
        "test" {
            Initialize-RuntimeTestEnv -Jobs $jobs
            $restItems = @($Rest)
            $expr = if ($restItems.Count -gt 0 -and -not [string]::IsNullOrWhiteSpace($restItems[0])) { $restItems[0] } else { "" }
            $extra = @(if ($restItems.Count -gt 1) { $restItems[1..($restItems.Count - 1)] })
            $nextestArgs = @(
                "nextest", "run", "--locked", "--offline", "--lib",
                "--no-default-features", "--features", "runtime-defaults",
                "--build-jobs", "$jobs", "--test-threads", "$testThreads"
            )
            if (-not [string]::IsNullOrWhiteSpace($expr)) {
                $nextestArgs += @("-E", $expr)
            }
            if ($extra.Count -gt 0) { $nextestArgs += $extra }
            Write-Host "[gateway-fast-dev] cargo $($nextestArgs -join ' ') (incremental=1)"
            & cargo @nextestArgs
            exit $LASTEXITCODE
        }
        "crate" {
            Initialize-RuntimeTestEnv -Jobs $jobs
            $restItems = @($Rest | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
            $pkg = if ($restItems.Count -gt 0) { $restItems[0] } else { "gateway-core" }
            $extra = @(if ($restItems.Count -gt 1) { $restItems[1..($restItems.Count - 1)] })
            $nextestArgs = @("nextest", "run", "--locked", "--offline", "--build-jobs", "$jobs", "--test-threads", "$testThreads")
            if ($pkg -eq "gateway-local-data") {
                $nextestArgs += @("--manifest-path", "crates/gateway-local-data/Cargo.toml")
            } else {
                $nextestArgs += @("-p", $pkg)
            }
            if ($extra.Count -gt 0) { $nextestArgs += $extra }
            Write-Host "[gateway-fast-dev] cargo $($nextestArgs -join ' ') (incremental=1)"
            & cargo @nextestArgs
            exit $LASTEXITCODE
        }
        "suite" {
            Initialize-RuntimeTestEnv -Jobs $jobs
            $restItems = @($Rest | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
            $suiteName = if ($restItems.Count -gt 0) { $restItems[0] } else { "smoke" }
            $expr = if ($restItems.Count -gt 1) { $restItems[1] } else { "" }
            $nextestArgs = @(
                "nextest", "run", "--locked", "--offline", "--profile", "ci",
                "--test", $suiteName,
                "--no-default-features", "--features", "runtime-defaults",
                "--build-jobs", "$jobs", "--test-threads", "$testThreads"
            )
            if (-not [string]::IsNullOrWhiteSpace($expr)) {
                $nextestArgs += @("-E", $expr)
            }
            Write-Host "[gateway-fast-dev] cargo $($nextestArgs -join ' ') (incremental=1)"
            & cargo @nextestArgs
            exit $LASTEXITCODE
        }
        "tier" {
            Initialize-RuntimeTestEnv -Jobs $jobs
            $planRaw = @(& python "tools/plan-gateway-ci-tier.py" --local --json)
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
            $decision = ($planRaw -join "`n") | ConvertFrom-Json
            if ($decision.tier -eq "skip") {
                Write-Host "[gateway-fast-dev] tier=skip ($($decision.reason)); no Rust test run required."
                exit 0
            }
            $nextestArgs = @(
                "nextest", "run", "--locked", "--offline", "--profile", "ci",
                "--no-default-features", "--features", "runtime-defaults",
                "--build-jobs", "$jobs", "--test-threads", "$testThreads"
            )
            if ($decision.tier -eq "slim" -and -not [string]::IsNullOrWhiteSpace([string]$decision.filter)) {
                $nextestArgs += @("-E", [string]$decision.filter)
            }
            if ($Rest.Count -gt 0) { $nextestArgs += $Rest }
            Write-Host "[gateway-fast-dev] tier=$($decision.tier) ($($decision.reason)) -> cargo $($nextestArgs -join ' ')"
            & cargo @nextestArgs
            exit $LASTEXITCODE
        }
        "unit" {
            $filterArgs = @($Rest | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
            if ($filterArgs.Count -eq 0) {
                throw "Pass a test substring filter to 'unit' (e.g. npm run test:rust:unit --prefix scripts -- opencode); use 'test' mode for the full process-isolated suite."
            }
            Initialize-RuntimeTestEnv -Jobs $jobs
            $buildArgs = @(
                "test", "--no-run", "--locked", "--offline", "--lib",
                "--no-default-features", "--features", "runtime-defaults",
                "--jobs", "$jobs"
            )
            Write-Host "[gateway-fast-dev] cargo $($buildArgs -join ' ') (incremental=1)"
            & cargo @buildArgs
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
            $binary = Find-NewestLibTestBinary
            $binArgs = @("--color", "never", "--test-threads", "$testThreads") + $filterArgs
            Write-Host "[gateway-fast-dev] unit $($binary.Name) $($binArgs -join ' ')"
            & $binary.FullName @binArgs
            exit $LASTEXITCODE
        }
        "retest" {
            $filterArgs = @($Rest | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
            if ($filterArgs.Count -eq 0) {
                throw "Pass a test name filter to 'retest' (e.g. npm run test:rust:retest --prefix scripts -- opencode) so all 6000+ unit tests do not run accidentally."
            }
            Initialize-RuntimeTestEnv -Jobs $jobs
            $binary = Find-NewestLibTestBinary
            Warn-IfTestBinaryStale -Binary $binary
            $binArgs = @("--color", "never", "--test-threads", "$testThreads") + $filterArgs
            Write-Host "[gateway-fast-dev] retest $($binary.Name) $($binArgs -join ' ')"
            & $binary.FullName @binArgs
            exit $LASTEXITCODE
        }
    }
} finally {
    Pop-Location
    foreach ($key in $savedEnv.Keys) {
        [Environment]::SetEnvironmentVariable($key, $savedEnv[$key], "Process")
    }
}
