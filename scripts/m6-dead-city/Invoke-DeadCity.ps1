#Requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From = 'DC05',
    [Parameter(ParameterSetName='Replay')][string]$Through = 'DC26',
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

# A timed menu save can occur on the way to the last landmark. Check the
# actual checkpoint, including the exit from the guarded chest corridor.
$positions = [ordered]@{
    Entry = 163804,113824
    DC05 = 189293,107023
    DC16 = 151576,89831
    DC18 = 124219,60088
    DC19 = 131097,56565
    DC20 = 132094,56173
    DC24 = 111272,68610
    DC25 = 86490,94580
    DC26 = 75422,101293
    DC31 = 88902,84975
    DC32 = 81807,101511
    DC33 = 48020,144630
    DC34 = 62738,157036
    DC35 = 78904,158924
    DC36 = 78846,158189
    DC39 = 78846,158189
    DC48 = 88073,141017
    DC52 = 124096,139532
    DC54 = 123551,168793
    DC55 = 123546,169714
    DC56 = 123145,167938
}
$names = @($positions.Keys)
$stages = @(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'stages.jsonl') |
    ForEach-Object { $_ | ConvertFrom-Json -AsHashtable })
$labels = @($stages | ForEach-Object { Test-StageInputs $_ })
if (($labels -join ',') -cne ($names[1..($names.Count-1)] -join ',') -or
    ($stages.id -join ',') -cne ($labels -join ',')) { throw 'Unexpected Dead City stages' }

$kingRewards = @{DC54=3000; DC55=4250; DC56=5500}

function Get-RidgeCrystals($Save) {
    # Ignore crystals elsewhere on the map. The two pot drops have distinct positions.
    foreach ($point in @(@(93078,84675,2424), @(93578,85175,2424))) {
        $items=@($Save.items | Where-Object {
            $_.kind -eq 'INVITEM_Crystal' -and $_.place.World.position.Count -eq 3 -and
                ($_.place.World.position -join ',') -ceq ($point -join ',')
        })
        if ($items.Count -ne 1 -or $items[0].quantity -ne 1 -or $items[0].name -cnotmatch '^[A-Za-z0-9_]+$') {
            throw "Expected one Crystal at $point"
        }
        $items[0].name
    }
}

function Assert-JailSwitches($Save,[string]$Id) {
    $city=$Save.kept.deadcity
    $vars=@{}
    foreach ($pair in $city.vars) { $vars[$pair[0]]=$pair[1] }
    foreach ($switch in 'aswitch1','aswitch2','aswitch3','aswitch4','mswitch2','cswitch4') {
        if ($city.interactions.doors[$switch].state -ne 'Opened') {throw "$Id inactive $switch"}
    }
    foreach ($cell in 'Cell01','Cell02','Cell03','Cell04','Cell24') {
        if ($city.interactions.doors[$cell.ToLowerInvariant()].state -ne 'Opened' -or
            $vars["DeadCity::Jail::$cell"] -ne 'down') {throw "$Id closed $cell"}
    }
    foreach ($flag in 'AS1Active','AS2Active','AS3Active','AS4Active','CS4Active') {
        if ($vars["DeadCity::Jail::$flag"] -ne 'none') {throw "$Id pending $flag"}
    }
    if ($vars['DeadCity::Jail::MSwitch'] -ne '2') {throw "$Id expected main switch 2"}
    $bridge=$Id -ne 'DC48'
    $state=if ($bridge) {'Opened'} else {'Closed'}
    $flag=if ($bridge) {'down'} else {'up'}
    if ($city.interactions.doors.kswitch.state -ne $state -or
        $city.interactions.doors.spmove2.state -ne $state -or
        $vars['DeadCity::Bridge::spmove2'] -ne $flag -or
        $vars['DeadCity::Bridge::KSActive'] -ne 'none') {throw "$Id wrong bridge state"}
}

