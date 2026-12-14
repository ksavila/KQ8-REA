#Requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From='SwampSupply',
    [Parameter(ParameterSetName='Replay')][string]$Through='SwampWispEastRing',
    [Parameter(ParameterSetName='Replay')][switch]$Fast
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

$start=@{
    replay=@{id='SwampReload'}
    expect=@{level=14; xp=39290; removed=@(); secret=$false; items=@{
        INVITEM_Mushroom=0; INVITEM_ChainMailGloves=0; INVITEM_HearingHorn=0
    }}
}
$legs=@($start) + @(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'swamp-horn.jsonl') |
    ForEach-Object { $_ | ConvertFrom-Json -AsHashtable })
$ids=@($legs | ForEach-Object { $_.replay.id })
foreach ($leg in $legs[1..($legs.Count-1)]) {
    $id=Test-StageInputs $leg.replay -AllowStationary
    if ($id -cne $leg.replay.id) { throw "Invalid replay label $id" }
}
if (($ids | Select-Object -Unique).Count -ne $ids.Count) { throw 'Duplicate Swamp checkpoint' }
if ($List) { $ids[1..($ids.Count-1)]; return }

$visibleClicks=@{
    SwampWeedSecret='Whsprweeds'
    SwampWispsMet='Wisp1'
    SwampWispsSecretTold='Wisp1'
    SwampWispsFlowerReady='Wisp1'
    SwampPoisonProtected='flower1'
    SwampShortBowEarnedNormal='skltnbow'
    SwampGateOpenedNormal='switch01'
    SwampPlateDisabledNormal='clicker2'
    SwampSecondMaskPieceNormal='Chest1'
    SwampHandTileDoorOpen='Rtswdoor'
    SwampLadleChestOpenNormal='fienchst'
    SwampGoldenLadleEarnedNormal='fienchst'
    SwampLadleWestTileReturn='fienlvr.01'
    SwampPoisonClearedNormal='kettle'
}

