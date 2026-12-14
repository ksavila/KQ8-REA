#Requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From='DC86',
    [Parameter(ParameterSetName='Replay')][string]$Through='SwampReload',
    [Parameter(ParameterSetName='Replay')][switch]$Fast
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

$start=[ordered]@{replay=@{id='DC77'}; expect=@{world='DeadCity'; position=@(121512,174269,864); xp=11590}}
$legs=@($start) + @(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'altar-exit.jsonl') |
    ForEach-Object { $_ | ConvertFrom-Json -AsHashtable })
$ids=@($legs | ForEach-Object { $_.replay.id })
foreach ($leg in $legs[1..($legs.Count-1)]) {
    $id=Test-StageInputs $leg.replay -AllowStationary
    if ($id -cne $leg.replay.id -or $leg.expect.world -cnotin 'DeadCity','Swamp' -or
        $leg.expect.position.Count -ne 3 -or $leg.expect.xp -le 0) { throw "Invalid checkpoint $id" }
}
if (($ids | Select-Object -Unique).Count -ne $ids.Count) { throw 'Duplicate altar exit checkpoint' }
if ($List) { $ids[1..($ids.Count-1)]; return }

$deaths=[ordered]@{
    DC93=@('skelhamr')
    DC99=@('sneezy11')
    DC100=@('sneezy13')
    DC101=@('sneezy12')
    DC105=@('skeleton37')
    DC106=@('sneezy14','sneezy15')
}
$logChecks=@{
    DC92='(?m)^traps: .*fakdortp.cs .*handsOff false'
    DC93='(?m)^update \d+: Skelhamr: its death ended .*experience 10000'
    DC110='(?m)^update \d+: test --aim altar_a1 .*hits altar_a1 first'
    DC114='(?m)^doors: update \d+: door Drawbg01: movement ''open'' finished'
    SwampArrival='(?m)^popup: Yes .*portaa10 gets Accept'
    SwampProphetTalk='(?m)^update \d+: test --aim Protree .*hits Protree first'
    SwampProphetDeparted='(?m)^walk-route at Walk clear of the Prophet Tree after reloading '
}

function Read-ExitSlot([string]$Path, [int]$Index, [switch]$InputSlot) {
    $s=Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $j=$s.journey
    $expected=$legs[$Index].expect
    $id=$ids[$Index]
    if ($s.label -cne $id -or $s.world -cne $expected.world -or $s.connor_dying -ne $false -or
        $s.combat_death -or $j.combat_level -ne 1 -or $j.god_mode -ne $false -or $j.ai_off -ne $false -or
        $j.stats.stats[0] -le 0 -or $j.stats.level -ne 14 -or $j.stats.stats[4] -ne $expected.xp) {
        throw "$id expected a living Normal save in $($expected.world) with $($expected.xp) experience"
    }
    for ($axis=0; $axis -lt 3; $axis++) {
        # Incoming Slime shots can interrupt the final steps on the low ground.
        $tolerance=if ($axis -eq 2) {260} elseif ($id -eq 'SwampProphetDeparted') {1500} else {450}
        if ([Math]::Abs($s.position[$axis]-$expected.position[$axis]) -gt $tolerance) {
            throw "$id saved in the wrong place ($($s.position -join ','))"
        }
    }
    if ($id -in 'DC95','DC96','DC103','DC107' -and $j.stats.stats[0] -ne 140) {
        throw "$id expected full health after using the well"
    }
    if ($expected.world -ceq 'Swamp' -and (!$InputSlot -or $s.version -ge 3)) {
        $horn=@($s.items | Where-Object { $_.kind -ceq 'INVITEM_HearingHorn' -and $_.place.World })
        if ($horn.Count -ne 1) { throw "$id expected one Hearing Horn in the world" }
    }
    if ($expected.Contains('prophet')) {
        $progress=@($s.kept.swamp.vars | Where-Object { $_[0] -ceq 'Swamp::Protree::metConnor' })
        $coins=($j.items | Where-Object kind -eq 'INVITEM_SilverCoins').quantity
        if ($progress.Count -ne 1 -or [int]$progress[0][1] -ne $expected.prophet -or $coins -ne $expected.coins -or
            [bool]$s.conversation.active -ne $expected.conversing -or
            $s.camera.following -eq $expected.conversing -or (!$expected.conversing -and $s.camera.flight)) {
            throw "$id unexpected Prophet Tree dialogue, payment or camera state"
        }
    }
    $city=$s.kept.deadcity
    if ('skelking' -notin $city.gone) { throw "$id expected the Skeleton King defeated" }
    foreach ($kind in 'INVITEM_SkelKingSword','INVITEM_Mask1') {
        if (($j.items | Where-Object kind -eq $kind).quantity -ne 1) { throw "$id is missing $kind" }
    }
    foreach ($checkpoint in $deaths.Keys) {
        $defeated=$Index -ge [array]::IndexOf($ids,$checkpoint)
        foreach ($enemy in $deaths[$checkpoint]) {
            if (($enemy -in $city.gone) -ne $defeated) { throw "$id unexpected state of $enemy" }
        }
    }
    $reveal=$Index -ge [array]::IndexOf($ids,'DC92')
    if (('fakdortp' -in $city.gone) -ne $reveal) { throw "$id unexpected state of the altar scene" }
    if ($id -eq 'DC92' -and ($s.conversation.hands_off -or !$s.camera.following -or $s.camera.flight)) {
        throw "$id expected control and camera follow after the altar scene"
    }
    $hammer=$Index -ge [array]::IndexOf($ids,'DC110')
    $guardPotion=$Index -lt [array]::IndexOf($ids,'DC93')
    $bridge=$Index -ge [array]::IndexOf($ids,'DC114')
    $items=@{ INVITEM_AzrielHammer=$hammer; INVITEM_Invulnerable=$guardPotion }
    foreach ($kind in $items.Keys) {
        if (([int](($j.items | Where-Object kind -eq $kind).quantity) -eq 1) -ne $items[$kind]) {
            throw "$id unexpected quantity of $kind"
        }
    }
    $taken=@($city.vars | Where-Object { $_[0] -ceq 'DeadCity::Hammer::Taken' -and $_[1] -ceq 'true' }).Count -eq 1
    $lowered=@($city.vars | Where-Object { $_[0] -ceq 'DeadCity::Reaper::ConDropedBridge' -and $_[1] -ceq 'true' }).Count -eq 1
    if ($taken -ne $hammer -or $lowered -ne $bridge -or
        ($city.interactions.doors.lever1.state -ceq 'Opened') -ne $bridge) {
        throw "$id unexpected Hammer or bridge state"
    }
    [pscustomobject]@{
        File=$Path; World=$s.world; HP=$j.stats.stats[0]; XP=$j.stats.stats[4]
        Position=$s.position -join ','; SHA256=(Get-FileHash -LiteralPath $Path).Hash
    }
}

