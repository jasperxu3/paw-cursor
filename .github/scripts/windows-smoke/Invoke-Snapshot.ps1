param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('before', 'after-apply', 'after-restore')]
    [string]$Label
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

. (Join-Path $PSScriptRoot 'Common.ps1')

$cs = @'
using System;
using System.Runtime.InteropServices;
using System.Security.Cryptography;

public static class PawSmokeFingerprint
{
    private const uint IDC_ARROW = 32512;
    private const uint IDC_IBEAM = 32513;
    private const uint IDC_WAIT = 32514;
    private const uint IDC_HAND = 32649;
    private const uint IDC_APPSTARTING = 32650;

    [DllImport("user32.dll", EntryPoint = "LoadCursorW", SetLastError = true)]
    private static extern IntPtr LoadCursorW(IntPtr hInstance, IntPtr lpCursorName);

    [DllImport("user32.dll", EntryPoint = "CopyIcon", SetLastError = true)]
    private static extern IntPtr CopyIcon(IntPtr hIcon);

    [DllImport("user32.dll", EntryPoint = "DestroyIcon", SetLastError = true)]
    private static extern bool DestroyIcon(IntPtr hIcon);

    [DllImport("user32.dll", EntryPoint = "GetIconInfo", SetLastError = true)]
    private static extern bool GetIconInfo(IntPtr hIcon, out ICONINFO piconinfo);

    [DllImport("user32.dll", EntryPoint = "GetDC", SetLastError = true)]
    private static extern IntPtr GetDC(IntPtr hWnd);

