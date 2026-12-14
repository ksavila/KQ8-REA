#Requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From = '02ClearCorner',
    [Parameter(ParameterSetName='Replay')][string]$Through,
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List,
    [Parameter(ParameterSetName='Replay')][Parameter(ParameterSetName='List')][switch]$TruthRoute,
    [Parameter(ParameterSetName='Replay')][Parameter(ParameterSetName='List')][switch]$LinkedRoute,
    [Parameter(ParameterSetName='Replay')][ValidateRange(1,2147483647)][int]$EntryItemNumber=485,
    [Parameter(Mandatory,ParameterSetName='Import')][string[]]$ImportStages,
    [Parameter(ParameterSetName='Import')][switch]$Append,
    [string]$Fixture = (Join-Path $PSScriptRoot 'stages.jsonl')
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')
$solution = '03 Up','08 Left','03 Right','05 Down','01 Right','07 Left','08 Down','06 Left','02 Up','05 Down','07 Left','03 Right','02 Up','02 Right','07 Up','01 Down','04 Right'
$pushCounts = [ordered]@{Tiles59=6; Tiles61=5; Center64=4; OrderKey65=2}
$pieceOrder = 1,2,5,4,3

if ($LinkedRoute) { $TruthRoute=$true }

if ($PSBoundParameters.ContainsKey('EntryItemNumber') -and !$TruthRoute) {
    throw 'Use -EntryItemNumber with -TruthRoute or -LinkedRoute'
}
$itemNumberShift=$EntryItemNumber-481

function Convert-TempleReplayLine([string]$Line,[int]$NumberShift) {
    if ($NumberShift -ne 0) {
        $Line = [regex]::Replace($Line, '"NoName(\d+)(?=,|")', {
            param($m)
            $number = [int]$m.Groups[1].Value
            if ($number -lt 481) { throw "Unexpected pre-entry item $number" }
            '"NoName' + ($number + $NumberShift)
        })
    }
    $Line | ConvertFrom-Json -AsHashtable
}

