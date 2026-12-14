#Requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From='BarrenWestCrystalsNormal',
    [Parameter(ParameterSetName='Replay')][string]$Through,
    [Parameter(ParameterSetName='Replay')][switch]$Fast
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

$arrival=@{replay=@{id='BarrenArrivalReloadNormal'};expect=@{
    position=@(183000,95500,1277);items=@{INVITEM_BlackDiamond=1;INVITEM_Crystal=0}
}}
$fixtures=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'stages.jsonl') |
    ForEach-Object { $_ | ConvertFrom-Json -AsHashtable }
$legs=@($arrival)+@($fixtures)
$ids=@($legs | ForEach-Object { $_.replay.id })
if (($ids | Select-Object -Unique).Count -ne $ids.Count) { throw 'Duplicate Barren checkpoint' }
foreach ($leg in $fixtures) { $null=Test-StageInputs $leg.replay -AllowStationary }
if ($List) { $ids[1..($ids.Count-1)]; return }

function Read-BarrenSlot([string]$Path,[int]$Index) {
    $s=Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $id=$ids[$Index]
    $expected=$legs[$Index].expect
    $world=$expected.world ?? 'Barren'
    $j=$s.journey
    if ($s.label -cne $id -or $s.world -cne $world -or $j.combat_level -ne 1 -or
        $j.god_mode -ne $false -or $j.ai_off -ne $false -or $j.stats.stats[0] -le 0 -or
        $s.connor_dying -or $s.combat_death -or $s.conversation.hands_off) {
        throw "$id expected a living Normal save in $world with controls enabled"
    }
    if ($expected.choice) {
        $choice=$s.choice.state
        if ($s.camera.following -or $choice.list.script -cne $expected.choice.script -or
            $choice.made -ne $false -or $choice.circle.Count -ne $expected.choice.points) {
            throw "$id expected the unresolved $($expected.choice.script) choice"
        }
    } elseif (!$s.camera.following) {
        throw "$id expected the camera to follow Connor"
    }
    if ($null -ne $expected.health -and $j.stats.stats[0] -ne $expected.health) {
        throw "$id expected $($expected.health) health, got $($j.stats.stats[0])"
    }
    if ($j.map_marks.sage_gnome -ne $true -or !$j.map_marks.teleport_earned[4] -or
        @($s.kept.gnome.vars | Where-Object { $_[0] -ceq 'Gnome::Sage::Met' -and $_[1] -ceq '2' }).Count -ne 1 -or
        [int]($j.items | Where-Object kind -ceq 'INVITEM_CrystalPyramid').quantity -ne 1) {
        throw "$id lost the prior Gnome quest state"
    }
    if ($expected.position) {
        for ($axis=0;$axis -lt 3;$axis++) {
            if ([math]::Abs($s.position[$axis]-$expected.position[$axis]) -gt 500) {
                throw "$id saved outside its expected position ($($s.position -join ','))"
            }
        }
    }
    foreach ($kind in $expected.items.Keys) {
        $quantity=($j.items | Where-Object kind -ceq $kind |
            Measure-Object -Property quantity -Sum).Sum
        if ([int]$quantity -ne $expected.items[$kind]) {
            throw "$id expected $($expected.items[$kind]) $kind, got $([int]$quantity)"
        }
    }
    foreach ($name in $expected.vars.Keys) {
        if (@($s.kept.barren.vars | Where-Object { $_[0] -ceq $name -and $_[1] -ceq $expected.vars[$name] }).Count -ne 1) {
            throw "$id did not retain $name"
        }
    }
    foreach ($name in $expected.doors.Keys) {
        if ($s.kept.barren.interactions.doors[$name].state -cne $expected.doors[$name]) {
            throw "$id did not retain the $name door state"
        }
    }
    foreach ($name in $expected.gone) {
        if ($name -cnotin $s.kept.barren.gone) { throw "$id expected $name to stay gone" }
    }
    if ($expected.dying -and @($s.kept.barren.characters | Where-Object {
        $_.name -ceq $expected.dying -and $_.character.state -ceq 'Die'
    }).Count -ne 1) {
        throw "$id expected the saved death animation for $($expected.dying)"
    }
    if ($expected.tile) {
        $tile=$s.secondary_tile
        if ($tile.kind -cne 'Barren' -or $tile.sequence.previous -ne $expected.tile.prime -or
            $tile.sequence.revealed -ne $expected.tile.revealed -or $tile.solved -ne $expected.tile.solved -or
            $tile.sequence.valid -ne ($null -ne $expected.tile.prime)) {
            throw "$id did not retain the expected Barren tile sequence"
        }
        if ($expected.tile.motion) {
            if ($tile.stage.Jumping.motion -cne $expected.tile.motion -or
                $tile.pose.phase -le 0 -or $tile.pose.phase -ge 1) {
                throw "$id expected an in-progress tile jump"
            }
        } elseif ($tile.stage -cne 'Keys') {
            throw "$id expected the tile controller ready for input"
        }
    }
    if ($expected.tile_exited -and $null -ne $s.secondary_tile) {
        throw "$id still has a tile controller after leaving the floor"
    }
    if ($expected.rope -and $s.rope_place.settings.status -cne $expected.rope) {
        throw "$id expected the rope available at $($expected.rope)"
    }
    [pscustomobject]@{File=$Path;Save=$s;SHA256=(Get-FileHash -LiteralPath $Path).Hash}
}

