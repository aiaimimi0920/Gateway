param([Parameter(Mandatory)][string]$UiExe, [Parameter(Mandatory)][string]$Scratch)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $UiExe).Path
$root = Join-Path (Resolve-Path -LiteralPath $Scratch).Path ("tray-" + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$utf8 = New-Object Text.UTF8Encoding($false)
# Reserve a loopback port without serving a gateway. Existing-server mode never
# starts a backend; this measures the native shell, not console readiness.
$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
$listener.Start()
$port = $listener.LocalEndpoint.Port
if ($port -eq 4200) { $listener.Stop(); throw "Reserved port collision" }
[IO.File]::WriteAllText("$root/connection.json", (@{mode='existing'; serverUrl="http://127.0.0.1:$port"; localPort=$port} | ConvertTo-Json), $utf8)
[IO.File]::WriteAllText("$root/desktop-settings.json", '{"closeBehavior":"tray"}', $utf8)
[IO.File]::WriteAllText("$root/gateway.json", '{"enable_management_ui":true}', $utf8)
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class TrayProbe {
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w,uint m,IntPtr a,IntPtr b);
 [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr w);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
}
"@
$env:GATEWAY_CONFIG_FILE = "$root/gateway.json"
$env:GATEWAY_DATA_DIR = $root
$env:WEBVIEW2_USER_DATA_FOLDER = "$root/webview"
$timer = [Diagnostics.Stopwatch]::StartNew()
$p = $null
function OwnedWebViews {
    @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
        Where-Object { $_.CommandLine -and $_.CommandLine.IndexOf($root,[StringComparison]::OrdinalIgnoreCase) -ge 0 } |
        Select-Object ProcessId,HandleCount)
}
try {
    $p = Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -ArgumentList @('--gateway-data-dir',"`"$root`"") -WindowStyle Hidden -PassThru
    do { Start-Sleep -Milliseconds 100; $p.Refresh(); $hwnd = $p.MainWindowHandle } while (!$hwnd -and !$p.HasExited -and $timer.Elapsed.TotalSeconds -lt 30)
    if (!$hwnd) { throw 'No observable native window within 30 seconds' }
    $ms = $timer.ElapsedMilliseconds
    Start-Sleep -Seconds 2
    $before = @(OwnedWebViews)
    $p.Refresh()
    $handles = $p.HandleCount
    if (![TrayProbe]::PostMessage($hwnd, 16, [IntPtr]::Zero, [IntPtr]::Zero)) { throw 'WM_CLOSE failed' }
    Start-Sleep -Seconds 2
    $hidden = ![TrayProbe]::IsWindowVisible($hwnd) -and !$p.HasExited
    Start-Sleep -Seconds 63
    $p.Refresh()
    $after = @(OwnedWebViews)
    $receipt = [ordered]@{ exe=$exe; sha256=(Get-FileHash $exe).Hash; mode='isolated trusted shell, no backend'; port=$port; pid=$p.Id; coldWindowMs=$ms; before=$before; hidden=$hidden; windowDestroyed=![TrayProbe]::IsWindow($hwnd); shellAlive=!$p.HasExited; handlesBefore=$handles; handlesAfter=$p.HandleCount; after=$after }
} finally {
    $listener.Stop()
    # Only the launched process object; never terminate by name or by port.
    if ($p -and !$p.HasExited) { $p.Kill(); $p.WaitForExit() }
}
Start-Sleep -Seconds 2
$receipt.remainingProfileWebViews = @(OwnedWebViews)
$receipt.cleanup = 'explicit termination of isolated shell, not a tray Exit test'
$receipt | ConvertTo-Json -Depth 4
