#Requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From='IceWorldGriffinSceneNormal',
    [Parameter(ParameterSetName='Replay')][string]$Through,
    [Parameter(ParameterSetName='Replay')][switch]$Fast,
    [switch]$ArmedGuard,
    [switch]$HenchmanReload
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

$arrival=@{replay=@{id='IceWorldArrivalPlatformNormal'};expect=@{
    world='IceWorld';position=@(308600,306850,17265)
    vars=@{barren=@{'Barren::VentPipe::Capped01'='1';'Barren::VentPipe::Capped02'='1'}}
}}
$fixtures=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'stages.jsonl') |
    ForEach-Object { $_ | ConvertFrom-Json -AsHashtable }
if ($ArmedGuard -and $HenchmanReload) { throw 'Choose one alternate replay' }
if ($HenchmanReload) {
    $arrival=$fixtures | Where-Object { $_.replay.id -ceq 'IceWorldFourthMaskSceneNormal' }
    $fixtures=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'henchman-reload.jsonl') |
        ForEach-Object { $_ | ConvertFrom-Json -AsHashtable }
    if (!$PSBoundParameters.ContainsKey('From')) { $From=$fixtures[0].replay.id }
}
if ($ArmedGuard) {
    $arrival=$fixtures | Where-Object { $_.replay.id -ceq 'IceWorldCastleJailOrderedNormal' }
    $fixtures=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'armed-guard.jsonl') |
        ForEach-Object { $_ | ConvertFrom-Json -AsHashtable }
    if (!$PSBoundParameters.ContainsKey('From')) { $From=$fixtures[0].replay.id }
}
$legs=@($arrival)+@($fixtures)
$ids=@($legs | ForEach-Object { $_.replay.id })
if (($ids | Select-Object -Unique).Count -ne $ids.Count) { throw 'Duplicate Ice World checkpoint' }
foreach ($leg in $fixtures) { $null=Test-StageInputs $leg.replay -AllowStationary }
if ($List) { $ids[1..($ids.Count-1)]; return }

function Read-IceCheckpoint([string]$Path, $Leg) {
    $s=Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $id=$Leg.replay.id
    $expected=$Leg.expect
    $j=$s.journey
    if ($s.label -cne $id -or $s.world -cne $expected.world -or $j.combat_level -ne 1 -or
        $j.god_mode -ne $false -or $j.ai_off -ne $false -or $j.stats.stats[0] -le 0 -or
        $s.connor_dying -or $s.combat_death -or $s.conversation.hands_off -or !$s.camera.following) {
        throw "$id expected a living Normal save in $($expected.world) with controls enabled"
    }
    if ($null -ne $expected.health -and $j.stats.stats[0] -ne $expected.health) {
        throw "$id expected $($expected.health) health, got $($j.stats.stats[0])"
    }
    if ($expected.Contains('xp') -and $j.stats.stats[4] -ne $expected.xp) {
        throw "$id expected $($expected.xp) experience, got $($j.stats.stats[4])"
    }
    if ($expected.rope -and $s.rope_place.settings.status -cne $expected.rope) {
        throw "$id expected the rope available at $($expected.rope)"
    }
    if ($expected.Contains('weapon_set') -and $s.weapon_state.weapon_set -cne $expected.weapon_set) {
        throw "$id unexpected equipped movement list"
    }
    for ($axis=0;$axis -lt 3;$axis++) {
        if ([math]::Abs($s.position[$axis]-$expected.position[$axis]) -gt 500) {
            throw "$id saved outside its expected position ($($s.position -join ','))"
        }
    }
    foreach ($kind in $expected.items.Keys) {
        $quantity=($j.items | Where-Object kind -ceq $kind | Measure-Object quantity -Sum).Sum
        if ([int]$quantity -ne $expected.items[$kind]) { throw "$id unexpected quantity of $kind" }
    }
    foreach ($region in $expected.vars.Keys) {
        foreach ($name in $expected.vars[$region].Keys) {
            $value=$expected.vars[$region][$name]
            if (@($s.kept[$region].vars | Where-Object { $_[0] -ceq $name -and $_[1] -ceq $value }).Count -ne 1) {
                throw "$id did not retain $name = $value"
            }
        }
    }
    foreach ($region in $expected.gone.Keys) {
        foreach ($name in $expected.gone[$region]) {
            if ($name -cnotin $s.kept[$region].gone) { throw "$id expected $name to stay gone" }
        }
    }
    foreach ($region in $expected.doors.Keys) {
        foreach ($name in $expected.doors[$region].Keys) {
            if ($s.kept[$region].interactions.doors[$name].state -cne $expected.doors[$region][$name]) {
                throw "$id did not retain the $name door state"
            }
        }
    }
    [pscustomobject]@{File=$Path;Save=$s;SHA256=(Get-FileHash -LiteralPath $Path).Hash}
}