$first=[array]::IndexOf($ids,$From)
$last=if ($Through) {[array]::IndexOf($ids,$Through)} else {$ids.Count-1}
if ($first -lt 1 -or $last -lt $first) { throw 'Choose an ordered range from -List' }
$install=(Resolve-Path -LiteralPath $Game).Path
$exe=(Resolve-Path -LiteralPath $Viewer).Path
$previous=Read-BarrenSlot (Resolve-Path -LiteralPath $Slot).Path ($first-1)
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
        $next=Read-BarrenSlot (Join-Path $dir 'slots/slot-2.json') $index
        $log=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/viewer.log') -Raw
        $run=Get-Content -LiteralPath (Join-Path $dir 'run.out') -Raw
        if ((Test-ReplayDeath $log) -or $run -notmatch '(?m)^RESULT: PASS' -or
            (Get-FileHash -LiteralPath (Join-Path $dir 'slots/slot-1.json')).Hash -cne $previous.SHA256) {
            throw "$id missing the successful replay from the preceding save"
        }
        foreach ($name in $leg.visible_click) {
            $target=[regex]::Escape($name)
            if ($log -notmatch "(?m)^update \d+: test --aim $target .*through gameplay pixel .*hits $target first") {
                throw "$id missing a visible click on $name"
            }
        }
        if ($leg.visible_shot) {
            $fight=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/fight.log') -Raw
            foreach ($name in $leg.visible_shot) {
                $target=[regex]::Escape($name)
                if ($fight -notmatch "(?m)^update \d+: Connor: test --aim $target .*through gameplay pixel .*shot click at object $target " -or
                    $fight -notmatch "(?m)^update \d+: Connor: bolt\d+ update \d+: touches object $target ") {
                    throw "$id missing a visible shot that reached $name"
                }
            }
        }
        $resumeMotion=$legs[($index-1)].expect.tile.motion
        if ($resumeMotion) {
            $motion=[regex]::Escape($resumeMotion)
            $movement=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/connor.log') -Raw
            if ($movement -notmatch ('secondary tile Barren: restored Jumping .*motion: "'+$motion+'"') -or
                $movement -notmatch "secondary tile Barren: landed $motion at update " -or
                $log -match 'enters Barren tile controller') {
                throw "$id did not resume the saved Barren jump"
            }
        }
        $resumeChoice=$legs[($index-1)].expect.choice
        if ($resumeChoice) {
            $movement=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/connor.log') -Raw
            $script=[regex]::Escape($resumeChoice.script)
            if ($movement -notmatch "(?m)^Choice restored: $script, made false, cached $($resumeChoice.points) points" -or
                $movement -notmatch "(?m)^connor update \d+: forward key: chooses $($resumeChoice.selection) .*; $script gets DoChoice $($resumeChoice.selection)") {
                throw "$id did not resume and select the saved Barren choice"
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
