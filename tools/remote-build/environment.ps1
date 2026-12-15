# Project-private toolchain; never changes the build host's user or machine settings.
function Resolve-RemoteBuildWorkspace {
    param([Parameter(Mandatory)][string]$Root)
    $rootPath = [IO.Path]::GetFullPath($Root).TrimEnd('\', '/')
    if ([IO.Path]::GetPathRoot($rootPath) -ne "C:\") { throw "Remote builds require local C:." }
    $cursor = Get-Item -LiteralPath $rootPath
    while ($null -ne $cursor) {
        if ($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Linked workspace rejected." }
        $cursor = $cursor.Parent
    }
    return $rootPath
}
function Resolve-RemoteBuildPython {
    param([Parameter(Mandatory)][string]$Path)
    if ($Path -notmatch '^C:[\\/]' -or $Path.Contains(';')) {
        throw "Remote Python requires an absolute local C: path."
    }
    $full = [IO.Path]::GetFullPath($Path)
    $null = Resolve-RemoteBuildWorkspace ([IO.Path]::GetDirectoryName($full))
    $file = Get-Item -LiteralPath $full -ErrorAction Stop
    if ($file.PSIsContainer -or $file.Extension -ne ".exe" -or
        ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Remote Python requires a regular executable."
    }
    return $full
}
function Test-RemoteCargoConfig {
    param([string]$Existing, [string]$Expected)
    # Older private templates pinned 1..6 jobs. The process environment overrides
    # that line; accept only this exact historical variation without rewriting it.
    $normalized = $Existing -creplace '\A\[build\]\njobs = [1-6]\n', "[build]`n"
    return [string]::Equals($normalized, $Expected, [StringComparison]::Ordinal)
}
function Initialize-RemoteBuildEnvironment {
    param([Parameter(Mandatory)][string]$Root, [ValidateRange(1, 6)][int]$Jobs = 3)
    $rootPath = Resolve-RemoteBuildWorkspace $Root
    $tools = Join-Path $rootPath ".build-tools"
    $toolchain = Join-Path $tools "rustup/toolchains/1.98.0-x86_64-pc-windows-msvc"
    $vs = "C:/BuildTools/VS2022"
    $python = if ($env:GATEWAY_REMOTE_PYTHON) {
        $env:GATEWAY_REMOTE_PYTHON
    } elseif (Test-Path -LiteralPath "$tools/python/python.exe" -PathType Leaf) {
        "$tools/python/python.exe"
    } else {
        "$env:LOCALAPPDATA/Programs/Python/Python310/python.exe"
    }
    $python = Resolve-RemoteBuildPython $python
    # This pinned rustc supplies "-flavor link"; use the multi-flavor LLD driver.
    $lld = Join-Path $toolchain "lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe"
    $vcvars = Join-Path $vs "VC/Auxiliary/Build/vcvars64.bat"
    foreach ($path in @("$toolchain/bin/cargo.exe", "$toolchain/bin/rustc.exe", $lld,
        "$tools/pwsh/pwsh.exe", "$tools/node/node.exe", "$tools/git/cmd/git.exe",
        "$tools/bin/cargo-nextest.exe", "$tools/bin/rtk.exe", "$tools/native/nasm.exe",
        "$tools/native/libclang.dll", "$tools/native/llvm-mt.exe", $python, $vcvars)) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Required tool missing: $path" }
    }
    foreach ($name in @("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")) {
        if ([Environment]::GetEnvironmentVariable($name, "Process")) { throw "Unset inherited $name." }
    }
    $variables = & $env:ComSpec /d /s /c "`"$vcvars`" >nul && set"
    if ($LASTEXITCODE -ne 0) { throw "MSVC environment initialization failed." }
    foreach ($entry in $variables) {
        if ($entry -match '^([^=]+)=(.*)$') {
            [Environment]::SetEnvironmentVariable($Matches[1], $Matches[2], "Process")
        }
    }
    $paths = @("$toolchain/bin", "$tools/bin", "$tools/pwsh", "$tools/node",
        "$tools/git/cmd", "$tools/git/usr/bin", "$tools/native", (Split-Path $python),
        "$vs/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin",
        "$vs/Common7/IDE/CommonExtensions/Microsoft/CMake/Ninja")
    $env:PATH = ($paths -join ";") + ";" + $env:PATH
    $env:CARGO_HOME = Join-Path $tools "cargo"
    $env:RUSTUP_HOME = Join-Path $tools "rustup"
    $env:CARGO_BUILD_JOBS = "$Jobs"
    $env:CARGO_INCREMENTAL = "1"
    $env:LIBCLANG_PATH = Join-Path $tools "native"
    $env:PYTHON = $python
    $env:PYTHONDONTWRITEBYTECODE = "1"
    $env:GATEWAY_CPA_BSSL_BUILD_ROOT = Join-Path $tools "cpa-bssl"
    $env:npm_config_cache = Join-Path $tools "npm-cache"
    $env:TEMP = Join-Path $tools "temp"
    $env:TMP = $env:TEMP
    foreach ($directory in @($env:CARGO_HOME, $env:npm_config_cache, $env:TEMP,
        $env:GATEWAY_CPA_BSSL_BUILD_ROOT, "$tools/receipts")) {
        [void][IO.Directory]::CreateDirectory($directory)
    }
    # Keep one persistent configuration instead of toggling per-command fingerprints;
    # concurrency is driven dynamically via CARGO_BUILD_JOBS / --jobs.
    $config = @(
        "[build]", "incremental = true", "",
        "[target.x86_64-pc-windows-msvc]", "linker = '$($lld.Replace('\', '/'))'", "",
        "[profile.dev]", "debug = 0", "", "[profile.test]", "debug = 0", "",
        "[profile.dev.build-override]", "opt-level = 3", "",
        "[profile.test.build-override]", "opt-level = 3", ""
    )
    foreach ($package in @("resvg", "usvg", "tiny-skia", "tiny-skia-path", "png", "fdeflate",
        "flate2", "miniz_oxide", "crc32fast", "simd-adler32", "adler2", "image-webp",
        "moxcms", "rxing", "qrcode", "sha2", "sha1", "ring", "rustls")) {
        $config += @("[profile.dev.package.$package]", "opt-level = 2")
    }
    $configPath = Join-Path $env:CARGO_HOME "config.toml"
    $text = ($config -join "`n") + "`n"
    if ((Test-Path -LiteralPath $configPath) -and
        -not (Test-RemoteCargoConfig ([IO.File]::ReadAllText($configPath)) $text)) {
        throw "Existing remote Cargo configuration differs; review before changing it."
    }
    if (-not (Test-Path -LiteralPath $configPath)) {
        [IO.File]::WriteAllText($configPath, $text, [Text.UTF8Encoding]::new($false))
    }
    return $rootPath
}