$stages = @()
if ($PSCmdlet.ParameterSetName -ne 'Import' -or $Append) {
    if ($TruthRoute -and $PSBoundParameters.ContainsKey('Fixture')) { throw 'Use -TruthRoute with the bundled fixture only' }
    $shift=if ($TruthRoute) {$itemNumberShift} else {0}
    $stages=@(Get-Content -LiteralPath $Fixture | ForEach-Object {
        $stage=Convert-TempleReplayLine $_ $shift
        $stage
        if ($LinkedRoute -and $stage.id -ceq 'West51') {
            Get-Content -LiteralPath (Join-Path $PSScriptRoot 'linked-west.jsonl') |
                ForEach-Object { Convert-TempleReplayLine $_ $itemNumberShift }
            # Defeating the west spear guard generates two additional drops.
            $shift+=2
        }
    })
}
if ($ImportStages) {
    if (!$Append -and (Test-Path -LiteralPath $Fixture)) { throw 'Choose a new fixture file or use -Append' }
    $stages += @(foreach ($dir in $ImportStages) { Read-StageInputs $dir })
}
if ($TruthRoute) {
    # The Truth Key and Hench4 bring the next full-health level up
    # forward to the first guard. Reserve the Elixir for the east hall.
    foreach ($stage in $stages) {
        $points = $stage.route.landmarks
        switch ($stage.id) {
            '05ArchDuel'    { $points[1].heal.at_health = 120 }
            '09BendDefense' { $points[2].heal.at_health = 180 }
            '10HallLoot' {
                # Pick the nearer Crystal first. It hides the far one.
                $stage.route.start = 24
                $stage.inputs = @('--key','physical:c,12') + $stage.inputs
                $points[0].aim = 'NoName' + ($EntryItemNumber + 4)
                $points[1].aim = 'NoName' + ($EntryItemNumber + 3)
                $points[0].xy = $points[1].xy = @(107640,96370)
                $points[0].radius = 400
                $points[1].radius = 480
                if ($LinkedRoute) {
                    # At the linked entrance the third-person camera sits
                    # on the far side of the wall after 09BendDefense.
                    $stage.route.start = 75
                    $stage.inputs[1] = 'physical:f2,45'
                    $stage.inputs = @('--key','physical-hold:next:69,47') + @(
                        foreach ($arg in $stage.inputs) {
                            if ($arg -match '^menu:') { $arg -replace ',142$',',230' }
                            elseif ($arg -ceq '155') {'260'}
                            else {$arg}
                        }
                    )
                }
            }
            '11EastMouth' {
                $stage.inputs = @('--key','4,46') + $stage.inputs
                if ($LinkedRoute) {
                    # Start west of the wall before taking the narrow north lane.
                    $stage.route.landmarks = @(
                        @{name='align-west-of-the-hall-wall';xy=@(109282,100310);radius=115;run=$false},
                        @{name='enter-the-narrow-north-lane';xy=@(109343,100775);radius=105;run=$false},
                        @{name='clear-the-north-lane';xy=@(109423,102605);radius=170;run=$false}
                    ) + $stage.route.landmarks
                    $stage.inputs = @('--key','physical:f2,5') + @(
                        foreach ($arg in $stage.inputs) {
                            if ($arg -match '^menu:') {
                                ($arg -replace '^menu:','menu-ready:') -replace ',\d+$',',345'
                            } elseif ($arg -ceq '255') {'550'}
                            else {$arg}
                        }
                    )
                    $step=[array]::IndexOf($stage.inputs,'--updates')
                    $stage.inputs[$step+1]='560'
                }
            }
            '01Intercept' {
                if ($LinkedRoute) {
                    # Reloading while the guard is still attacking can put
                    # Connor in reach before he can finish the fight.
                    $stage.inputs[3] = $stage.inputs[3].Replace('menu:', 'menu-ready:').Replace(',236', ',265')
                    $stage.inputs[5] = '380'
                }
            }
            '02Recover' {
                if ($LinkedRoute) {
                    # The linked route arrives in first person. The drops
                    # sit above the floor, so use the camera ray after sheathing.
                    $stage.route.start=2
                    $stage.route.landmarks=@(@{
                        name='stay-within-reach-of-the-hall-drops'
                        xy=@(104793,88366);radius=180;run=$false
                    })
                    $stage.inputs=@(
                        '--key','alt,4'
                        '--aim',("NoName{0},44" -f ($EntryItemNumber+13))
                        '--aim',("NoName{0},60" -f ($EntryItemNumber+12))
                        '--aim',("NoName{0},76" -f ($EntryItemNumber+14))
                        '--key','2,82','--key','2,89','--key','2,97'
                    ) + @($stage.inputs | Select-Object -Skip 10)
                    break
                }
                # Look down in first person to reach the three drops at
                # Connor's feet. Drink each Crystal after its pickup.
                $stage.route.start = 60
                $drink = @{ '2,57'='2,78'; '2,76'='2,93'; '2,96'='2,106' }
                $stage.inputs = @('--key','physical:f2,37','--key','physical-hold:next:65,42',
                                  '--key','physical:f2,112') + @(foreach ($inputArg in $stage.inputs) {
                    if ($drink.ContainsKey($inputArg)) { $drink[$inputArg] } else { $inputArg }
                })
            }
            'Brake49' {
                if ($LinkedRoute) {
                    # Stay north of the south wall's projecting corner.
                    $points[1].xy = @(101150,91110)
                    $points[1].radius = 210
                    $stage.inputs[11] = $stage.inputs[11].Replace('menu:', 'menu-ready:')
                    $stage.inputs[13] = '260'
                }
            }
            'Altar110' {
                if ($LinkedRoute) {
                    $stage.inputs += @('--key','6,348')
                }
            }
            'Altar111' {
                if ($LinkedRoute) {
                    # The more damaging third fight needs the next shield.
                    # Use the remaining Crystal midway through this one.
                    $shield = [array]::IndexOf($stage.inputs,'5,247')
                    $stage.inputs[$shield] = '2,336'
                }
            }
            'Altar112' {
                if ($LinkedRoute) {
                    $strength = [array]::IndexOf($stage.inputs,'6,261')
                    $stage.inputs[$strength] = '5,261'
                }
            }
            'Altar116' {
                if ($LinkedRoute) {
                    # Walk the last few steps. The running stop can
                    # carry Connor sideways after the route arrives.
                    $points[1].xy = @(101205,95490)
                    $points[1].radius = 85
                    $points[1].run = $false
                    $stage.inputs = @($stage.inputs | ForEach-Object {
                        $_ -replace '^menu:(.*),565$', 'menu-ready:$1,540'
                    })
                    $stage.inputs[-1] = '690'
                }
            }
        }
    }
}
$names = @($stages | ForEach-Object { $_.id })
$labels = @($stages | ForEach-Object { Test-StageInputs $_ })
if (!$names.Count -or ($names | Sort-Object -Unique).Count -ne $names.Count -or
    ($labels | Sort-Object -Unique).Count -ne $names.Count) {
    throw 'Empty stage list or duplicate stage ID or save label'
}
$index = @{}
$moves = 0
$pushAfter = for ($i=0; $i -lt $names.Count; $i++) {
    $index[$names[$i]] = $i
    $moves += [int]$pushCounts[$names[$i]]
    $moves
}
$last = -1
foreach ($gate in '02ClearCorner','37Archon','39TurnPush','Armor50','Portal55','Order58','Tiles59','Tiles61',
        'Center64','OrderKey65','Back66','Grail80','Unlock88','Revisit92','Torch97','Guard98',
        'Dash100','Vault102','Duel103','Loot104','Leave105','Again106','Way107','Portal108','Archon109') {
    if (!$index.ContainsKey($gate) -or $index[$gate] -le $last) { throw "Missing or out-of-order milestone $gate" }
    $last = $index[$gate]
}
# Count accepted placements in route order. Retries can leave gaps in stage numbers.
$placed = 0
$altarAfter = for ($i=0; $i -lt $names.Count; $i++) {
    if ($names[$i] -like 'Altar*') {
        if ($i -le $index.Archon109 -or $placed -ge $pieceOrder.Count) {
            throw "Unexpected placement at $($names[$i])"
        }
        $placed++
    }
    $placed
}
if ($ImportStages) {
    $stages | ForEach-Object { $_ | ConvertTo-Json -Depth 12 -Compress } | Set-Content -LiteralPath $Fixture -Encoding utf8NoBOM
    Write-Output "Validated and wrote $($stages.Count) stages through $($names[-1])"
    return
}
if (!$Through) { $Through = $names[-1] }
$ending = $Through -eq 'Ending' -or $From -eq 'Ending'
if ($ending) {
    if ($names[-1] -ne 'Altar116' -or $altarAfter[-1] -ne 5 -or
        ($Through -ne 'Ending' -and $Through -ne 'Altar116')) {
        throw 'The ending route requires the complete fixture through Altar116.'
    }
    $Through = 'Ending'
    $index.Ending = $names.Count
}
if (!$index.ContainsKey($From) -or !$index.ContainsKey($Through) -or $index[$From] -gt $index[$Through]) {
    throw 'Unknown or reversed stage range. Use -List for valid stage names.'
}