function Assert-RoundDoor($Save,[string]$Id) {
    $city=$Save.kept.deadcity
    $afterIntro=$kingRewards.ContainsKey($Id)
    $opened=$afterIntro -or $Id -in 'DC39','DC48','DC52'
    $expected=if ($opened) {'Opened'} else {'Closed'}
    foreach ($panel in 'doornw2a','doornw2b','doornw2c','doornw2d') {
        if ($city.interactions.doors[$panel].state -ne $expected) {throw "$Id expected $panel $expected"}
    }
    if ($Save.journey.hand -or $Save.journey.stats.level -ne 13 -or
        $Save.journey.stats.stats[4] -ne (17250 + 2000*[int]$opened + $kingRewards[$Id])) {throw "$Id unexpected hand or reward"}
    foreach ($pot in 'pot.plt16','pot.plt17') {
        if ($pot -notin $city.gone) {throw "$Id pot still intact $pot"}
    }
    $carried=@($Save.journey.items | Where-Object kind -eq 'INVITEM_Crystal')
    if ($Id -eq 'DC31') {
        if ($carried.Count) {throw "$Id unexpected early Crystal"}
        $null=Get-RidgeCrystals $Save
    } elseif ($afterIntro -or $Id -in 'DC48','DC52') {
        $remaining=[int]($Id -eq 'DC48')
        if ($carried.Count -ne $remaining -or ($remaining -and $carried[0].quantity -ne 1)) {
            throw "$Id wrong Crystal count"
        }
        Assert-JailSwitches $Save $Id
    } elseif ($carried.Count -ne 1 -or $carried[0].quantity -ne 2) {
        throw "$Id expected both Crystals"
    }
}

function Assert-KingApproach($Save,[string]$Id) {
    $city=$Save.kept.deadcity
    $trap=@($city.vars | Where-Object { $_[0] -ceq 'DeadCity::SkelKing::TrapOn' })
    if ($trap.Count -ne 1 -or $trap[0][1] -cne 'false' -or
        $Save.camera.following -ne $true -or $Save.camera.flight) {
        throw "$Id did not return to the player camera after the introduction"
    }
    if ('skelking' -in $city.gone -or
        ('skeleton8' -in $city.gone) -ne ($Id -in 'DC55','DC56') -or
        ('skeleton7' -in $city.gone) -ne ($Id -eq 'DC56')) {
        throw "$Id wrong bridge guard state"
    }
}

function Assert-DeadCitySlot([string]$Path, [int]$Number) {
    $id = $names[$Number]
    $s = Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $j = $s.journey
    $hp = $j.stats.stats[0]
    if ($s.world -ne 'DeadCity' -or $j.combat_level -ne 1 -or $j.ai_off -or $j.god_mode -or
        $s.connor_dying -or $s.combat_death -or $hp -le 0) { throw "$id requires a living Normal save with AI and ordinary damage" }
    $xy = $positions[$id]
    $minimumX = $xy[0] - 750
    # The jail replay can save anywhere from the last required turn to
    # its next waypoint on the same lane. The next test runs east from there.
    $maximumX = if ($id -eq 'DC48') { 91250 } else { $xy[0] + 750 }
    if ($s.position[0] -lt $minimumX -or $s.position[0] -gt $maximumX -or
        [Math]::Abs($s.position[1]-$xy[1]) -gt 750) {
        throw "$id wrong position $($s.position)"
    }
    $square = @($j.items | Where-Object { $_.kind -eq 'INVITEM_SquareKey' -and $_.quantity -gt 0 })
    $round = @($j.items | Where-Object { $_.kind -eq 'INVITEM_RoundKey' -and $_.quantity -gt 0 })
    if ($square.Count -ne [int]($id -in 'DC16','DC18') -or $round.Count -ne [int]($Number -ge 6 -and $Number -lt [array]::IndexOf($names,'DC39')) -or
        ($square + $round | Where-Object { $_.quantity -ne 1 })) { throw "$id wrong key inventory" }
    $city = $s.kept.deadcity
    if ($Number -ge 4) {
        foreach ($panel in 'doornw3a','doornw3b','doornw3c','doornw3d') {
            if ($city.interactions.doors[$panel].state -ne 'Opened') { throw "$id closed panel $panel" }
        }
    }
    if (($city.gone -contains 'skfight1') -ne ($Number -ge 5)) { throw "$id unexpected guard state" }
    if ($id -eq 'DC26' -and $hp -ne 130) { throw "$id healing incomplete" }
    if ($Number -gt [array]::IndexOf($names,'DC26')) { Assert-RoundDoor $s $id }
    if ($kingRewards.ContainsKey($id)) { Assert-KingApproach $s $id }
    return $hp
}

