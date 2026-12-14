#Requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From='DC48',
    [Parameter(ParameterSetName='Replay')][string]$Through='DC81',
    [Parameter(ParameterSetName='Replay')][switch]$Fast
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

$checkpoints=[ordered]@{
    DC39=@{Position=79020,158260,864; Experience=19250; Crystals=2}
    DC48=@{Position=89137,141007,864; Experience=19250; Crystals=2}
    DC52=@{Position=124106,139530,864; Experience=19250; Crystals=1}
    DC64=@{Position=88039,169736,1849; Experience=19250; Crystals=1}
    DC65=@{Position=93878,172978,3600; Experience=19250; Crystals=1}
    DC66=@{Position=95541,164123,3600; Experience=19250; Crystals=1}
    DC67=@{Position=95877,164875,8770; Experience=19250; Crystals=1}
    DC68=@{Position=95878,165280,8770; Experience=19250; Crystals=1}
    DC69=@{Position=99375,168019,8770; Experience=19250; Crystals=1}
    DC70=@{Position=98595,168151,13890; Experience=22250; Crystals=1}
    DC71=@{Position=96165,171068,13890; Experience=22250; Crystals=4}
    DC72=@{Position=98513,168394,13890; Experience=22250; Crystals=3}
    DC73=@{Position=100000,168150,8770; Experience=22250; Crystals=3}
    DC74=@{Position=96126,165243,8770; Experience=22250; Crystals=3}
    DC75=@{Position=95877,163875,3600; Experience=22250; Crystals=3}
    DC76=@{Position=123213,153593,864; Experience=22250; Crystals=3}
    DC54=@{Position=123536,168124,864; Experience=25250; Crystals=3}
    DC55=@{Position=123534,169778,864; Experience=26500; Crystals=3}
    DC56=@{Position=123099,167895,864; Experience=27750; Crystals=3}
    DC57=@{Position=123251,168579,864; Experience=30150}
    DC58=@{Position=123228,169170,864; Experience=32550}
    DC59=@{Position=122708,174183,864; Experience=32550}
    DC60=@{Position=122708,174183,864; Experience=32550}
    DC61=@{Position=122708,174183,864; Experience=32550}
    DC62=@{Position=122708,174183,864; Experience=11590}
    DC63=@{Position=123453,174354,864; Experience=11590; Crystals=1}
    DC77=@{Position=121512,174269,864; Experience=11590; Crystals=2}
    DC80=@{Position=68748,142174,864; Experience=12590; Crystals=1}
    DC81=@{Position=59802,141300,2322; Experience=16590; Crystals=0}
}
$defeats = [ordered]@{DC55=@('skeleton8'); DC56=@('skeleton7'); DC57=@('skeleton10','skeleton11'); DC58=@('skeleton12','skeleton13')}
$ids=@($checkpoints.Keys)
$stages=@(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'king-approach.jsonl') |
    ForEach-Object { $_ | ConvertFrom-Json -AsHashtable })
$labels=@($stages | ForEach-Object { Test-StageInputs $_ -AllowStationary })
if (($labels -join ',') -cne ($ids[1..($ids.Count-1)] -join ',') -or
    ($stages.id -join ',') -cne ($labels -join ',')) { throw 'Unexpected King approach stages' }
if ($List) { $labels; return }

