# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
#
# launder.ps1 - automated Word laundering of the MRP synthetic corpus
# (plan decision 13.2-22). Runs on the machine that HAS Microsoft Word:
# the MRP bench has none, which is why Word COM was excluded there only.
#
# Per file this is exactly the manual protocol, executed by real Word
# through COM automation (so the saved XML is authentic Word output):
#   1. copy <id>.docx from Source to Out (originals stay untouched)
#   2. open the copy in Word (invisible, alerts off, no auto-repair)
#   3. assert the anchor word occurs exactly once in the body
#   4. Find.Execute replace-all (match case, whole word)
#   5. assert the anchor is gone and the replacement is present
#   6. Save() (same name, same format) and Close()
#
# The run is recorded in Out\launder-log.json (machine, OS, Word
# version/build, per-file outcome): that log feeds the manifest of the
# laundered tier when the files come back to the bench.
#
# Usage, from the folder that holds the 50 .docx + manifest.json:
#   powershell -ExecutionPolicy Bypass -File .\launder.ps1
# Options:
#   -Source <dir>    folder with the docx + manifest.json (default: script dir)
#   -Out <dir>       destination folder            (default: ..\DOCX-LAVATI)
#   -Only id1,id2    launder a subset only         (default: all files)
#   -DryRun          no Word, no copies: print the plan and exit
#
# Prerequisites on this machine: Word installed, activated and started at
# least once interactively (first-run dialogs would block automation).
# Failures are never swallowed: a file that fails is closed WITHOUT
# saving, shown in red and reported in the log.