function Get-TempleWorld([int]$After) {
    if ($After -lt $index.Portal55) { return 'temple2' }
    if ($After -lt $index.Revisit92) { return 'temple3' }
    if ($After -lt $index.Again106) { return 'temple2' }
    if ($After -lt $index.Portal108) { return 'temple3' }
    return 'temple4'
}

function Assert-HallDoorState($Path, $Temple, $Flag, $Leaves, [bool]$Open) {
    $expected = if ($Open) { 'Opened' } else { 'Closed' }
    $closed = @($Temple.vars | Where-Object { $_[0] -eq $Flag })
    if ($closed.Count -ne 1 -or [string]$closed[0][1] -ne [string](!$Open)) {
        throw "$Path expected $Flag to be $(!$Open)"
    }
    foreach ($leaf in $Leaves) {
        if ($Temple.interactions.doors[$leaf].state -ne $expected) {
            throw "$Path expected Temple 3 $leaf to be $expected"
        }
    }
}

function Assert-CampaignSlot([string]$Path, [int]$After) {
    $s = Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $j = $s.journey
    $world = Get-TempleWorld $After
    if ($s.world -ne $world -or $j.combat_level -ne 1 -or $false -ne $j.god_mode -or
        $false -ne $j.ai_off -or $false -ne $s.connor_dying -or $s.combat_death -or $j.stats.stats[0] -le 0) {
        throw "$Path requires a living Normal $world save with AI on and god mode off"
    }
    if ($After -ge 0 -and $s.label -cne $labels[$After]) { throw "$Path expected previous save $($labels[$After])" }
    $required = @('TempleSword')
    if ($After -lt 0) {
        $elixir = @($j.items | Where-Object kind -eq 'INVITEM_ElixerOfLife')
        if ($elixir.Count -ne 1 -or $elixir[0].quantity -lt 2) { throw "$Path needs the two-elixir entrance save" }
    }
    if ($After -lt $index.Armor50) { $required += 'MarbleTablet1' }
    else {
        $required += 'TempleArmor'
        if ($After -lt $index.Grail80) { $required += 'MarbleTablet2' }
        else { $required += 'Grail','MarbleTablet3' }
    }
    $t = $s.kept.temple2
    if ($LinkedRoute -and $After -ge $index.Temple2WestGuardClearedNormal -and
        'spearchucker2' -notin $t.gone) { throw "$Path missing the west spear guard defeat" }
    foreach ($guard in @{ '05ArchDuel'='Hallhench1'; '09BendDefense'='Hallhench2'; '11EastMouth'='Chench2' }.GetEnumerator()) {
        $battle = $index[$guard.Key]
        if ($After -lt $battle -or $t.gone -contains $guard.Value) { continue }
        # The save menu can interrupt Die before the body is removed.
        # Require the actual death state now and removal by the next save.
        $actor = @($t.characters | Where-Object { $_.name -eq $guard.Value })
        if ($After -ne $battle -or $actor.Count -ne 1 -or $actor[0].character.fight.stats[0] -ne 0 -or
            $actor[0].character.fight.dying -ne 'Die' -or $actor[0].animation.movement -ne 'die') {
            throw "$Path missing victory over $($guard.Value)"
        }
    }
    if ($After -ge $index.Torch97 -and ($t.interactions.doors.exitdr2a.state -ne 'Opened' -or
        $t.interactions.doors.exitdr2b.state -ne 'Opened')) { throw "$Path vault entrance closed" }
    if ($After -eq $index.Vault102 -and $false -ne $s.view_flags.script_locked) {
        throw "$Path vault scene did not release control"
    }
    $vars = @{}
    foreach ($pair in $t.vars) { $vars[$pair[0]] = $pair[1] }
    if ($After -ge $index['37Archon'] -and ($vars['Temple2::LightDoor::Closed'] -ne 'false' -or
        $t.interactions.doors.door02a.state -ne 'Opened' -or $t.interactions.doors.door02b.state -ne 'Opened')) {
        throw "$Path lost an open Light door"
    }
    $book = $After -ge $index['39TurnPush']
    if ($book -and ($vars['Temple2::Book::Pushed'] -ne 'true' -or 'litekey' -notin $t.gone -or 'pushbook' -notin $t.gone)) {
        throw "$Path missing completed book or Light Key pickup"
    }
    $solved = $After -ge $index.OrderKey65
    if ($After -ge $index.Portal55) {
        # The saved Temple 3 record must agree with its quest flags even in other regions.
        Assert-HallDoorState $Path $s.kept.temple3 'Temple3::OrderDoor::Closed' @('door02a','door02b') ($After -ge $index.Order58)
        Assert-HallDoorState $Path $s.kept.temple3 'Temple3::KeyDoor::Closed' @('door03a','door03b') $solved
        $objects = $s.kept.temple3.interactions
        $tiles = $objects.push_tiles
        if ($tiles.cells.Count -ne 9 -or $tiles.solved -ne $solved) { throw "$Path wrong puzzle state" }
        if ($solved) {
            foreach ($i in 1..9) {
                if ($tiles.cells["order0$i"] -ne @(11,12,13,21,22,23,31,32,33)[$i-1]) { throw "$Path moved solved tile $i" }
            }
        }
        if ($After -eq $index.Back66 -and $s.position[1] -gt 120500) { throw "$Path still inside the puzzle room" }
        if ($After -ge $index.Unlock88 -and ($objects.doors.exitdr1a.state -ne 'Opened' -or
            $objects.doors.exitdr1b.state -ne 'Opened')) { throw "$Path exit still closed" }
    }
    $placed = 0
    if ($world -eq 'temple4') {
        $placed = $altarAfter[$After]
        $temple4 = $s.kept.temple4
        $altar = @($temple4.vars | Where-Object { $_[0] -eq 'Temple4::Altar::Piece' })
        if ($j.in_temple4 -isnot [bool] -or $j.in_temple4 -ne ($After -ge $index.Archon109) -or
            $false -ne $s.view_flags.script_locked) {
            throw "$Path wrong Archon state or control still locked"
        }
        if ($altar.Count -ne 1 -or [string]$altar[0][1] -cne "$placed") {
            throw "$Path expected $placed altar placements"
        }
        foreach ($fight in 1..3) {
            if (("Lucfight$fight" -in $temple4.gone) -ne ($placed -ge $fight)) {
                throw "$Path unexpected Lucfight$fight state after $placed placements"
            }
        }
        if ($LinkedRoute -and $After -eq $index.Altar116 -and
            ([math]::Abs($s.position[0]-101180) -gt 140 -or
             $s.position[1] -lt 95250 -or $s.position[1] -gt 95650)) {
            throw "$Path missed the final approach to the vortex"
        }
    }
    $armorDoorOpened=$t.interactions.doors.door01a.state -eq 'Opened' -and
        $t.interactions.doors.door01b.state -eq 'Opened'
    if ($After -eq $index.Armor50 -and !$armorDoorOpened) {
        throw "$Path expected both armor door leaves open"
    }

    $milestoneItems = @{
        LightKey=($book -and $After -lt $index.Armor50 -and !$armorDoorOpened)
        OrderKey=($solved -and $After -lt $index.Grail80)
        Mask5=($After -ge $index.Vault102)
    }
    for ($p=0; $p -lt $pieceOrder.Count; $p++) {
        $id = $pieceOrder[$p]
        $milestoneItems["Piece$id"] = ($id -ne 5 -or $After -ge $index.Vault102) -and $p -ge $placed
    }
    foreach ($kind in $required + @($milestoneItems.Keys)) {
        $items = @($j.items | Where-Object kind -eq "INVITEM_$kind")
        $count = [int]($kind -in $required -or $milestoneItems[$kind])
        if ($items.Count -ne $count -or ($count -and $items[0].quantity -ne 1)) { throw "$Path expected $count $kind" }
    }
    $j.stats.stats[0]
}

