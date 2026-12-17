Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

. (Join-Path $PSScriptRoot 'Common.ps1')

try {
    $result = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'report-result.json')
    if ($null -eq $result) {
        Write-Host '::error::Windows cloud smoke result is missing (report-result.json not found)'
        exit 1
    }
    $passed = [bool](Get-HValue -Table $result -Key 'passed' -Default $false)
    $osLabel = [string](Get-HValue -Table $result -Key 'os_label' -Default 'unknown')
    $reasons = @(Get-HValue -Table $result -Key 'reasons' -Default @())
    if ($passed) {
        Write-Host ("Windows cloud smoke PASSED for {0}" -f $osLabel)
        exit 0
    }
    $reasonText = 'unknown failure'
    if ($reasons.Count -gt 0) {
        $reasonText = ($reasons -join '; ')
    }
    Write-Host ("::error::Windows cloud smoke FAILED for {0}: {1}" -f $osLabel, $reasonText)
    Write-Host ("Windows cloud smoke FAILED for {0}: {1}" -f $osLabel, $reasonText)
    exit 1
} catch {
    Write-Host ("::error::Windows cloud smoke result check threw: " + $_.Exception.Message)
    exit 1
}
