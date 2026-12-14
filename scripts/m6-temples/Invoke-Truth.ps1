#Requires -Version 7.0
# Replay the Hall of Truth from the earned Tablet 0 checkpoint (run 1476).
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From = 'Sword2',
    [Parameter(ParameterSetName='Replay')][string]$Through = 'Entry27',
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

$stages = @(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'truth.jsonl') | ForEach-Object {
    $_ | ConvertFrom-Json -AsHashtable
})
$names = 'Sword2','Elixir3','Approach4','Truth5','Cross6','Hall9','Key10','Back11','Return12',
    'Unlock13','Sword14','Exit15','West16','North17','Bend18','Duel19','Drops20','Ramp21',
    'Tablet22','Niche24','Threshold25','Entry27'
if ($stages.Count -ne $names.Count) { throw 'Incomplete Hall of Truth fixture' }
$index = @{}
for ($i=0; $i -lt $names.Count; $i++) {
    $name = $names[$i]
    if ($stages[$i].id -cne $name -or (Test-StageInputs $stages[$i]) -cne $name) {
        throw "Expected stage and save label $name"
    }
    $index[$name] = $i
}
if (!$index.ContainsKey($From) -or !$index.ContainsKey($Through) -or $index[$From] -gt $index[$Through]) {
    throw 'Unknown or reversed stage range. Use -List for valid stage names.'
}

function Assert-TruthSlot([string]$Path, [int]$After) {
    $s = Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $j = $s.journey
    $world = if ($After -eq $index.Entry27) { 'temple2' } else { 'temple1' }
    if ($s.world -ne $world -or $j.combat_level -ne 1 -or $false -ne $j.god_mode -or
        $false -ne $j.ai_off -or $false -ne $s.connor_dying -or $s.combat_death -or
        $j.stats.stats[0] -le 0 -or $false -ne $s.view_flags.script_locked) {
        throw "$Path requires a living Normal $world save with control restored, AI on and god mode off"
    }
    if ($After -lt 0) {
        if ($j.stats.stats[0] -ne 75 -or $s.position.Count -ne 3 -or
            [math]::Abs($s.position[0]-70226) -gt 2 -or [math]::Abs($s.position[1]-59792) -gt 2 -or
            [math]::Abs($s.position[2]-6106) -gt 2) { throw "$Path requires the run 1476 Tablet 0 checkpoint" }
    } elseif ($s.label -cne $names[$After]) { throw "$Path expected save $($names[$After])" }

    $t = $s.kept.temple1
    $flags = @{}
    foreach ($pair in $t.vars) { $flags[$pair[0]] = $pair[1] }
    $admitted = $After -ge $index.Truth5
    $key = $After -ge $index.Key10
    $unlocked = $After -ge $index.Unlock13
    $sword = $After -ge $index.Sword14
    $guard = $After -ge $index.Duel19
    $exitOpen = $After -ge $index.Tablet22
    if ($flags['Temple1::TruthDoor::Closed'] -ne [string](!$admitted) -or
        $flags['Temple1::MaskDoor::Opened'] -ne [string]$exitOpen) { throw "$Path wrong Temple 1 door flags" }
    $open = @{
        door02a=$admitted; door02b=$admitted; door01a=$unlocked; door01b=$unlocked
        exitdr1a=$exitOpen; exitdr1b=$exitOpen
        't1niche0.06'=($After -ge $index.Approach4)
        't1niche0.07'=($After -ge $index.Return12)
        't1niche0.03'=($After -ge $index.Niche24)
    }
    foreach ($door in $open.Keys) {
        $state = if ($open[$door]) { 'Opened' } else { 'Closed' }
        if ($t.interactions.doors[$door].state -ne $state) { throw "$Path expected $door $state" }
    }
    if (('truthkey' -in $t.gone) -ne $key -or ('fakbeast' -in $t.gone) -ne $key -or
        ('tsword' -in $t.gone) -ne $sword -or ('hench4' -in $t.gone) -ne $guard -or
        ($key -and $t.interactions.animations['ivzbrdg.3'].animation.movement -ne 'stop2')) {
        throw "$Path wrong bridge, quest objects or guard"
    }

    # The key levels Connor up, restoring full health without spending the first Elixir.
    $level = if ($key) { 30 } else { 29 }
    $xp = if ($key) { 37601 } else { 137601 }
    if ($sword) { $xp += 50000 }
    if ($guard) { $xp += 5000 }
    if ($exitOpen) { $xp += 50000 }
    if ($j.stats.level -ne $level -or $j.stats.stats[4] -ne $xp -or
        (($After -eq $index.Key10 -or $After -ge $index.Threshold25) -and $j.stats.stats[0] -ne 300)) {
        throw "$Path unexpected health, level or experience"
    }
    $items = @{
        Piece1=1; Piece2=1; Piece3=1; Piece4=1; Piece5=0
        TruthKey=[int]($key -and !$unlocked); TempleSword=[int]$sword
        MarbleTablet0=[int](!$sword); MarbleTablet1=[int]$sword
        Crystal=3*[int]($After -lt 0 -or $After -eq $index.Drops20)
        ElixerOfLife=[int]($After -ge $index.Approach4) + [int]($After -ge $index.Return12) + [int]($After -eq $index.Niche24)
    }
    foreach ($kind in $items.Keys) {
        $found = @($j.items | Where-Object kind -eq "INVITEM_$kind")
        $count = $items[$kind]
        if ($found.Count -ne [int]($count -gt 0) -or ($count -and $found[0].quantity -ne $count)) {
            throw "$Path expected $count $kind"
        }
    }
    $j.stats.stats[0]
}

