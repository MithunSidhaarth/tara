# Starts the real tara.exe on a Windows desktop, pokes it, and records what happened.
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force probe-out | Out-Null
$out = (Resolve-Path probe-out).Path
function Say($t) { Write-Host $t; Add-Content "$out\report.txt" $t }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public class W {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", EntryPoint="GetWindowLongW")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint cmd);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint f, IntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  public static List<IntPtr> All() {
    var l = new List<IntPtr>();
    EnumWindows((h, p) => { l.Add(h); return true; }, IntPtr.Zero);
    return l;
  }
  public static string Cls(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
  public static string Txt(IntPtr h) { var s = new StringBuilder(256); GetWindowText(h, s, 256); return s.ToString(); }
}
"@
[W]::SetProcessDPIAware() | Out-Null

function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
  $bmp.Save("$out\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
  Say "shot $name"
}
function Windows-Of($procId) {
  $z = 0
  foreach ($h in [W]::All()) {
    $p = [uint32]0
    [W]::GetWindowThreadProcessId($h, [ref]$p) | Out-Null
    if ($p -eq $procId -and [W]::IsWindowVisible($h)) {
      $r = New-Object W+RECT
      [W]::GetWindowRect($h, [ref]$r) | Out-Null
      $owner = [W]::GetWindow($h, 4)
      $oc = if ($owner -ne [IntPtr]::Zero) { [W]::Cls($owner) } else { '-' }
      Say ("  z{0} '{1}' rect={2},{3} {4}x{5} style={6:X8} ex={7:X8} owner={8}" -f $z, [W]::Txt($h), $r.L, $r.T, ($r.R-$r.L), ($r.B-$r.T), [W]::GetWindowLong($h, -16), [W]::GetWindowLong($h, -20), $oc)
    }
    $z++
  }
}
function Rect-Of($procId, $title) {
  foreach ($h in [W]::All()) {
    $p = [uint32]0
    [W]::GetWindowThreadProcessId($h, [ref]$p) | Out-Null
    if ($p -eq $procId -and [W]::IsWindowVisible($h) -and [W]::Txt($h) -eq $title) {
      $r = New-Object W+RECT
      [W]::GetWindowRect($h, [ref]$r) | Out-Null
      return $r
    }
  }
  return $null
}
function Dwm-Ms { $d = Get-Process dwm -ErrorAction SilentlyContinue | Select-Object -First 1; if ($d) { $d.TotalProcessorTime.TotalMilliseconds } else { 0 } }
function Emit-Shots {
  $enc = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
  $ps = New-Object System.Drawing.Imaging.EncoderParameters 1
  $ps.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), ([long]62)
  foreach ($f in Get-ChildItem "$out\*.png") {
    $src = [System.Drawing.Image]::FromFile($f.FullName)
    $w = 1280; $h = [int]($src.Height * $w / $src.Width)
    $small = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($small)
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.DrawImage($src, 0, 0, $w, $h)
    $ms = New-Object System.IO.MemoryStream
    $small.Save($ms, $enc, $ps)
    $b64 = [Convert]::ToBase64String($ms.ToArray())
    for ($k = 0; $k -lt $b64.Length; $k += 4000) {
      Write-Host ("IMG|{0}|{1}" -f $f.BaseName, $b64.Substring($k, [Math]::Min(4000, $b64.Length - $k)))
    }
    $g.Dispose(); $small.Dispose(); $src.Dispose(); $ms.Dispose()
  }
}
function RightClick($x, $y) {
  [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 500
  [W]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 150
  [W]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero)
}
function Type-Keys($text) {
  foreach ($ch in $text.ToUpper().ToCharArray()) { Key ([byte][char]$ch); Start-Sleep -Milliseconds 250 }
}
function Front {
  $h = [W]::GetForegroundWindow()
  Say ("  foreground: {0} '{1}'" -f [W]::Cls($h), [W]::Txt($h))
}
function Click($x, $y) {
  [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 400
  [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 120
  [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
}
function Drag($x1, $y1, $x2, $y2) {
  [W]::SetCursorPos($x1, $y1) | Out-Null; Start-Sleep -Milliseconds 500
  [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 250
  for ($i = 1; $i -le 40; $i++) {
    [W]::SetCursorPos([int]($x1 + ($x2 - $x1) * $i / 40), [int]($y1 + ($y2 - $y1) * $i / 40)) | Out-Null
    [W]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 30
  }
  Start-Sleep -Milliseconds 400
  [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
}
function Key($vk, [switch]$alt) {
  if ($alt) { [W]::keybd_event(0x12, 0, 0, [IntPtr]::Zero) }
  Start-Sleep -Milliseconds 80
  [W]::keybd_event($vk, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 80
  [W]::keybd_event($vk, 0, 2, [IntPtr]::Zero)
  if ($alt) { [W]::keybd_event(0x12, 0, 2, [IntPtr]::Zero) }
}

$exe = (Resolve-Path target\release).Path
Copy-Item C:\msys64\mingw64\bin\opengl32.dll $exe -Force
Get-ChildItem C:\msys64\mingw64\bin\libgallium*.dll -ErrorAction SilentlyContinue | Copy-Item -Destination $exe -Force
$env:PATH = "C:\msys64\mingw64\bin;$env:PATH"
$env:GALLIUM_DRIVER = 'llvmpipe'
New-Item -ItemType Directory -Force "$env:APPDATA\Tara" | Out-Null
'{"welcome": false, "widgets_off": []}' | Set-Content "$env:APPDATA\Tara\config.json" -Encoding ascii

try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Say "could not change resolution: $_" }
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Say "screen $($b.Width)x$($b.Height)"
Say "cores $([Environment]::ProcessorCount)"
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 3
Shot '00-desktop-before'

$proc = Start-Process "$exe\tara.exe" -PassThru -RedirectStandardError "$out\stderr.txt" -RedirectStandardOutput "$out\stdout.txt"
Start-Sleep 30
if ($proc.HasExited) { Say "tara exited early with code $($proc.ExitCode)"; exit 0 }
Say 'windows after start:'; Windows-Of $proc.Id
Shot '01-idle'

# how much work does it do while the mouse moves over the clock?
$proc.Refresh(); $c0 = $proc.TotalProcessorTime.TotalMilliseconds; $d0 = Dwm-Ms
$sw = [Diagnostics.Stopwatch]::StartNew()
$i = 0
while ($sw.Elapsed.TotalSeconds -lt 15) {
  [W]::SetCursorPos(90 + ($i * 7) % 250, 90 + ($i * 3) % 100) | Out-Null
  [W]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 16; $i++
}
$proc.Refresh(); $c1 = $proc.TotalProcessorTime.TotalMilliseconds
Say ("CPU while hovering the clock for 15s: {0:N0} ms   (dwm: {1:N0} ms)" -f ($c1 - $c0), ((Dwm-Ms) - $d0))
Shot '02-hover'

[W]::SetCursorPos(($b.Width - 5), [int]($b.Height / 2)) | Out-Null
Start-Sleep 6
$proc.Refresh(); $c0 = $proc.TotalProcessorTime.TotalMilliseconds
Start-Sleep 10
$proc.Refresh(); $c1 = $proc.TotalProcessorTime.TotalMilliseconds
Say ("CPU while idle for 10s: {0:N0} ms" -f ($c1 - $c0))

$r = Rect-Of $proc.Id 'Tara note'
if ($r) {
  Click ($r.L + 116) ($r.T + 136)
  Start-Sleep 2
  Type-Keys 'hello'
  Start-Sleep 4
  Shot '02b-note-typed'
  Say ('note saved as: ' + (Get-Content "$env:APPDATA\Tara\config.json" -Raw | ConvertFrom-Json).note)
} else { Say 'no note window' }

$r = Rect-Of $proc.Id 'Tara used'
if ($r) {
  RightClick ($r.L + 166) ($r.T + 82)
  Start-Sleep 5
  Say 'windows with a right-click menu open:'; Windows-Of $proc.Id
  Shot '02c-menu'
  Key 0x1B
  Start-Sleep 4
  Say 'windows after closing the menu:'; Windows-Of $proc.Id
}

Click 200 215
Start-Sleep 3
Say 'windows after clicking the clock:'; Windows-Of $proc.Id
Shot '03-clicked-clock'

$proc.Refresh(); $c0 = $proc.TotalProcessorTime.TotalMilliseconds
Drag 200 215 640 455
$proc.Refresh(); $c1 = $proc.TotalProcessorTime.TotalMilliseconds
Say ("CPU for one drag of the clock: {0:N0} ms" -f ($c1 - $c0))
Start-Sleep 4
Say 'windows after dragging the clock:'; Windows-Of $proc.Id
Shot '04-dragged'
Say ('config: ' + (Get-Content "$env:APPDATA\Tara\config.json" -Raw))

$r = Rect-Of $proc.Id 'Tara clock'
if ($r) {
  Drag ($r.R - 25) ($r.B - 25) ($r.R + 100) ($r.B + 50)
  Start-Sleep 4
  Say 'windows after resizing the clock:'; Windows-Of $proc.Id
  Shot '04b-resized'
  Say ('config: ' + (Get-Content "$env:APPDATA\Tara\config.json" -Raw))
}
$r = Rect-Of $proc.Id 'Tara find'
if ($r) {
  Click ($r.L + 250) ([int](($r.T + $r.B) / 2))
  Start-Sleep 6
  Say 'windows after clicking the find bar:'; Windows-Of $proc.Id
  Shot '04c-find-clicked'
  Key 0x1B
  Start-Sleep 4
}

Key 0x20 -alt
Start-Sleep 6
Say 'windows with the drawer open:'; Windows-Of $proc.Id
Shot '05-drawer'
Type-Keys 'calc'
Start-Sleep 3
Shot '05b-search'
Key 0x1B
Start-Sleep 5
Say 'windows after closing the drawer:'; Windows-Of $proc.Id
Shot '06-drawer-closed'

# Win+D: the widgets should still be there
[W]::keybd_event(0x5B, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::keybd_event(0x44, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::keybd_event(0x44, 0, 2, [IntPtr]::Zero)
[W]::keybd_event(0x5B, 0, 2, [IntPtr]::Zero)
Start-Sleep 5
Say 'windows after Win+D:'; Front; Windows-Of $proc.Id
Shot '07-show-desktop'
Key 0x20 -alt
Start-Sleep 6
Shot '07b-drawer-on-show-desktop'
Key 0x1B
Start-Sleep 4

$np = Start-Process notepad -PassThru
Start-Sleep 6
Say 'windows with notepad open:'; Windows-Of $proc.Id
Shot '08-notepad-over'
# stay in notepad for a while, moving the mouse now and then, and see if it gets counted
for ($i = 0; $i -lt 17; $i++) {
  [W]::SetCursorPos(500 + $i * 9, 400) | Out-Null
  [W]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep 5
}
Front
Say ('screentime: ' + (Get-Content "$env:APPDATA\Tara\screentime.json" -Raw))
[W]::keybd_event(0x5B, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::keybd_event(0x44, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::keybd_event(0x44, 0, 2, [IntPtr]::Zero)
[W]::keybd_event(0x5B, 0, 2, [IntPtr]::Zero)
Start-Sleep 5
Say 'windows after Win+D over notepad:'; Front; Windows-Of $proc.Id
Shot '09-show-desktop-over-notepad'

Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Start-Sleep 2

# the same thing on a laptop set to 150% display scaling
'{"welcome": false}' | Set-Content "$env:APPDATA\Tara\config.json" -Encoding ascii
$env:SLINT_SCALE_FACTOR = '1.5'
$p2 = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 25
Say 'windows at 150% scaling:'; Windows-Of $p2.Id
Shot '10-scale-150'
Stop-Process -Id $p2.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SLINT_SCALE_FACTOR
Start-Sleep 2

# first launch ever, with the welcome animation
'{}' | Set-Content "$env:APPDATA\Tara\config.json" -Encoding ascii
$p3 = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 30
Say 'windows once the welcome animation is over:'; Windows-Of $p3.Id
Shot '11-after-welcome'
Stop-Process -Id $p3.Id -Force -ErrorAction SilentlyContinue
Say 'done'
Emit-Shots
exit 0