$first=[array]::IndexOf($ids,$From)
$last=[array]::IndexOf($ids,$Through)
if ($first -lt 1 -or $last -lt $first) { throw 'Choose an ordered range from -List' }
$install=(Resolve-Path -LiteralPath $Game).Path
$exe=(Resolve-Path -LiteralPath $Viewer).Path
$previous=Read-ExitSlot (Resolve-Path -LiteralPath $Slot).Path ($first-1) -InputSlot
$root=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputRoot)
$relative=[IO.Path]::GetRelativePath($install,$root)
if ((Test-Path -LiteralPath $root) -or
    (![IO.Path]::IsPathRooted($relative) -and $relative -notmatch '^\.\.([\\/]|$)')) {
    throw 'Choose a new output directory outside your game installation'
}
$options=Join-Path $install 'Options.cs'
$optionsHash=(Get-FileHash -LiteralPath $options).Hash
$null=New-Item -Path $root -ItemType Directory
$oldClock=$env:KQ8_TEST_REPLAY_CLOCK
try {
    $env:KQ8_TEST_REPLAY_CLOCK=if ($Fast) {'1'} else {$null}
    for ($i=$first; $i -le $last; $i++) {
        $stage=$legs[$i].replay
        $id=$stage.id
        $dir=Join-Path $root $id
        Invoke-Stage $stage $dir $previous.File
        $next=Read-ExitSlot (Join-Path $dir 'slots/slot-2.json') $i
        $run=Get-Content -LiteralPath (Join-Path $dir 'run.out') -Raw
        $logs=Join-Path $dir 'kq8-artifacts/logs'
        $log=Get-Content -LiteralPath (Join-Path $logs 'viewer.log') -Raw
        $outcome=if ($id -eq 'DC93') { Get-Content -LiteralPath (Join-Path $logs 'fight.log') -Raw } else { $log }
        if ((Test-ReplayDeath $log) -or $run -notmatch '(?m)^RESULT: PASS' -or
            ($logChecks.ContainsKey($id) -and $outcome -notmatch $logChecks[$id])) {
            throw "$id missing live outcome in viewer log"
        }
        if ($id -eq 'DC114' -and $log -notmatch '(?m)^update \d+: test --aim lever1 .*hits lever1 first') {
            throw "$id expected a visible throw at the bridge lever"
        }
        if ($id -eq 'SwampReload' -and ($next.HP -ne $previous.HP -or $next.Position -cne $previous.Position)) {
            throw "$id did not restore the arrival health and position"
        }
        if ((Get-FileHash -LiteralPath (Join-Path $dir 'slots/slot-1.json')).Hash -cne $previous.SHA256) {
            throw "$id did not load the previous stage output"
        }
        [pscustomobject]@{
            Stage=$id; InputSHA256=$previous.SHA256; World=$next.World; HP=$next.HP; XP=$next.XP
            File=$next.File; SHA256=$next.SHA256
        } | Export-Csv -Append -NoTypeInformation -LiteralPath "$root/verified.csv"
        Write-Host "Passed $id in $($next.World) with $($next.HP) health"
        $previous=$next
    }
} catch {
    "Failed at $id. Last verified save $($previous.File). $($_.Exception.Message)" |
        Set-Content -LiteralPath "$root/failure.txt" -Encoding utf8NoBOM
    throw
} finally {
    $env:KQ8_TEST_REPLAY_CLOCK=$oldClock
    if ((Get-FileHash -LiteralPath $options).Hash -cne $optionsHash) { throw 'Game options changed during the replay' }
}