function Assert-StageLogs([string]$Directory, [int]$Number) {
    $logs = Join-Path $Directory 'kq8-artifacts/logs'
    $run = Join-Path $logs 'viewer.log'
    $doors = Join-Path $logs 'doors.log'
    $fight = Join-Path $logs 'fight.log'
    $source = Get-TempleWorld ($Number-1)
    $destination = Get-TempleWorld $Number
    if (!(Select-String -LiteralPath $run -SimpleMatch 'RESULT: PASS' -Quiet) -or
        !(Select-String -LiteralPath $run -SimpleMatch "save restored in $source " -Quiet) -or
        ($source -ne $destination -and !(Select-String -LiteralPath $run -SimpleMatch "world change: $source -> $destination (portal " -Quiet)) -or
        (Select-String -LiteralPath $run,$doors,$fight -Pattern 'test --(command|console|at|click)\b|god mode is on|RESULT: FAIL' -Quiet)) {
        throw "Check replay or unexpected input in $logs"
    }
    # Walk-route combat sends regular attacks through SwingAt. The log
    # calls this --swing even though that viewer switch is forbidden here.
    $targets = @($stages[$Number].route.landmarks | ForEach-Object { $_.fight })
    if ($names[$Number] -ceq 'Temple2WestGuardClearedNormal' -and
        (!(Select-String -LiteralPath $run -SimpleMatch 'walk-route landed' -Quiet) -or
        !(Select-String -LiteralPath $fight -Pattern 'spearchucker2: hit by Connor, Normal: .*below 0: it dies' -Quiet))) {
        throw "$Directory missing the running jump or the ordinary sword defeat"
    }
    if ($names[$Number] -ceq 'Temple2WestGuardLootNormal') {
        $items=Join-Path $logs 'items.log'
        $found=@(Select-String -LiteralPath $items -Pattern 'click NoName\d+ \(INVITEM_Crystal x1\).*IN REACH: picked up')
        if ($found.Count -ne 1) { throw "$Directory missing the reachable west guard Crystal" }
    }
    if ($names[$Number] -eq '02Recover') {
        $items=Join-Path $logs 'items.log'
        $pickups=@(Select-String -LiteralPath $items -Pattern 'click NoName\d+ \(INVITEM_Crystal x1\).*IN REACH: picked up')
        if ($pickups.Count -ne 3) { throw "$Directory did not collect all three recovery Crystals" }
    }
    if ($names[$Number] -eq '10HallLoot') {
        $items = Join-Path $logs 'items.log'
        $pickups = @(Select-String -LiteralPath $items -Pattern 'click NoName\d+ \(INVITEM_Crystal x1\).*IN REACH: picked up')
        if ($pickups.Count -ne 2) { throw "$Directory did not collect both hall Crystals" }
    }
    foreach ($hit in Select-String -LiteralPath $doors,$fight -Pattern 'test --swing ([^: ]+)') {
        if ($hit.Matches[0].Groups[1].Value -notin $targets) { throw "Unexpected combat input in $logs" }
    }
    $move = $pushAfter[$Number] - [int]$pushCounts[$names[$Number]]
    foreach ($hit in Select-String -LiteralPath $doors -Pattern 'order(\d+): KQPushTile push (\w+): .*blocked=false') {
        $op = $hit.Matches[0].Groups[1].Value + ' ' + $hit.Matches[0].Groups[2].Value
        if ($op -ne $solution[$move]) { throw "Unexpected move $op in $doors" }
        $move++
    }
    if ($move -ne $pushAfter[$Number]) { throw "$doors has $move of $($pushAfter[$Number]) expected pushes" }
}