function Set-KeyTargets($Stage,$Before) {
    if ($Stage.id -eq 'DC31') {
        # Let the camera settle after running. The first two pots can
        # intercept shots aimed at the one behind them.
        foreach ($i in 1..80) {
            $point=@{name="Hold line $i"; xy=@(88902,84975); run=$false; radius=1000}
            if ($i -in 38,59,80) { $point.aim='pot.plt16' }
            $Stage.route.landmarks += $point
        }
    }
    if ($Stage.id -eq 'DC32') {
        $drops=@(Get-RidgeCrystals $Before)
        foreach ($i in 0,1) { $Stage.route.landmarks[$i].aim=$drops[$i] }
    }
    if ($Stage.id -eq 'DC24') {
        $keys = @($Before.items | Where-Object {
            $_.kind -eq 'INVITEM_RoundKey' -and $_.place.World.position.Count -eq 3
        })
        if ($keys.Count -ne 1 -or $keys[0].quantity -ne 1 -or $keys[0].name -cnotmatch '^[A-Za-z0-9_]+$') {
            throw 'DC24 expected exactly one dropped Round Key'
        }
        $Stage.route.landmarks[0].aim = $keys[0].name
    }
    if ($Stage.id -eq 'DC26') {
        $stats = $Before.journey.stats
        if ($stats.level -ne 13 -or $stats.stats[0] -notin (1..130)) { throw 'Unexpected pre-well stats' }
        $drinks = [int][Math]::Ceiling((130 - $stats.stats[0])/5)
        $approach = @($Stage.route.landmarks | Where-Object { !$_.aim })
        $template = $Stage.route.landmarks | Where-Object aim -eq 'well2' | Select-Object -First 1
        $clicks = @(for ($n=1; $n -le $drinks; $n++) {
            @{name="drink$n"; run=$false; xy=$template.xy; radius=$template.radius; aim='well2'}
        })
        $Stage.route.landmarks = $approach + $clicks
    }
    $null = Test-StageInputs $Stage
}