#Requires -Version 5.1
[CmdletBinding()]
param(
    [string]$Source = '',
    [string]$Out = '',
    [string[]]$Only = @(),
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

# --- paths --------------------------------------------------------------------
if (-not $Source) {
    $Source = if ($PSScriptRoot) { $PSScriptRoot } else { (Get-Location).Path }
}
$Source = [System.IO.Path]::GetFullPath($Source)
if (-not $Out) { $Out = Join-Path (Split-Path $Source -Parent) 'DOCX-LAVATI' }
$Out = [System.IO.Path]::GetFullPath($Out)
$manifestPath = Join-Path $Source 'manifest.json'

if (-not (Test-Path -LiteralPath $manifestPath)) {
    Write-Host "ERRORE: manifest.json non trovato in '$Source'." -ForegroundColor Red
    Write-Host "Eseguire lo script dalla cartella con i 50 .docx e manifest.json, oppure usare -Source."
    exit 2
}
$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json

$sourceWithSep = $Source.TrimEnd('\') + '\'
if ($Out.TrimEnd('\') -eq $Source.TrimEnd('\') -or
    $Out.StartsWith($sourceWithSep, [System.StringComparison]::OrdinalIgnoreCase)) {
    Write-Host "ERRORE: la cartella di output ('$Out') coincide con o sta dentro la sorgente: gli originali devono restare separati." -ForegroundColor Red
    exit 2
}

$files = @($manifest.files)
if ($Only.Count -gt 0) {
    # -File invocation passes "a,b" as ONE string: split on commas too.
    $wanted = @($Only | ForEach-Object { $_.Split(',') } |
                ForEach-Object { $_.Trim().ToLowerInvariant() } |
                Where-Object { $_ })
    $files = @($files | Where-Object { $wanted -contains $_.id.ToLowerInvariant() })
    $known = @($files | ForEach-Object { [string]$_.id.ToLowerInvariant() })
    $missing = @($wanted | Where-Object { $known -notcontains $_ })
    if ($missing.Count -gt 0) {
        Write-Host "ERRORE: file richiesti con -Only non presenti nel manifest: $($missing -join ', ')" -ForegroundColor Red
        exit 2
    }
}

# --- plan (shared by DryRun and the real run) ----------------------------------
function Count-Word([string]$text, [string]$word) {
    return [regex]::Matches($text, ('\b' + [regex]::Escape($word) + '\b')).Count
}

$plan = New-Object System.Collections.Generic.List[object]
foreach ($f in $files) {
    $edit = $f.ground_truth.edit
    $docx = Join-Path $Source ($f.id + '.docx')
    if ($null -eq $edit) {
        $plan.Add([pscustomobject]@{
            id = $f.id; find = ''; replace = ''
            exists = (Test-Path -LiteralPath $docx)
            note = 'nessuna modifica dichiarata nel manifest'
        })
        continue
    }
    $plan.Add([pscustomobject]@{
        id = $f.id; find = $edit.find; replace = $edit.replace
        exists = (Test-Path -LiteralPath $docx)
        note = ''
    })
}

if ($DryRun) {
    Write-Host "DRY RUN - piano di lavatura ($($plan.Count) file)" -ForegroundColor Cyan
    Write-Host "Source: $Source"
    Write-Host "Out:    $Out"
    Write-Host "Word:   non avviato in dry run"
    $plan | Format-Table id, find, replace, exists, note -AutoSize
    $bad = @($plan | Where-Object { -not $_.exists })
    if ($bad.Count -gt 0) {
        Write-Host "ATTENZIONE: $($bad.Count) file dichiarati nel manifest mancano su disco." -ForegroundColor Red
        exit 1
    }
    exit 0
}

# --- Word ----------------------------------------------------------------------
Write-Host "Avvio di Word..."
try {
    $word = New-Object -ComObject Word.Application
} catch {
    Write-Host "ERRORE: Word non risulta installato o automatizzabile su questa macchina:" -ForegroundColor Red
    Write-Host ('  ' + $_.Exception.Message)
    exit 2
}

$wordInfo = @{ version = [string]$word.Version; build = '' }
try { $wordInfo.build = [string]$word.Build } catch {}

$start = (Get-Date).ToString('o')
$results = New-Object System.Collections.Generic.List[object]

try {
    $word.Visible = $false
    $word.DisplayAlerts = 0   # wdAlertsNone

    New-Item -ItemType Directory -Path $Out -Force | Out-Null

    foreach ($p in $plan) {
        $doc = $null
        $entry = @{ id = $p.id; status = 'failed'; note = '' }
        try {
            if (-not $p.exists) {
                $entry.note = 'file docx mancante nella cartella sorgente'
                Write-Host ("  MISS  {0}.docx" -f $p.id) -ForegroundColor Red
                continue
            }
            if (-not $p.find) {
                $entry.status = 'skipped'
                $entry.note = 'nessuna modifica dichiarata nel manifest'
                Write-Host ("  SKIP  {0}.docx  {1}" -f $p.id, $entry.note) -ForegroundColor Yellow
                continue
            }

            $src = Join-Path $Source ($p.id + '.docx')
            $dst = Join-Path $Out ($p.id + '.docx')
            Copy-Item -LiteralPath $src -Destination $dst -Force

            $doc = $word.Documents.Open($dst)

            # Anchors live in a body paragraph: the main text story is the
            # right scope (headers, footers and notes are not searched).
            $nBefore = Count-Word ([string]$doc.Content.Text) $p.find
            if ($nBefore -ne 1) {
                $entry.note = ("ancora '{0}' trovata {1} volte (attese 1): file NON salvato" -f $p.find, $nBefore)
                Write-Host ("  FAIL  {0}.docx  {1}" -f $p.id, $entry.note) -ForegroundColor Red
                continue
            }

            # Find.Execute(FindText, MatchCase, MatchWholeWord, MatchWildcards,
            # MatchSoundsLike, MatchAllWordForms, Forward, Wrap, Format,
            # ReplaceWith, Replace) with Wrap=1 (wdFindContinue) and
            # Replace=2 (wdReplaceAll).
            $replaced = $doc.Content.Find.Execute(
                $p.find, $true, $true, $false, $false, $false,
                $true, 1, $false, $p.replace, 2)

            if (-not $replaced) {
                $entry.note = 'sostituzione non eseguita da Word: file NON salvato'
                Write-Host ("  FAIL  {0}.docx  {1}" -f $p.id, $entry.note) -ForegroundColor Red
                continue
            }

            $textAfter = [string]$doc.Content.Text
            $nOld = Count-Word $textAfter $p.find
            $nNew = Count-Word $textAfter $p.replace
            if ($nOld -ne 0 -or $nNew -lt 1) {
                $entry.note = ("verifica post-sostituzione fallita (residui: {0}, nuove: {1}): file NON salvato" -f $nOld, $nNew)
                Write-Host ("  FAIL  {0}.docx  {1}" -f $p.id, $entry.note) -ForegroundColor Red
                continue
            }

            $doc.Save()
            $entry.status = 'ok'
            $entry.note = ("'{0}' -> '{1}'" -f $p.find, $p.replace)
            Write-Host ("  OK    {0}.docx  {1}" -f $p.id, $entry.note) -ForegroundColor Green
        } catch {
            $entry.note = 'ECCEZIONE: ' + $_.Exception.Message
            Write-Host ("  FAIL  {0}.docx  {1}" -f $p.id, $entry.note) -ForegroundColor Red
        } finally {
            if ($doc) {
                # 0 = wdDoNotSaveChanges: after Save() there is nothing to
                # discard; on any failure path the copy stays unmodified.
                try { $doc.Close(0) } catch {}
            }
            $results.Add($entry)
        }
    }
} finally {
    try { $word.Quit() } catch {}
    [GC]::Collect()
    [GC]::WaitForPendingFinalizers()
}

# --- log and summary -------------------------------------------------------------
$end = (Get-Date).ToString('o')
$log = @{
    machine  = $env:COMPUTERNAME
    user     = $env:USERNAME
    os       = [System.Environment]::OSVersion.VersionString
    word     = $wordInfo
    source   = $Source
    out      = $Out
    started  = $start
    finished = $end
    files    = $results
}
$logPath = Join-Path $Out 'launder-log.json'
$log | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $logPath -Encoding UTF8

$ok = @($results | Where-Object { $_.status -eq 'ok' })
$failed = @($results | Where-Object { $_.status -eq 'failed' })
$skipped = @($results | Where-Object { $_.status -eq 'skipped' })

Write-Host ''
Write-Host ("Lavatura completata: {0} OK, {1} falliti, {2} saltati" -f $ok.Count, $failed.Count, $skipped.Count)
Write-Host "File lavati in: $Out"
Write-Host "Log:            $logPath"
Write-Host "Riporta al banco la cartella di output COMPLETA (docx + launder-log.json)."
if ($failed.Count -gt 0) {
    Write-Host ''
    Write-Host 'File falliti (NON salvati - segnalarli come da protocollo):' -ForegroundColor Red
    $failed | ForEach-Object { Write-Host ("  {0}: {1}" -f $_.id, $_.note) -ForegroundColor Red }
    exit 1
}
exit 0
