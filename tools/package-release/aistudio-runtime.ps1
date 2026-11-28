# No credential files are accepted. Node validates the opt-in runtime manifest and source/hash bindings.
function Copy-AistudioHttpRuntime([string]$ScriptsRoot, [string]$PackageScripts, [string]$BuildKind) {
    $validator = Join-Path $PSScriptRoot "aistudio-runtime.mjs"
    if (Get-Command rtk -ErrorAction SilentlyContinue) {
        & rtk proxy node $validator $ScriptsRoot $PackageScripts $BuildKind
    } else {
        & node $validator $ScriptsRoot $PackageScripts $BuildKind
    }
    if ($LASTEXITCODE -ne 0) { throw "AI Studio native runtime package validation failed." }
}