function Read-ApproachSlot([string]$Path, [string]$Id) {
    $s=Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $j=$s.journey
    $expected=$checkpoints[$Id]
    $index=[array]::IndexOf($ids,$Id)
    $city=$s.kept.deadcity
    $won=$index -ge [array]::IndexOf($ids,'DC62')
    $level=13+[int]$won
    $protection=17+[int]$won
    if ($s.label -cne $Id -or $s.world -cne 'DeadCity' -or $j.combat_level -ne 1 -or
        $j.god_mode -ne $false -or $j.ai_off -ne $false -or $s.connor_dying -ne $false -or
        $s.combat_death -or $j.stats.stats[0] -le 0 -or $j.stats.level -ne $level -or
        $j.stats.stats[3] -ne $protection -or
        $j.stats.stats[4] -ne $expected.Experience) {
        throw "$Id requires the living Normal campaign and its expected rewards"
    }
    for ($axis=0; $axis -lt 3; $axis++) {
        $tolerance=if ($axis -eq 2) { 260 } else { 650 }
        if ([Math]::Abs($s.position[$axis]-$expected.Position[$axis]) -gt $tolerance) {
            throw "$Id saved at the wrong position ($($s.position -join ','))"
        }
    }
    if ($Id -ne 'DC39') {
        $bridge=if ($Id -eq 'DC48') {'Closed'} else {'Opened'}
        if ($city.interactions.doors.kswitch.state -ne $bridge -or
            $city.interactions.doors.spmove2.state -ne $bridge) { throw "$Id wrong jail bridge state" }
        foreach ($cell in 'cell01','cell02','cell03','cell04','cell24') {
            if ($city.interactions.doors[$cell].state -ne 'Opened') { throw "$Id closed $cell" }
        }
    }
    $crystals=[int](($j.items | Where-Object kind -eq 'INVITEM_Crystal').quantity)
    if ($expected.ContainsKey('Crystals') -and $crystals -ne $expected.Crystals) {
        throw "$Id expected $($expected.Crystals) Crystals and found $crystals"
    }
    $hasReveal=($j.items | Where-Object kind -eq 'INVITEM_Clarity').quantity -eq 1
    $expectsReveal=$index -ge [array]::IndexOf($ids,'DC71') -and $index -lt [array]::IndexOf($ids,'DC80')
    if ($hasReveal -ne $expectsReveal) { throw "$Id wrong Potion of Reveal state" }
    if ($Id -in 'DC63','DC77') {
        foreach ($kind in 'INVITEM_SkelKingSword','INVITEM_Invulnerable') {
            if (($j.items | Where-Object kind -eq $kind).quantity -ne 1) { throw "$Id missing the King's $kind" }
        }
        $coins=if ($Id -eq 'DC63') {25} else {50}
        if (($j.items | Where-Object kind -eq 'INVITEM_SilverCoins').quantity -ne $coins) { throw "$Id wrong silver coin reward" }
    }
    if ($Id -in 'DC80','DC81' -and 'fakdortp' -notin $city.gone) { throw "$Id expected the altar scene to end" }
    if ($Id -eq 'DC81') {
        $taken=@($city.vars | Where-Object { $_[0] -ceq 'DeadCity::Hammer::Taken' })
        if ($taken.Count -ne 1 -or $taken[0][1] -cne 'true' -or
            ($j.items | Where-Object kind -eq 'INVITEM_AzrielHammer').quantity -ne 1) {
            throw "$Id missing Azriel's Hammer"
        }
    }
    if ($Id -eq 'DC67') {
        if ($s.rope_climb.state.stage -cne 'Hanging') { throw "$Id expected a hanging save" }
    } elseif ($s.rope_climb) {
        throw "$Id expected to have finished the climb"
    }
    foreach ($fight in $defeats.Keys) {
        $finished=$index -ge [array]::IndexOf($ids,$fight)
        foreach ($guard in $defeats[$fight]) {
            if (($guard -in $city.gone) -ne $finished) { throw "$Id unexpected state for $guard" }
        }
    }
    if ($index -ge [array]::IndexOf($ids,'DC54') -and
        ($s.camera.following -ne $true -or $s.camera.flight)) { throw "$Id expected camera follow restored" }
    $king=@($city.characters | Where-Object name -eq 'Skelking')
    if (('skelking' -in $city.gone) -ne $won) { throw "$Id unexpected Skeleton King state" }
    $kingHP=if ($won) {0} else {$king.character.fight.stats[0]}
    [pscustomobject]@{
        File=$Path; Label=$Id; HP=$j.stats.stats[0]; XP=$j.stats.stats[4]; Crystals=$crystals
        KingHP=$kingHP; SHA256=(Get-FileHash -LiteralPath $Path).Hash
    }
}

