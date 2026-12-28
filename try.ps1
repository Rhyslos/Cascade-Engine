$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force out | Out-Null
$log = "out/log.txt"
function Say($t) { $line = "{0:HH:mm:ss.fff} {1}" -f (Get-Date), $t; Write-Host $line; Add-Content $log $line }
Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms -TypeDefinition @"
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Diagnostics; using System.Threading;
public static class T {
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsHungAppWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClipCursor(out RECT r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  public struct POINT { public int X, Y; } public struct RECT { public int L, T, R, B; }
  public static long Wait(IntPtr h) { IntPtr r; var s = Stopwatch.StartNew(); var ok = SendMessageTimeout(h, 0, IntPtr.Zero, IntPtr.Zero, 0, 5000, out r); return ok == IntPtr.Zero ? -1 : s.ElapsedMilliseconds; }
  public static void Slide(int x, int y, int n, int ms) { for (int i = 0; i < n; i++) { mouse_event(1, x, y, 0, UIntPtr.Zero); Thread.Sleep(ms); } }
  public static string Clip() { RECT r; GetClipCursor(out r); POINT p; GetCursorPos(out p); return "clip " + r.L + "," + r.T + "," + r.R + "," + r.B + " mouse " + p.X + "," + p.Y; }
  public static void Shot(string f) { var b = System.Windows.Forms.Screen.PrimaryScreen.Bounds; using (var p = new Bitmap(b.Width, b.Height)) { using (var g = Graphics.FromImage(p)) g.CopyFromScreen(0, 0, 0, 0, b.Size); p.Save(f); } }
}
"@
[T]::SetProcessDPIAware() | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Say "no resolution: $_" }
gh release download build-1300 -R Rhyslos/Cascade-Engine -p '*.exe'
Start-Process ./cascade-engine-setup.exe -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/DIR=C:\ce' -Wait
$exe = Get-ChildItem C:\ce -Recurse -Filter *.exe | Where-Object Name -notlike 'unins*' | Select-Object -First 1
Say "exe $($exe.FullName)"
Get-Process | Where-Object { $_.Path -like 'C:\ce\*' } | Stop-Process -Force
$env:RUST_LOG = 'warn'
$p = Start-Process $exe.FullName -ArgumentList "`"$PWD\Lamps`"" -PassThru -RedirectStandardError out/err.txt -RedirectStandardOutput out/out.txt
Start-Sleep 45
$p.Refresh(); $h = $p.MainWindowHandle
[T]::SetForegroundWindow($h) | Out-Null
$r = New-Object T+RECT; [T]::GetWindowRect($h, [ref]$r) | Out-Null
Say "window $h $($r.L),$($r.T),$($r.R),$($r.B) exited $($p.HasExited) front $([T]::GetForegroundWindow())"
$x = [int]($r.L + ($r.R - $r.L) * 0.42); $y = [int]($r.T + ($r.B - $r.T) * 0.30)
function Look($n) { Say "$n wait $([T]::Wait($h)) ms hung $([T]::IsHungAppWindow($h)) $([T]::Clip()) cpu $([int]$p.TotalProcessorTime.TotalMilliseconds)"; [T]::Shot("out/$n.png"); $p.Refresh() }
[T]::SetCursorPos($x, $y) | Out-Null
Start-Sleep 1; Look 'a-still'
[T]::Slide(1, 0, 100, 5); Look 'b-hover'
[T]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 600; Look 'c-right-held'
[T]::Slide(4, 0, 100, 5); Look 'd-turned'
Start-Sleep 2; Look 'e-turned-later'
[T]::keybd_event(0x57, 0x11, 0, [UIntPtr]::Zero); Start-Sleep 2; Look 'f-w-held'
[T]::keybd_event(0x57, 0x11, 2, [UIntPtr]::Zero); Start-Sleep 1
[T]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1; Look 'g-let-go'
Start-Sleep 3; Look 'h-later'
Stop-Process -Id $p.Id -Force
