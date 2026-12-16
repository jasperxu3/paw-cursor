param(
    [string]$OsLabel = 'unknown'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

. (Join-Path $PSScriptRoot 'Common.ps1')

function Format-MdCell {
    param($Value)
    if ($null -eq $Value) {
        return 'n/a'
    }
    $text = [string]$Value
    $text = $text -replace "`r`n", ' '
    $text = $text -replace "`n", ' '
    $text = $text -replace "`r", ' '
    $text = $text.Replace('|', '\|')
    if ([string]::IsNullOrWhiteSpace($text)) {
        return 'n/a'
    }
    return $text
}

function Format-CodeBlock {
    param($Text)
    $raw = [string]$Text
    $raw = $raw -replace '```', '` ` `'
    return ('```text' + "`n" + $raw + "`n" + '```')
}

function Format-SignatureShort {
    param([string]$Signature)
    if ([string]::IsNullOrWhiteSpace($Signature)) {
        return 'n/a'
    }
    $parts = $Signature -split ':', 2
    if ($parts.Length -ne 2) {
        return $Signature
    }
    $hash = $parts[1]
    if ($hash.Length -gt 16) {
        $hash = $hash.Substring(0, 16) + '...'
    }
    return ("{0}:{1}" -f $parts[0], $hash)
}

function Get-SpiInfo {
    param([string[]]$Lines)
    $info = [ordered]@{
        called        = $false
        failed        = $false
        error_code    = ''
        retry_ok      = $false
        retry_error   = ''
        fallback_ran  = $false
        evidence      = @()
        matched_lines = @()
    }
    $evidence = @()
    $matched = @()
    $sawFailure = $false
    $sawRetryOk = $false
    foreach ($line in @($Lines)) {
        if ($null -eq $line) {
            continue
        }
        $text = [string]$line
        if ($text -match 'op=refresh ' -or $text -match 'step=spi_set_cursors' -or $text -match 'step=fallback') {
            $matched += $text
        }
        if ($text -match 'step=spi_set_cursors_retry\b') {
            $info.called = $true
            if ($text -match 'status=ok') {
                $info.retry_ok = $true
                $sawRetryOk = $true
            } else {
                $m = [regex]::Match($text, 'last_error=(\d+)')
                if ($m.Success) {
                    $info.retry_error = $m.Groups[1].Value
                }
            }
        } elseif ($text -match 'step=spi_set_cursors\b') {
            $info.called = $true
            if ($text -match 'phase=error') {
                $info.failed = $true
                $sawFailure = $true
                $m = [regex]::Match($text, 'last_error=(\d+)')
                if ($m.Success) {
                    $info.error_code = $m.Groups[1].Value
                }
            }
        }
        if ($text -match 'step=fallback' -or $text -match 'fallback refresh failed') {
            $evidence += $text
            $info.fallback_ran = $true
        }
    }
    if ($sawFailure -and -not $sawRetryOk) {
        $info.fallback_ran = $true
        if ($evidence.Count -eq 0) {
            $evidence += 'SPI_SETCURSORS failed and the fWinIni=0 retry did not return TRUE; code enters the SetSystemCursor fallback (successful per-slot fallback installs are not logged)'
        }
    }
    $info.evidence = $evidence
    $info.matched_lines = $matched
    return $info
}

function Format-SpiSummary {
    param($Spi, [bool]$OperationOk, [bool]$ResultExists)
    if ($Spi.failed) {
        $parts = @('是')
        if (-not [string]::IsNullOrWhiteSpace($Spi.error_code)) {
            $parts += "错误 $($Spi.error_code)"
        }
        if ($Spi.retry_ok) {
            $parts += 'fWinIni=0 重试成功'
        } elseif (-not [string]::IsNullOrWhiteSpace($Spi.retry_error)) {
            $parts += "重试失败 错误 $($Spi.retry_error)"
        }
        return ($parts -join '；')
    }
    if ($Spi.called) {
        return '否'
    }
    if ($OperationOk) {
        return '否（成功）'
    }
    if ($ResultExists) {
        return '未调用/无日志'
    }
    return 'n/a'
}

function Format-FallbackSummary {
    param($Spi, [bool]$OperationOk)
    if ($Spi.fallback_ran) {
        return '是'
    }
    if ($Spi.failed -and $Spi.retry_ok) {
        return '否（重试成功）'
    }
    if ($OperationOk -or $Spi.called) {
        return '否'
    }
    return '未知/未调用'
}

function Get-ExitCodeValue {
    param($Result)
    if ($null -eq $Result) {
        return $null
    }
    return (Get-HValue -Table $Result -Key 'exit_code' -Default $null)
}

function Test-SpiFallbackSuccess {
    param($Spi, [bool]$OperationOk)
    if ($null -eq $Spi) {
        return $false
    }
    return ([bool]$Spi.failed -and [bool]$Spi.fallback_ran -and $OperationOk)
}

function Test-ExitZero {
    param($Result)
    $code = Get-ExitCodeValue -Result $Result
    if ($null -eq $code) {
        return $false
    }
    return ([int]$code -eq 0)
}

function Get-RegComparisonEntry {
    param($BeforeEntries, $AfterEntries, [string]$ValueName)
    $key = $ValueName.ToLowerInvariant()
    $beforeEntry = Get-HValue -Table $BeforeEntries -Key $key -Default $null
    $afterEntry = Get-HValue -Table $AfterEntries -Key $key -Default $null
    $beforeRaw = '<absent>'
    $afterRaw = '<absent>'
    $beforeName = ''
    $afterName = ''
    if ($null -ne $beforeEntry) {
        $beforeRaw = [string](Get-HValue -Table $beforeEntry -Key 'raw' -Default '')
        $beforeName = [string](Get-HValue -Table $beforeEntry -Key 'name' -Default '')
    }
    if ($null -ne $afterEntry) {
        $afterRaw = [string](Get-HValue -Table $afterEntry -Key 'raw' -Default '')
        $afterName = [string](Get-HValue -Table $afterEntry -Key 'name' -Default '')
    }
    $presenceMatch = (($null -ne $beforeEntry) -eq ($null -ne $afterEntry))
    $rawMatch = ($beforeRaw -ceq $afterRaw)
    $nameMatch = ($beforeName -ceq $afterName)
    return [ordered]@{
        name           = $ValueName
        before_name    = $beforeName
        after_name     = $afterName
        before         = $beforeRaw
        after          = $afterRaw
        presence_match = $presenceMatch
        raw_match      = $rawMatch
        name_match     = $nameMatch
        match          = ($presenceMatch -and $rawMatch -and $nameMatch)
    }
}

function Write-FallbackReport {
    param([string]$ErrorText)
    try {
        Ensure-Directory -Path $script:SmokeRoot
        $fallbackReport = @(
            '# Windows Cloud Smoke Report',
            '',
            '## 汇总',
            '',
            '| 系统 | 会话 | apply 退出码 | SPI 是否失败及错误码 | 是否走了后备 | 光标是否真的变了 | restore 退出码 | 是否完全恢复 |',
            '|---|---|---|---|---|---|---|---|',
            ("| {0} | n/a | n/a | n/a | n/a | n/a | n/a | 否（报告生成异常） |" -f (Format-MdCell $OsLabel)),
            '',
            '## 报告生成异常',
            '',
            (Format-CodeBlock $ErrorText)
        ) -join "`n"
        [System.IO.File]::WriteAllText((Join-Path $script:SmokeRoot 'report.md'), $fallbackReport, [System.Text.UTF8Encoding]::new($false))
        Write-JsonFile -Path (Join-Path $script:SmokeRoot 'report-result.json') -Data ([ordered]@{
            passed         = $false
            os_label       = $OsLabel
            reasons        = @("report generation failed: $ErrorText")
            criteria       = [ordered]@{}
            timestamp_utc  = (Get-Date).ToUniversalTime().ToString('o')
        })
        $summaryPath = [string]$env:GITHUB_STEP_SUMMARY
        if (-not [string]::IsNullOrWhiteSpace($summaryPath)) {
            $summaryText = "`n## Windows Cloud Smoke ($OsLabel)`n`n| 系统 | 会话 | apply 退出码 | SPI 是否失败及错误码 | 是否走了后备 | 光标是否真的变了 | restore 退出码 | 是否完全恢复 |`n|---|---|---|---|---|---|---|---|`n| $OsLabel | n/a | n/a | n/a | n/a | n/a | n/a | 否（报告生成异常） |`n"
            [System.IO.File]::AppendAllText($summaryPath, $summaryText, [System.Text.UTF8Encoding]::new($false))
        }
    } catch {
        Write-Host ("fallback report failed: " + $_.Exception.Message)
    }
}

try {
    Ensure-Directory -Path $script:SmokeRoot

    # Collect diagnostic log and data files.
    $logSrcDir = Join-Path $script:PawDataDir 'logs'
    $logDstDir = Join-Path $script:SmokeRoot 'logs'
    Ensure-Directory -Path $logDstDir
    foreach ($logName in @('paw-cursor.log', 'paw-cursor.log.1')) {
        $src = Join-Path $logSrcDir $logName
        if (Test-Path -LiteralPath $src) {
            try {
                Copy-Item -LiteralPath $src -Destination (Join-Path $logDstDir $logName) -Force
            } catch {
                Write-Host ("copy log failed ({0}): {1}" -f $logName, $_.Exception.Message)
            }
        }
    }
    $dataDstDir = Join-Path $script:SmokeRoot 'pawdata'
    Ensure-Directory -Path $dataDstDir
    foreach ($dataName in @('backup.json', 'config.json')) {
        $src = Join-Path $script:PawDataDir $dataName
        if (Test-Path -LiteralPath $src) {
            try {
                Copy-Item -LiteralPath $src -Destination (Join-Path $dataDstDir $dataName) -Force
            } catch {
                Write-Host ("copy data failed ({0}): {1}" -f $dataName, $_.Exception.Message)
            }
        }
    }

    # Also collect the App's data directory (LOCALAPPDATA\PawCursor) into
    # artifact path app-data/. Test-AppSmoke already does this, but doing it
    # again here is idempotent and covers the case where that step timed out.
    $appDataCollection = Copy-AppDataToArtifact

    $logPath = Join-Path $logDstDir 'paw-cursor.log'
    if (-not (Test-Path -LiteralPath $logPath)) {
        $rotatedPath = Join-Path $logDstDir 'paw-cursor.log.1'
        if (Test-Path -LiteralPath $rotatedPath) {
            $logPath = $rotatedPath
        } else {
            $logPath = ''
        }
    }
    $logText = ''
    if (-not [string]::IsNullOrWhiteSpace($logPath)) {
        try {
            $logText = [System.IO.File]::ReadAllText($logPath)
        } catch {
            $logText = ''
        }
    }
    $logLines = @()
    if (-not [string]::IsNullOrWhiteSpace($logText)) {
        $logLines = @($logText -split "`r?`n" | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
    }

    $applyLines = @()
    $restoreLines = @()
    $currentBlock = ''
    foreach ($line in $logLines) {
        $text = [string]$line
        if ($text -match 'op=apply ') {
            $applyLines += $text
            if ($text -match 'phase=start') {
                $currentBlock = 'apply'
            }
            continue
        }
        if ($text -match 'op=restore ') {
            $restoreLines += $text
            if ($text -match 'phase=start') {
                $currentBlock = 'restore'
            }
            continue
        }
        if ($text -match 'op=refresh ') {
            if ($currentBlock -eq 'restore') {
                $restoreLines += $text
            } else {
                $applyLines += $text
            }
        }
    }

    $applySpi = Get-SpiInfo -Lines $applyLines
    $restoreSpi = Get-SpiInfo -Lines $restoreLines

    $envInfo = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'environment.json')
    $applyResult = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'apply-result.json')
    $restoreResult = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'restore-result.json')
    $afterChecks = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'after-apply-checks.json')
    $screenshot = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'screenshot.json')
    $appSmoke = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'app-smoke.json')
    $beforeFp = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'before-fingerprint.json')
    $afterApplyFp = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'after-apply-fingerprint.json')
    $afterRestoreFp = Read-JsonFile -Path (Join-Path $script:SmokeRoot 'after-restore-fingerprint.json')

    $beforeReg = ConvertFrom-RegExport -Path (Join-Path $script:SmokeRoot 'before.reg')
    $afterApplyReg = ConvertFrom-RegExport -Path (Join-Path $script:SmokeRoot 'after-apply.reg')
    $afterRestoreReg = ConvertFrom-RegExport -Path (Join-Path $script:SmokeRoot 'after-restore.reg')
    $beforeEntries = Get-HValue -Table $beforeReg -Key 'entries' -Default @{}
    $afterRestoreEntries = Get-HValue -Table $afterRestoreReg -Key 'entries' -Default @{}

    $applyExit = Get-ExitCodeValue -Result $applyResult
    $restoreExit = Get-ExitCodeValue -Result $restoreResult
    $applyOk = Test-ExitZero -Result $applyResult
    $restoreOk = Test-ExitZero -Result $restoreResult

    $beforeArrow = Get-CursorSignature -Fingerprint $beforeFp -State 'Arrow'
    $afterApplyArrow = Get-CursorSignature -Fingerprint $afterApplyFp -State 'Arrow'
    $afterRestoreArrow = Get-CursorSignature -Fingerprint $afterRestoreFp -State 'Arrow'
    $cursorChanged = (-not [string]::IsNullOrWhiteSpace($beforeArrow)) -and (-not [string]::IsNullOrWhiteSpace($afterApplyArrow)) -and ($beforeArrow -cne $afterApplyArrow)
    $arrowRestored = (-not [string]::IsNullOrWhiteSpace($beforeArrow)) -and ($beforeArrow -ceq $afterRestoreArrow)

    $beforeSnapshotOk = [bool](Get-HValue -Table $beforeReg -Key 'exists' -Default $false)
    $afterRestoreSnapshotOk = [bool](Get-HValue -Table $afterRestoreReg -Key 'exists' -Default $false)
    $snapshotsAvailable = $beforeSnapshotOk -and $afterRestoreSnapshotOk

    $slotComparisons = @()
    $allSlotsRestored = $snapshotsAvailable
    $mismatchSlots = @()
    foreach ($role in $script:SlotRoles) {
        $comparison = Get-RegComparisonEntry -BeforeEntries $beforeEntries -AfterEntries $afterRestoreEntries -ValueName $role
        if (-not $snapshotsAvailable) {
            $comparison.match = $false
        }
        if (-not $comparison.match) {
            $allSlotsRestored = $false
            $mismatchSlots += $role
        }
        $slotComparisons += $comparison
    }
    $schemeComparison = Get-RegComparisonEntry -BeforeEntries $beforeEntries -AfterEntries $afterRestoreEntries -ValueName 'Scheme Source'
    if (-not $snapshotsAvailable) {
        $schemeComparison.match = $false
    }
    $schemeRestored = $snapshotsAvailable -and $schemeComparison.match
    $defaultComparison = Get-RegComparisonEntry -BeforeEntries $beforeEntries -AfterEntries $afterRestoreEntries -ValueName '(Default)'

    $fullyRestored = $restoreOk -and $snapshotsAvailable -and $allSlotsRestored -and $schemeRestored -and $arrowRestored

    $reasons = @()
    if (-not $applyOk) {
        if ($null -eq $applyResult) {
            $reasons += 'apply 没有结果文件'
        } else {
            $reasons += "apply 未成功（退出码 $applyExit）"
        }
    }
    if (-not $cursorChanged) {
        $reasons += '光标指纹没有变化或指纹不可用'
    }
    if (-not $restoreOk) {
        if ($null -eq $restoreResult) {
            $reasons += 'restore 没有结果文件'
        } else {
            $reasons += "restore 未成功（退出码 $restoreExit）"
        }
    }
    if (-not $snapshotsAvailable) {
        $reasons += 'before.reg 或 after-restore.reg 缺失，无法确认完全恢复'
    }
    if ($snapshotsAvailable -and -not $allSlotsRestored) {
        $reasons += ("17 槽位有 {0} 个不一致：{1}" -f $mismatchSlots.Count, ($mismatchSlots -join ', '))
    }
    if ($snapshotsAvailable -and -not $schemeRestored) {
        $reasons += 'Scheme Source 未恢复原样'
    }
    if (-not $arrowRestored) {
        $reasons += 'Arrow 指纹未恢复到前快照值'
    }
    $passed = $applyOk -and $cursorChanged -and $restoreOk -and $fullyRestored

    $sessionId = Get-HValue -Table $envInfo -Key 'session_id' -Default 'n/a'
    $userInteractive = Get-HValue -Table $envInfo -Key 'user_interactive' -Default 'n/a'
    $inputDesktop = Get-HValue -Table $envInfo -Key 'input_desktop' -Default 'n/a'
    $osCaption = Get-HValue -Table $envInfo -Key 'os_caption' -Default 'n/a'
    $osVersion = Get-HValue -Table $envInfo -Key 'os_version' -Default 'n/a'
    $osBuild = Get-HValue -Table $envInfo -Key 'os_build' -Default 'n/a'

    $spiCell = Format-SpiSummary -Spi $applySpi -OperationOk $applyOk -ResultExists ($null -ne $applyResult)
    if ($restoreSpi.failed) {
        $spiCell = "$spiCell；restore: 是"
        if (-not [string]::IsNullOrWhiteSpace($restoreSpi.error_code)) {
            $spiCell = "$spiCell（错误 $($restoreSpi.error_code)）"
        }
    }
    $fallbackCell = Format-FallbackSummary -Spi $applySpi -OperationOk $applyOk
    if ($restoreSpi.fallback_ran -and -not $applySpi.fallback_ran) {
        $fallbackCell = "$fallbackCell；restore: 是"
    }
    $spiFallbackStages = @()
    if (Test-SpiFallbackSuccess -Spi $applySpi -OperationOk $applyOk) {
        $spiFallbackStages += 'apply'
    }
    if (Test-SpiFallbackSuccess -Spi $restoreSpi -OperationOk $restoreOk) {
        $spiFallbackStages += 'restore'
    }
    $spiFallbackSuccess = ($spiFallbackStages.Count -gt 0)
    $spiFallbackBanner = ''
    if ($spiFallbackSuccess) {
        $spiFallbackBanner = "**⚠ SPI 失败，已走后备**（$($spiFallbackStages -join '、')）"
        $fallbackCell = $spiFallbackBanner
    }
    $cursorChangedCell = if ($cursorChanged) { '是' } else { '否' }
    $restoreCellText = if ($null -eq $restoreExit) { 'n/a' } else { [string]$restoreExit }
    if ($fullyRestored) {
        $fullRestoreCell = '是'
    } else {
        $shortReasons = @()
        if (-not $restoreOk) { $shortReasons += 'restore 失败' }
        if (-not $snapshotsAvailable) { $shortReasons += '快照缺失' }
        if ($snapshotsAvailable -and -not $allSlotsRestored) { $shortReasons += "$($mismatchSlots.Count) 槽位不一致" }
        if ($snapshotsAvailable -and -not $schemeRestored) { $shortReasons += 'Scheme Source 不同' }
        if (-not $arrowRestored) { $shortReasons += 'Arrow 指纹不同' }
        if ($shortReasons.Count -eq 0) { $shortReasons += '未恢复' }
        $fullRestoreCell = '否（' + ($shortReasons -join '，') + '）'
    }

    $osCell = "$OsLabel / $osCaption / $osVersion / build $osBuild"
    $sessionCell = "session=$sessionId, UserInteractive=$userInteractive, desktop=$inputDesktop"

    $summaryTableLines = @(
        '| 系统 | 会话 | apply 退出码 | SPI 是否失败及错误码 | 是否走了后备 | 光标是否真的变了 | restore 退出码 | 是否完全恢复 |',
        '|---|---|---|---|---|---|---|---|',
        ("| {0} | {1} | {2} | {3} | {4} | {5} | {6} | {7} |" -f `
            (Format-MdCell $osCell), (Format-MdCell $sessionCell), (Format-MdCell $(if ($null -eq $applyExit) { 'n/a' } else { [string]$applyExit })), `
            (Format-MdCell $spiCell), (Format-MdCell $fallbackCell), (Format-MdCell $cursorChangedCell), `
            (Format-MdCell $restoreCellText), (Format-MdCell $fullRestoreCell))
    )
    $summaryTable = ($summaryTableLines -join "`n")

    $lines = [System.Collections.Generic.List[string]]::new()
    $lines.Add('# Windows Cloud Smoke Report')
    $lines.Add('')
    $lines.Add('## 汇总')
    $lines.Add('')
    $lines.Add($summaryTable)
    $lines.Add('')
    if ($spiFallbackSuccess) {
        $lines.Add($spiFallbackBanner)
        $lines.Add('')
    }
    $lines.Add(("**判定：{0}**" -f $(if ($passed) { 'PASS（绿）' } else { 'FAIL（红）' })))
    if ($reasons.Count -gt 0) {
        $lines.Add('')
        $lines.Add('未通过原因：')
        foreach ($reason in $reasons) {
            $lines.Add("- $reason")
        }
    }
    $lines.Add('')
    $lines.Add('## 环境记录')
    $lines.Add('')
    $lines.Add(("| 项 | 值 |"))
    $lines.Add(("|---|---|"))
    $envRows = @(
        @('matrix OS', $OsLabel),
        @('OS caption', $osCaption),
        @('OS version', $osVersion),
        @('OS build', $osBuild),
        @('OS display version', (Get-HValue $envInfo 'os_display_version' 'n/a')),
        @('OS version string', (Get-HValue $envInfo 'os_version_string' 'n/a')),
        @('Architecture', (Get-HValue $envInfo 'os_architecture' 'n/a')),
        @('Session ID', $sessionId),
        @('UserInteractive', $userInteractive),
        @('Current user', (Get-HValue $envInfo 'current_user' 'n/a')),
        @('Input desktop', $inputDesktop),
        @('DPI raw', (Get-HValue $envInfo 'dpi_raw' 'n/a')),
        @('DPI percent', (Get-HValue $envInfo 'dpi_percent' 'n/a')),
        @('PowerShell', (Get-HValue $envInfo 'powershell_version' 'n/a')),
        @('Environment error', (Get-HValue $envInfo 'error' ''))
    )
    foreach ($row in $envRows) {
        $lines.Add(("| {0} | {1} |" -f (Format-MdCell $row[0]), (Format-MdCell $row[1])))
    }
    $lines.Add('')
    $lines.Add('## apply / restore 执行结果')
    $lines.Add('')
    $lines.Add('| 操作 | 退出码 | 耗时 ms | 错误 |')
    $lines.Add('|---|---|---|---|')
    foreach ($pair in @(@('apply', $applyResult, $applyExit), @('restore', $restoreResult, $restoreExit))) {
        $name = $pair[0]
        $res = $pair[1]
        $code = $pair[2]
        $duration = Get-HValue -Table $res -Key 'duration_ms' -Default 'n/a'
        $err = Get-HValue -Table $res -Key 'error' -Default ''
        $lines.Add(("| {0} | {1} | {2} | {3} |" -f $name, (Format-MdCell $(if ($null -eq $code) { 'n/a' } else { [string]$code })), (Format-MdCell $duration), (Format-MdCell $err)))
    }
    $lines.Add('')
    foreach ($pair in @(@('apply', $applyResult), @('restore', $restoreResult))) {
        $name = $pair[0]
        $res = $pair[1]
        $lines.Add("### $name 输出")
        $lines.Add('')
        if ($null -eq $res) {
            $lines.Add('（没有结果文件）')
            $lines.Add('')
            continue
        }
        $cmd = [string](Get-HValue $res 'command' '')
        $argsText = @(Get-HValue $res 'arguments' @()) -join ' '
        $genDir = [string](Get-HValue $res 'gen_dir' '')
        $lines.Add(("- 命令：``{0} {1}``" -f $cmd, $argsText))
        if (-not [string]::IsNullOrWhiteSpace($genDir)) {
            $lines.Add("- 生成目录：``$genDir``")
        }
        $stdout = [string](Get-HValue $res 'stdout' '')
        $stderr = [string](Get-HValue $res 'stderr' '')
        $lines.Add('')
        $lines.Add('stdout:')
        $lines.Add('')
        $lines.Add((Format-CodeBlock $stdout))
        $lines.Add('')
        $lines.Add('stderr:')
        $lines.Add('')
        $lines.Add((Format-CodeBlock $stderr))
        $lines.Add('')
    }

    $lines.Add('## 诊断日志分析')
    $lines.Add('')
    $lines.Add(("日志文件：{0}" -f $(if ([string]::IsNullOrWhiteSpace($logPath)) { '（未找到 paw-cursor.log / paw-cursor.log.1）' } else { "``$logPath``（已收集到 artifact 的 logs/ 目录）" })))
    $lines.Add('')
    $lines.Add('| 阶段 | SPI 是否调用 | SPI 是否失败 | 首次错误码 | fWinIni=0 重试 | 重试错误码 | 是否走后备 |')
    $lines.Add('|---|---|---|---|---|---|---|')
    foreach ($pair in @(@('apply', $applySpi), @('restore', $restoreSpi))) {
        $name = $pair[0]
        $spi = $pair[1]
        $lines.Add(("| {0} | {1} | {2} | {3} | {4} | {5} | {6} |" -f `
            $name, (Format-MdCell $spi.called), (Format-MdCell $spi.failed), (Format-MdCell $(if ([string]::IsNullOrWhiteSpace($spi.error_code)) { 'n/a' } else { $spi.error_code })), `
            (Format-MdCell $(if ($spi.retry_ok) { '成功' } elseif (-not [string]::IsNullOrWhiteSpace($spi.retry_error)) { '失败' } else { '未执行/无日志' })), `
            (Format-MdCell $(if ([string]::IsNullOrWhiteSpace($spi.retry_error)) { 'n/a' } else { $spi.retry_error })), `
            (Format-MdCell $spi.fallback_ran)))
    }
    $lines.Add('')
    foreach ($pair in @(@('apply', $applySpi), @('restore', $restoreSpi))) {
        $name = $pair[0]
        $spi = $pair[1]
        $lines.Add(("### {0} 相关刷新日志" -f $name))
        $lines.Add('')
        if ($spi.matched_lines.Count -eq 0) {
            $lines.Add('（没有 op=refresh / SPI / fallback 日志行）')
        } else {
            $lines.Add((Format-CodeBlock (($spi.matched_lines) -join "`n")))
        }
        $lines.Add('')
    }
    if (-not [string]::IsNullOrWhiteSpace($logText)) {
        $lines.Add('### paw-cursor.log 全文')
        $lines.Add('')
        if ($logText.Length -gt 100000) {
            $lines.Add((Format-CodeBlock ($logText.Substring(0, 100000) + "`n... [truncated in report; see logs/paw-cursor.log] ...")))
        } else {
            $lines.Add((Format-CodeBlock $logText))
        }
        $lines.Add('')
    }

    $lines.Add('## apply 后 17 槽位检查')
    $lines.Add('')
    if ($null -eq $afterChecks) {
        $lines.Add('（没有 after-apply-checks.json）')
    } else {
        $genDirValue = [string](Get-HValue $afterChecks 'gen_dir' '')
        $lines.Add(("生成目录：``{0}``；指向生成目录的槽位：{1}/{2}；cursor_changed={3}" -f `
            $genDirValue, (Get-HValue $afterChecks 'slots_pointing_to_gen' 0), (Get-HValue $afterChecks 'slots_total' 17), (Get-HValue $afterChecks 'cursor_changed' $false)))
        $lines.Add('')
        $lines.Add('| 槽位 | 期望文件 | 注册表值 | 指向生成目录 | 文件名匹配 |')
        $lines.Add('|---|---|---|---|---|')
        $slotRows = @(Get-HValue $afterChecks 'slots' @())
        foreach ($slotRow in $slotRows) {
            $lines.Add(("| {0} | {1} | {2} | {3} | {4} |" -f `
                (Format-MdCell (Get-HValue $slotRow 'role' 'n/a')), `
                (Format-MdCell (Get-HValue $slotRow 'expected_file' 'n/a')), `
                (Format-MdCell (Get-HValue $slotRow 'registry_value' '')), `
                (Format-MdCell (Get-HValue $slotRow 'points_to_gen' $false)), `
                (Format-MdCell (Get-HValue $slotRow 'file_matches' $false))))
        }
    }
    $lines.Add('')

    $lines.Add('## 光标指纹对比')
    $lines.Add('')
    $lines.Add('指纹算法：LoadCursorW -> CopyIcon -> GetIconInfo -> GetObject/GetDIBits(32bpp BGRA) -> SHA-256；表格中 hash 截断到 16 位，完整值见各 fingerprint JSON。')
    $lines.Add('')
    $lines.Add('| 状态 | before | after-apply | after-restore |')
    $lines.Add('|---|---|---|---|')
    foreach ($state in @('Arrow', 'Wait', 'IBeam', 'Hand', 'AppStarting')) {
        $b = Get-CursorSignature -Fingerprint $beforeFp -State $state
        $a = Get-CursorSignature -Fingerprint $afterApplyFp -State $state
        $r = Get-CursorSignature -Fingerprint $afterRestoreFp -State $state
        $lines.Add(("| {0} | {1} | {2} | {3} |" -f $state, (Format-MdCell (Format-SignatureShort $b)), (Format-MdCell (Format-SignatureShort $a)), (Format-MdCell (Format-SignatureShort $r))))
    }
    $lines.Add('')
    $lines.Add(("- Arrow before 完整指纹：``{0}``" -f $(if ([string]::IsNullOrWhiteSpace($beforeArrow)) { 'n/a' } else { $beforeArrow })))
    $lines.Add(("- Arrow after-apply 完整指纹：``{0}``" -f $(if ([string]::IsNullOrWhiteSpace($afterApplyArrow)) { 'n/a' } else { $afterApplyArrow })))
    $lines.Add(("- Arrow after-restore 完整指纹：``{0}``" -f $(if ([string]::IsNullOrWhiteSpace($afterRestoreArrow)) { 'n/a' } else { $afterRestoreArrow })))
    $lines.Add(("- cursor_changed={0}；Arrow 指纹恢复={1}" -f $cursorChanged, $arrowRestored))
    $lines.Add('')

    $lines.Add('## 注册表前后对比（before.reg vs after-restore.reg）')
    $lines.Add('')
    $lines.Add('| 项 | 一致 | before | after-restore |')
    $lines.Add('|---|---|---|---|')
    foreach ($comparison in $slotComparisons) {
        $lines.Add(("| {0} | {1} | {2} | {3} |" -f `
            (Format-MdCell $comparison.name), (Format-MdCell $comparison.match), `
            (Format-MdCell $comparison.before), (Format-MdCell $comparison.after)))
    }
    $lines.Add(("| Scheme Source | {0} | {1} | {2} |" -f (Format-MdCell $schemeComparison.match), (Format-MdCell $schemeComparison.before), (Format-MdCell $schemeComparison.after)))
    $lines.Add(("| (Default)（参考，不参与判定） | {0} | {1} | {2} |" -f (Format-MdCell $defaultComparison.match), (Format-MdCell $defaultComparison.before), (Format-MdCell $defaultComparison.after)))
    $lines.Add('')
    $lines.Add(("- before.reg 存在={0}；after-apply.reg 存在={1}；after-restore.reg 存在={2}" -f $beforeSnapshotOk, [bool](Get-HValue $afterApplyReg 'exists' $false), $afterRestoreSnapshotOk))
    $lines.Add(("- 17 槽位全部恢复={0}；Scheme Source 恢复={1}" -f $allSlotsRestored, $schemeRestored))
    $lines.Add('')

    $lines.Add('## 截图（尽力而为）')
    $lines.Add('')
    if ($null -eq $screenshot) {
        $lines.Add('（没有 screenshot.json）')
    } else {
        $lines.Add(("- 成功：{0}" -f (Get-HValue $screenshot 'ok' $false)))
        $lines.Add(("- 文件：``{0}``" -f (Get-HValue $screenshot 'file' 'n/a')))
        $bounds = Get-HValue $screenshot 'bounds' $null
        if ($null -ne $bounds) {
            $lines.Add(("- 屏幕：x={0}, y={1}, width={2}, height={3}" -f (Get-HValue $bounds 'x' 0), (Get-HValue $bounds 'y' 0), (Get-HValue $bounds 'width' 0), (Get-HValue $bounds 'height' 0)))
        }
        $lines.Add(("- 光标绘制：status={0}, flags={1}, pos={2}, error={3}" -f (Get-HValue $screenshot 'cursor_status' 'n/a'), (Get-HValue $screenshot 'cursor_flags' ''), (Get-HValue $screenshot 'cursor_pos' ''), (Get-HValue $screenshot 'cursor_error' '')))
        $lines.Add(("- 截图错误：{0}" -f (Get-HValue $screenshot 'error' '')))
    }
    $lines.Add('')

    $lines.Add('## App 启动冒烟（PawCursor.exe）')
    $lines.Add('')
    if ($null -eq $appSmoke) {
        $lines.Add('（没有 app-smoke.json）')
    } else {
        $lines.Add(("- 启动：{0}；PID={1}；等待 8 秒后仍存活={2}；提前退出={3}；退出码={4}；已结束={5}" -f `
            (Get-HValue $appSmoke 'started' $false), (Get-HValue $appSmoke 'pid' 0), (Get-HValue $appSmoke 'alive_after_8s' $false), `
            (Get-HValue $appSmoke 'exited_early' $false), (Get-HValue $appSmoke 'exit_code' 'n/a'), (Get-HValue $appSmoke 'killed' $false)))
        $lines.Add(("- LOCALAPPDATA={0}；数据目录={1}" -f (Get-HValue $appSmoke 'localappdata' 'n/a'), (Get-HValue $appSmoke 'data_dir' 'n/a')))
        $lines.Add(("- App 数据收集：源存在={0}；已收集 {1} 个文件（{2} bytes）到 artifact 的 ``app-data/``；错误={3}" -f `
            (Get-HValue $appSmoke 'app_data_source_exists' $false), (Get-HValue $appSmoke 'app_data_copied_files' 0), `
            (Get-HValue $appSmoke 'app_data_copied_bytes' 0), (Get-HValue $appSmoke 'app_data_collect_error' '')))
        $lines.Add(("- 错误：{0}；结束错误：{1}" -f (Get-HValue $appSmoke 'error' ''), (Get-HValue $appSmoke 'kill_error' '')))
    }
    $lines.Add(("- Build-Report 复核收集：源存在={0}；{1} 个文件（{2} bytes）；错误={3}" -f `
        $appDataCollection.source_exists, $appDataCollection.copied_files, $appDataCollection.copied_bytes, $appDataCollection.error))
    $lines.Add('')

    $lines.Add('## 收集的文件')
    $lines.Add('')
    try {
        $collectedFiles = @(Get-ChildItem -LiteralPath $script:SmokeRoot -Recurse -File -ErrorAction Stop | Sort-Object FullName)
        foreach ($file in $collectedFiles) {
            $rel = $file.FullName.Substring($script:SmokeRoot.Length).TrimStart([char[]]@('\', '/'))
            $lines.Add(("- ``{0}`` ({1} bytes)" -f $rel, $file.Length))
        }
    } catch {
        $lines.Add(("- 文件列表失败：$($_.Exception.Message)"))
    }
    $lines.Add('')

    $reportText = ($lines -join "`n")
    [System.IO.File]::WriteAllText((Join-Path $script:SmokeRoot 'report.md'), $reportText, [System.Text.UTF8Encoding]::new($false))

    $resultRecord = [ordered]@{
        passed                 = $passed
        os_label               = $OsLabel
        timestamp_utc          = (Get-Date).ToUniversalTime().ToString('o')
        reasons                = $reasons
        criteria               = [ordered]@{
            apply_ok             = $applyOk
            cursor_changed       = $cursorChanged
            restore_ok           = $restoreOk
            fully_restored       = $fullyRestored
            snapshots_available  = $snapshotsAvailable
            slots_restored       = $allSlotsRestored
            scheme_source_restored = $schemeRestored
            arrow_fingerprint_restored = $arrowRestored
        }
        apply_exit_code        = $applyExit
        restore_exit_code      = $restoreExit
        apply_spi              = $applySpi
        restore_spi            = $restoreSpi
        summary                = [ordered]@{
            os                     = $osCell
            session                = $sessionCell
            apply_exit_code        = $applyExit
            spi                    = $spiCell
            fallback               = $fallbackCell
            spi_fallback_success   = $spiFallbackSuccess
            spi_fallback_stages    = $spiFallbackStages
            cursor_changed         = $cursorChanged
            restore_exit_code      = $restoreExit
            fully_restored         = $fullyRestored
        }
        app_data_collected     = $appDataCollection
    }
    Write-JsonFile -Path (Join-Path $script:SmokeRoot 'report-result.json') -Data $resultRecord

    $summaryPath = [string]$env:GITHUB_STEP_SUMMARY
    if (-not [string]::IsNullOrWhiteSpace($summaryPath)) {
        $summaryLines = @(
            '',
            ("## Windows Cloud Smoke — {0}" -f $OsLabel),
            '',
            $summaryTable
        )
        if ($spiFallbackSuccess) {
            $summaryLines += ''
            $summaryLines += $spiFallbackBanner
        }
        $summaryLines += ''
        $summaryLines += ("判定：{0}" -f $(if ($passed) { 'PASS（绿）' } else { 'FAIL（红）' }))
        if ($reasons.Count -gt 0) {
            $summaryLines += ('未通过原因：' + ($reasons -join '；'))
        }
        $summaryLines += ''
        $summaryText = ($summaryLines -join "`n")
        [System.IO.File]::AppendAllText($summaryPath, $summaryText, [System.Text.UTF8Encoding]::new($false))
    }

    Write-Host ("report generated: passed={0} apply_ok={1} cursor_changed={2} restore_ok={3} fully_restored={4}" -f $passed, $applyOk, $cursorChanged, $restoreOk, $fullyRestored)
    if ($reasons.Count -gt 0) {
        Write-Host ("reasons: " + ($reasons -join '; '))
    }
} catch {
    Write-Host ("report generation error: " + $_.Exception.Message)
    Write-FallbackReport -ErrorText $_.Exception.Message
}
exit 0