function Get-EndingInputs {
    # The final slot is in sword reach. Use the last Elixir between attacks.
    $healTick = if ($LinkedRoute) { 160 } else { 80 }
    $inputs = @('--frames','130000','--key',"4,$healTick")
    if ($LinkedRoute) {
        # Use the ordinary heavy swing after Lucreto's first stagger.
        $inputs += @('--key','physical-hold:shift:440,145')
    }
    for ($tick=4; $tick -le 126; $tick+=5) { $inputs += @('--aim',"LucEnd,$tick") }
    for ($tick=150; $tick -le 436; $tick+=5) { $inputs += @('--aim',"LucEnd,$tick") }
    @{
        route = @{start=2; landmarks=@(@{name='close'; xy=@(101165,95355); radius=320; run=$false})}
        inputs = $inputs + @('--updates','970')
    }
}

function Assert-Ending([string]$Directory) {
    $logs = Join-Path $Directory 'kq8-artifacts/logs'
    $viewer = Get-Content -LiteralPath "$logs/viewer.log" -Raw
    $fight = Get-Content -LiteralPath "$logs/fight.log" -Raw
    $traps = Get-Content -LiteralPath "$logs/traps.log" -Raw
    if (Test-ReplayDeath $viewer) { throw "Connor died during the ending. See $logs/fight.log" }
    if (($viewer + $fight + $traps) -match 'test --(command|console|at|click|swing)\b|god mode is on|RESULT: FAIL' -or
        $fight -notmatch 'Connor: hit by LucEnd, Normal:' -or
        [regex]::Matches($fight, "LucEnd: hit by Connor, Normal:.*flinches: 'reactback' starts at once").Count -lt 2) {
        throw "Final combat failed in $Directory"
    }
    $pos = -1
    foreach ($event in 'trap vortexTrap: On LucEnd','loadAnim lsuck1: playing','loadAnim lsuck2: playing',
        'loadAnim vortexbye: playing','loadAnim imdone: playing') {
        $pos = $traps.IndexOf($event, $pos+1, [StringComparison]::Ordinal)
        if ($pos -lt 0) { throw "Missing or out of order in traps.log — $event" }
    }
    $stats = (Get-Content -LiteralPath "$Directory/slots/slot-1.json" -Raw | ConvertFrom-Json -AsHashtable).journey.stats
    if ($stats.level -lt 16) { throw 'Unexpected final level' }
    $score = 163830 + ($stats.level - 15) * 150000 + $stats.stats[4]
    $markers = @('save restored in','ending: killGame disabled gameplay',
        'movie: w32ndg_1.dll first picture, PCM start 1136116 stereo samples',
        'movie: w32ndg_1.dll finished after 774 intervals, 774 decoded pictures, returning to Menu')
    foreach ($n in 1..25) {
        $source = if ($n -eq 1) {'doCredits'} else {'timer'}
        $photo = if ($n -eq 25) {"true, score Some($score)"} else {'false, score None'}
        $markers += "credits: $source 400.MSG card $n/25, team photo $photo"
    }
    $markers += 'credits: fading menu theme for one second before Main',
        'credits: returned to Main after one-second theme fade','frames='
    $pos = -1
    foreach ($event in $markers) {
        $pos = $viewer.IndexOf($event, $pos+1, [StringComparison]::Ordinal)
        if ($pos -lt 0) { throw "Missing or out of order in viewer.log — $event" }
    }
    if ([regex]::Matches($viewer,'(?m)^credits: .*400\.MSG card ').Count -ne 25) { throw 'Unexpected credits count' }
    Write-Output "Passed the vortex, movie, 25 credit cards and return to Main. Score $score."
}

