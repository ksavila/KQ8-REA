#Requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From='GnomeFirstRockNormal',
    [Parameter(ParameterSetName='Replay')][string]$Through='GnomeFirstDoorCrossedNormal',
    [Parameter(ParameterSetName='Replay')][switch]$Fast
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

$start=@{replay=@{id='SwampGnomeArrivalNormal'};expect=@{xp=148375;level=18;items=@{INVITEM_Rock=0}}}
$legs=@($start)+@(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'stages.jsonl') |
    ForEach-Object { $_ | ConvertFrom-Json -AsHashtable })
$ids=@($legs | ForEach-Object { $_.replay.id })
foreach ($leg in $legs[1..($legs.Count-1)]) {
    $id=Test-StageInputs $leg.replay -AllowStationary
    if ($id -cne $leg.replay.id) { throw "Invalid replay label $id" }
}
if (($ids | Select-Object -Unique).Count -ne $ids.Count) { throw 'Duplicate Gnome checkpoint' }
if ($List) { $ids[1..($ids.Count-1)]; return }

function Assert-RocksOnPlate($Save,[string]$Label,[string]$Name,[int]$Count) {
    $plate=@($Save.traps.states | Where-Object name -ceq $Name)
    if ($plate.Count -ne 1) { throw "$Label expected one trap named $Name" }
    $rocks=@($Save.items | Where-Object {
        $_.kind -ceq 'INVITEM_Rock' -and $_.place.World -and $_.name -cin $plate[0].inside
    })
    if ($rocks.Count -ne $Count) { throw "$Label expected $Count world Rock(s) on $Name" }
}

function Find-WorldRockAt($Save,$Position) {
    $Save.items | Where-Object {
        $p=$_.place.World.position
        $_.kind -ceq 'INVITEM_Rock' -and $p.Count -eq 3 -and
        [math]::Abs($p[0]-$Position[0]) -lt 1 -and
        [math]::Abs($p[1]-$Position[1]) -lt 1 -and
        [math]::Abs($p[2]-$Position[2]) -lt 1
    }
}

function Read-GnomeSlot([string]$Path,[int]$Index) {
    $s=Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $j=$s.journey
    $id=$ids[$Index]
    $expected=$legs[$Index].expect
    $world=$expected.world ?? 'Gnome'
    if ($s.label -cne $id -or $s.world -cne $world -or $s.connor_dying -ne $false -or
        $s.combat_death -or $j.combat_level -ne 1 -or $j.god_mode -ne $false -or $j.ai_off -ne $false -or
        $j.stats.stats[0] -le 0 -or $j.stats.level -ne $expected.level -or $j.stats.stats[4] -ne $expected.xp -or
        $s.conversation.hands_off -or !$s.camera.following) {
        throw "$id expected a living Normal save with $($expected.xp) experience and control restored"
    }
    if (@($s.kept.swamp.vars | Where-Object { $_[0] -ceq 'Swamp::Tower::poisonOff' -and $_[1] -ceq '1' }).Count -ne 1) {
        throw "$id did not retain the prior Swamp quest result"
    }
    if ($expected.barren_mark -and ($j.map_marks.sage_gnome -ne $true -or
        $j.map_marks.visited[4] -ne $true -or $j.map_marks.teleport_earned[4] -ne $true)) {
        throw "$id did not retain the Barren map mark from Sage"
    }
    if ($expected.on_gnome_pad -and ($j.map_marks.teleport_earned[3] -ne $true -or
        @($s.traps.states | Where-Object {
            $_.name -ceq 'gnometeleport' -and !$_.gone -and 'Connor' -cin $_.inside
        }).Count -ne 1)) {
        throw "$id expected Connor on the earned Gnome teleporter pad"
    }
    if ($expected.position) {
        for ($axis=0;$axis -lt 3;$axis++) {
            if ([math]::Abs($s.position[$axis]-$expected.position[$axis]) -gt 500) {
                throw "$id saved outside its expected position ($($s.position -join ','))"
            }
        }
    }
    foreach ($kind in $expected.items.Keys) {
        $quantity=[int]($j.items | Where-Object kind -ceq $kind).quantity
        if ($quantity -ne $expected.items[$kind]) { throw "$id unexpected quantity of $kind" }
    }
    foreach ($name in $expected.gone) {
        if ($name -cnotin $s.kept.gnome.gone) { throw "$id expected $name to stay gone" }
    }
    foreach ($name in $expected.vars.Keys) {
        if (@($s.kept.gnome.vars | Where-Object { $_[0] -ceq $name -and $_[1] -ceq $expected.vars[$name] }).Count -ne 1) {
            throw "$id did not retain $name"
        }
    }
    if ($expected.dying -and @($s.kept.gnome.characters | Where-Object {
        $_.name -ceq $expected.dying -and $_.character.state -ceq 'Die'
    }).Count -ne 1) {
        throw "$id expected the saved death animation for $($expected.dying)"
    }
    foreach ($name in $expected.enemy_health.Keys) {
        $enemy=@($s.kept.gnome.characters | Where-Object name -ceq $name)
        if ($enemy.Count -ne 1 -or $enemy[0].character.fight.stats[0] -ne $expected.enemy_health[$name]) {
            throw "$id expected $name to have $($expected.enemy_health[$name]) health"
        }
    }
    if ($expected.first_plate) {
        Assert-RocksOnPlate $s $id 'triptrp1.kq' 1
        $doors=$s.kept.gnome.interactions.doors
        if ($doors.door01a.state -cne 'Opened' -or $doors.door01b.state -cne 'Opened') {
            throw "$id expected both leaves to stay open"
        }
    }
    foreach ($name in $expected.plates.Keys) {
        Assert-RocksOnPlate $s $id $name $expected.plates[$name]
    }
    foreach ($placement in $expected.rock_positions) {
        if (@(Find-WorldRockAt $s $placement).Count -ne 1) {
            throw "$id expected one retained Rock at $($placement -join ',')"
        }
    }
    foreach ($name in $expected.open_doors) {
        if ($s.kept.gnome.interactions.doors[$name].state -cne 'Opened') {
            throw "$id expected door $name to stay open"
        }
    }
    if ($expected.rope_status -and $s.rope_place.settings.status -cne $expected.rope_status) {
        throw "$id expected rope status $($expected.rope_status)"
    }
    if ($expected.boulder_position) {
        $boulder=$s.kept.gnome.prop_placements.boulder.position
        if ($boulder.Count -ne 3) { throw "$id expected the saved boulder placement" }
        for ($axis=0;$axis -lt 3;$axis++) {
            if ([math]::Abs($boulder[$axis]-$expected.boulder_position[$axis]) -gt 1) {
                throw "$id saved the boulder outside its expected position"
            }
        }
    }
    foreach ($name in $expected.hidden) {
        if ($s.kept.gnome.interactions.visibility[$name] -ne $true) {
            throw "$id expected $name to stay hidden"
        }
    }
    [pscustomobject]@{File=$Path; Save=$s; SHA256=(Get-FileHash -LiteralPath $Path).Hash}
}

