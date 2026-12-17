Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

. (Join-Path $PSScriptRoot 'Common.ps1')

$checks = [ordered]@{
    label                    = 'after-apply'
    timestamp_utc            = (Get-Date).ToUniversalTime().ToString('o')
    gen_dir                  = ''
    slots                    = @()
    slots_pointing_to_gen    = 0
    slots_total              = $script:SlotRoles.Count
    all_slots_point_to_gen   = $false
    cursor_changed           = $false
    before_arrow_signature   = ''
    after_apply_arrow_signature = ''
    changed_states           = @()
    before_fingerprint_ok    = $false
    after_fingerprint_ok     = $false
    error                    = ''
}

try {
    Ensure-Directory -Path $script:SmokeRoot

    $applyResult = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'apply-result.json')
    $genDir = ''
    if ($null -ne $applyResult) {
        $genDir = [string](Get-HValue -Table $applyResult -Key 'gen_dir' -Default '')
    }
    if ([string]::IsNullOrWhiteSpace($genDir)) {
        $backup = Read-JsonFile -Path (Join-Path $script:PawDataDir 'backup.json')
        if ($null -ne $backup) {
            $activeGen = [string](Get-HValue -Table $backup -Key 'active_gen_dir' -Default '')
            if (-not [string]::IsNullOrWhiteSpace($activeGen)) {
                $genDir = $activeGen
            }
        }
    }
    $checks.gen_dir = $genDir
    $genNorm = $genDir.Trim().TrimEnd([char]'\').TrimEnd([char]'/').ToLowerInvariant()

    $afterReg = ConvertFrom-RegExport -Path (Join-Path $script:SmokeRoot 'after-apply.reg')
    $entries = Get-HValue -Table $afterReg -Key 'entries' -Default @{}
    $slotList = @()
    $pointingCount = 0
    foreach ($role in $script:SlotRoles) {
        $expectedFile = [string]$script:SlotFiles[$role]
        $entry = Get-HValue -Table $entries -Key $role.ToLowerInvariant() -Default $null
        $raw = ''
        if ($null -ne $entry) {
            $raw = [string](Get-HValue -Table $entry -Key 'raw' -Default '')
        }
        $decoded = ConvertFrom-RegTextValue -Raw $raw
        $valuePath = $decoded.Trim().Trim([char]'"')
        $valueDirNorm = ''
        $fileName = ''
        if (-not [string]::IsNullOrWhiteSpace($valuePath)) {
            $valuePathNorm = $valuePath.Replace('/', '\')
            try {
                $valueDirNorm = [System.IO.Path]::GetDirectoryName($valuePathNorm)
                if ($null -eq $valueDirNorm) { $valueDirNorm = '' }
                $valueDirNorm = $valueDirNorm.TrimEnd([char]'\').ToLowerInvariant()
                $fileName = [System.IO.Path]::GetFileName($valuePathNorm)
            } catch {
                $valueDirNorm = ''
                $fileName = ''
            }
        }
        $points = $false
        if (-not [string]::IsNullOrWhiteSpace($genNorm) -and -not [string]::IsNullOrWhiteSpace($valueDirNorm)) {
            $points = ($valueDirNorm -eq $genNorm)
        }
        $fileMatch = ($fileName -ieq $expectedFile)
        if ($points) { $pointingCount++ }
        $slotList += [ordered]@{
            role           = $role
            expected_file  = $expectedFile
            registry_value = $valuePath
            points_to_gen  = $points
            file_matches   = $fileMatch
            present        = ($null -ne $entry)
        }
    }
    $checks.slots = $slotList
    $checks.slots_pointing_to_gen = $pointingCount
    $checks.all_slots_point_to_gen = ($pointingCount -eq $script:SlotRoles.Count)

    $beforeFp = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'before-fingerprint.json')
    $afterFp = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'after-apply-fingerprint.json')
    $checks.before_fingerprint_ok = [bool](Get-HValue -Table $beforeFp -Key 'ok' -Default $false)
    $checks.after_fingerprint_ok = [bool](Get-HValue -Table $afterFp -Key 'ok' -Default $false)

    $beforeArrow = Get-CursorSignature -Fingerprint $beforeFp -State 'Arrow'
    $afterArrow = Get-CursorSignature -Fingerprint $afterFp -State 'Arrow'
    $checks.before_arrow_signature = $beforeArrow
    $checks.after_apply_arrow_signature = $afterArrow
    $checks.cursor_changed = (-not [string]::IsNullOrWhiteSpace($beforeArrow)) -and (-not [string]::IsNullOrWhiteSpace($afterArrow)) -and ($beforeArrow -ne $afterArrow)

    $changed = @()
    foreach ($state in @('Arrow', 'Wait', 'IBeam', 'Hand', 'AppStarting')) {
        $b = Get-CursorSignature -Fingerprint $beforeFp -State $state
        $a = Get-CursorSignature -Fingerprint $afterFp -State $state
        if ((-not [string]::IsNullOrWhiteSpace($b)) -and (-not [string]::IsNullOrWhiteSpace($a)) -and ($b -ne $a)) {
            $changed += $state
        }
    }
    $checks.changed_states = $changed

    Write-Host ("after-apply checks: gen_dir={0} slots_pointing_to_gen={1}/{2} cursor_changed={3} changed_states={4}" -f `
        $checks.gen_dir, $checks.slots_pointing_to_gen, $checks.slots_total, $checks.cursor_changed, ($changed -join ','))
} catch {
    $checks.error = $_.Exception.Message
    Write-Host ("after-apply checks error: " + $_.Exception.Message)
}

try {
    Ensure-Directory -Path $script:SmokeRoot
    Write-JsonFile -Path (Join-Path $script:SmokeRoot 'after-apply-checks.json') -Data $checks
} catch {
    Write-Host ("failed to write after-apply-checks.json: " + $_.Exception.Message)
}
exit 0
