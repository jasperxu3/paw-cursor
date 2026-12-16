param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('apply', 'restore')]
    [string]$Operation
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

. (Join-Path $PSScriptRoot 'Common.ps1')

$result = [ordered]@{
    operation    = $Operation
    command      = ''
    arguments    = @()
    exit_code    = $null
    stdout       = ''
    stderr       = ''
    error        = ''
    started_utc  = ''
    finished_utc = ''
    duration_ms  = 0
    gen_dir      = ''
    backup_path  = ''
    data_dir     = $script:PawDataDir
}

try {
    Ensure-Directory -Path $script:SmokeRoot
    $workspace = [string]$env:GITHUB_WORKSPACE
    if ([string]::IsNullOrWhiteSpace($workspace)) {
        $workspace = (Get-Location).Path
    }
    $exe = Join-Path $workspace 'windows\target\release\paw-cursor-cli.exe'
    $arguments = @()
    if ($Operation -eq 'apply') {
        $arguments = @('apply', 'orange')
    } else {
        $arguments = @('restore')
    }
    $result.command = $exe
    $result.arguments = $arguments

    if (-not (Test-Path -LiteralPath $exe)) {
        $result.error = "missing executable: $exe"
        Write-Host ("[{0}] {1}" -f $Operation, $result.error)
    } else {
        $start = Get-Date
        $result.started_utc = $start.ToUniversalTime().ToString('o')
        $capture = Invoke-ProcessCapture -FilePath $exe -Arguments $arguments -WorkingDirectory $workspace -EnvironmentOverrides @{ 'PAW_CURSOR_DATA_DIR' = $script:PawDataDir } -TimeoutMs 120000
        $finish = Get-Date
        $result.finished_utc = $finish.ToUniversalTime().ToString('o')
        $result.duration_ms = [int64][math]::Round(($finish - $start).TotalMilliseconds, 0)
        $result.exit_code = $capture.exit_code
        $result.stdout = [string]$capture.stdout
        $result.stderr = [string]$capture.stderr
        $result.error = [string]$capture.error

        if ($Operation -eq 'apply') {
            if (-not [string]::IsNullOrWhiteSpace($result.stdout)) {
                $m = [regex]::Match($result.stdout, '(?m)^Generation directory:\s*(.+?)\s*$')
                if ($m.Success) {
                    $result.gen_dir = $m.Groups[1].Value.Trim()
                }
                $bm = [regex]::Match($result.stdout, '(?m)^Backup:\s*(.+?)\s*$')
                if ($bm.Success) {
                    $result.backup_path = $bm.Groups[1].Value.Trim()
                }
            }
            if ([string]::IsNullOrWhiteSpace($result.gen_dir)) {
                $backup = Read-JsonFile -Path (Join-Path $script:PawDataDir 'backup.json')
                if ($null -ne $backup) {
                    $activeGen = [string](Get-HValue -Table $backup -Key 'active_gen_dir' -Default '')
                    if (-not [string]::IsNullOrWhiteSpace($activeGen)) {
                        $result.gen_dir = $activeGen
                    }
                }
            }
        }

        Write-Host ("[{0}] exit_code={1} duration_ms={2}" -f $Operation, $result.exit_code, $result.duration_ms)
        if (-not [string]::IsNullOrWhiteSpace($result.stdout)) {
            Write-Host ("[{0}] stdout: {1}" -f $Operation, $result.stdout.TrimEnd())
        }
        if (-not [string]::IsNullOrWhiteSpace($result.stderr)) {
            Write-Host ("[{0}] stderr: {1}" -f $Operation, $result.stderr.TrimEnd())
        }
        if (-not [string]::IsNullOrWhiteSpace($result.error)) {
            Write-Host ("[{0}] error: {1}" -f $Operation, $result.error)
        }
    }
} catch {
    $result.error = $_.Exception.Message
    Write-Host ("[{0}] unexpected error: {1}" -f $Operation, $_.Exception.Message)
}

try {
    Ensure-Directory -Path $script:SmokeRoot
    Write-JsonFile -Path (Join-Path $script:SmokeRoot "$Operation-result.json") -Data $result
} catch {
    Write-Host ("failed to write $Operation-result.json: " + $_.Exception.Message)
}
exit 0
