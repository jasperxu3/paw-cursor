Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

# Shared helpers for the GitHub-hosted Windows cursor smoke workflow.
# Kept dot-sourceable; callers must not rely on $ErrorActionPreference = 'Stop'.

function Get-TempRoot {
    if (-not [string]::IsNullOrWhiteSpace($env:RUNNER_TEMP)) {
        return $env:RUNNER_TEMP
    }
    return [System.IO.Path]::GetTempPath()
}

function Get-SmokeRoot {
    if (-not [string]::IsNullOrWhiteSpace($env:WIN_SMOKE_DIR)) {
        return $env:WIN_SMOKE_DIR
    }
    return (Join-Path (Get-TempRoot) 'win-smoke')
}

function Get-PawDataDir {
    if (-not [string]::IsNullOrWhiteSpace($env:WIN_SMOKE_PAWDATA)) {
        return $env:WIN_SMOKE_PAWDATA
    }
    return (Join-Path (Get-TempRoot) 'pawdata')
}

$script:SmokeRoot = Get-SmokeRoot
$script:PawDataDir = Get-PawDataDir
$script:AppLocalAppDataDir = Join-Path (Get-TempRoot) 'appdata-local'
$script:AppDataRoot = Join-Path $script:AppLocalAppDataDir 'PawCursor'
$script:AppDataArtifactDir = Join-Path $script:SmokeRoot 'app-data'

$script:SlotRoles = @(
    'Arrow',
    'Help',
    'AppStarting',
    'Wait',
    'crosshair',
    'IBeam',
    'NWPen',
    'No',
    'SizeNS',
    'SizeWE',
    'SizeNWSE',
    'SizeNESW',
    'SizeAll',
    'UpArrow',
    'Hand',
    'Pin',
    'Person'
)

$script:SlotFiles = @{
    'Arrow'       = 'arrow.cur'
    'Help'        = 'help.cur'
    'AppStarting' = 'wait.ani'
    'Wait'        = 'wait.ani'
    'crosshair'   = 'crosshair.cur'
    'IBeam'       = 'text.cur'
    'NWPen'       = 'text.cur'
    'No'          = 'not-allowed.cur'
    'SizeNS'      = 'resize-ns.cur'
    'SizeWE'      = 'resize-ew.cur'
    'SizeNWSE'    = 'resize-nwse.cur'
    'SizeNESW'    = 'resize-nesw.cur'
    'SizeAll'     = 'grab-open.cur'
    'UpArrow'     = 'arrow.cur'
    'Hand'        = 'link.cur'
    'Pin'         = 'arrow.cur'
    'Person'      = 'arrow.cur'
}

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) {
        New-Item -ItemType Directory -Force -Path $Path | Out-Null
    }
}