function Assert-DeadCityLogs([string]$Directory, $Stage) {
    $Id = $Stage.id
    $logs = Join-Path $Directory 'kq8-artifacts/logs'
    $path = Join-Path $logs 'viewer.log'
    if (!(Select-String -LiteralPath $path -Pattern 'RESULT: PASS' -Quiet) -or
        (Select-String -LiteralPath $path -Pattern 'test --command|test --console|test --at |god mode is on' -Quiet)) {
        throw "$Id failed or used unexpected inputs"
    }
    $picks = @{DC16='chstskey','sqrekey'; DC19='doornw3a'}
    if ($Id -eq 'DC24') { $picks.DC24 = $Stage.route.landmarks[0].aim }
    if ($Id -eq 'DC31') {
        foreach ($pot in 'pot.plt16','pot.plt17') {
            $exact=[regex]::Escape($pot)
            if (!(Select-String -LiteralPath $path -Pattern "test --aim $exact .*through gameplay pixel.*aim pick meets object $exact " -Quiet)) {
                throw "$Id missing visible aim at $pot"
            }
        }
    }
    if ($Id -eq 'DC32') { $picks.DC32 = @($Stage.route.landmarks[0..1] | ForEach-Object { $_.aim }) }
    if ($Id -eq 'DC39') { $picks.DC39 = 'doornw2d' }
    if ($Id -in 'DC48','DC52') {
        if ($Id -eq 'DC48' -and !(Select-String -LiteralPath $path -SimpleMatch 'walk-route at east2 on update ' -Quiet)) {
            throw "$Id did not reach the eastern lane"
        }
        $picks.DC48 = 'ASwitch1','ASwitch2','ASwitch3','ASwitch4','MSwitch2','CSwitch4'
        $picks.DC52 = 'KSwitch'
        $uses=@(Select-String -LiteralPath (Join-Path $logs 'items.log') -SimpleMatch 'INVITEM_Crystal, slot used')
        if ($uses.Count -ne 1) {throw "$Id expected one Crystal use"}
    }
    foreach ($pick in $picks[$Id]) {
        if (!(Select-String -LiteralPath $path -Pattern "test --aim $pick .*through gameplay pixel.*hits $pick first" -Quiet)) {
            throw "$Id missing visible click on $pick"
        }
    }
    if ($Id -eq 'DC54') {
        foreach ($state in 'true','false') {
            if (!(Select-String -LiteralPath $path -Pattern "skingtp\.cs .*applied: handsOff $state\b" -Quiet)) {
                throw "$Id missing input transition $state"
            }
        }
    }
    if ($Id -in 'DC55','DC56') {
        $guard=if ($Id -eq 'DC55') {'skeleton8'} else {'skeleton7'}
        if (!(Select-String -LiteralPath (Join-Path $logs 'fight.log') -Pattern "${guard}: its death ended .*Connor gets its experience 1250" -Quiet)) {
            throw "$Id missing defeat reward for $guard"
        }
    }
    if ($Id -eq 'DC56' -and !(Select-String -LiteralPath $path -Pattern 'test --aim skeleton7 .*through gameplay pixel.*aim pick meets character skeleton7 ' -Quiet)) {
        throw "$Id missing visible crossbow aim"
    }
    if ($Id -eq 'DC26') {
        $count = @($Stage.route.landmarks | Where-Object aim -eq 'well2').Count
        $rays = @(Select-String -LiteralPath $path -Pattern 'test --aim well2 .*through gameplay pixel.*hits well2 first')
        $uses = @(Select-String -LiteralPath (Join-Path $logs 'doors.log') -Pattern 'click well2 .*IN REACH')
        if ($rays.Count -ne $count -or $uses.Count -ne $count) {
            throw "$Id expected $count visible drinks"
        }
    }
}

if ($List) { $labels; return }
$first = [array]::IndexOf($names,$From)
$last = [array]::IndexOf($names,$Through)
if ($first -lt 1 -or $last -lt $first) { throw 'Choose an ordered range from -List' }
$previous = (Get-Item -LiteralPath $Slot).FullName
$exe = (Get-Item -LiteralPath $Viewer).FullName
$install = (Get-Item -LiteralPath $Game).FullName
$root = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputRoot)
$relative = [IO.Path]::GetRelativePath($install,$root)
if ((Test-Path -LiteralPath $root) -or
    (![IO.Path]::IsPathRooted($relative) -and $relative -notmatch '^\.\.([\\/]|$)')) {
    throw 'Choose a new output directory outside your game installation'
}
$null = Assert-DeadCitySlot $previous ($first-1)
$null = New-Item -ItemType Directory -Path $root
for ($i=$first; $i -le $last; $i++) {
    $id = $names[$i]
    $dir = Join-Path $root $id
    Write-Output "Running $id"
    $stage = $stages[$i-1]
    if ($id -in 'DC24','DC26','DC31','DC32') {
        Set-KeyTargets $stage (Get-Content -LiteralPath $previous -Raw | ConvertFrom-Json -AsHashtable)
    }
    Invoke-Stage $stage $dir $previous
    Assert-DeadCityLogs $dir $stage
    $previous = Join-Path $dir 'slots/slot-2.json'
    $hp = Assert-DeadCitySlot $previous $i
    Write-Output "Passed $id with $hp HP"
}
Write-Output "Last verified slot $previous"
