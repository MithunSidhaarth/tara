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
  [DllImport("user32.dll")] public static extern uint GetGuiResources(IntPtr h, uint flags);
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
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch {}
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 3

function Check($ok, $what) { if ($ok) { Say "PASS  $what" } else { Say "FAIL  $what" } }
function WinD {
  [W]::keybd_event(0x5B, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
  [W]::keybd_event(0x44, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
  [W]::keybd_event(0x44, 0, 2, [IntPtr]::Zero)
  [W]::keybd_event(0x5B, 0, 2, [IntPtr]::Zero)
}
function Cfg { Get-Content "$env:APPDATA\Tara\config.json" -Raw | ConvertFrom-Json }
function Tara-Windows($procId) {
  $z = 0; $list = @()
  foreach ($h in [W]::All()) {
    $p = [uint32]0
    [W]::GetWindowThreadProcessId($h, [ref]$p) | Out-Null
    if ($p -eq $procId -and [W]::IsWindowVisible($h) -and [W]::Txt($h) -like 'Tara*') {
      $list += [pscustomobject]@{ Z = $z; Title = [W]::Txt($h); Top = (([W]::GetWindowLong($h, -20) -band 8) -ne 0) }
    }
    $z++
  }
  $list
}
function Widgets { @(Tara-Windows $proc.Id | Where-Object { $_.Title -ne 'Tara' }) }
function All-Up($what) {
  $w = Widgets
  $down = @($w | Where-Object { -not $_.Top } | ForEach-Object { $_.Title })
  Check ($w.Count -ge 7 -and $down.Count -eq 0) ("$what : all $($w.Count) widgets visible on the desktop" + $(if ($down.Count) { ' (hidden: ' + ($down -join ', ') + ')' } else { '' }))
}
function Z-Of-Class($cls) {
  $z = 0
  foreach ($h in [W]::All()) {
    if ([W]::Cls($h) -eq $cls -and [W]::IsWindowVisible($h)) { return $z }
    $z++
  }
  return -1
}
function Overlay { @(Tara-Windows $proc.Id | Where-Object { $_.Title -eq 'Tara' }).Count -gt 0 }

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Spi {
  [DllImport("user32.dll", EntryPoint="SystemParametersInfoW")] public static extern bool Set(uint a, uint b, IntPtr c, uint d);
  [DllImport("user32.dll", EntryPoint="SystemParametersInfoW")] public static extern bool Get(uint a, uint b, ref int c, uint d);
}
"@
$on = 0; [Spi]::Get(0x1042, 0, [ref]$on, 0) | Out-Null
Say "  animation effects before: $on"
[Spi]::Set(0x1043, 0, [IntPtr]1, 3) | Out-Null
[Spi]::Get(0x1042, 0, [ref]$on, 0) | Out-Null
Check ($on -ne 0) 'animation effects are on for this test'
$proc = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 28
Check (-not $proc.HasExited) 'starts'
Check ((Widgets).Count -eq 7) "7 widgets on screen (got $((Widgets).Count))"
Shot '01-start'

# ---- lag
$proc.Refresh(); $c0 = $proc.TotalProcessorTime.TotalMilliseconds
$sw = [Diagnostics.Stopwatch]::StartNew(); $i = 0
while ($sw.Elapsed.TotalSeconds -lt 15) {
  [W]::SetCursorPos(90 + ($i * 7) % 250, 90 + ($i * 3) % 100) | Out-Null
  [W]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 16; $i++
}
$proc.Refresh(); $ms = $proc.TotalProcessorTime.TotalMilliseconds - $c0
Check ($ms -lt 2500) ("hovering for 15s used {0:N0} ms CPU (old build: 22,391)" -f $ms)
[W]::SetCursorPos(1915, 540) | Out-Null
Start-Sleep 6
$proc.Refresh(); $c0 = $proc.TotalProcessorTime.TotalMilliseconds
Start-Sleep 10
$proc.Refresh(); $ms = $proc.TotalProcessorTime.TotalMilliseconds - $c0
Check ($ms -lt 500) ("idle for 10s used {0:N0} ms CPU" -f $ms)

# ---- note
$r = Rect-Of $proc.Id 'Tara note'
Click ($r.L + 116) ($r.T + 136); Start-Sleep 2
Type-Keys 'hello'; Start-Sleep 4
Check ((Cfg).note -eq 'hello') 'note: typing is saved'

# ---- favorites through the right-click menu
$r = Rect-Of $proc.Id 'Tara used'
RightClick ($r.L + 166) ($r.T + 82); Start-Sleep 5
Check (Overlay) 'right-click opens the menu'
Click ($r.L + 224) ($r.T + 172); Start-Sleep 5
$fav = @((Cfg).favorites)
Check ($fav.Count -eq 1) ("favorites: added " + ($fav -join ', '))
Shot '02-favorite'
if (Overlay) { Key 0x1B; Start-Sleep 3 }

# ---- drag, then resize
$proc.Refresh(); $c0 = $proc.TotalProcessorTime.TotalMilliseconds
Drag 200 215 640 455
$proc.Refresh(); $ms = $proc.TotalProcessorTime.TotalMilliseconds - $c0
Start-Sleep 4
$r = Rect-Of $proc.Id 'Tara clock'
Check ($r.L -gt 300 -and $r.T -gt 150) "drag: clock moved to $($r.L),$($r.T)"
Check ($ms -lt 1500) ("drag used {0:N0} ms CPU" -f $ms)
$w0 = $r.R - $r.L
Drag ($r.R - 25) ($r.B - 25) ($r.R + 100) ($r.B + 50)
Start-Sleep 4
$r2 = Rect-Of $proc.Id 'Tara clock'
Say "  clock width $w0 -> $($r2.R - $r2.L)   zoom: $((Cfg).widget_zoom | ConvertTo-Json -Compress)"

# ---- drawer: search and launch
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
Key 0x20 -alt; Start-Sleep 6
Check (Overlay) 'alt+space opens the drawer'
Type-Keys 'notepad'; Start-Sleep 3
Shot '03-search'
Key 0x0D; Start-Sleep 9
$np = @(Get-Process notepad -ErrorAction SilentlyContinue)
Check ($np.Count -gt 0) 'drawer: type notepad + enter opens Notepad'
Check (-not (Overlay)) 'drawer closes itself after opening an app'
$nz = Z-Of-Class 'Notepad'
$above = @(Widgets | Where-Object { $_.Z -lt $nz })
Check ($nz -ge 0 -and $above.Count -eq 0) "widgets stay under open apps (notepad z=$nz, widgets above it: $($above.Count))"

# ---- screen time counts the app in front
for ($i = 0; $i -lt 16; $i++) {
  [W]::SetCursorPos(500 + $i * 9, 400) | Out-Null
  [W]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep 5
}
$st = Get-Content "$env:APPDATA\Tara\screentime.json" -Raw
Check ($st -match 'Notepad') "screen time counted Notepad: $($st -replace '\s','')"

# ---- Win+D over an app
WinD; Start-Sleep 6
All-Up 'Win+D over an app'
Shot '04-win-d-over-app'
WinD; Start-Sleep 5
$np | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep 4

# ---- Win+D with each kind of widget focused, starting from an app on top each time
foreach ($t in @(@('Tara find', 'search bar'), @('Tara note', 'note'), @('Tara clock', 'clock'), @('Tara cal', 'calendar'))) {
  $app = Start-Process notepad -PassThru
  Start-Sleep 5
  Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue
  Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 2
  $r = Rect-Of $proc.Id $t[0]
  if ($t[0] -eq 'Tara find') {
    Click ($r.L + 250) ([int](($r.T + $r.B) / 2)); Start-Sleep 5
    Key 0x1B; Start-Sleep 4
  } elseif ($t[0] -eq 'Tara cal') {
    Click ($r.L + 160) ($r.B - 24); Start-Sleep 3
  } else {
    Click ($r.L + 60) ($r.B - 40); Start-Sleep 3
  }
  Front
  WinD; Start-Sleep 6
  All-Up "Win+D with the $($t[1]) focused"
  if ($t[0] -eq 'Tara find') {
    Shot '05-win-d-search'
    Key 0x20 -alt; Start-Sleep 6
    $o = @(Tara-Windows $proc.Id | Where-Object { $_.Title -eq 'Tara' })
    Check ($o.Count -eq 1 -and $o[0].Top) 'drawer opens on top while the desktop is showing'
    Key 0x1B; Start-Sleep 4
  }
  WinD; Start-Sleep 4
}

# ---- the search window: small, and closes like it should
function Open-Search { Key 0x20 -alt; Start-Sleep 5 }
Open-Search
$r = Rect-Of $proc.Id 'Tara'
$px = if ($r) { ($r.R - $r.L) * ($r.B - $r.T) } else { 0 }
Check ($px -gt 0 -and $px -lt 900000) ("search window is {0}x{1}, not the whole screen" -f ($r.R - $r.L), ($r.B - $r.T))
Shot '06a-search-open'
Click 1750 800; Start-Sleep 4
Check (-not (Overlay)) 'clicking on the desktop closes search'
$fr = Rect-Of $proc.Id 'Tara find'
Click ($fr.L + 250) ([int](($fr.T + $fr.B) / 2)); Start-Sleep 6
Check (Overlay) 'clicking the search bar opens search'
Click ($fr.L + 250) ([int](($fr.T + $fr.B) / 2)); Start-Sleep 4
Check (-not (Overlay)) 'clicking the search bar again closes it'
Open-Search
Type-Keys 'notepad'; Start-Sleep 3
$r = Rect-Of $proc.Id 'Tara'
RightClick ($r.L + 330) ($r.T + 210); Start-Sleep 3
Shot '06b-menu-in-search'
Check (Overlay) 'right-click inside search keeps search open'
Key 0x1B; Start-Sleep 2
Check (Overlay) 'esc closes only the menu first'
Key 0x1B; Start-Sleep 3
Check (-not (Overlay)) 'second esc closes search'
$ur = Rect-Of $proc.Id 'Tara used'
RightClick ($ur.L + 166) ($ur.T + 82); Start-Sleep 5
$r = Rect-Of $proc.Id 'Tara'
Check ($r -and ($r.R - $r.L) -lt 400) ("a widget's right-click menu gets a menu-sized window: {0}x{1}" -f ($r.R - $r.L), ($r.B - $r.T))
Shot '06c-widget-menu'
Click 1750 800; Start-Sleep 4
Check (-not (Overlay)) 'clicking on the desktop closes the menu'

# ---- drawer soak
$proc.Refresh()
Key 0x20 -alt; Start-Sleep 3; Key 0x1B; Start-Sleep 3
$proc.Refresh()
$m0 = $proc.PrivateMemorySize64 / 1MB; $h0 = $proc.HandleCount; $g0 = [W]::GetGuiResources($proc.Handle, 0); $u0 = [W]::GetGuiResources($proc.Handle, 1)
for ($i = 0; $i -lt 40; $i++) {
  Key 0x20 -alt; Start-Sleep -Milliseconds 1100
  Key 0x1B; Start-Sleep -Milliseconds 1100
}
Start-Sleep 6
$proc.Refresh()
$m1 = $proc.PrivateMemorySize64 / 1MB; $h1 = $proc.HandleCount; $g1 = [W]::GetGuiResources($proc.Handle, 0); $u1 = [W]::GetGuiResources($proc.Handle, 1)
Check (($m1 - $m0) -lt 40) ("40 drawer opens: memory {0:N0} -> {1:N0} MB" -f $m0, $m1)
Check (($h1 - $h0) -lt 100) "40 drawer opens: handles $h0 -> $h1"
Check (($g1 - $g0) -lt 100 -and ($u1 - $u0) -lt 40) "40 drawer opens: GDI $g0 -> $g1, USER $u0 -> $u1"
Check (-not (Overlay)) 'drawer is fully gone when closed'
[W]::SetCursorPos(1915, 540) | Out-Null
Start-Sleep 3
$proc.Refresh(); $c0 = $proc.TotalProcessorTime.TotalMilliseconds
Start-Sleep 10
$proc.Refresh(); $ms = $proc.TotalProcessorTime.TotalMilliseconds - $c0
Check ($ms -lt 500) ("idle after all of that: {0:N0} ms CPU in 10s" -f $ms)

# ---- restart: everything should come back where it was
$before = Rect-Of $proc.Id 'Tara clock'
Stop-Process -Id $proc.Id -Force; Start-Sleep 3
$proc = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 28
$after = Rect-Of $proc.Id 'Tara clock'
Check ($after -and $before.L -eq $after.L -and $before.T -eq $after.T -and $before.R -eq $after.R -and $before.B -eq $after.B) "restart: clock back at $($after.L),$($after.T) size $($after.R - $after.L)x$($after.B - $after.T) (was $($before.L),$($before.T) $($before.R - $before.L)x$($before.B - $before.T))"
Check ((Cfg).note -eq 'hello') 'restart: note still there'
Check (@((Cfg).favorites).Count -eq 1) 'restart: favorite still there'
Shot '06-after-restart'
$second = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 8
Check ($second.HasExited) 'opening Tara twice does not make a second copy'

Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Start-Sleep 2
'{}' | Set-Content "$env:APPDATA\Tara\config.json" -Encoding ascii
$proc = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 35
Check ((Widgets).Count -ge 6 -and -not (Overlay)) 'first launch: welcome animation plays and clears away'
Check ((Rect-Of $proc.Id 'Tara csage') -eq $null) 'csage widget is off by default'
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Start-Sleep 2

# ---- the liquid opening, slowed down 6x so screenshots can catch it
'{"welcome": false, "csage": true}' | Set-Content "$env:APPDATA\Tara\config.json" -Encoding ascii
$env:TARA_DEBUG = "$out\frames.txt"
$env:SLINT_SLOW_ANIMATIONS = '6'
$proc = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 35
Check ((Rect-Of $proc.Id 'Tara csage') -ne $null) 'csage widget shows once switched on'
Shot '07a-csage-not-installed'
[W]::SetCursorPos(1915, 540) | Out-Null
foreach ($round in 1, 2, 3) {
  $t0 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  Key 0x20 -alt
  if ($round -eq 3) {
    foreach ($k in 1..6) { Shot "08-opening-$k"; Start-Sleep -Milliseconds 380 }
  }
  Start-Sleep 9
  $t1 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  Check (Overlay) "open $round : search is open"
  $f = @(Get-Content $env:TARA_DEBUG -ErrorAction SilentlyContinue | ForEach-Object { [long](($_ -split ' ')[0]) - $t0 } | Where-Object { $_ -ge 0 -and $_ -lt ($t1 - $t0) })
  $moving = @($f | Where-Object { $_ -lt 6500 }).Count
  Say ("  opening $round : frames at " + (($f | ForEach-Object { $_ }) -join ' '))
  Check ($moving -ge 22) "open $round : the liquid plays ($moving frames in the first 6.5s)"
  Key 0x1B; Start-Sleep 5
  Check (-not (Overlay)) "open $round : esc closes it"
}
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:\SLINT_SLOW_ANIMATIONS
Start-Sleep 3
$proc = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 35
[W]::SetCursorPos(1915, 540) | Out-Null
Key 0x20 -alt; Start-Sleep 7
$proc.Refresh(); $c0 = $proc.TotalProcessorTime.TotalMilliseconds
Start-Sleep 8
$proc.Refresh(); $ms = $proc.TotalProcessorTime.TotalMilliseconds - $c0
Check ($ms -lt 1500) ("search sitting open for 8s (just the cursor blinking) used {0:N0} ms CPU" -f $ms)
Key 0x1B; Start-Sleep 4
Check (-not (Overlay)) 'esc closes it'
# typing straight away, while the liquid is still moving
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
Key 0x20 -alt; Start-Sleep -Milliseconds 300
Type-Keys 'notepad'; Start-Sleep 3
Key 0x0D; Start-Sleep 9
Check (@(Get-Process notepad -ErrorAction SilentlyContinue).Count -gt 0) 'typing during the animation: notepad + enter opens Notepad'
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 3
if (Overlay) { Key 0x1B; Start-Sleep 3 }
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue

# ---- the csage widget, against the real csage
python -m pip install -q uv 2>&1 | Out-Null
python -m uv tool install -q --python 3.12 git+https://github.com/MithunSidhaarth/csage 2>&1 | ForEach-Object { Say "  $_" }
$cs = "$env:USERPROFILE\.local\bin\csage.exe"
Check (Test-Path $cs) 'csage installs'
$env:PYTHONUTF8 = '1'
& $cs add-token 'sk-ant-oat01-not-a-real-token-one' --email kc@example.com 2>&1 | ForEach-Object { Say "  $_" }
& $cs add-token 'sk-ant-oat01-not-a-real-token-two' --email college@example.com 2>&1 | ForEach-Object { Say "  $_" }
& $cs alias 1 main 2>&1 | ForEach-Object { Say "  $_" }
& $cs switch 2 --json 2>&1 | Out-Null
function Active { try { ((& $cs status --json) -join "`n" | ConvertFrom-Json).active.number } catch { -1 } }
Check ((Active) -eq 2) 'csage has two accounts, on #2'
$proc = Start-Process "$exe\tara.exe" -PassThru
Start-Sleep 40
[W]::SetCursorPos(1915, 540) | Out-Null
Shot '07b-csage-accounts'
$r = Rect-Of $proc.Id 'Tara csage'
Say "  csage window: $($r.L),$($r.T) $($r.R - $r.L)x$($r.B - $r.T)"
Check (($r.B - $r.T) -gt 370) 'csage widget grew to fit both accounts'
Click ($r.L + 146) ($r.T + 246); Start-Sleep 2
Shot '07c-csage-asks'
Check ((Active) -eq 2) 'clicking an account asks first, nothing switched yet'
Click ($r.L + 207) ($r.T + 273); Start-Sleep 15
Check ((Active) -eq 1) 'confirming switches csage to #1'
Shot '07d-csage-switched'
Click ($r.L + 146) ($r.T + 314); Start-Sleep 2
Click ($r.L + 207) ($r.T + 341); Start-Sleep 15
Check ((Active) -eq 2) 'and back to #2'
[W]::SetCursorPos(1915, 540) | Out-Null
Start-Sleep 5
$proc.Refresh(); $c0 = $proc.TotalProcessorTime.TotalMilliseconds
Start-Sleep 10
$proc.Refresh(); $ms = $proc.TotalProcessorTime.TotalMilliseconds - $c0
Check ($ms -lt 700) ("idle with the csage widget on: {0:N0} ms CPU in 10s" -f $ms)
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Say 'done'
Emit-Shots
exit 0
