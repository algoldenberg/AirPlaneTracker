# Проверка на настоящей Windows: установка, показ, раскрытие, перетаскивание, размер, автозапуск, удаление.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class M {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
}
'@
New-Item -ItemType Directory -Force shots | Out-Null
function Shot($n) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size)
  $i.Save("$PWD\shots\win-$n.png"); $g.Dispose(); $i.Dispose()
}
function Move-To($x, $y) { [M]::SetCursorPos($x, $y) | Out-Null; [M]::mouse_event(1, 0, 0, 0, 0); [M]::mouse_event(1, 1, 0, 0, 0); Start-Sleep -Milliseconds 60 }
function Mem($n) { $p = Get-Process FlorentinPlanes; "{0}: private {1:N1} MB, working set {2:N1} MB, cpu {3:N2} s" -f $n, ($p.PrivateMemorySize64/1MB), ($p.WorkingSet64/1MB), $p.CPU }

$env:FLORENTIN_API = 'http://127.0.0.1:8099'
Start-Process python -ArgumentList 'ci/mock.py' -WindowStyle Hidden
Move-To 700 600
Start-Process -Wait dist/FlorentinPlanes-Setup.exe -ArgumentList '/S'
$exe = "$env:LOCALAPPDATA\Programs\Florentin Planes\FlorentinPlanes.exe"
if (!(Test-Path $exe)) { throw 'not installed' }
Start-Process $exe; Start-Sleep 5; Shot '1-flight'; Mem 'shown'
Move-To 200 80; Start-Sleep -Milliseconds 400
[M]::mouse_event(2, 0, 0, 0, 0); [M]::mouse_event(4, 0, 0, 0, 0); Start-Sleep 2; Shot '2-open'; Mem 'open'
[M]::mouse_event(2, 0, 0, 0, 0)
foreach ($i in 1..10) { Move-To (200 + 60 * $i) (80 + 20 * $i) }
[M]::mouse_event(4, 0, 0, 0, 0); Start-Sleep 1; Shot '3-dragged'
foreach ($i in 1..3) { [M]::mouse_event(0x800, 0, 0, 120, 0); Start-Sleep -Milliseconds 100 }
Start-Sleep 1; Shot '4-zoomed'
Move-To 400 740; Start-Sleep 14; Shot '5-hidden'; Mem 'hidden'
Start-Sleep 10; Mem 'hidden +10 s'
$run = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').'Florentin Planes'
"autostart: $run"; if ($run -notlike '*FlorentinPlanes.exe*') { throw 'no autostart' }
Get-ItemProperty 'HKCU:\Software\Florentin Planes' | Format-List Zoom, Edge, Along
Start-Process -Wait "$env:LOCALAPPDATA\Programs\Florentin Planes\Uninstall.exe" -ArgumentList '/S'; Start-Sleep 4
if (Test-Path $exe) { throw 'not removed' }
if (Get-Process FlorentinPlanes -ErrorAction SilentlyContinue) { throw 'still running' }
'uninstalled cleanly'
