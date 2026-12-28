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
  static volatile bool going; static Thread hand; public static int Sent;
  public static void Flood(int hz) { going = true; Sent = 0; hand = new Thread(() => { var s = Stopwatch.StartNew(); long n = 0; while (going) { if (s.Elapsed.TotalSeconds * hz > n) { mouse_event(1, (n / 400) % 2 == 0 ? 1 : -1, 0, 0, UIntPtr.Zero); n++; Sent++; } } }); hand.Start(); }
  public static void Calm() { going = false; hand.Join(); }
  public static string Watch(IntPtr h, int n) { string o = ""; for (int i = 0; i < n; i++) { o += Wait(h) + " "; Thread.Sleep(200); } return o; }
  [DllImport("kernel32.dll")] static extern IntPtr OpenThread(uint a, bool i, uint id);
  [DllImport("kernel32.dll")] static extern int GetThreadDescription(IntPtr h, out IntPtr s);
  public static string Name(int id) { var h = OpenThread(0x0800, false, (uint)id); IntPtr s; if (h == IntPtr.Zero || GetThreadDescription(h, out s) < 0) return "?"; return Marshal.PtrToStringUni(s); }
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
Get-CimInstance Win32_VideoController | ForEach-Object { Say "card $($_.Name)" }
Say "cores $env:NUMBER_OF_PROCESSORS $((Get-CimInstance Win32_Processor).Name)"
foreach ($try in 1..4) {
  $p = Start-Process $exe.FullName -ArgumentList "`"$PWD\Lamps`"" -PassThru
  $was = 0
  foreach ($n in 1..8) { Start-Sleep 4; $p.Refresh(); $c = [int]$p.TotalProcessorTime.TotalMilliseconds; $h = $p.MainWindowHandle; Say "try $try cpu +$($c - $was) wait $([T]::Wait($h))"; $was = $c }
  $p.Refresh(); $p.Threads | Sort-Object { $_.TotalProcessorTime } -Descending | Select-Object -First 8 | ForEach-Object { Say "   thread $([T]::Name($_.Id)) $([int]$_.TotalProcessorTime.TotalMilliseconds)" }
  $p.Modules | Where-Object ModuleName -match 'warp|d3d|vulkan|opengl|lvp' | ForEach-Object { Say "   uses $($_.ModuleName)" }
  [T]::Shot("out/try$try.png")
  Stop-Process -Id $p.Id -Force; Start-Sleep 2
}