function Read-SwampSlot([string]$Path, [int]$Index, [switch]$InputSlot) {
    $s=Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $j=$s.journey
    $id=$ids[$Index]
    $expected=$legs[$Index].expect
    $world=$expected.world ?? 'Swamp'
    if ($s.label -cne $id -or $s.world -cne $world -or $s.connor_dying -ne $false -or
        $s.combat_death -or $j.combat_level -ne 1 -or $j.god_mode -ne $false -or $j.ai_off -ne $false -or
        $j.stats.stats[0] -le 0 -or $j.stats.level -ne $expected.level -or $j.stats.stats[4] -ne $expected.xp) {
        throw "$id expected a living Normal save with $($expected.xp) experience"
    }
    if ($expected.full_health -and $j.stats.stats[0] -ne ($j.stats.level * 10)) {
        throw "$id did not have full health"
    }
    if ($expected.position) {
        for ($axis=0; $axis -lt 3; $axis++) {
            $tolerance=if ($axis -eq 2) {350} else {700}
            if ([math]::Abs($s.position[$axis]-$expected.position[$axis]) -gt $tolerance) {
                throw "$id saved in the wrong place ($($s.position -join ','))"
            }
        }
    }
    foreach ($kind in $expected.items.Keys) {
        $quantity=[int]($j.items | Where-Object kind -ceq $kind).quantity
        if ($quantity -ne $expected.items[$kind]) { throw "$id unexpected quantity of $kind" }
    }
    if ($expected.rope_status -and $s.rope_place.settings.status -cne $expected.rope_status) {
        throw "$id did not finish in the expected rope position"
    }
    if ($expected.Contains('tile_active') -and
        ($s.secondary_tile.kind -ceq 'Swamp') -ne $expected.tile_active) {
        throw "$id saved with the wrong Swamp tile controller state"
    }
    $ranged=if ($expected.items.INVITEM_ShortBow) {'INVITEM_ShortBow'} else {'INVITEM_AzrielHammer'}
    foreach ($kind in $ranged,'INVITEM_SkelKingSword','INVITEM_Mask1') {
        if ([int]($j.items | Where-Object kind -ceq $kind).quantity -ne 1) { throw "$id is missing $kind" }
    }
    $swamp=$s.kept.swamp
    foreach ($object in 'boardup.01','boardup.02','slime1','slime2','slime7',
        'crvplant23','crvplant24','crvplant25','crvplant40','crvplant41','crvplant42','crvplant43','crvplant44',
        'swmpwich','switchclick','clicker2','platrap','henchman','fiend17','fiend18','slime3') {
        if (($object -in $swamp.gone) -ne ($object -in $expected.removed)) {
            throw "$id unexpected state of $object"
        }
    }
    if ($id -eq 'SwampProtectedCrossingPlantClear' -and
        @($swamp.characters | Where-Object { $_.name -ceq 'crvplant25' -and $_.character.state -ceq 'Die' }).Count -ne 1) {
        throw "$id expected the plant to be in its death animation at the save"
    }
    if ($id -eq 'SwampSecondMaskPieceNormal' -and (
        $swamp.interactions.doors.chest1.state -cne 'Opened' -or
        @($swamp.vars | Where-Object { $_[0] -ceq 'Swamp::Henchman::metConnor' -and $_[1] -ceq '1' }).Count -ne 1 -or
        @($swamp.characters | Where-Object { $_.name -ceq 'Henchman' -and $_.character.fight.stats[0] -gt 0 }).Count -ne 1)) {
        throw "$id expected the open chest and a live Henchman after the scene"
    }
    if ($id -eq 'SwampHenchmanLastPartNormal' -and
        @($swamp.characters | Where-Object { $_.name -ceq 'Henchman' -and $_.character.fight.stats[0] -in 1..60 }).Count -ne 1) {
        throw "$id did not retain the wounded Henchman"
    }
    if ($id -eq 'SwampHenchmanDefeatedNormal' -and
        @($s.items | Where-Object { $_.kind -ceq 'INVITEM_hmhand' -and $_.place.World }).Count -ne 1) {
        throw "$id expected one Hand reward in the world"
    }
    if ($id -eq 'SwampSouthFiendDefeatedNormal' -and
        @($swamp.characters | Where-Object { $_.name -ceq 'fiend18' -and $_.character.state -ceq 'Die' }).Count -ne 1) {
        throw "$id expected the defeated south Fiend's pending death animation"
    }
    if ($id -eq 'SwampLadlePursuingSlimeDefeated' -and
        @($swamp.characters | Where-Object { $_.name -ceq 'slime3' -and $_.character.state -ceq 'Die' }).Count -ne 1) {
        throw "$id expected the defeated Slime's pending death animation"
    }
    if ($expected.ladle_chains) {
        foreach ($number in 1,2) {
            if (@($swamp.vars | Where-Object { $_[0] -ceq "Swamp::Tile::PullChain$number" -and $_[1] -ceq '1' }).Count -ne 1) {
                throw "$id did not retain chain $number"
            }
        }
    }
    if ($id -eq 'SwampLadleChestOpenNormal' -and
        @($s.items | Where-Object { $_.kind -ceq 'INVITEM_Ladle' -and $_.place.World }).Count -ne 1) {
        throw "$id expected the Ladle to be inside the opened chest"
    }
    if ($expected.Contains('witch_health_max') -and $expected.witch_health_max -gt 0) {
        $witch=@($swamp.characters | Where-Object name -ceq 'Swmpwich')
        if ($witch.Count -ne 1 -or $witch[0].character.fight.stats[0] -gt $expected.witch_health_max) {
            throw "$id unexpected Witch health"
        }
    }
    $secret=@($swamp.vars | Where-Object { $_[0] -ceq 'Swamp::Whisps::GotSecret' -and $_[1] -cin 'true','1' }).Count -eq 1
    $gate=@($swamp.vars | Where-Object { $_[0] -ceq 'Swamp::Tower::gateOpen' -and $_[1] -cin 'true','1' }).Count -eq 1
    $bowTaken=@($swamp.vars | Where-Object { $_[0] -ceq 'Swamp::skltnbow::full' -and $_[1] -cin 'false','0' }).Count -eq 1
    if ($gate -ne [bool]$expected.gate_open -or $bowTaken -ne [bool]$expected.items.INVITEM_ShortBow) {
        throw "$id unexpected gate or Short Bow state"
    }
    $poisonCleared=@($swamp.vars | Where-Object { $_[0] -ceq 'Swamp::Tower::poisonOff' -and $_[1] -cin 'true','1' }).Count -eq 1
    if ($poisonCleared -ne [bool]$expected.poison_cleared) { throw "$id unexpected poison state" }
    $worldHorns=@($s.items | Where-Object { $_.kind -ceq 'INVITEM_HearingHorn' -and $_.place.World }).Count
    $expectedHorns=[int](!$expected.secret -and $expected.items.INVITEM_HearingHorn -eq 0)
    $speaking=[bool]$s.conversation.active
    $protected=[bool]($j.terrain_hazards.immunity -band 256)
    if ($secret -ne $expected.secret -or
        ((!$InputSlot -or $s.version -ge 3) -and $worldHorns -ne $expectedHorns) -or
        $protected -ne [bool]$expected.protected -or
        $speaking -ne [bool]$expected.wisp_dialogue -or
        ($speaking -and ($s.conversation.active.partner -cne 'Wisp1' -or $s.conversation.active.stage -cne 'Talking')) -or
        ($secret -and ($s.conversation.hands_off -or $s.camera.following -eq $speaking -or (!$speaking -and $s.camera.flight)))) {
        throw "$id unexpected Horn, secret or player control state"
    }
    foreach ($name in $expected.wisps.Keys) {
        $value=@($swamp.vars | Where-Object { $_[0] -ceq "Swamp::Whisps::$name" })
        if ($value.Count -ne 1 -or $value[0][1] -cne $expected.wisps[$name]) {
            throw "$id unexpected Wisp dialogue flag $name"
        }
    }
    [pscustomobject]@{File=$Path; Save=$s; SHA256=(Get-FileHash -LiteralPath $Path).Hash}
}

