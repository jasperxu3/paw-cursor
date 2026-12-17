Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

. (Join-Path $PSScriptRoot 'Common.ps1')

$record = [ordered]@{
    timestamp_utc  = (Get-Date).ToUniversalTime().ToString('o')
    exe            = ''
    localappdata   = $script:AppLocalAppDataDir
    data_dir       = $script:AppDataRoot
    started        = $false
    pid            = 0
    alive_after_8s = $false
    exited_early   = $false
    exit_code      = $null
    killed         = $false
    kill_error     = ''
    app_data_source_exists = $false
    app_data_copied_files  = 0
    app_data_copied_bytes  = 0
    app_data_destination   = $script:AppDataArtifactDir
    app_data_collect_error = ''
    error          = ''
}

$proc = $null
try {
    Ensure-Directory -Path $script:SmokeRoot
    $workspace = [string]$env:GITHUB_WORKSPACE
    if ([string]::IsNullOrWhiteSpace($workspace)) {
        $workspace = (Get-Location).Path
    }
    $exe = Join-Path $workspace 'windows\target\release\PawCursor.exe'
    $record.exe = $exe
    if (-not (Test-Path -LiteralPath $exe)) {
        $record.error = "missing executable: $exe"
        Write-Host ("app-smoke: " + $record.error)
    } else {
        Ensure-Directory -Path $script:AppLocalAppDataDir
        $psi = [System.Diagnostics.ProcessStartInfo]::new()
        $psi.FileName = $exe
        $psi.WorkingDirectory = $workspace
        $psi.UseShellExecute = $false
        $psi.CreateNoWindow = $true
        # PawCursor.exe currently resolves its data root as
        # %LOCALAPPDATA%\PawCursor only (it does not read
        # PAW_CURSOR_DATA_DIR). Point LOCALAPPDATA at a temp directory and also
        # set PAW_CURSOR_DATA_DIR to the same root in case the app adds support.
        $psi.Environment['LOCALAPPDATA'] = $script:AppLocalAppDataDir
        $psi.Environment['PAW_CURSOR_DATA_DIR'] = $script:AppDataRoot
        $proc = [System.Diagnostics.Process]::new()
        $proc.StartInfo = $psi
        if (-not $proc.Start()) {
            $record.error = 'Process.Start returned false'
        } else {
            $record.started = $true
            $record.pid = [int]$proc.Id
            Write-Host ("app-smoke: started pid={0}, waiting 8000 ms" -f $record.pid)
            $exited = $proc.WaitForExit(8000)
            if ($exited) {
                $record.exited_early = $true
                try { $record.exit_code = [int]$proc.ExitCode } catch { $record.exit_code = $null }
            } else {
                $record.alive_after_8s = $true
                try {
                    $proc.Kill($true)
                    $record.killed = $true
                    [void]$proc.WaitForExit(5000)
                } catch {
                    $record.kill_error = $_.Exception.Message
                    try {
                        Stop-Process -Id $record.pid -Force -ErrorAction Stop
                        $record.killed = $true
                    } catch {
                        $record.kill_error = $record.kill_error + " | fallback: " + $_.Exception.Message
                    }
                }
            }
        }
    }
} catch {
    $record.error = $_.Exception.Message
    Write-Host ("app-smoke error: " + $record.error)
} finally {
    if ($null -ne $proc) {
        try { $proc.Dispose() } catch { }
    }
}

$collect = Copy-AppDataToArtifact
$record.app_data_source_exists = [bool]$collect.source_exists
$record.app_data_copied_files = [int]$collect.copied_files
$record.app_data_copied_bytes = [int64]$collect.copied_bytes
$record.app_data_collect_error = [string]$collect.error

try {
    Ensure-Directory -Path $script:SmokeRoot
    Write-JsonFile -Path (Join-Path $script:SmokeRoot 'app-smoke.json') -Data $record
} catch {
    Write-Host ("failed to write app-smoke.json: " + $_.Exception.Message)
}
Write-Host ("app-smoke: started={0} alive_after_8s={1} exited_early={2} exit_code={3} killed={4} app_data_files={5} error={6}" -f `
    $record.started, $record.alive_after_8s, $record.exited_early, $record.exit_code, $record.killed, $record.app_data_copied_files, $record.error)
exit 0