    [DllImport("user32.dll", EntryPoint = "ReleaseDC", SetLastError = true)]
    private static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);

    [DllImport("gdi32.dll", EntryPoint = "CreateCompatibleDC", SetLastError = true)]
    private static extern IntPtr CreateCompatibleDC(IntPtr hdc);

    [DllImport("gdi32.dll", EntryPoint = "DeleteDC", SetLastError = true)]
    private static extern bool DeleteDC(IntPtr hdc);

    [DllImport("gdi32.dll", EntryPoint = "GetObjectW", SetLastError = true)]
    private static extern int GetObjectW(IntPtr hgdiobj, int cbBuffer, out BITMAP lpvObject);

    [DllImport("gdi32.dll", EntryPoint = "GetDIBits", SetLastError = true)]
    private static extern int GetDIBits(IntPtr hdc, IntPtr hbm, uint start, uint cLines, byte[] lpvBits, ref BITMAPINFO lpbmi, uint usage);

    [DllImport("gdi32.dll", EntryPoint = "DeleteObject", SetLastError = true)]
    private static extern bool DeleteObject(IntPtr hObject);

    [StructLayout(LayoutKind.Sequential)]
    private struct ICONINFO
    {
        public int fIcon;
        public int xHotspot;
        public int yHotspot;
        public IntPtr hbmMask;
        public IntPtr hbmColor;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAP
    {
        public int bmType;
        public int bmWidth;
        public int bmHeight;
        public int bmWidthBytes;
        public ushort bmPlanes;
        public ushort bmBitsPixel;
        public IntPtr bmBits;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAPINFOHEADER
    {
        public uint biSize;
        public int biWidth;
        public int biHeight;
        public ushort biPlanes;
        public ushort biBitCount;
        public uint biCompression;
        public uint biSizeImage;
        public int biXPelsPerMeter;
        public int biYPelsPerMeter;
        public uint biClrUsed;
        public uint biClrImportant;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct RGBQUAD
    {
        public byte rgbBlue;
        public byte rgbGreen;
        public byte rgbRed;
        public byte rgbReserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAPINFO
    {
        public BITMAPINFOHEADER bmiHeader;
        public RGBQUAD bmiColors;
    }

    private static string Hex(byte[] bytes)
    {
        char[] chars = new char[bytes.Length * 2];
        const string digits = "0123456789abcdef";
        for (int i = 0; i < bytes.Length; i++)
        {
            chars[i * 2] = digits[bytes[i] >> 4];
            chars[i * 2 + 1] = digits[bytes[i] & 0xF];
        }
        return new string(chars);
    }

    private static string Clean(string value)
    {
        if (value == null) return "";
        return value.Replace('\t', ' ').Replace('\r', ' ').Replace('\n', ' ');
    }

    private static string OneState(string name, uint idc)
    {
        IntPtr original = IntPtr.Zero;
        IntPtr copied = IntPtr.Zero;
        IntPtr hbmMask = IntPtr.Zero;
        IntPtr hbmColor = IntPtr.Zero;
        IntPtr screenDc = IntPtr.Zero;
        IntPtr memDc = IntPtr.Zero;
        try
        {
            original = LoadCursorW(IntPtr.Zero, new IntPtr((long)idc));
            if (original == IntPtr.Zero)
            {
                int err = Marshal.GetLastWin32Error();
                return name + "\terror\t0\t0\t\terror LoadCursorW failed (GetLastError=" + err + ")";
            }
            // Always copy the shared system cursor before GetIconInfo; in
            // particular IDC_WAIT / IDC_APPSTARTING are shared animated cursors.
            copied = CopyIcon(original);
            if (copied == IntPtr.Zero)
            {
                int err = Marshal.GetLastWin32Error();
                return name + "\terror\t0\t0\t\terror CopyIcon failed (GetLastError=" + err + ")";
            }
            ICONINFO info;
            info.fIcon = 0;
            info.xHotspot = 0;
            info.yHotspot = 0;
            info.hbmMask = IntPtr.Zero;
            info.hbmColor = IntPtr.Zero;
            if (!GetIconInfo(copied, out info))
            {
                int err = Marshal.GetLastWin32Error();
                return name + "\terror\t0\t0\t\terror GetIconInfo failed (GetLastError=" + err + ")";
            }
            hbmMask = info.hbmMask;
            hbmColor = info.hbmColor;
            IntPtr target = hbmColor != IntPtr.Zero ? hbmColor : hbmMask;
            if (target == IntPtr.Zero)
            {
                return name + "\terror\t0\t0\t\terror GetIconInfo returned null bitmaps";
            }
            BITMAP bmp;
            int got = GetObjectW(target, Marshal.SizeOf(typeof(BITMAP)), out bmp);
            if (got == 0)
            {
                int err = Marshal.GetLastWin32Error();
                return name + "\terror\t0\t0\t\terror GetObjectW failed (GetLastError=" + err + ")";
            }
            int width = bmp.bmWidth;
            int height = bmp.bmHeight;
            if (width <= 0 || height <= 0)
            {
                return name + "\terror\t" + width + "\t" + height + "\t\terror invalid bitmap dimensions";
            }
            screenDc = GetDC(IntPtr.Zero);
            memDc = CreateCompatibleDC(screenDc);
            if (memDc == IntPtr.Zero)
            {
                int err = Marshal.GetLastWin32Error();
                return name + "\terror\t" + width + "\t" + height + "\t\terror CreateCompatibleDC failed (GetLastError=" + err + ")";
            }
            BITMAPINFO bmi = new BITMAPINFO();
            bmi.bmiHeader.biSize = (uint)Marshal.SizeOf(typeof(BITMAPINFOHEADER));
            bmi.bmiHeader.biWidth = width;
            bmi.bmiHeader.biHeight = -height;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = 0;
            bmi.bmiHeader.biSizeImage = (uint)(width * height * 4);
            byte[] pixels = new byte[width * height * 4];
            int lines = GetDIBits(memDc, target, 0, (uint)height, pixels, ref bmi, 0);
            if (lines == 0)
            {
                int err = Marshal.GetLastWin32Error();
                return name + "\terror\t" + width + "\t" + height + "\t\terror GetDIBits failed (GetLastError=" + err + ")";
            }
            byte[] hash;
            using (SHA256 sha = SHA256.Create())
            {
                hash = sha.ComputeHash(pixels);
            }
            return name + "\tok\t" + width + "\t" + height + "\t" + Hex(hash) + "\t";
        }
        catch (Exception ex)
        {
            return name + "\terror\t0\t0\t\terror " + Clean(ex.GetType().Name + ": " + ex.Message);
        }
        finally
        {
            if (hbmMask != IntPtr.Zero) { try { DeleteObject(hbmMask); } catch { } }
            if (hbmColor != IntPtr.Zero) { try { DeleteObject(hbmColor); } catch { } }
            if (copied != IntPtr.Zero) { try { DestroyIcon(copied); } catch { } }
            if (memDc != IntPtr.Zero) { try { DeleteDC(memDc); } catch { } }
            if (screenDc != IntPtr.Zero) { try { ReleaseDC(IntPtr.Zero, screenDc); } catch { } }
        }
    }

    public static string[] Capture()
    {
        return new string[]
        {
            OneState("Arrow", IDC_ARROW),
            OneState("Wait", IDC_WAIT),
            OneState("IBeam", IDC_IBEAM),
            OneState("Hand", IDC_HAND),
            OneState("AppStarting", IDC_APPSTARTING)
        };
    }
}
'@

try {
    Ensure-Directory -Path $script:SmokeRoot

    # Registry export snapshot.
    $regPath = Join-Path $script:SmokeRoot "$Label.reg"
    if (Test-Path -LiteralPath $regPath) {
        Remove-Item -LiteralPath $regPath -Force -ErrorAction SilentlyContinue
    }
    $regExe = Join-Path $env:SystemRoot 'System32\reg.exe'
    if (-not (Test-Path -LiteralPath $regExe)) {
        $regExe = 'reg.exe'
    }
    $regResult = Invoke-ProcessCapture -FilePath $regExe -Arguments @('export', 'HKCU\Control Panel\Cursors', $regPath, '/y') -TimeoutMs 60000
    $regRecord = [ordered]@{
        label         = $Label
        timestamp_utc = (Get-Date).ToUniversalTime().ToString('o')
        path          = $regPath
        exit_code     = $regResult.exit_code
        stdout        = [string]$regResult.stdout
        stderr        = [string]$regResult.stderr
        error         = [string]$regResult.error
        exists        = $false
        size_bytes    = 0
    }
    if (Test-Path -LiteralPath $regPath) {
        $regFile = Get-Item -LiteralPath $regPath
        $regRecord.exists = $true
        $regRecord.size_bytes = [int64]$regFile.Length
    }
    Write-JsonFile -Path (Join-Path $script:SmokeRoot "reg-export-$Label.json") -Data $regRecord
    Write-Host ("reg export [{0}] exit_code={1} exists={2} size={3}" -f $Label, $regRecord.exit_code, $regRecord.exists, $regRecord.size_bytes)
    if (-not [string]::IsNullOrWhiteSpace($regRecord.stderr)) {
        Write-Host ("reg export stderr: " + $regRecord.stderr)
    }

    # Cursor fingerprint snapshot.
    Add-Type -TypeDefinition $cs -Language CSharp
    $lines = [PawSmokeFingerprint]::Capture()
    $cursors = [ordered]@{}
    foreach ($line in $lines) {
        $parts = ([string]$line) -split "`t", 6
        $state = 'unknown'
        if ($parts.Length -ge 1) { $state = $parts[0] }
        $status = 'error'
        if ($parts.Length -ge 2) { $status = $parts[1] }
        $width = 0
        if ($parts.Length -ge 3) { $width = [int]$parts[2] }
        $height = 0
        if ($parts.Length -ge 4) { $height = [int]$parts[3] }
        $sha = ''
        if ($parts.Length -ge 5) { $sha = $parts[4] }
        $err = ''
        if ($parts.Length -ge 6) { $err = $parts[5] }
        $cursors[$state] = [ordered]@{
            status = $status
            width  = $width
            height = $height
            sha256 = $sha
            error  = $err
        }
    }
    $fingerprint = [ordered]@{
        label         = $Label
        timestamp_utc = (Get-Date).ToUniversalTime().ToString('o')
        ok            = $true
        error         = ''
        cursors       = $cursors
    }
    Write-JsonFile -Path (Join-Path $script:SmokeRoot "$Label-fingerprint.json") -Data $fingerprint
    $arrow = Get-HValue -Table $cursors -Key 'Arrow' -Default $null
    if ($null -ne $arrow) {
        Write-Host ("fingerprint [{0}] Arrow={1}x{2}:{3}" -f $Label, $arrow['width'], $arrow['height'], $arrow['sha256'])
    } else {
        Write-Host ("fingerprint [{0}] Arrow missing" -f $Label)
    }
} catch {
    Write-Host ("snapshot {0} error: {1}" -f $Label, $_.Exception.Message)
    try {
        Ensure-Directory -Path $script:SmokeRoot
        $fingerprint = [ordered]@{
            label         = $Label
            timestamp_utc = (Get-Date).ToUniversalTime().ToString('o')
            ok            = $false
            error         = $_.Exception.Message
            cursors       = [ordered]@{}
        }
        Write-JsonFile -Path (Join-Path $script:SmokeRoot "$Label-fingerprint.json") -Data $fingerprint
    } catch {
        Write-Host ("failed to write fallback fingerprint: " + $_.Exception.Message)
    }
}
exit 0