function Set-PickupNames($Leg, $Previous) {
    foreach ($point in $Leg.replay.route.landmarks) {
        if ($point.aim -cnotmatch '^NoName\d+$') { continue }
        $selector=$Leg.pickups[$point.aim]
        if (!$selector) { throw "$($Leg.replay.id) is missing a pickup selector" }
        $candidates=@($Previous.Save.items | Where-Object {
            $pos=$_.place.World.position
            $_.kind -ceq $selector.kind -and $pos.Count -eq 3 -and
            [math]::Abs($pos[0]-$selector.position[0]) -lt 1 -and
            [math]::Abs($pos[1]-$selector.position[1]) -lt 1 -and
            [math]::Abs($pos[2]-$selector.position[2]) -lt 1
        })
        if ($candidates.Count -ne 1) { throw "$($Leg.replay.id) cannot find one world item of kind $($selector.kind)" }
        # The route still has to hit the item with the ordinary visible click.
        $point.aim=$candidates[0].name
    }
}

$first=[array]::IndexOf($ids,$From)
$last=[array]::IndexOf($ids,$Through)
if ($first -lt 1 -or $last -lt $first) { throw 'Choose an ordered range from -List' }
$install=(Resolve-Path -LiteralPath $Game).Path
$exe=(Resolve-Path -LiteralPath $Viewer).Path
$previous=Read-SwampSlot (Resolve-Path -LiteralPath $Slot).Path ($first-1) -InputSlot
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
        $leg=$legs[$i]
        $id=$ids[$i]
        Set-PickupNames $leg $previous
        $null=Test-StageInputs $leg.replay -AllowStationary
        $dir=Join-Path $root $id
        Invoke-Stage $leg.replay $dir $previous.File
        $next=Read-SwampSlot (Join-Path $dir 'slots/slot-2.json') $i
        $run=Get-Content -LiteralPath (Join-Path $dir 'run.out') -Raw
        $log=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/viewer.log') -Raw
        $click=$visibleClicks[$id]
        if ((Test-ReplayDeath $log) -or $run -notmatch '(?m)^RESULT: PASS' -or
            ($click -and $log -notmatch "(?m)^update \d+: test --aim $click .*hits $click first")) {
            throw "$id missing live outcome in viewer log"
        }
        foreach ($point in $leg.replay.route.landmarks | Where-Object visible_melee) {
            $target=[regex]::Escape($point.fight)
            if ($log -notmatch "(?m)^update \d+: test --aim $target .*through gameplay pixel .*swing pick meets character $target ") {
                throw "$id missing a visible melee click on $($point.fight)"
            }
        }
        if ($id -in 'SwampWitchWallEdgeHammer','SwampWitchCoverVolley','SwampWitchCoverVolleyTwo','SwampWitchDefeatedNormal') {
            $fight=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/fight.log') -Raw
            if ($fight -notmatch '(?m)^update \d+: Swmpwich: hit by Connor, Projectile:' -or
                $next.Save.journey.stats.stats[0] -lt $previous.Save.journey.stats.stats[0]) {
                throw "$id expected a successful Hammer strike from cover"
            }
        }
        if ($id -eq 'SwampGateReloadInside' -and $log -notmatch '(?m)^walk-route at Walk through the reloaded open gate ') {
            throw "$id did not walk through the reloaded gate"
        }
        if ($id -eq 'SwampTowerSecondFloorNormal' -and (
            $log -notmatch '(?m)^walk-route running jump requested ' -or
            $next.Save.journey.stats.stats[0] -ne $previous.Save.journey.stats.stats[0])) {
            throw "$id did not jump the middle arrow lane without losing health"
        }
        if ($id -eq 'SwampPlateDisabledNormal') {
            $fight=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/fight.log') -Raw
            if ($fight -notmatch '(?m)^update \d+: Connor: bolt\d+ .*touches object clicker2 .*Projectile' -or
                $log -notmatch '(?m)^traps: update \d+: plate\.cs line \d+: applied: platrap deleted:') {
                throw "$id did not disable the plate with a real Bow hit"
            }
        }
        if ($id -eq 'SwampChestApproachNormal' -and (
            $log -notmatch '(?m)^walk-route at cross dropped plate ' -or
            $next.Save.journey.stats.stats[0] -ne $previous.Save.journey.stats.stats[0])) {
            throw "$id failed to cross the reloaded plate or lost health reaching the chest"
        }
        if ($id -eq 'SwampSecondMaskPieceNormal' -and
            $log -notmatch '(?m)^traps: update \d+: chest1\.cs line \d+: applied: handsOff false:') {
            throw "$id did not return control after the chest scene"
        }
        if ($id -in 'SwampHenchmanLastPartNormal','SwampHenchmanDefeatedNormal') {
            $fight=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/fight.log') -Raw
            if ($fight -notmatch '(?m)^update \d+: Henchman: hit by Connor, Normal:' -or
                $fight -match '(?m)^update \d+: Connor: hit by Henchman, Normal:') {
                throw "$id did not land sword hits while avoiding the guard's attacks"
            }
        }
        if ($id -eq 'SwampHenchmanHandEarnedNormal') {
            $hand=$leg.replay.route.landmarks | Where-Object aim | Select-Object -ExpandProperty aim
            if ($log -notmatch ("(?m)^update \d+: test --aim {0} .*through gameplay pixel .*hits {0} first" -f [regex]::Escape($hand))) {
                throw "$id did not pick up the visible Hand"
            }
        }
        if ($leg.expect.rope_climb -and (
            $log -notmatch '(?m)^update \d+: test --aim-center .*through gameplay pixel .*the click starts the climb' -or
            $log -notmatch '(?m)^rope: update \d+: rope state: gravity on;.*the camera follows' -or
            $next.Save.journey.stats.stats[0] -ne $previous.Save.journey.stats.stats[0])) {
            throw "$id did not complete the normal rope climb without damage"
        }
        if ($id -eq 'SwampHandTileDoorOpen') {
            $items=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/items.log') -Raw
            if ($items -notmatch '(?m)^update \d+: world click with \S+ \(INVITEM_hmhand\) in hand: accepted:') {
                throw "$id did not use the Hand through the normal inventory control"
            }
        }
        if ($id -in 'SwampFiendTileCrossingComplete','SwampLadleEastTileReturn') {
            $landed=[regex]::Matches($log,'(?m)^walk-route: Swamp (?:Tile2|tile) accepted (tile-?\d+) ')
            $order=@($landed | ForEach-Object { $_.Groups[1].Value }) -join ','
            $expectedOrder=@($leg.replay.route.landmarks.name) -join ','
            $exitScript=if ($id -eq 'SwampFiendTileCrossingComplete') {'fiendoor'} else {'swdoor'}
            if ($order -cne $expectedOrder -or $log -notmatch
                "(?m)^traps: update \d+: $exitScript\.cs line \d+: applied: handsOff false:") {
                throw "$id did not jump the full tile route and regain control"
            }
        }
        if ($id -eq 'SwampLadleBothChainsNormal') {
            foreach ($chain in 'pulchin.01','pulchin.02') {
                $target=[regex]::Escape($chain)
                if ($log -notmatch "(?m)^update \d+: test --aim $target .*hits $target first") {
                    throw "$id missing a player-visible click on $chain"
                }
            }
        }
        if ($id -eq 'SwampGoldenLadleEarnedNormal') {
            $items=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/items.log') -Raw
            if ($items -notmatch '(?m)^update \d+: chest fienchst: 2nd click: .*INVITEM_Ladle 0 -> 1') {
                throw "$id did not pick up the Ladle through the open chest"
            }
        }
        if ($id -eq 'SwampPoisonClearedNormal') {
            $items=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/items.log') -Raw
            if ($items -notmatch '(?m)^update \d+: world click with \S+ \(INVITEM_Ladle\) in hand: accepted:' -or
                $log -notmatch "(?m)^doors: update \d+: object Snail: movement 'Birthx' finished" -or
                $log -notmatch '(?m)^traps: update \d+: snail\.cs line \d+: applied: handsOff false:') {
                throw "$id did not finish the original kettle sequence"
            }
        }
        if ($id -eq 'SwampGnomeArrivalNormal' -and (
            $log -notmatch '(?m)^popup: Yes \(test --key popup:yes\): skport4 gets Accept' -or
            $log -notmatch '(?m)^== world change: Swamp -> Gnome \(portal skport4\) ==' -or
            $log -notmatch '(?m)^portal arrival: update \d+: skport4: the arrival movement ended;')) {
            throw "$id did not enter through the original portal and finish the arrival animation"
        }
        if ($id -eq 'SwampPoisonProtectionReload' -and (
            $next.Save.journey.terrain_hazards.immunity -ne $previous.Save.journey.terrain_hazards.immunity -or
            $next.Save.journey.stats.stats[0] -ne $previous.Save.journey.stats.stats[0] -or
            [math]::Abs($next.Save.position[1]-$previous.Save.position[1]) -lt 700)) {
            throw "$id did not keep the protection and walk safely away from the flower"
        }
        if ((Get-FileHash -LiteralPath (Join-Path $dir 'slots/slot-1.json')).Hash -cne $previous.SHA256) {
            throw "$id did not load the previous stage output"
        }
        [pscustomobject]@{
            Stage=$id; InputSHA256=$previous.SHA256; World=$next.Save.world
            HP=$next.Save.journey.stats.stats[0]; XP=$next.Save.journey.stats.stats[4]
            File=$next.File; SHA256=$next.SHA256
        } | Export-Csv -Append -NoTypeInformation -LiteralPath "$root/verified.csv"
        Write-Host "Passed $id with $($next.Save.journey.stats.stats[0]) health"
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
