# Node copies the locked production closure and checks both browser worker imports.
function Copy-ChatgptBrowserRuntime([string]$ScriptsRoot, [string]$PackageScripts) {
    $verifier = Join-Path $PSScriptRoot "verify-browser-runtime.mjs"
    if (Get-Command rtk -ErrorAction SilentlyContinue) {
        & rtk proxy node $verifier $ScriptsRoot $PackageScripts
    } else {
        & node $verifier $ScriptsRoot $PackageScripts
    }
    if ($LASTEXITCODE -ne 0) { throw "Packaged browser worker dependency/import check failed." }
}
