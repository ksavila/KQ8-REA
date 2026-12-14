#Requires -Version 7.0
# Drive the existing Normal checks in one direction. Only an explicit
# resume can start from a file. A failure never selects a different save.
[CmdletBinding()]
param(
    [switch]$List, [string]$Game=$env:KQ8_GAME_DIR,
    [string]$Viewer, [string]$TestExe, [string]$Slot, [string]$OutputRoot,
    [string]$ResumeFrom,
    [string]$From='NewGame', [string]$Through='DC56', [switch]$Fast, [switch]$Swamp,
    [ValidateRange(1,86400)][int]$TestTimeoutSeconds=3600
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$hall = Join-Path $PSScriptRoot 'Invoke-NormalRoute.ps1'
$central = Join-Path $PSScriptRoot 'Invoke-CentralRoute.ps1'
$keys = Join-Path $PSScriptRoot 'Invoke-DeadCity.ps1'
$king = Join-Path $PSScriptRoot 'Invoke-KingApproach.ps1'
$altarExit = Join-Path $PSScriptRoot 'Invoke-AltarExit.ps1'
. (Join-Path $PSScriptRoot '../m6-test-process.ps1')
if ($Swamp -and !$PSBoundParameters.ContainsKey('Through')) { $Through='SwampReload' }

function Step-Record($Part,$Name,$InputLabel,$OutputLabel) {
    [pscustomobject]@{ Part=$Part; Stage=$Name; InputLabel=$InputLabel; OutputLabel=$OutputLabel }
}
$plan = @(
    Step-Record Arrival NewGame '' DeadCityReload
    foreach ($s in (& $hall -List)) { Step-Record Hall $s.Stage $s.InputLabel $s.OutputLabel }
    foreach ($s in (& $central -List)) { Step-Record Central $s.Stage $s.InputLabel $s.Stage }
    $lastLabel='SquareKeyNorthEast'
    foreach ($name in (& $keys -List)) {
        Step-Record Keys $name $lastLabel $name
        $lastLabel=$name
        if ($Swamp -and $name -ceq 'DC39') { break }
    }
    if ($Swamp) {
        foreach ($name in (& $king -List)) {
            Step-Record King $name $lastLabel $name
            $lastLabel=$name
            if ($name -ceq 'DC77') { break }
        }
        foreach ($name in (& $altarExit -List)) {
            Step-Record AltarExit $name $lastLabel $name
            $lastLabel=$name
        }
    }
)
for ($i=1; $i -lt $plan.Count; $i++) {
    if ($plan[$i].InputLabel -cne $plan[$i-1].OutputLabel) { throw "Broken plan before $($plan[$i].Stage)" }
}
if (($plan.Stage | Sort-Object -Unique).Count -ne $plan.Count) { throw 'Duplicate campaign stage' }
function Read-CampaignResume([string]$Report, $FullPlan) {
    $reportPath = (Resolve-Path -LiteralPath $Report).Path
    $reportDirectory = Split-Path -Parent $reportPath
    $records = @(Import-Csv -LiteralPath $reportPath)
    if (!$records.Count) { throw 'The report has no verified stages.' }
    $index = [array]::IndexOf($FullPlan.Stage, $records[0].Stage)
    if ($index -lt 0 -or $index + $records.Count -gt $FullPlan.Count) {
        throw 'The report does not match the current stage list.'
    }
    $expectedInput = if ($index -eq 0) { '' } else { $records[0].InputSHA256 }
    if ($index -gt 0 -and $expectedInput -cnotmatch '^[A-F0-9]{64}$') {
        throw 'The report has no valid starting save hash.'
    }

    foreach ($record in $records) {
        $step = $FullPlan[$index]
        if ($record.Stage -cne $step.Stage -or $record.Label -cne $step.OutputLabel -or
            $record.InputSHA256 -cne $expectedInput) {
            throw "Unexpected stage or save transfer at $($record.Stage)."
        }
        if (!$record.File -or ![IO.Path]::IsPathFullyQualified($record.File)) {
            throw "No absolute save path at $($record.Stage)."
        }
        $relative = [IO.Path]::GetRelativePath($reportDirectory, $record.File)
        if ([IO.Path]::IsPathRooted($relative) -or $relative -match '^\.\.([\\/]|$)') {
            throw "Save for $($record.Stage) is outside the report directory."
        }
        if ((Get-FileHash -LiteralPath $record.File).Hash -cne $record.SHA256) {
            throw "Save for $($record.Stage) differs from the report."
        }
        $expectedInput = $record.SHA256
        $index++
    }

    [pscustomobject]@{ Index = $index - 1; File = $records[-1].File; SHA256 = $expectedInput }
}

$first = [array]::IndexOf($plan.Stage,$From)
$last = [array]::IndexOf($plan.Stage,$Through)
$resume = $null
if ($ResumeFrom) {
    if ($PSBoundParameters.ContainsKey('From') -or $PSBoundParameters.ContainsKey('Slot')) {
        throw 'Use -ResumeFrom without -From or -Slot.'
    }
    $resume = Read-CampaignResume $ResumeFrom $plan
    if ($resume.Index -eq $last) {
        if (!$List) { Write-Host "The report already reaches $Through. Last save $($resume.File)" }
        return
    }
    $first = $resume.Index + 1
    $Slot = $resume.File
}
if ($first -lt 0 -or $last -lt $first) { throw 'Unknown or reversed stages. Use -List to see their names.' }
$plan = @($plan[$first..$last])
if ($List) { $plan; return }
if (!$Game) { throw 'Specify -Game or set KQ8_GAME_DIR to the GOG installation.' }
if (($first -eq 0) -eq [bool]$Slot) { throw 'NewGame cannot take a slot. A later start requires the preceding -Slot.' }
$Game=(Resolve-Path -LiteralPath $Game).Path
$options=Join-Path $Game 'Options.cs'
$optionsHash=(Get-FileHash -LiteralPath $options).Hash
if (!$OutputRoot) { $OutputRoot=Join-Path $repo ('target/m6-campaign-'+[guid]::NewGuid().ToString('N')) }
$root=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputRoot)
$relative=[IO.Path]::GetRelativePath($Game,$root)
if ((Test-Path -LiteralPath $root) -or (![IO.Path]::IsPathRooted($relative) -and $relative -notmatch '^\.\.([\\/]|$)')) {
    throw 'Use a new output directory outside the GOG installation.'
}