function Assert-TruthLogs([string]$Directory, [int]$Number) {
    $logs = Join-Path $Directory 'kq8-artifacts/logs'
    $run = Join-Path $logs 'viewer.log'
    $doors = Join-Path $logs 'doors.log'
    $fight = Join-Path $logs 'fight.log'
    if (!(Select-String -LiteralPath $run -SimpleMatch 'RESULT: PASS' -Quiet) -or
        !(Select-String -LiteralPath $run -SimpleMatch 'save restored in temple1 ' -Quiet) -or
        (Select-String -LiteralPath $run,$doors,$fight -Pattern 'test --(command|console|at|click|swing)\b|god mode is on|RESULT: FAIL' -Quiet)) {
        throw "Check replay or unexpected input in $logs"
    }
    $stage = $stages[$Number]
    $mark = "walk-route at $($stage.route.landmarks[-1].name) on update "
    if ($Number -eq $index.Entry27) { $mark = 'world change: temple1 -> temple2 (portal portal)' }
    if (!(Select-String -LiteralPath $run -SimpleMatch $mark -Quiet)) { throw "$logs missing $mark" }

    # Require the actual camera ray to hit each target. The closed panel initially hides the Elixir.
    $targets = @($stage.route.landmarks | ForEach-Object { if ($_.aim) { $_.aim } })
    for ($k=0; $k -lt $stage.inputs.Count; $k+=2) {
        if ($stage.inputs[$k] -eq '--aim') { $targets += ($stage.inputs[$k+1] -split ',')[0] }
    }
    foreach ($target in $targets | Sort-Object -Unique) {
        $hit = "hits $target first,"
        if ($Number -eq $index.Elixir3) { $hit = 'hits t1niche0.06 first,' }
        if ($target -eq 'hench4') { $hit = 'swing pick meets character hench4 ' }
        $pattern = 'test --aim ' + [regex]::Escape($target) + ' .*' + [regex]::Escape($hit)
        if (!(Select-String -LiteralPath $doors -Pattern $pattern -Quiet)) { throw "$logs expected $hit" }
    }
    $event = switch ($stage.id) {
        'Truth5'   { 'script archon\.cs Archon EndLoop byebye' }
        'Key10'    { 'trap bst2key: On Connor at' }
        'Unlock13' { 'script door01\.cs door01a ConnorAction \S+ INVITEM_TruthKey' }
        'Sword14'  { 'script swordget\.cs tsword ConnorAction do do' }
        'Duel19'   { 'hench4: hit by Connor, Normal:' }
        'Tablet22' { 'script exitdr1\.cs exitdr1a ConnorAction \S+ INVITEM_MarbleTablet1' }
        'Entry27'  { 'popup: Yes .*portal gets Accept' }
    }
    if ($event -and !(Select-String -LiteralPath $doors,$fight,$run,(Join-Path $logs 'traps.log') -Pattern $event -Quiet)) {
        throw "$logs missing player interaction for $($stage.id)"
    }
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
$null = Assert-TruthSlot $previous ($index[$From]-1)
$null = New-Item -ItemType Directory -Path $root
for ($i=$index[$From]; $i -le $index[$Through]; $i++) {
    $dir = Join-Path $root $names[$i]
    Write-Output "Running $($names[$i])"
    Invoke-Stage $stages[$i] $dir $previous
    Assert-TruthLogs $dir $i
    $previous = Join-Path $dir 'slots/slot-2.json'
    $hp = Assert-TruthSlot $previous $i
    Write-Output "Passed $($names[$i]) with $hp HP"
}
Write-Output "Last verified slot $previous"