if ($List) { $names; return }

$previous = (Get-Item -LiteralPath $Slot).FullName
$exe = (Get-Item -LiteralPath $Viewer).FullName
$install = (Get-Item -LiteralPath $Game).FullName
$root = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputRoot)
$relative = [IO.Path]::GetRelativePath($install, $root)
if ((Test-Path -LiteralPath $root) -or
    (![IO.Path]::IsPathRooted($relative) -and $relative -notmatch '^\.\.([\\/]|$)')) {
    throw 'Choose a new output directory outside your game installation'
}
$null = Assert-CampaignSlot $previous ($index[$From]-1)
if ($index[$From] -eq 0 -and !$PSBoundParameters.ContainsKey('Fixture')) {
    $initial = Get-Content -LiteralPath $previous -Raw | ConvertFrom-Json -AsHashtable
    $expected = if ($TruthRoute) { $EntryItemNumber } else { 481 }
    if ($initial.journey.next_no_name -ne $expected) {
        throw 'The item IDs do not match this replay. Use -TruthRoute with the Entry27 save from Invoke-Truth.ps1.'
    }
}
$null = New-Item -ItemType Directory -Path $root
for ($i=$index[$From]; $i -lt $names.Count -and $i -le $index[$Through]; $i++) {
    $dir = Join-Path $root $names[$i]
    Write-Output "Running $($names[$i])"
    $stage=$stages[$i]
    if ($stage.id -ceq 'Armor50') {
        $incoming=Get-Content -LiteralPath $previous -Raw | ConvertFrom-Json -AsHashtable
        $doors=$incoming.kept.temple2.interactions.doors
        if ($doors.door01a.state -eq 'Opened' -and $doors.door01b.state -eq 'Opened') {
            # The preceding stage can use the Light Key before this retry.
            $click=[array]::IndexOf($stage.inputs,'door01a,18')
            if ($click -gt 0 -and $stage.inputs[$click-1] -ceq '--aim') {
                $stage.inputs=@(for ($n=0;$n -lt $stage.inputs.Count;$n++) {
                    if ($n -lt $click-1 -or $n -gt $click) { $stage.inputs[$n] }
                })
            }
        }
    }
    Invoke-Stage $stage $dir $previous
    Assert-StageLogs $dir $i
    $inputHash=(Get-FileHash -LiteralPath $previous).Hash
    $previous = Join-Path $dir 'slots/slot-2.json'
    $hp = Assert-CampaignSlot $previous $i
    [pscustomobject]@{
        Stage=$names[$i]; Label=$labels[$i]; World=(Get-TempleWorld $i)
        InputSHA256=$inputHash; File=$previous; HP=$hp
        SHA256=(Get-FileHash -LiteralPath $previous).Hash
    } | Export-Csv -LiteralPath (Join-Path $root 'verified.csv') -NoTypeInformation -Append
    Write-Output "Passed $($names[$i]) with $hp HP at board move $($pushAfter[$i])/17"
}
Write-Output "Last verified slot $previous"
if ($ending) {
    $dir = Join-Path $root 'Ending'
    Write-Output 'Running the final battle, movie and credits'
    Invoke-Stage (Get-EndingInputs) $dir $previous -Final
    Assert-Ending $dir
}
