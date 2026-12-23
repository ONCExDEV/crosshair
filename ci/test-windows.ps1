# Runs the real program and presses real buttons.
# Usage: ci/test-windows.ps1 path/to/pinpoint.exe folder-for-pictures
# Only for a build server: it presses keys on whatever desktop it runs on.
param([string]$exe, [string]$out)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only run this on a build server.' }
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path $env:TEMP "pinpoint-$PID"
New-Item -ItemType Directory -Force "$env:APPDATA\Pinpoint" | Out-Null
$cfg = "$env:APPDATA\Pinpoint\config.toml"
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class U {
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
[void][U]::SetProcessDPIAware()
$script:failed = $false
function Check($name, $ok) { if ($ok) { "ok    $name" } else { "FAIL  $name"; $script:failed = $true } }
# The middle of the screen, as text that can be compared.
function Middle($name) {
  $b = New-Object Drawing.Bitmap 100, 100
  $g = [Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen([U]::GetSystemMetrics(0) / 2 - 50, [U]::GetSystemMetrics(1) / 2 - 50, 0, 0, $b.Size)
  $b.Save("$out\$name.png")
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Bmp)
  [Convert]::ToBase64String($m.ToArray())
}
function Key($vk) { [U]::keybd_event($vk, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80; [U]::keybd_event($vk, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 400 }

@'
enabled = false
open_settings_on_start = false
[[profiles]]
id = 1
name = "One"
fade = true
fade_to = 0.0
fade_key = { ctrl = false, alt = false, shift = false, key = "Mouse4" }
[[profiles]]
id = 2
name = "Two"
cross = false
circle = true
[[loadouts]]
name = "Test"
everywhere = true
[[loadouts.slots]]
crosshair = 1
key = { ctrl = false, alt = false, shift = false, key = "F7" }
[[loadouts.slots]]
crosshair = 2
key = { ctrl = false, alt = false, shift = true, key = "F8" }
'@ | Set-Content $cfg -Encoding ascii
$p = Start-Process $exe '--background' -PassThru
Start-Sleep 3
Check 'it keeps running' (-not $p.HasExited)
$empty = Middle '0-hidden'
# Ctrl + Alt + F1 shows it.
foreach ($k in 0x11, 0x12) { [U]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }
Key 0x70
foreach ($k in 0x12, 0x11) { [U]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
Start-Sleep -Milliseconds 300
$one = Middle '1-one'
Check 'Ctrl+Alt+F1 shows it' ($one -ne $empty)
Key 0x77
Check 'F8 without Shift does nothing' ((Middle '2-same') -eq $one)
[U]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero); Key 0x77; [U]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero)
$two = Middle '3-two'
Check 'Shift+F8 shows the second crosshair' ($two -ne $one -and $two -ne $empty)
Key 0x76
Check 'F7 shows the first one again' ((Middle '4-one') -eq $one)
[U]::mouse_event(0x80, 0, 0, 1, [UIntPtr]::Zero); Start-Sleep -Milliseconds 400
Check 'holding a mouse button makes it see-through' ((Middle '5-faded') -eq $empty)
[U]::mouse_event(0x100, 0, 0, 1, [UIntPtr]::Zero); Start-Sleep -Milliseconds 400
Check 'and letting go brings it back' ((Middle '6-back') -eq $one)
$p.Refresh(); $a = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 10; $p.Refresh(); $used = $p.TotalProcessorTime.TotalMilliseconds - $a
Check "hardly any CPU while looking at buttons ($used ms in 10 s)" ($used -le 200)
Stop-Process -Id $p.Id
exit [int]$script:failed
