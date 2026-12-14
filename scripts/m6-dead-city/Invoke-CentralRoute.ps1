#Requires -Version 7.0
# Continue an earned Normal save through central Dead City.
[CmdletBinding(DefaultParameterSetName='Play')]
param(
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List,
    [Parameter(ParameterSetName='Play')][string]$Viewer='./target/release/kq8-viewer.exe',
    [Parameter(ParameterSetName='Play')][string]$Game=$env:KQ8_GAME_DIR,
    [Parameter(Mandatory,ParameterSetName='Play')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Play')][string]$OutputRoot,
    [string]$From='SkullCentral', [string]$Through, [switch]$Fast,
    [switch]$EarlyShield
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

function New-CentralStage($Row, [int]$HP, $Before=$null) {
    # The second route reaches the bend with the melee guard already
    # closing in. Use the same earned potion before his first hit.
    if ($EarlyShield -and $Row.id -in 'BowGuysClearEarly','SkeletonClearEarly') {
        $Row = $Row | ConvertTo-Json -Depth 10 | ConvertFrom-Json -AsHashtable
        if ($Row.id -eq 'BowGuysClearEarly') {
            $Row.extra = @('--key','5,120')
            $Row.tick = 207
        } else {
            # In this approach the guard has already followed Connor around
            # the bend. Deal with him before he can block the return walk.
            $duel = $Row.route.landmarks[-1]
            $duel.xy = @(145390,108340)
            $duel.radius = 600
            $Row.route.landmarks = @($duel) + $Row.route.landmarks[0..1]
            $Row.extra = @('--key','left:IDCTL_INVBAR_SHORT,1')
            $Row.tick = 365
        }
    }
    if ($EarlyShield -and $Row.id -in 'EastStrip','Zombie9Clear','HealedForEast','HealedBoneBridge','ArcherClearSouthBank','MoldReturnNorth','RidgeWest','ObeliskGap') {
        # Allow for the final walking turn and the delayed experience
        # award after the third zombie falls in the second route.
        $Row = $Row | ConvertTo-Json -Depth 10 | ConvertFrom-Json -AsHashtable
        $Row.tick = switch ($Row.id) {
            EastStrip { 220 }
            Zombie9Clear { 420 }
            HealedForEast { 480 } # Longer approach and 22 drinks at 11 HP.
            HealedBoneBridge { 139 }
            ArcherClearSouthBank { 320 }
            RidgeWest { 132 }
            ObeliskGap { 150 }
            MoldReturnNorth { 245 } # Recover from a hit on the way past the obelisk.
        }
    }
    if ($EarlyShield -and $Row.id -eq 'MoldGuardDown') {
        # The guard crosses the camera before the old 25-update pause ends.
        $Row = $Row | ConvertTo-Json -Depth 10 | ConvertFrom-Json -AsHashtable
        $Row.route.start = 1
        $Row.route.landmarks[0].radius = 450
    }
    if ($EarlyShield -and $Row.id -in 'RustShieldEastLane','ShieldCell03Bypass') {
        # Take the south turn directly. Continuing east and retracing
        # the same corridor leaves the pursuing archer in range.
        $Row = $Row | ConvertTo-Json -Depth 10 | ConvertFrom-Json -AsHashtable
        if ($Row.id -eq 'RustShieldEastLane') {
            $Row.route.landmarks = $Row.route.landmarks[0..1]
            $Row.tick = 210
        } else {
            $Row.route.start = 1
            $Row.route.landmarks = $Row.route.landmarks[2..7]
        }
    }
    $route = $Row.route
    if ($Before -and $Row.id -in 'FeatherCarriedRock','MoldRockPickup','MoldEarned','MoldWestFast','BrokenShieldEarned') {
        # Resolve generated names from the earned slot before checking visibility.
        $route = $route | ConvertTo-Json -Depth 10 | ConvertFrom-Json -AsHashtable
        foreach ($point in $route.landmarks) {
            switch ($point.aim) {
                RockOnPlateFour { $point.aim = ((Get-PlateRock $Before 'triptrp4') -split ' ')[0] }
                RockOnPlateThree { $point.aim = ((Get-PlateRock $Before 'triptrp3') -split ' ')[0] }
                WorldBrokenShield { $point.aim = Get-CentralTarget $Before 'INVITEM_BrokenShield' 171306 84104 }
                WorldMold { $point.aim = Get-CentralTarget $Before 'INVITEM_Mold' 188071 174715 }
                RidgeMushroom1 { $point.aim = Get-CentralTarget $Before 'INVITEM_Mushroom' 189040 175792 }
                RidgeMushroom2 { $point.aim = Get-CentralTarget $Before 'INVITEM_Mushroom' 189241 176048 }
                RidgeMushroom3 { $point.aim = Get-CentralTarget $Before 'INVITEM_Mushroom' 189784 175109 }
            }
        }
    }
    if ($Row.id -in 'SkullCentral','HealedForEast','NorthArcherHealed','PostMoldWellHealed','PostSylphWell') {
        $drinks = [int][Math]::Ceiling((10*$Row.lvl - $HP)/5)
        if ($drinks -lt 0) { throw 'Unexpected health at the central well' }
        $well = if ($Row.id -eq 'SkullCentral') { 67250,105750 } else { 67000,105000 }
        $drink = @(for ($i=1; $i -le $drinks; $i++) {
            @{name="Drink at the Sylph well $i"; xy=$well; radius=900; run=$false; aim='well2'}
        })
        $points = if ($Row.id -eq 'SkullCentral') {
            $route.landmarks[0..2]+$drink+$route.landmarks[3..5]
        } else { $route.landmarks+$drink }
        $route = if ($points) { @{start=$route.start; landmarks=@($points)} } else { $null }
    }
    $save = "menu:down:down:down:enter:release:enter:release:escape:type=$($Row.id):enter:release:down:down:down:enter:release:left:enter:release,$($Row.tick)"
    $argsList = @('--frames',[string][Math]::Max(2600, ($Row.tick+100)*16))
    if ($Row.extra) { $argsList += $Row.extra }
    $argsList += @('--key',$save,'--updates',[string]($Row.tick+35))
    $stage = @{id=$Row.id; route=$route; inputs=$argsList}
    if ((Test-StageInputs $stage -AllowStationary) -cne $Row.id) { throw "Wrong save label for $($Row.id)" }
    return $stage
}

function Get-CentralTarget($Save,$Kind,$X,$Y) {
    $targets = @($Save.items | Where-Object {
        $p = $_.place.World.position
        $_.kind -ceq $Kind -and $p.Count -eq 3 -and
            [Math]::Abs($p[0]-$X) -le 10 -and [Math]::Abs($p[1]-$Y) -le 10
    })
    if ($targets.Count -ne 1) { throw "Expected one $Kind near $X,$Y" }
    return $targets[0].name
}

function Get-PlateRock($Save,[string]$Name) {
    $plate = @($Save.traps.states | Where-Object name -eq $Name)
    if ($plate.Count -ne 1) { throw "Expected one $Name" }
    $names = @($plate[0].inside) + @($plate[0].pending_inside)
    $names = @($names | Where-Object { $_ })
    $item = @($Save.items | Where-Object name -eq $names[0])
    if ($names.Count -ne 1 -or $item.Count -ne 1 -or $item[0].kind -ne 'INVITEM_Rock' -or
        $item[0].quantity -ne 1 -or $item[0].place.World.position.Count -ne 3) {
        throw "Expected a single rock on $Name"
    }
    "$($item[0].name) $($item[0].place.World.position)"
}

function Read-CentralSave([string]$File,[string]$Label) {
    $s = Get-Content -LiteralPath $File -Raw | ConvertFrom-Json -AsHashtable
    $j = $s.journey
    if ($s.label -cne $Label -or $s.world -cne 'DeadCity' -or
        $j.combat_level -ne 1 -or $j.ai_off -ne $false -or $j.god_mode -ne $false -or
        $s.connor_dying -ne $false -or $s.combat_death -or $j.stats.stats[0] -le 0) {
        throw "Expected a living $Label in Dead City on Normal with AI and ordinary damage"
    }
    foreach ($kind in 'Mace','SmCrossbow') {
        $items = @($j.items | Where-Object kind -eq "INVITEM_$kind")
        if ($items.Count -ne 1 -or $items[0].quantity -ne 1) { throw "$Label missing $kind" }
    }
    $index = [array]::IndexOf($names,$Label)
    $hasSkull = $index -lt [array]::IndexOf($names,'ClickableFeather')
    $hasFeather = $index -ge [array]::IndexOf($names,'FeatherAfterReload') -and
        $index -lt [array]::IndexOf($names,'ScalesSolved')
    foreach ($kind in 'GoodSkull','Feather') {
        $want = if ($kind -eq 'GoodSkull') { $hasSkull } else { $hasFeather }
        $carried = @($j.items | Where-Object { $_.kind -eq "INVITEM_$kind" -and $_.place.Carried -eq 'Connor' })
        if ($carried.Count -ne [int]$want -or ($want -and $carried[0].quantity -ne 1)) {
            throw "$Label unexpected inventory for $kind"
        }
    }
    return $s
}

function Assert-CentralResult($Before,$After,$Row,[string]$Directory,$Stage) {
    $id = $Row.id
    $stats = $After.journey.stats
    $hp = $stats.stats[0]
    $goal = if ($EarlyShield -and $id -in 'SkeletonClearEarly','RustShieldEastLane') {
        $Stage.route.landmarks[-1].xy
    } else { $Row.xy }
    if ($stats.level -ne $Row.lvl -or $stats.stats[4] -ne $Row.xp -or
        $hp -gt 10*$stats.level -or [Math]::Abs($After.position[0]-$goal[0]) -gt 900 -or
        [Math]::Abs($After.position[1]-$goal[1]) -gt 900) {
        throw "$id unexpected position $($After.position) or stats $($stats.stats)"
    }
    if ((Get-PlateRock $After 'triptrp5') -cne (Get-PlateRock $Before 'triptrp5')) {
        throw "$id western plate rock changed"
    }
    $logs = Join-Path $Directory 'kq8-artifacts/logs'
    $viewerLog = Get-Content -LiteralPath (Join-Path $logs 'viewer.log') -Raw
    if ($viewerLog -notmatch 'RESULT: PASS' -or $viewerLog -notmatch 'save restored in DeadCity' -or
        $viewerLog -match 'test --click: clicks |test --aim-point |walk-route blocked|walk-route could not see|Connor entered Die') {
        throw "Invalid gameplay or exit log at $id"
    }
    foreach ($p in $Stage.route.landmarks) {
        if (!$viewerLog.Contains("walk-route at $($p.name) on update")) { throw "$id did not reach $($p.name)" }
        if ($p.aim -and $p.aim -ne 'well2') {
            $target = [regex]::Escape($p.aim)
            if ($viewerLog -notmatch "test --aim $target \(camera through gameplay pixel .* hits $target first") {
                throw "$id missing visible interaction with $($p.aim)"
            }
        }
        if ($p.until_var -and
            !$viewerLog.Contains("walk-route observed $($p.until_var.name) = $($p.until_var.value) at $($p.name)")) {
            throw "$id missing portal transition at $($p.name)"
        }
        if ($p.fight) {
            $fight = Get-Content -LiteralPath (Join-Path $logs 'fight.log') -Raw
            if ($p.fight -notin $After.kept.deadcity.gone -or
                !$fight.Contains("$($p.fight): hit by Connor") -or
                [regex]::Matches($fight,[regex]::Escape("$($p.fight): its death ended (rule 32)")).Count -ne 1) {
                throw "$id expected one defeat of $($p.fight)"
            }
            if ($p.ranged -and !$viewerLog.Contains("test --aim $($p.fight) (camera through gameplay pixel")) {
                throw "$id missing visible combat input"
            }
        }
    }
    if ($id -in 'SkullCentral','HealedForEast','NorthArcherHealed','PostMoldWellHealed','PostSylphWell') {
        $count = [int][Math]::Ceiling((10*$stats.level - $Before.journey.stats.stats[0])/5)
        $doors = Get-Content -LiteralPath (Join-Path $logs 'doors.log') -Raw
        if ($hp -ne 10*$stats.level -or [regex]::Matches($doors,'KQStatsChangeRequestEvent 5 0 0 0 0 to Connor').Count -ne $count -or
            [regex]::Matches($viewerLog,'test --aim well2 \(camera through gameplay pixel .* hits well2 first').Count -ne $count) {
            throw "$id expected $count drinks and full health"
        }
    }
    if ($id -eq 'MoldWestFast') {
        $items = Get-Content -LiteralPath (Join-Path $logs 'items.log') -Raw
        if ([regex]::Matches($items,'INVITEM_Mushroom, slot used').Count -ne 3) {
            throw "$id missing healing from ridge mushrooms"
        }
    }
    $shieldStage = if ($EarlyShield) { 'BowGuysClearEarly' } else { 'SkeletonClearEarly' }
    if ($id -eq $shieldStage) {
        # A running effect keeps its zero-quantity item until the last tick.
        $shield = @($Before.journey.items | Where-Object kind -eq 'INVITEM_Invulnerable')
        $left = @($After.journey.items | Where-Object { $_.kind -eq 'INVITEM_Invulnerable' -and $_.quantity -ne 0 })
        $active = @($After.journey.potions | ForEach-Object { $_[0] } |
            Where-Object { $_.effect -eq 'Shield' -and $_.left -gt 0 })
        if ($shield.Count -ne 1 -or $shield[0].quantity -ne 1 -or $left.Count -or
            $active.Count -ne 1 -or $active[0].item -ne $shield[0].name -or
            !(Select-String -LiteralPath (Join-Path $logs 'items.log') -SimpleMatch 'INVITEM_Invulnerable, slot used' -Quiet)) {
            throw "$id expected the earned shield potion to be used"
        }
    }
    if ($id -eq 'RockHoldsPlate' -and
        ($viewerLog -notmatch 'test --aim-ground .*camera through gameplay pixel .*immediate throw' -or
        @($Before.journey.items | Where-Object { $_.kind -eq 'INVITEM_Rock' -and $_.quantity -eq 1 }).Count -ne 1)) {
        throw "$id expected a visible throw of the carried rock"
    }
    $index = [array]::IndexOf($names,$id)
    if ($index -ge [array]::IndexOf($names,'PortalPlate') -and
        $index -lt [array]::IndexOf($names,'FeatherCarriedRock')) {
        $plate = $After.traps.states | Where-Object name -eq 'triptrp4'
        if ($id -in 'PortalPlate','PlateReload') {
            if ($plate.inside.Count -ne 1 -or $plate.inside[0] -ne 'Connor') { throw "$id expected Connor on the eastern plate" }
        } else {
            $rock = Get-PlateRock $After 'triptrp4'
            if ($After.journey.items.kind -contains 'INVITEM_Rock' -or
                ($id -ne 'RockHoldsPlate' -and $rock -cne (Get-PlateRock $Before 'triptrp4'))) {
                throw "$id incorrect eastern plate rock"
            }
        }
        foreach ($name in 'portrap4','portrp4b') {
            if (($After.traps.states | Where-Object name -eq $name).mask -ne 4) { throw "$id missing $name" }
        }
    }
    $firstUse = [array]::IndexOf($names,'HealedEastPortal')
    $returned = [array]::IndexOf($names,'FeatherReturnPortal')
    $secondUse = [array]::IndexOf($names,'ArcherClearPortalFour')
    $atWell = ($index -ge $returned -and $index -lt $secondUse) -or
        $index -ge [array]::IndexOf($names,'CarryFeatherHome')
    $expected = @{
        FirstFour = $index -ge $firstUse
        FourOn = $index -lt $firstUse -or $atWell
        NineOn = !$atWell
    }
    foreach ($flag in $expected.Keys) {
        $vars = @($After.kept.deadcity.vars | Where-Object { $_[0] -ceq "DeadCity::Portal::$flag" })
        if ($vars.Count -ne 1 -or $vars[0][1] -cne $expected[$flag].ToString().ToLowerInvariant()) {
            throw "$id unexpected $flag state"
        }
    }
    $firstPerson = $id -eq 'NorthArcherHealed' -or $index -ge [array]::IndexOf($names,'BrokenShieldEarned')
    if ([bool]$After.camera.first_person -ne $firstPerson) {
        throw "$id unexpected camera mode"
    }
    if ($index -ge [array]::IndexOf($names,'MoldCentral')) {
        Assert-MoldQuest $Before $After $id $index $viewerLog
    } elseif ($index -ge [array]::IndexOf($names,'ClickableFeather')) {
        Assert-FeatherQuest $Before $After $id $index $viewerLog
    }
    if ($id -in 'PlateReload','RockPlateReload','NorthArcherReturned','FeatherEastLaneReload','FeatherPlateThreeReload','MoldCentral','PostSylphWellReload','CentralSouthReload' -and (($Before.journey.stats.stats -join ',') -ne ($stats.stats -join ',') -or
        ($Before.position -join ',') -ne ($After.position -join ','))) {
        throw "$id reload changed the position or stats"
    }
}

function Assert-FeatherQuest($Before,$After,$Id,[int]$Index,[string]$ViewerLog) {
    $city = $After.kept.deadcity
    $vars = @{}
    foreach ($pair in $city.vars) { $vars[$pair[0]] = $pair[1] }
    $motion = @{}
    foreach ($state in $city.states) { $motion[$state.name] = $state.movement }
    if ($vars['DeadCity::Skulls::StatHasGoodSkull'] -cne 'true' -or
        $motion.skstatbs -ne 'open' -or $motion.skstattp -ne 'goodhead') {
        throw "$Id statue did not retain the Good Skull"
    }
    if ($Id -eq 'ClickableFeather') {
        if ($motion.feather -ne 'fall' -or 'feather' -in $city.gone) { throw "$Id expected the fallen Feather" }
    } elseif ('feather' -notin $city.gone) {
        throw "$Id original Feather still present"
    }
    if ($Index -lt [array]::IndexOf($names,'FeatherCarriedRock')) { return }

    $traps = @{}
    foreach ($trap in $After.traps.states) { $traps[$trap.name] = $trap }
    $rocks = @($After.journey.items | Where-Object kind -eq 'INVITEM_Rock')
    if ($motion.trip4 -ne 'up' -or !$traps.triptrp4 -or $traps.triptrp4.inside.Count -or
        $traps.triptrp4.pending_inside.Count -or $traps.portrap4.mask -ne 0 -or $traps.portrp4b.mask -ne 0) {
        throw "$Id lost evidence of plate four release"
    }
    if ($Id -eq 'FeatherCarriedRock') {
        if ($rocks.Count -ne 1 -or $rocks[0].quantity -ne 1) { throw "$Id expected one carried rock" }
        return
    }
    $rock = Get-PlateRock $After 'triptrp3'
    if ($rocks.Count -or $motion.trip3 -ne 'down' -or $traps.portrap3.mask -ne 4 -or $traps.portrp3b.mask -ne 4) {
        throw "$Id expected a rock holding plate three"
    }
    if ($Id -eq 'FeatherPlateThree') {
        if ($ViewerLog -notmatch 'test --aim-ground .*camera through gameplay pixel .*immediate throw') {
            throw "$Id missing visible throw"
        }
    } elseif ($rock -cne (Get-PlateRock $Before 'triptrp3')) { throw "$Id rock moved off plate three" }

    if ($Index -lt [array]::IndexOf($names,'ScalesFixed')) { return }
    $returned = $Id -eq 'ScalesReturn'
    if ($vars['DeadCity::Portal::FirstThree'] -ne 'true' -or
        $vars['DeadCity::Portal::ThreeOn'] -ne $returned.ToString() -or
        $vars['DeadCity::Portal::SevenOn'] -ne (!$returned).ToString()) {
        throw "$Id incorrect scales portal state"
    }
    if ($Id -eq 'ScalesFixed') {
        if ($After.scales.step -ne 'Ready' -or $vars['DeadCity::Scales::Complete'] -ne 'false' -or
            'Connor' -notin $traps.scaltrap.inside) { throw "$Id expected active scales" }
        return
    }
    $copy = @($city.object_copies | Where-Object name -eq $vars['DeadCity::Scales::FeatherName'])
    $mold = @($After.items | Where-Object kind -eq 'INVITEM_Mold')
    if ($vars['DeadCity::Scales::Complete'] -ne 'true' -or $vars['DeadCity::Scales::Feather'] -ne 'right' -or
        $copy.Count -ne 1 -or $copy[0].file -ne 'sclfthr.kq' -or $motion.heart -ne 'beating' -or
        $mold.Count -ne 1 -or $mold[0].place.World.position.Count -ne 3 -or 'azriel' -notin $city.gone -or
        @($city.terrain_changes.heights | Where-Object { $_.elapsed -eq $_.frames }).Count -ne 5) {
        throw "$Id incomplete scales reward or terrain changes"
    }
    # Older saves used to lose these overrides during the scripted exit.
    foreach ($name in 'scale','scalelt','scalert','heart') {
        $type = if ($name -eq 'heart') { 33 } else { 1 }
        $saved = @($city.states | Where-Object name -eq $name)
        if ($saved.Count -ne 1 -or $saved[0].collision_type -ne $type) {
            throw "$Id lost collision type for $name"
        }
    }
    switch ($Id) {
        ScalesSolved {
            if ($After.scales.step -ne 'Ready' -or $vars['DeadCity::Scales::Connor'] -ne 'left') {
                throw "$Id expected Connor on the left dish"
            }
        }
        ScalesExit {
            if ($After.scales.step -ne 'Leave' -or $vars['DeadCity::Scales::Connor'] -ne 'none') {
                throw "$Id expected a scripted exit"
            }
        }
        ScalesReturn {
            if ($After.scales -or $traps.scaltrap.inside.Count -or !$After.camera.following -or
                $After.conversation.active -or $After.conversation.hands_off) {
                throw "$Id expected the exit to finish after reloading"
            }
        }
    }
}

function Assert-MoldQuest($Before,$After,$Id,[int]$Index,[string]$ViewerLog) {
    $city = $After.kept.deadcity
    $vars = @{}
    foreach ($pair in $city.vars) { $vars[$pair[0]] = $pair[1] }
    if ($vars['DeadCity::Scales::Complete'] -ne 'true' -or $vars['DeadCity::Portal::ThreeOn'] -ne 'true' -or
        $vars['DeadCity::Portal::FirstThree'] -ne 'true' -or $vars['DeadCity::Portal::SevenOn'] -ne 'false') {
        throw "$Id lost the scales or return portal flags"
    }
    $traps = @{}
    foreach ($trap in $After.traps.states) { $traps[$trap.name] = $trap }
    $pickup = [array]::IndexOf($names,'MoldRockPickup')
    $carry = @($After.journey.items | Where-Object kind -eq 'INVITEM_Rock')
    if ($carry.Count -ne [int]($Index -eq $pickup) -or ($carry.Count -and $carry[0].quantity -ne 1)) {
        throw "$Id unexpected carried rocks"
    }
    foreach ($n in 3,4) {
        $held = if ($n -eq 3) { $Index -lt $pickup } else { $Index -gt $pickup }
        $plate = "triptrp$n"
        $mask = if ($held) { 4 } else { 0 }
        if ($traps["portrap$n"].mask -ne $mask -or $traps["portrp${n}b"].mask -ne $mask) {
            throw "$Id unexpected portal mask at $plate"
        }
        if ($held) {
            $rock = Get-PlateRock $After $plate
            if ($Id -eq 'MoldPlateFour') {
                if ($ViewerLog -notmatch 'test --aim-ground .*camera through gameplay pixel .*immediate throw') {
                    throw "$Id missing plate throw"
                }
            } elseif ($rock -ne (Get-PlateRock $Before $plate)) { throw "$Id changed rock on $plate" }
        } elseif (!$traps[$plate] -or $traps[$plate].inside.Count -or $traps[$plate].pending_inside.Count) {
            throw "$Id expected empty $plate"
        }
    }
    $received = $Index -ge [array]::IndexOf($names,'MoldEarned')
    $given = $Index -ge [array]::IndexOf($names,'PostMoldSylph2')
    $worldMold = @($After.items | Where-Object { $_.kind -eq 'INVITEM_Mold' -and $_.place.World })
    $carriedMold = @($After.journey.items | Where-Object kind -eq 'INVITEM_Mold')
    if ($worldMold.Count -ne [int](!$received) -or $carriedMold.Count -ne [int]($received -and !$given) -or
        ($carriedMold.Count -and $carriedMold[0].quantity -ne 1) -or
        $vars['DeadCity::Sylph::hasMold'] -ne $given.ToString() -or
        $vars['DeadCity::Sylph::metConnor'] -ne $(if ($given) { '2' } else { '3' })) {
        throw "$Id unexpected Mold or Sylph state"
    }
    if ($Index -ge [array]::IndexOf($names,'RustShieldWestRidge')) {
        Assert-ShieldQuest $After $Index $vars
    }
    if ($Id -eq 'MoldWestFast' -and ($After.journey.items.kind -contains 'INVITEM_Mushroom' -or
        [regex]::Matches($ViewerLog,'walk-route pressed inventory key 1 at Use ridge mushroom').Count -ne 3)) {
        throw "$Id expected three mushroom uses"
    }
    if ($Id -in 'PostMoldSylph','PostMoldSylph2' -and
        ($After.journey.items.kind -notcontains 'INVITEM_Piece1' -or $After.journey.hand -or
        $After.conversation.active -or $After.conversation.hands_off -or
        $vars['DeadCity::Sylph::castSpell'] -ne 'false')) {
        throw "$Id expected the piece and restored controls before the shield quest"
    }
}

function Assert-ShieldQuest($Save,[int]$Index,$Vars) {
    $id = $Save.label
    $city = $Save.kept.deadcity
    $j = $Save.journey
    $found = $Index -ge [array]::IndexOf($names,'BrokenShieldEarned')
    $rusted = $Index -ge [array]::IndexOf($names,'EarnedRiverRust')
    $spell = $Index -ge [array]::IndexOf($names,'EarnedSylphRust')
    if ($id -eq 'WarriorClicked') {
        $null = Get-CentralTarget $Save 'INVITEM_BrokenShield' 171306 84104
        if ('deadwr1' -notin $city.gone) { throw "$id expected the warrior to release the shield" }
    }
    $expected = @{
        INVITEM_BrokenShield = $found -and !$rusted
        INVITEM_RustedBrokenShield = $rusted -and !$spell
        INVITEM_NoArmor = $true
        INVITEM_SquareKey = $false
        INVITEM_RoundKey = $false
    }
    foreach ($kind in $expected.Keys) {
        $items = @($j.items | Where-Object kind -eq $kind)
        if ($items.Count -ne [int]$expected[$kind] -or ($items.Count -and $items[0].quantity -ne 1)) {
            throw "$id unexpected $kind inventory"
        }
    }
    if (($Vars['DeadCity::RiverControl::rivercn2::Used'] -eq 'true') -ne $rusted -or
        $Vars['DeadCity::Sylph::hasRustyShield'] -ne $spell.ToString() -or
        $Vars['DeadCity::Sylph::castSpell'] -ne $spell.ToString() -or
        $j.stats.stats[3] -ne (12 + 5*[int]$spell)) {
        throw "$id inconsistent river exchange or Sylph reward"
    }
    if ($id -eq 'SquareKeyNorthEast') {
        foreach ($panel in 'doornw3a','doornw3b','doornw3c','doornw3d') {
            if ($city.interactions.doors[$panel].state -ne 'Closed') { throw "$id expected closed $panel" }
        }
        if ('skfight1' -in $city.gone) { throw "$id fight-room guard defeated too early" }
    }
}

function Get-CentralRecord($Save,[string]$File,[string]$Hash,[bool]$Copy) {
    [pscustomobject]@{ file=$File; label=$Save.label; world=$Save.world; hp=$Save.journey.stats.stats[0]
        lvl=$Save.journey.stats.level; xp=$Save.journey.stats.stats[4]; normal=$true; sha256=$Hash; copied=$Copy }
}

$rows = @(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'central.jsonl') |
    ForEach-Object { $_ | ConvertFrom-Json -AsHashtable })
$names = @('SkullReturnedReload') + @($rows | ForEach-Object { $_.id })
if (($names | Sort-Object -Unique).Count -ne $names.Count) { throw 'Duplicate stage' }
$first = [array]::IndexOf($names, $From)
$last = if ($Through) { [array]::IndexOf($names,$Through) } else { $rows.Count }
if ($first -lt 1 -or $last -lt $first) { throw 'Invalid stage range' }
if ($List) {
    for ($i=$first; $i -le $last; $i++) {
        $null = New-CentralStage $rows[$i-1] 55
        [pscustomobject]@{ Stage=$names[$i]; InputLabel=$names[$i-1] }
    }
    return
}

$exe = (Resolve-Path -LiteralPath $Viewer).Path
$install = (Resolve-Path -LiteralPath $Game).Path
$options = Join-Path $install 'Options.cs'
$optionsHash = (Get-FileHash -LiteralPath $options).Hash
$previous = (Resolve-Path -LiteralPath $Slot).Path
$before = Read-CentralSave $previous $names[$first-1]
$root = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputRoot)
$relative = [IO.Path]::GetRelativePath($install,$root)
if ((Test-Path -LiteralPath $root) -or
    (![IO.Path]::IsPathRooted($relative) -and $relative -notmatch '^\.\.([\\/]|$)')) {
    throw 'Choose a new output directory outside your game installation'
}
$null = New-Item -ItemType Directory -Path $root
$originalClock = $env:KQ8_TEST_REPLAY_CLOCK
try {
    $env:KQ8_TEST_REPLAY_CLOCK = if ($Fast) { '1' } else { $null }
    for ($i=$first; $i -le $last; $i++) {
        $row = $rows[$i-1]
        $stage = New-CentralStage $row $before.journey.stats.stats[0] $before
        $dir = Join-Path $root $row.id
        $sourceHash = (Get-FileHash -LiteralPath $previous).Hash
        Write-Output "Running $($row.id) from $($before.label) with $($before.journey.stats.stats[0]) HP"
        Invoke-Stage $stage $dir $previous
        $copy = Join-Path $dir 'slots/slot-1.json'
        if ((Get-FileHash -LiteralPath $previous).Hash -ne $sourceHash -or
            (Get-FileHash -LiteralPath $copy).Hash -ne $sourceHash -or
            (Get-FileHash -LiteralPath $options).Hash -ne $optionsHash) { throw "Unexpected input change at $($row.id)" }
        $next = Join-Path $dir 'slots/slot-2.json'
        $after = Read-CentralSave $next $row.id
        Assert-CentralResult $before $after $row $dir $stage
        $hash = (Get-FileHash -LiteralPath $next).Hash
        @(
            Get-CentralRecord $before $copy $sourceHash $true
            Get-CentralRecord $after $next $hash $false
        ) | Export-Csv -LiteralPath (Join-Path $root 'verified.csv') -Append -NoTypeInformation
        Write-Output "Verified $($after.label) with $($after.journey.stats.stats[0]) HP and $($after.journey.stats.stats[4]) XP"
        $previous = $next
        $before = $after
    }
} finally {
    $env:KQ8_TEST_REPLAY_CLOCK = $originalClock
    if ((Get-FileHash -LiteralPath $options).Hash -ne $optionsHash) { throw 'Game options changed during replay' }
}
