Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

. (Join-Path $PSScriptRoot 'Common.ps1')

$cs = @'
using System;
using System.Runtime.InteropServices;

public static class PawSmokeScreen
{
    [StructLayout(LayoutKind.Sequential)]
    private struct POINT
    {
        public int X;
        public int Y;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct CURSORINFO
    {
        public uint cbSize;
        public uint flags;
        public IntPtr hCursor;
        public POINT ptScreenPos;
    }

    [DllImport("user32.dll", EntryPoint = "GetCursorInfo", SetLastError = true)]
    private static extern bool GetCursorInfo(ref CURSORINFO pci);

    [DllImport("user32.dll", EntryPoint = "DrawIconEx", SetLastError = true)]
    private static extern bool DrawIconEx(IntPtr hdc, int xLeft, int yTop, IntPtr hIcon, int cxWidth, int cyWidth, uint istepIfAniCur, IntPtr hbrFlickerFreeDraw, uint diFlags);

    [DllImport("user32.dll", EntryPoint = "GetSystemMetrics", SetLastError = true)]
    private static extern int GetSystemMetrics(int nIndex);

    public static int[] GetVirtualScreen()
    {
        return new int[]
        {
            GetSystemMetrics(76), // SM_XVIRTUALSCREEN
            GetSystemMetrics(77), // SM_YVIRTUALSCREEN
            GetSystemMetrics(78), // SM_CXVIRTUALSCREEN
            GetSystemMetrics(79)  // SM_CYVIRTUALSCREEN
        };
    }

    public static string[] DrawCurrentCursor(IntPtr hdc, int offsetX, int offsetY)
    {
        CURSORINFO ci = new CURSORINFO();
        ci.cbSize = (uint)Marshal.SizeOf(typeof(CURSORINFO));
        ci.flags = 0;
        ci.hCursor = IntPtr.Zero;
        ci.ptScreenPos.X = 0;
        ci.ptScreenPos.Y = 0;
        if (!GetCursorInfo(ref ci))
        {
            int err = Marshal.GetLastWin32Error();
            return new string[] { "get_cursor_info_failed", "GetCursorInfo failed (GetLastError=" + err + ")", "0", "0", "0" };
        }
        string flags = ci.flags.ToString();
        string x = ci.ptScreenPos.X.ToString();
        string y = ci.ptScreenPos.Y.ToString();
        if ((ci.flags & 1u) == 0)
        {
            return new string[] { "not_showing", "cursor not showing (flags=" + flags + ")", flags, x, y };
        }
        if (ci.hCursor == IntPtr.Zero)
        {
            return new string[] { "no_handle", "GetCursorInfo returned null hCursor", flags, x, y };
        }
        bool ok = DrawIconEx(hdc, ci.ptScreenPos.X - offsetX, ci.ptScreenPos.Y - offsetY, ci.hCursor, 0, 0, 0, IntPtr.Zero, 3u); // DI_NORMAL
        if (!ok)
        {
            int err = Marshal.GetLastWin32Error();
            return new string[] { "draw_failed", "DrawIconEx failed (GetLastError=" + err + ")", flags, x, y };
        }
        return new string[] { "drawn", "", flags, x, y };
    }
}
'@

$pngPath = Join-Path $script:SmokeRoot 'after-apply.png'
$record = [ordered]@{
    ok            = $false
    timestamp_utc = (Get-Date).ToUniversalTime().ToString('o')
    file          = $pngPath
    width         = 0
    height        = 0
    bounds        = [ordered]@{ x = 0; y = 0; width = 0; height = 0 }
    cursor_status = 'not_attempted'
    cursor_error  = ''
    cursor_flags  = ''
    cursor_pos    = ''
    error         = ''
}

try {
    Ensure-Directory -Path $script:SmokeRoot
    Add-Type -AssemblyName System.Drawing
    Add-Type -TypeDefinition $cs -Language CSharp

    $screen = [PawSmokeScreen]::GetVirtualScreen()
    $left = [int]$screen[0]
    $top = [int]$screen[1]
    $width = [int]$screen[2]
    $height = [int]$screen[3]
    $record.bounds = [ordered]@{ x = $left; y = $top; width = $width; height = $height }
    $record.width = $width
    $record.height = $height
    if ($width -le 0 -or $height -le 0) {
        throw "invalid virtual screen bounds ${width}x${height}"
    }

    $bitmap = [System.Drawing.Bitmap]::new($width, $height)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($left, $top, 0, 0, [System.Drawing.Size]::new($width, $height))
        $hdc = $graphics.GetHdc()
        try {
            $cursor = [PawSmokeScreen]::DrawCurrentCursor($hdc, $left, $top)
            $record.cursor_status = [string]$cursor[0]
            $record.cursor_error = [string]$cursor[1]
            $record.cursor_flags = [string]$cursor[2]
            $record.cursor_pos = ("{0},{1}" -f $cursor[3], $cursor[4])
        } finally {
            $graphics.ReleaseHdc($hdc)
        }
        $bitmap.Save($pngPath, [System.Drawing.Imaging.ImageFormat]::Png)
        if (Test-Path -LiteralPath $pngPath) {
            $record.ok = $true
        } else {
            $record.error = 'bitmap.Save produced no file'
        }
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
} catch {
    $record.error = $_.Exception.Message
    if ($null -ne $_.Exception.InnerException) {
        $record.error = $record.error + " | inner: " + $_.Exception.InnerException.Message
    }
    try {
        if (Test-Path -LiteralPath $pngPath) {
            Remove-Item -LiteralPath $pngPath -Force -ErrorAction SilentlyContinue
        }
    } catch {
    }
}

try {
    Ensure-Directory -Path $script:SmokeRoot
    Write-JsonFile -Path (Join-Path $script:SmokeRoot 'screenshot.json') -Data $record
} catch {
    Write-Host ("failed to write screenshot.json: " + $_.Exception.Message)
}
Write-Host ("screenshot ok={0} error={1} cursor_status={2} cursor_error={3}" -f $record.ok, $record.error, $record.cursor_status, $record.cursor_error)
exit 0