$first=[array]::IndexOf($ids,$From)
$last=[array]::IndexOf($ids,$Through)
if ($first -lt 1 -or $last -lt $first) { throw 'Choose an ordered range from -List' }
$install=(Resolve-Path -LiteralPath $Game).Path
$exe=(Resolve-Path -LiteralPath $Viewer).Path
$previous=Read-GnomeSlot (Resolve-Path -LiteralPath $Slot).Path ($first-1)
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
    for ($i=$first;$i -le $last;$i++) {
        $leg=$legs[$i]
        $id=$ids[$i]
        $clicks=@($leg.visible_click) | Where-Object { $_ }
        if ($leg.rock_position) {
            $rock=@(Find-WorldRockAt $previous.Save $leg.rock_position)
            if ($rock.Count -ne 1) { throw "$id expected one Rock at the saved world placement" }
            $clicks=@($rock[0].name)
            $leg.replay.route.landmarks[-1].aim=$rock[0].name
        }
        $null=Test-StageInputs $leg.replay -AllowStationary
        $dir=Join-Path $root $id
        Invoke-Stage $leg.replay $dir $previous.File
        $next=Read-GnomeSlot (Join-Path $dir 'slots/slot-2.json') $i
        $log=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/viewer.log') -Raw
        $run=Get-Content -LiteralPath (Join-Path $dir 'run.out') -Raw
        if ((Test-ReplayDeath $log) -or $run -notmatch '(?m)^RESULT: PASS') {
            throw "$id missing the expected live replay evidence"
        }
        if ($leg.expect.world -ceq 'Barren' -and $previous.Save.world -ceq 'Gnome') {
            $map=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/map.log') -Raw
            if ($map -notmatch 'the Go button lights \(map index Some\(4\) shown, on the pad true' -or
                $map -notmatch 'the Go button: runs Gnomtele.cs with \$1 = bartele.kq' -or
                $map -notmatch '== world change: Gnome -> Barren \(portal ') {
                throw "$id missing the earned Gnome-to-Barren map transfer"
            }
        }
        foreach ($click in $clicks) {
            $target=[regex]::Escape([string]$click)
            if ($log -notmatch "(?m)^update \d+: test --aim $target .*through gameplay pixel .*hits $target first") {
                throw "$id missing a visible click on $click"
            }
        }
        if ($leg.expect.healed -and
            $next.Save.journey.stats.stats[0]-$previous.Save.journey.stats.stats[0] -ne $leg.expect.healed) {
            throw "$id did not recover the expected health through the inventory"
        }
        foreach ($point in $leg.replay.route.landmarks | Where-Object ranged) {
            $target=[regex]::Escape($point.fight)
            $fight=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/fight.log') -Raw
            if ($log -notmatch "(?m)^update \d+: test --aim $target .*through gameplay pixel .*aim pick meets character $target " -or
                $fight -notmatch "(?m)^update \d+: ${target}: hit by Connor, Projectile:") {
                throw "$id missing a visible ranged hit on $($point.fight)"
            }
        }
        if ((Get-FileHash -LiteralPath (Join-Path $dir 'slots/slot-1.json')).Hash -cne $previous.SHA256) {
            throw "$id did not load the preceding save"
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
