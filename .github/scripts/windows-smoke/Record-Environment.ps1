param(
    [string]$OsLabel = 'unknown'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

. (Join-Path $PSScriptRoot 'Common.ps1')

$cs = @'
using System;
using System.Runtime.InteropServices;

public static class PawSmokeEnvironment
{
    [DllImport("user32.dll", EntryPoint = "OpenInputDesktop", SetLastError = true)]
    private static extern IntPtr OpenInputDesktop(uint dwFlags, bool fInherit, uint dwDesiredAccess);

    [DllImport("user32.dll", EntryPoint = "GetUserObjectInformationW", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool GetUserObjectInformationW(IntPtr hObj, int nIndex, IntPtr pvInfo, uint nLength, out uint lpnLengthNeeded);

    [DllImport("user32.dll", EntryPoint = "CloseDesktop", SetLastError = true)]
    private static extern bool CloseDesktop(IntPtr hDesktop);

    [DllImport("user32.dll", EntryPoint = "GetDpiForSystem", SetLastError = true)]
    private static extern uint GetDpiForSystem();

    [DllImport("user32.dll", EntryPoint = "GetDC", SetLastError = true)]
    private static extern IntPtr GetDC(IntPtr hWnd);

    [DllImport("user32.dll", EntryPoint = "ReleaseDC", SetLastError = true)]
    private static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);

    [DllImport("gdi32.dll", EntryPoint = "GetDeviceCaps", SetLastError = true)]
    private static extern int GetDeviceCaps(IntPtr hdc, int index);

    public static string GetInputDesktopName()
    {
        IntPtr desktop = IntPtr.Zero;
        IntPtr buffer = IntPtr.Zero;
        try
        {
            desktop = OpenInputDesktop(0, false, 0x0001); // DESKTOP_READOBJECTS
            if (desktop == IntPtr.Zero)
            {
                return "n/a";
            }
            uint needed = 0;
            GetUserObjectInformationW(desktop, 2, IntPtr.Zero, 0, out needed); // UOI_NAME
            if (needed < 2)
            {
                return "n/a";
            }
            buffer = Marshal.AllocHGlobal((int)needed);
            if (!GetUserObjectInformationW(desktop, 2, buffer, needed, out needed))
            {
                return "n/a";
            }
            string name = Marshal.PtrToStringUni(buffer);
            if (string.IsNullOrWhiteSpace(name))
            {
                return "n/a";
            }
            return name;
        }
        catch
        {
            return "n/a";
        }
        finally
        {
            if (buffer != IntPtr.Zero)
            {
                Marshal.FreeHGlobal(buffer);
            }
            if (desktop != IntPtr.Zero)
            {
                CloseDesktop(desktop);
            }
        }
    }

    public static uint GetSystemDpiRaw()
    {
        try
        {
            uint dpi = GetDpiForSystem();
            if (dpi > 0)
            {
                return dpi;
            }
        }
        catch
        {
        }
        IntPtr dc = GetDC(IntPtr.Zero);
        try
        {
            if (dc != IntPtr.Zero)
            {
                int dpi = GetDeviceCaps(dc, 88); // LOGPIXELSX
                if (dpi > 0)
                {
                    return (uint)dpi;
                }
            }
        }
        finally
        {
            if (dc != IntPtr.Zero)
            {
                ReleaseDC(IntPtr.Zero, dc);
            }
        }
        return 0;
    }
}
'@

$result = $null

try {
    Ensure-Directory -Path $script:SmokeRoot

    $result = [ordered]@{
        os_label             = $OsLabel
        timestamp_utc        = (Get-Date).ToUniversalTime().ToString('o')
        os_caption           = 'n/a'
        os_version           = 'n/a'
        os_build             = 'n/a'
        os_display_version   = 'n/a'
        os_version_string    = [System.Environment]::OSVersion.VersionString
        os_architecture      = [string]$env:PROCESSOR_ARCHITECTURE
        is_64bit_os          = [System.Environment]::Is64BitOperatingSystem
        session_id           = [System.Diagnostics.Process]::GetCurrentProcess().SessionId
        user_interactive     = [System.Environment]::UserInteractive
        current_user         = 'n/a'
        input_desktop        = 'n/a'
        dpi_raw              = 0
        dpi_percent          = 0
        powershell_version   = $PSVersionTable.PSVersion.ToString()
        computer_name        = [string]$env:COMPUTERNAME
        runner_os            = [string]$env:RUNNER_OS
        error                = ''
    }

    try {
        $cv = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction Stop
        if ($null -ne $cv) {
            $productName = $cv.PSObject.Properties['ProductName']
            if ($null -ne $productName -and -not [string]::IsNullOrWhiteSpace([string]$productName.Value)) {
                $result.os_caption = [string]$productName.Value
            }
            $currentVersion = $cv.PSObject.Properties['CurrentVersion']
            if ($null -ne $currentVersion -and -not [string]::IsNullOrWhiteSpace([string]$currentVersion.Value)) {
                $result.os_version = [string]$currentVersion.Value
            }
            $currentDisplay = $cv.PSObject.Properties['DisplayVersion']
            if ($null -ne $currentDisplay -and -not [string]::IsNullOrWhiteSpace([string]$currentDisplay.Value)) {
                $result.os_display_version = [string]$currentDisplay.Value
            }
            $buildNumber = ''
            $currentBuildNumber = $cv.PSObject.Properties['CurrentBuildNumber']
            if ($null -ne $currentBuildNumber -and -not [string]::IsNullOrWhiteSpace([string]$currentBuildNumber.Value)) {
                $buildNumber = [string]$currentBuildNumber.Value
            }
            $currentBuild = $cv.PSObject.Properties['CurrentBuild']
            if ([string]::IsNullOrWhiteSpace($buildNumber) -and $null -ne $currentBuild -and -not [string]::IsNullOrWhiteSpace([string]$currentBuild.Value)) {
                $buildNumber = [string]$currentBuild.Value
            }
            $ubr = $cv.PSObject.Properties['UBR']
            if ($null -ne $ubr -and $null -ne $ubr.Value) {
                $buildNumber = "$buildNumber.$($ubr.Value)"
            }
            if (-not [string]::IsNullOrWhiteSpace($buildNumber)) {
                $result.os_build = $buildNumber
            }
        }
    } catch {
        $result.error = $result.error + "registry: $($_.Exception.Message) "
    }

    try {
        $cim = Get-CimInstance -ClassName Win32_OperatingSystem -ErrorAction Stop
        if ($null -ne $cim) {
            if (-not [string]::IsNullOrWhiteSpace([string]$cim.Caption)) {
                $result.os_caption = [string]$cim.Caption
            }
            if (-not [string]::IsNullOrWhiteSpace([string]$cim.Version)) {
                $result.os_version = [string]$cim.Version
            }
            if (-not [string]::IsNullOrWhiteSpace([string]$cim.BuildNumber) -and [string]::IsNullOrWhiteSpace($result.os_build)) {
                $result.os_build = [string]$cim.BuildNumber
            }
        }
    } catch {
        $result.error = $result.error + "cim: $($_.Exception.Message) "
    }

    try {
        $identity = [System.Security.Principal.WindowsIdentity]::GetCurrent()
        if ($null -ne $identity -and -not [string]::IsNullOrWhiteSpace($identity.Name)) {
            $result.current_user = $identity.Name
        }
    } catch {
        $result.current_user = "$env:USERDOMAIN\$env:USERNAME"
    }

    Add-Type -TypeDefinition $cs -Language CSharp
    $result.input_desktop = [PawSmokeEnvironment]::GetInputDesktopName()
    $dpiRaw = [PawSmokeEnvironment]::GetSystemDpiRaw()
    $result.dpi_raw = [int]$dpiRaw
    if ($dpiRaw -gt 0) {
        $result.dpi_percent = [int][math]::Round(([double]$dpiRaw / 96.0) * 100.0, 0)
    }
} catch {
    if ($null -eq $result) {
        $result = [ordered]@{
            os_label     = $OsLabel
            timestamp_utc = (Get-Date).ToUniversalTime().ToString('o')
            error        = $_.Exception.Message
        }
    } else {
        $result.error = $result.error + "fatal: $($_.Exception.Message)"
    }
}

try {
    Ensure-Directory -Path $script:SmokeRoot
    Write-JsonFile -Path (Join-Path $script:SmokeRoot 'environment.json') -Data $result
} catch {
    Write-Host ("failed to write environment.json: " + $_.Exception.Message)
}

Write-Host ("environment: os={0} version={1} build={2} session={3} interactive={4} user={5} desktop={6} dpi={7} ({8}%)" -f `
    (Get-HValue -Table $result -Key 'os_caption' -Default 'n/a'), `
    (Get-HValue -Table $result -Key 'os_version' -Default 'n/a'), `
    (Get-HValue -Table $result -Key 'os_build' -Default 'n/a'), `
    (Get-HValue -Table $result -Key 'session_id' -Default 'n/a'), `
    (Get-HValue -Table $result -Key 'user_interactive' -Default 'n/a'), `
    (Get-HValue -Table $result -Key 'current_user' -Default 'n/a'), `
    (Get-HValue -Table $result -Key 'input_desktop' -Default 'n/a'), `
    (Get-HValue -Table $result -Key 'dpi_raw' -Default 'n/a'), `
    (Get-HValue -Table $result -Key 'dpi_percent' -Default 'n/a'))
exit 0