$first=[array]::IndexOf($ids,$From)
$last=if ($Through) {[array]::IndexOf($ids,$Through)} else {$ids.Count-1}
if ($first -lt 1 -or $last -lt $first) { throw 'Choose an ordered range from -List' }
$install=(Resolve-Path -LiteralPath $Game).Path
$exe=(Resolve-Path -LiteralPath $Viewer).Path
$previous=Read-IceCheckpoint (Resolve-Path -LiteralPath $Slot).Path $legs[$first-1]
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
    for ($index=$first;$index -le $last;$index++) {
        $leg=$legs[$index]
        $id=$ids[$index]
        $dir=Join-Path $root $id
        Invoke-Stage $leg.replay $dir $previous.File
        $next=Read-IceCheckpoint (Join-Path $dir 'slots/slot-2.json') $leg
        $log=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/viewer.log') -Raw
        $run=Get-Content -LiteralPath (Join-Path $dir 'run.out') -Raw
        if ((Test-ReplayDeath $log) -or $run -notmatch '(?m)^RESULT: PASS' -or
            (Get-FileHash -LiteralPath (Join-Path $dir 'slots/slot-1.json')).Hash -cne $previous.SHA256) {
            throw "$id missing the successful replay from the preceding save"
        }
        foreach ($name in $leg.visible_click) {
            $target=[regex]::Escape($name)
            if ($log -notmatch "(?m)^update \d+: test --aim(?: $target |\-center ).*through gameplay pixel .*hits $target first") {
                throw "$id missing a visible click on $name"
            }
        }
        if ($id -ceq 'IceWorldTowerReserveLootNormal') {
            foreach ($kind in 'SacredWater','Strength') {
                if ($log -notmatch "(?m)^items: update \d+: click NoName\d+ \(INVITEM_$kind x1\).*IN REACH: picked up") {
                    throw "$id did not pick up $kind"
                }
            }
        }
        if ($id -ceq 'IceWorldTowerDragonNormal') {
            $fight=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/fight.log') -Raw
            foreach ($head in 'dragrhed','draglhed') {
                if ($fight -notmatch "(?m)^update \d+: ${head}: hit by Connor, Fire: .*below 0: it dies" -or
                    $fight -notmatch "(?m)^update \d+: ${head}: Dragon head Die: Fire, .*permanently defeated") {
                    throw "$id missing the Flame Sword defeat of $head"
                }
            }
            if (!$log.Contains('walk-route landed') -or !$log.Contains('Dragon body death: applied: dragwall deleted')) {
                throw "$id missing the cave landing or removal of the route's wall"
            }
        }
        if ($id -ceq 'IceWorldTempleEntryNormal' -and (
            !$log.Contains('world change: Snowexit -> temple1 (portal portal4)') -or
            !$log.Contains('movie: w32mdl_1.dll finished after 255 intervals, 237 decoded pictures'))) {
            throw "$id missing the completed Temple 1 entrance movie and portal transition"
        }
        $shot=$leg.upper_shot ?? $leg.visible_hit
        if ($shot) {
            $fight=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/fight.log') -Raw
            $target=[regex]::Escape($shot)
            $height=if ($leg.upper_shot) {'upper part .*'} else {''}
            if ($fight -notmatch "(?m)^update \d+: Connor: test --aim $target .*through gameplay pixel .*$($height)shot click at (?:character|object) $target " -or
                $fight -notmatch "(?m)^update \d+: Connor: bolt\d+ update \d+: touches (?:object )?$target ") {
                throw "$id missing a visible shot that reached $shot"
            }
        }
        if ($leg.visible_swing) {
            $fight=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/fight.log') -Raw
            $target=[regex]::Escape($leg.visible_swing)
            if ($fight -notmatch "(?m)^update \d+: Connor: test --aim $target .*through gameplay pixel .*swing .*: $target picked, " -or
                $fight -notmatch "(?m)^update \d+: ${target}: hit by Connor, Normal: .*below 0: it dies") {
                throw "$id missing a visible melee victory over $($leg.visible_swing)"
            }
        }
        [pscustomobject]@{
            Stage=$id; InputSHA256=$previous.SHA256; World=$next.Save.world
            HP=$next.Save.journey.stats.stats[0]; XP=$next.Save.journey.stats.stats[4]
            File=$next.File; SHA256=$next.SHA256
        } | Export-Csv -Append -NoTypeInformation -LiteralPath (Join-Path $root 'verified.csv')
        Write-Host "Passed $id with $($next.Save.journey.stats.stats[0]) health"
        $previous=$next
    }
} finally {
    $env:KQ8_TEST_REPLAY_CLOCK=$oldClock
    if ((Get-FileHash -LiteralPath $options).Hash -cne $optionsHash) { throw 'Game options changed during the replay' }
}
