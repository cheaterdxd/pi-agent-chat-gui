param(
    [string]$Output = "$PSScriptRoot\..\docs\screenshots\preview.png"
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PreviewCapture {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref POINT point);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int command);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
[PreviewCapture]::SetProcessDPIAware() | Out-Null
$process = Get-Process -Name 'pi-harness-gui' | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (!$process) { throw 'Open the native preview first with cargo run --locked.' }
[PreviewCapture]::ShowWindow($process.MainWindowHandle, 9) | Out-Null
[PreviewCapture]::SetForegroundWindow($process.MainWindowHandle) | Out-Null
Start-Sleep -Milliseconds 800
if ([PreviewCapture]::GetForegroundWindow() -ne $process.MainWindowHandle) {
    throw 'Preview is not foreground. Click its window, then capture again; refusing to capture another app.'
}
$rect = New-Object PreviewCapture+RECT
[PreviewCapture]::GetClientRect($process.MainWindowHandle, [ref]$rect) | Out-Null
$origin = New-Object PreviewCapture+POINT
[PreviewCapture]::ClientToScreen($process.MainWindowHandle, [ref]$origin) | Out-Null
$bounds = [Windows.Forms.Screen]::FromHandle($process.MainWindowHandle).Bounds
if ($origin.X -lt $bounds.Left -or $origin.Y -lt $bounds.Top -or
    ($origin.X + $rect.Right) -gt $bounds.Right -or ($origin.Y + $rect.Bottom) -gt $bounds.Bottom) {
    throw 'Preview is partly outside the display. Move or resize its window before capturing.'
}
$bitmap = New-Object Drawing.Bitmap(($rect.Right - $rect.Left), ($rect.Bottom - $rect.Top))
$graphics = [Drawing.Graphics]::FromImage($bitmap)
try {
    $graphics.CopyFromScreen($origin.X, $origin.Y, 0, 0, $bitmap.Size)
    $path = [IO.Path]::GetFullPath($Output)
    [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path)) | Out-Null
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    Write-Output $path
} finally {
    $graphics.Dispose()
    $bitmap.Dispose()
}