function Assert-ApproachLogs($Stage, [string]$Directory, $Before, $After) {
    $id=$Stage.id
    $d=Join-Path $Directory 'kq8-artifacts/logs'
    $log=Join-Path $d 'viewer.log'
    if (!(Select-String -LiteralPath $log -Pattern 'RESULT: PASS' -Quiet) -or
        (Select-String -LiteralPath $log -Pattern 'test --command|test --console|test --at |god mode is on' -Quiet)) {
        throw "$id failed or used unexpected inputs"
    }
    if ($id -in 'DC67','DC70','DC73','DC75' -and
        !(Select-String -LiteralPath $log -Pattern 'test --aim-center .*through gameplay pixel.*rope is in hand: the click starts the climb' -Quiet)) {
        throw "$id missing the visible rope click"
    }
    $pickups=@{DC71=@('NoName51','NoName52','NoName53','NoName54'); DC63=@('NoName161','NoName160','NoName159'); DC77=@('NoName158','NoName157'); DC81=@('altar_a1')}
    if ($pickups.ContainsKey($id)) {
        foreach ($item in $pickups[$id]) {
            if (!(Select-String -LiteralPath $log -Pattern "test --aim $item .*through gameplay pixel.*hits $item first" -Quiet)) {
                throw "$id missing the visible pickup of $item"
            }
        }
    }
    if ($id -eq 'DC54' -and
        !(Select-String -LiteralPath $log -Pattern 'skingtp\.cs .*applied: handsOff false' -Quiet)) {
        throw "$id did not release the controls"
    }
    if ($id -eq 'DC80' -and (
        !(Select-String -LiteralPath "$d/items.log" -Pattern 'INVITEM_Clarity, slot used' -Quiet) -or
        !(Select-String -LiteralPath $log -Pattern 'fakdortp\.cs .*applied: handsOff false' -Quiet))) {
        throw "$id missing the revealed doorway and scene release"
    }
    foreach ($guard in $defeats[$id]) {
        if (!(Select-String -LiteralPath "$d/fight.log" -Pattern "${guard}: its death ended .*Connor gets its experience" -Quiet)) {
            throw "$id missing the defeat reward for $guard"
        }
        if ($id -ne 'DC55' -and
            !(Select-String -LiteralPath $log -Pattern "test --aim $guard .*through gameplay pixel.*aim pick meets character $guard " -Quiet)) {
            throw "$id missing the visible crossbow shot at $guard"
        }
    }
    if ($id -in 'DC59','DC60','DC61','DC62') {
        $startingHealth=if ($id -eq 'DC59') {800} else {$Before.KingHP}
        if ($After.KingHP -ge $startingHealth -or
            !(Select-String -LiteralPath "$d/fight.log" -Pattern "Skelking: hit by Connor, Projectile: .*health $startingHealth ->" -Quiet)) {
            throw "$id did not verify damage from the King's saved health"
        }
        if ($id -eq 'DC62' -and !(Select-String -LiteralPath "$d/fight.log" -Pattern 'Skelking: its death ended .*Connor gets its experience 20000' -Quiet)) {
            throw "$id missing the Skeleton King victory reward"
        }
    }
}

$first=[array]::IndexOf($ids,$From)
$last=[array]::IndexOf($ids,$Through)
if ($first -lt 1 -or $last -lt $first) { throw 'Choose an ordered range from -List' }
$install=(Resolve-Path -LiteralPath $Game).Path
$exe=(Resolve-Path -LiteralPath $Viewer).Path
$previous=Read-ApproachSlot (Resolve-Path -LiteralPath $Slot).Path $ids[$first-1]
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
    for ($n=$first; $n -le $last; $n++) {
        $stage=$stages[$n-1]
        $id=$stage.id
        $dir=Join-Path $root $id
        Invoke-Stage $stage $dir $previous.File
        $next=Read-ApproachSlot (Join-Path $dir 'slots/slot-2.json') $id
        Assert-ApproachLogs $stage $dir $previous $next
        if ((Get-FileHash -LiteralPath (Join-Path $dir 'slots/slot-1.json')).Hash -cne $previous.SHA256) {
            throw "$id received the wrong input save"
        }
        [pscustomobject]@{
            Stage=$id; InputSHA256=$previous.SHA256; Label=$next.Label; HP=$next.HP
            XP=$next.XP; Crystals=$next.Crystals; KingHP=$next.KingHP; File=$next.File; SHA256=$next.SHA256
        } | Export-Csv -Append -NoTypeInformation -LiteralPath "$root/verified.csv"
        Write-Host "Passed $id with $($next.HP) health"
        $previous=$next
    }
} catch {
    "Failed at $id. Last verified input $($previous.File). $($_.Exception.Message)" |
        Set-Content -LiteralPath "$root/failure.txt" -Encoding utf8NoBOM
    throw
} finally {
    $env:KQ8_TEST_REPLAY_CLOCK=$oldClock
    if ((Get-FileHash -LiteralPath $options).Hash -cne $optionsHash) { throw 'Game options changed during the replay' }
}