function Read-CampaignSlot([string]$File,[string]$Label) {
    $save=Get-Content -Raw -LiteralPath $File | ConvertFrom-Json -AsHashtable
    $j=$save.journey
    $world=if ($Label.StartsWith('Swamp',[StringComparison]::Ordinal)) {'Swamp'} else {'DeadCity'}
    if ($save.label -cne $Label -or $save.world -cne $world -or
        $j.combat_level -ne 1 -or $j.god_mode -ne $false -or $j.ai_off -ne $false -or
        $save.connor_dying -ne $false -or $save.combat_death -or $j.stats.stats[0] -le 0) {
        throw "Expected a living Normal save for $Label in $world"
    }
    [pscustomobject]@{ File=$File; Label=$Label; HP=$j.stats.stats[0]; SHA256=(Get-FileHash -LiteralPath $File).Hash }
}
$previous=$null
if ($Slot) {
    $previous = Read-CampaignSlot (Resolve-Path -LiteralPath $Slot).Path $plan[0].InputLabel
    if ($resume -and $previous.SHA256 -cne $resume.SHA256) { throw 'The resume save changed after verification.' }
}
if (!$Viewer) { $Viewer=Join-Path $repo 'target/release/kq8-viewer.exe' }
$Viewer=(Resolve-Path -LiteralPath $Viewer).Path
if ('Arrival' -in $plan.Part -or 'Hall' -in $plan.Part) {
    if (!$TestExe) {
        $messages = & cargo test --manifest-path (Join-Path $repo 'Cargo.toml') --locked --release -p kq8-viewer --test daventry_cottage_shield --no-run --message-format=json
        if ($LASTEXITCODE) {throw 'Could not build the automated Daventry test'}
        $tests = @($messages | ForEach-Object { $_ | ConvertFrom-Json } |
            Where-Object { $_.target.name -eq 'daventry_cottage_shield' -and $_.executable })
        if ($tests.Count -ne 1) {throw 'Expected one Daventry test executable'}
        $TestExe=$tests[0].executable
    }
    $TestExe=(Resolve-Path -LiteralPath $TestExe).Path
}