function Copy-AppDataToArtifact {
    $info = [ordered]@{
        source        = $script:AppDataRoot
        destination   = $script:AppDataArtifactDir
        source_exists = $false
        copied_files  = 0
        copied_bytes  = 0
        error         = ''
    }
    try {
        Ensure-Directory -Path $script:SmokeRoot
        if (-not (Test-Path -LiteralPath $script:AppDataRoot -PathType Container)) {
            return $info
        }
        $info.source_exists = $true
        Ensure-Directory -Path $script:AppDataArtifactDir
        $srcRoot = (Get-Item -LiteralPath $script:AppDataRoot).FullName.TrimEnd([char[]]@('\', '/'))
        $dstRoot = (Get-Item -LiteralPath $script:AppDataArtifactDir).FullName.TrimEnd([char[]]@('\', '/'))
        $items = @(Get-ChildItem -LiteralPath $srcRoot -Recurse -Force)
        foreach ($item in $items) {
            $rel = $item.FullName.Substring($srcRoot.Length).TrimStart([char[]]@('\', '/'))
            if ([string]::IsNullOrWhiteSpace($rel)) {
                continue
            }
            $target = Join-Path $dstRoot $rel
            if ($item.PSIsContainer) {
                Ensure-Directory -Path $target
            } else {
                $parent = Split-Path -Parent $target
                if (-not [string]::IsNullOrWhiteSpace($parent)) {
                    Ensure-Directory -Path $parent
                }
                Copy-Item -LiteralPath $item.FullName -Destination $target -Force
                $info.copied_files += 1
                $info.copied_bytes += [int64]$item.Length
            }
        }
    } catch {
        $info.error = $_.Exception.Message
    }
    return $info
}

function Write-JsonFile {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)]$Data
    )
    $parent = Split-Path -Parent $Path
    if (-not [string]::IsNullOrWhiteSpace($parent)) {
        Ensure-Directory -Path $parent
    }
    $json = ConvertTo-Json -InputObject $Data -Depth 12
    [System.IO.File]::WriteAllText($Path, $json, [System.Text.UTF8Encoding]::new($false))
}

function Read-JsonFile {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) {
        return $null
    }
    try {
        $raw = [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
        if ([string]::IsNullOrWhiteSpace($raw)) {
            return $null
        }
        return ($raw | ConvertFrom-Json -AsHashtable)
    } catch {
        return $null
    }
}

function Get-HValue {
    param(
        $Table,
        [Parameter(Mandatory = $true)][string]$Key,
        $Default = $null
    )
    if ($null -eq $Table) {
        return $Default
    }
    if ($Table -is [System.Collections.IDictionary]) {
        if ($Table.Contains($Key)) {
            return $Table[$Key]
        }
        return $Default
    }
    $prop = $Table.PSObject.Properties[$Key]
    if ($null -ne $prop) {
        return $prop.Value
    }
    return $Default
}

function Invoke-ProcessCapture {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string[]]$Arguments = @(),
        [string]$WorkingDirectory = '',
        [hashtable]$EnvironmentOverrides = @{},
        [int]$TimeoutMs = 180000
    )
    $result = [ordered]@{
        exit_code = $null
        stdout    = ''
        stderr    = ''
        error     = ''
    }
    $proc = $null
    try {
        $psi = [System.Diagnostics.ProcessStartInfo]::new()
        $psi.FileName = $FilePath
        if (-not [string]::IsNullOrWhiteSpace($WorkingDirectory)) {
            $psi.WorkingDirectory = $WorkingDirectory
        }
        $psi.UseShellExecute = $false
        $psi.CreateNoWindow = $true
        $psi.RedirectStandardOutput = $true
        $psi.RedirectStandardError = $true
        $psi.StandardOutputEncoding = [System.Text.UTF8Encoding]::new($false)
        $psi.StandardErrorEncoding = [System.Text.UTF8Encoding]::new($false)
        foreach ($key in $EnvironmentOverrides.Keys) {
            $psi.Environment[[string]$key] = [string]$EnvironmentOverrides[$key]
        }
        foreach ($arg in @($Arguments)) {
            if ($null -ne $arg) {
                [void]$psi.ArgumentList.Add([string]$arg)
            }
        }
        $proc = [System.Diagnostics.Process]::new()
        $proc.StartInfo = $psi
        if (-not $proc.Start()) {
            $result.error = 'Process.Start returned false'
            return $result
        }
        $outTask = $proc.StandardOutput.ReadToEndAsync()
        $errTask = $proc.StandardError.ReadToEndAsync()
        if (-not $proc.WaitForExit($TimeoutMs)) {
            try { $proc.Kill($true) } catch { }
            $result.error = "timed out after $TimeoutMs ms"
            return $result
        }
        $proc.WaitForExit()
        $result.stdout = $outTask.GetAwaiter().GetResult()
        $result.stderr = $errTask.GetAwaiter().GetResult()
        $result.exit_code = $proc.ExitCode
    } catch {
        $result.error = $_.Exception.Message
    } finally {
        if ($null -ne $proc) {
            $proc.Dispose()
        }
    }
    return $result
}

function Get-CursorSignature {
    param(
        $Fingerprint,
        [Parameter(Mandatory = $true)][string]$State
    )
    if ($null -eq $Fingerprint) {
        return ''
    }
    $cursors = Get-HValue -Table $Fingerprint -Key 'cursors' -Default $null
    if ($null -eq $cursors) {
        return ''
    }
    $entry = Get-HValue -Table $cursors -Key $State -Default $null
    if ($null -eq $entry) {
        return ''
    }
    $status = [string](Get-HValue -Table $entry -Key 'status' -Default '')
    if ($status -ne 'ok') {
        return ''
    }
    $sha = [string](Get-HValue -Table $entry -Key 'sha256' -Default '')
    if ([string]::IsNullOrWhiteSpace($sha)) {
        return ''
    }
    $width = [string](Get-HValue -Table $entry -Key 'width' -Default '')
    $height = [string](Get-HValue -Table $entry -Key 'height' -Default '')
    return "${width}x${height}:${sha}"
}

function ConvertFrom-RegTextValue {
    param([string]$Raw)
    if ($null -eq $Raw) {
        return ''
    }
    $text = $Raw.Trim()
    if ($text.Length -ge 2 -and $text.StartsWith('"') -and $text.EndsWith('"')) {
        $inner = $text.Substring(1, $text.Length - 2)
        return ($inner -replace '\\(["\\])', '$1')
    }
    return $text
}

function ConvertFrom-RegExport {
    param([Parameter(Mandatory = $true)][string]$Path)
    $info = [ordered]@{
        path    = $Path
        exists  = $false
        text    = ''
        entries = @{}
        error   = ''
    }
    if (-not (Test-Path -LiteralPath $Path)) {
        return $info
    }
    $info.exists = $true
    try {
        $text = [System.IO.File]::ReadAllText($Path)
        $info.text = $text
        # Join reg export continuation lines (a trailing backslash before CRLF).
        $joined = $text -replace '\\\r?\n[ \t]*', ''
        $lines = $joined -split "`r?`n"
        $inSection = $false
        foreach ($line in $lines) {
            $trim = $line.Trim()
            if ($trim.Length -eq 0) {
                continue
            }
            if ($trim.StartsWith('[')) {
                $inSection = ($trim -ieq '[HKEY_CURRENT_USER\Control Panel\Cursors]')
                continue
            }
            if (-not $inSection) {
                continue
            }
            if ($trim.StartsWith(';')) {
                continue
            }
            $name = $null
            $raw = $null
            if ($trim.StartsWith('@=')) {
                $name = '(Default)'
                $raw = $trim.Substring(2).Trim()
            } else {
                $match = [regex]::Match($trim, '^"((?:[^"\\]|\\.)*)"=(.*)$')
                if ($match.Success) {
                    $name = $match.Groups[1].Value -replace '\\(["\\])', '$1'
                    $raw = $match.Groups[2].Value.Trim()
                }
            }
            if ($null -ne $name) {
                $key = $name.ToLowerInvariant()
                $info.entries[$key] = [ordered]@{
                    name = $name
                    raw  = $raw
                }
            }
        }
    } catch {
        $info.error = $_.Exception.Message
    }
    return $info
}
