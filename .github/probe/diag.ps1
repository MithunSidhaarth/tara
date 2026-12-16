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
$env:TARA_DEBUG = "$out\debug.log"
New-Item -ItemType Directory -Force "$env:APPDATA\Tara" | Out-Null
'{"welcome": false}' | Set-Content "$env:APPDATA\Tara\config.json" -Encoding ascii
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch {}
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 3
function WinD {
  [W]::keybd_event(0x5B, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
  [W]::keybd_event(0x44, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
  [W]::keybd_event(0x44, 0, 2, [IntPtr]::Zero)
  [W]::keybd_event(0x5B, 0, 2, [IntPtr]::Zero)
}
function Mark($t) { Add-Content $env:TARA_DEBUG "---- $t"; Say "---- $t"; Front; Windows-Of $proc.Id }
$proc = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 25
Mark 'started'
$r = Rect-Of $proc.Id 'Tara find'
Click ($r.L + 250) ([int](($r.T + $r.B) / 2))
Start-Sleep 6
Mark 'clicked search bar, drawer should be open'
Key 0x1B
Start-Sleep 5
Mark 'drawer closed'
WinD
Start-Sleep 6
Mark 'after Win+D'
Shot 'd1-win-d'
WinD
Start-Sleep 5
Mark 'after second Win+D'
Start-Sleep 2
$r = Rect-Of $proc.Id 'Tara clock'
Click ($r.L + 190) ($r.T + 200)
Start-Sleep 3
Mark 'clicked clock'
WinD
Start-Sleep 6
Mark 'Win+D with clock focused'
Shot 'd2-win-d-clock'
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Get-Content $env:TARA_DEBUG | ForEach-Object { Write-Host "DBG $_" }
exit 0