function Invoke-Arrival([string]$Dir) {
    $null=New-Item -Path $Dir -ItemType Directory
    $psi=[Diagnostics.ProcessStartInfo]::new($TestExe)
    $psi.WorkingDirectory=$Dir
    foreach ($key in @($psi.Environment.Keys)) {
        if ($key -like 'KQ8_*_SLOT' -or $key -eq 'KQ8_SKULL_RIVER_CHECKPOINT') { $null=$psi.Environment.Remove($key) }
    }
    $psi.Environment['KQ8_GAME_DIR']=$Game
    $psi.Environment['KQ8_EARLY_VIEWER']=$Viewer
    $psi.Environment['KQ8_EARLY_OUTPUT_DIR']=$Dir
    foreach ($word in 'wizard_ring::ring_opens_dead_city_and_arrival_survives_reload','--ignored','--exact','--test-threads=1') {
        $psi.ArgumentList.Add($word)
    }
    $result=Invoke-LoggedTestProcess $psi "$Dir/result.log" $TestTimeoutSeconds
    if ($result.ExitCode -ne 0 -or $result.Report -notmatch 'test result: ok\. 1 passed; 0 failed') {
        throw "New Game failed. See $Dir/result.log"
    }
    $arrivals=@(Get-ChildItem -LiteralPath "$Dir/earned-dead-city-campaign" -Directory)
    if ($arrivals.Count -ne 1) { throw 'Expected one New Game arrival' }
    Join-Path $arrivals[0].FullName 'slots/slot-4.json'
}

$null=New-Item -Path $root -ItemType Directory
Write-Host "Campaign output $root"
$oldClock=$env:KQ8_TEST_REPLAY_CLOCK
try {
    $env:KQ8_TEST_REPLAY_CLOCK=if ($Fast) {'1'} else {$null}
    foreach ($step in $plan) {
        $id=$step.Stage
        $dir=Join-Path $root $id
        Write-Host "Checking $id"
        if ($step.Part -eq 'Arrival') {
            $next=Invoke-Arrival $dir
        } else {
            $common=@{ Game=$Game; Viewer=$Viewer; Slot=$previous.File; OutputRoot=$dir; From=$id; Through=$id }
            switch ($step.Part) {
                Hall {
                    & $hall @common -TestExe $TestExe -Fast:$Fast -TestTimeoutSeconds $TestTimeoutSeconds
                    $next=Join-Path $dir ($step.OutputLabel+'.json')
                    $copy=(Import-Csv -LiteralPath "$dir/verified.csv" | Select-Object -First 1).file
                }
                Central {
                    & $central @common -EarlyShield -Fast:$Fast
                    $next=Join-Path $dir "$id/slots/slot-2.json"
                    $copy=Join-Path $dir "$id/slots/slot-1.json"
                }
                Keys {
                    & $keys @common
                    $next=Join-Path $dir "$id/slots/slot-2.json"
                    $copy=Join-Path $dir "$id/slots/slot-1.json"
                }
                { $_ -in 'King','AltarExit' } {
                    $runner=if ($_ -eq 'King') { $king } else { $altarExit }
                    & $runner @common -Fast:$Fast
                    $next=Join-Path $dir "$id/slots/slot-2.json"
                    $copy=Join-Path $dir "$id/slots/slot-1.json"
                }
            }
            if ((Get-FileHash -LiteralPath $previous.File).Hash -ne $previous.SHA256 -or
                (Get-FileHash -LiteralPath $copy).Hash -ne $previous.SHA256) {throw "Input changed at $id"}
        }
        if ((Get-FileHash -LiteralPath $options).Hash -ne $optionsHash) { throw "Options changed at $id" }
        $verified=Read-CampaignSlot $next $step.OutputLabel
        [pscustomobject]@{Stage=$id; InputSHA256=$previous.SHA256; Label=$verified.Label; HP=$verified.HP
            File=$verified.File; SHA256=$verified.SHA256} |
            Export-Csv -NoTypeInformation -Append -LiteralPath "$root/verified.csv"
        $previous=$verified
    }
    Write-Host "Verified $($plan.Count) stages through $Through. Last save $($previous.File)"
} catch {
    "Failed at $id. Last verified input $($previous.File). $($_.Exception.Message)" |
        Set-Content -LiteralPath "$root/failure.txt" -Encoding utf8NoBOM
    throw
} finally {
    $env:KQ8_TEST_REPLAY_CLOCK=$oldClock
    if ((Get-FileHash -LiteralPath $options).Hash -ne $optionsHash) { throw 'Game options changed during replay' }
}
