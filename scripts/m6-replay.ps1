#Requires -Version 7.0
# Shared player-input validation and isolated process launcher for M6 replays.
$loadMenu = 'down,enter,release,enter,release'
$fixedArgs = @('--windowed','--sound','off','--menu-input',$loadMenu,'--walk-route','route.json')
$savePattern = '^menu(?:-ready)?:down:down:down:enter:release:enter:release:escape:type=([A-Za-z0-9]+):enter:release:(escape|down:down:down:enter:release:left:enter:release),(\d+)$'
$keyPattern = '^(?:[1-8]|alt|c|tab|physical:(?:[Cc]|[Ff](?:2|11)|space)|physical-hold:(?:next|prior|space):\d+|popup:yes|left:IDCTL_INVBAR_(?:SHORT|LONG|ROCKS|GOLD|QUEST[1-7LR])|left:IDCTL_MAPWIN_(?:RIGHT|TELEPORT)),\d+$'

# Fixed viewer options and absolute paths are never part of the fixture.
function Read-StageInputs([string]$Directory) {
    $raw = @(Get-Content -LiteralPath (Join-Path $Directory 'args.txt'))
    $inputs = [Collections.Generic.List[string]]::new()
    $seen = @{}
    for ($i=0; $i -lt $raw.Count; $i++) {
        $flag = $raw[$i]
        if ($flag -ceq '--windowed') { $seen[$flag] = $true; continue }
        $value = $raw[++$i]
        if (!$value -or $value.StartsWith('--')) { throw "$Directory missing value for $flag" }
        if ($flag -ceq '--game') { continue }
        if ($flag -cin '--sound','--menu-input','--walk-route') {
            if ($value -cne $fixedArgs[[array]::IndexOf($fixedArgs,$flag)+1]) { throw "$Directory unexpected $flag" }
            $seen[$flag] = $true
            continue
        }
        $inputs.Add($flag)
        $inputs.Add($value)
    }
    if ($seen.Count -ne 4) { throw "$Directory missing standard replay options" }
    $id = (Split-Path -Leaf $Directory) -replace '^m6-light-',''
    $route = Get-Content -LiteralPath (Join-Path $Directory 'route.json') -Raw | ConvertFrom-Json -AsHashtable
    [ordered]@{ id=$id; inputs=$inputs.ToArray(); route=$route }
}

function Test-StageInputs($Stage, [switch]$AllowStationary) {
    $id = $Stage.id
    $a = $Stage.inputs
    $r = $Stage.route
    if ($id -cnotmatch '^[A-Za-z0-9]+$' -or !$a -or $a.Count % 2 -or
        ((!$AllowStationary -or $null -ne $r) -and !$r.landmarks.Count) -or
        ($Stage.Keys | Where-Object { $_ -cnotin 'id','inputs','route' }) -or
        ($null -ne $r -and ($r.Keys | Where-Object { $_ -cnotin 'start','landmarks' }))) {
        throw "Invalid stage $id"
    }
    $timing = @{}
    $label = $null
    for ($i=0; $i -lt $a.Count; $i+=2) {
        $flag = $a[$i]
        $value = $a[$i+1]
        if ($flag -isnot [string] -or $value -isnot [string] -or $value -match '[\r\n]') { throw "$id invalid argument" }
        if ($flag -cin '--frames','--updates' -and $value -cmatch '^[1-9]\d*$' -and !$timing.ContainsKey($flag)) {
            $timing[$flag] = [int]$value
        } elseif ($flag -ceq '--key' -and !$label -and $value -cmatch $savePattern) {
            if ($value.StartsWith('menu-ready:') -and $null -eq $r) { throw "$id menu-ready requires a route" }
            $label = $Matches[1]
            $tick = [int]$Matches[3]
        } elseif (!(($flag -ceq '--aim' -and $value -cmatch '^[A-Za-z0-9_.]+,\d+$') -or
                    ($flag -ceq '--key' -and $value -cmatch $keyPattern) -or
                    ($AllowStationary -and $null -eq $r -and (
                        ($flag -ceq '--aim-center' -and $value -cmatch '^[1-9]\d*$') -or
                        ($flag -ceq '--key' -and $value -cmatch '^left:IDCTL_INVBAR_ROPE,\d+$'))) -or
                    ($AllowStationary -and $flag -ceq '--hold' -and $value -cmatch '^(?:-?1,0,0|0,-?1,0),(\d+),(\d+)$' -and
                        [int]$Matches[2] -gt [int]$Matches[1]))) {
            throw "$id disallowed input $flag $value"
        }
    }
    if (!$label -or $label -cnotin $id,"T2$id" -or $timing.Count -ne 2 -or $tick -ge $timing['--updates']) {
        throw "$id invalid save or timing"
    }
    $fields = 'name','xy','radius','run','aim','fight','heal','retreat','keep_weapon','big_swing','jump_toward','running_jump','until_var'
    if ($null -eq $r) { return $label }
    $fields += 'inventory_slot','aim_ground','ranged','aim_when_ready','aim_upper','visible_melee','tile_jump','break_object','z','z_tolerance','scene'
    foreach ($p in $r.landmarks) {
        if (($p.Keys | Where-Object { $_ -cnotin $fields }) -or $p.name -cnotmatch '^[A-Za-z0-9 _.:-]+$' -or
            $p.xy.Count -ne 2 -or $p.radius -le 0 -or ($p.Contains('run') -and $p.run -isnot [bool]) -or
            ($p.Contains('z_tolerance') -and (!$p.Contains('z') -or $p.z_tolerance -le 0)) -or
            ($p.Contains('scene') -and ($p.scene -isnot [System.Collections.IDictionary] -or
                $p.scene.Count -ne 2 -or ($p.scene.Keys | Where-Object { $_ -cnotin 'trigger','controller' }) -or
                $p.scene.trigger -isnot [string] -or $p.scene.controller -isnot [string] -or
                $p.scene.trigger -cnotmatch '^[A-Za-z0-9_.]+$' -or
                $p.scene.controller -cnotmatch '^[A-Za-z0-9_.]+$')) -or
            ($p.Contains('aim_upper') -and ($p.aim_upper -isnot [bool] -or ($p.aim_upper -and $p.ranged -ne $true))) -or
            ($p.Contains('visible_melee') -and $p.visible_melee -isnot [bool]) -or
            ($p.Contains('tile_jump') -and $p.tile_jump -isnot [bool]) -or
            ($p.Contains('break_object') -and
                ($p.break_object -cnotmatch '^[A-Za-z0-9_.]+$' -or $p.visible_melee -ne $true)) -or
            ($p.aim_ground -and $p.aim_ground.Count -ne 3) -or
            ($p.inventory_slot -and $p.inventory_slot -notin (1..8)) -or
            ($p.heal -and ($p.heal.Keys | Where-Object { $_ -cnotin 'slot','at_health' })) -or
            ($p.until_var -and ($p.until_var.Keys | Where-Object { $_ -cnotin 'name','value' }))) { throw "$id invalid landmark" }
    }
    # Permit only portable input tokens. Reject embedded paths and extra viewer options.
    if (($r | ConvertTo-Json -Depth 10 -Compress) -cmatch '[^A-Za-z0-9 ._:"{},\[\]-]|--|[A-Za-z]:[^:]') {
        throw "$id nonportable route"
    }
    $label
}

function Test-ReplayDeath([string]$ViewerLog) {
    $ViewerLog -match '(?m)^walk-route: Connor entered Die\b|^state: [^\r\n]*\bDie owns the animation\b'
}

function Invoke-Stage($Stage, [string]$Directory, [string]$Previous, [switch]$Final) {
    $Directory = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Directory)
    $saves = Join-Path $Directory 'slots'
    $null = New-Item -ItemType Directory -Path $saves
    $copy = Join-Path $saves 'slot-1.json'
    Copy-Item -LiteralPath $Previous -Destination $copy
    $hash = (Get-FileHash -LiteralPath $Previous).Hash
    if ($null -eq $Stage.route) {
        # Reload-only legs must not add movement after loading.
        $arguments = $fixedArgs[0..4] + $Stage.inputs
    } else {
        $Stage.route | ConvertTo-Json -Depth 10 -Compress | Set-Content -LiteralPath (Join-Path $Directory 'route.json') -Encoding utf8NoBOM
        $arguments = $fixedArgs + $Stage.inputs
    }
    $arguments | Set-Content -LiteralPath (Join-Path $Directory 'args.txt') -Encoding utf8NoBOM

    # ArgumentList preserves spaces and apostrophes. Only the copied slot is visible to this viewer.
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.WorkingDirectory = $Directory
    $start.UseShellExecute = $false
    $start.Environment['KQ8_SAVE_DIR'] = $saves
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($word in @('--game',$install) + $arguments) { $start.ArgumentList.Add($word) }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $process.StandardInput.Close()
        $out = $process.StandardOutput.ReadToEndAsync()
        $err = $process.StandardError.ReadToEndAsync()
        if ($Final) {
            # killGame freezes simulation updates. Credits advance on wall time.
            $log = Join-Path $Directory 'kq8-artifacts/logs/viewer.log'
            $clock = [Diagnostics.Stopwatch]::StartNew()
            while (!$process.WaitForExit(500) -and $clock.Elapsed.TotalSeconds -lt 360) {
                if (!(Test-Path -LiteralPath $log)) { continue }
                $progress = Get-Content -LiteralPath $log -Raw
                if ($progress -match '(?s)credits: returned to Main after one-second theme fade.*frames=' -or
                    $progress -match 'awaiting acknowledgement|presentation: missing movie' -or
                    (Test-ReplayDeath $progress)) { break }
            }
            if (!$process.HasExited) { $process.Kill(); $process.WaitForExit() }
        } elseif (!$process.WaitForExit(300000)) { $process.Kill(); $process.WaitForExit(); throw "Timeout in $Directory" }
        $out.Result | Set-Content -LiteralPath (Join-Path $Directory 'run.out')
        $err.Result | Set-Content -LiteralPath (Join-Path $Directory 'run.err')
        if (!$Final -and $process.ExitCode -ne 0) { throw "Viewer failed in $Directory with exit code $($process.ExitCode)" }
    } finally {
        if (!$process.HasExited) { $process.Kill(); $process.WaitForExit() }
        $process.Dispose()
    }
    if ((Get-FileHash -LiteralPath $copy).Hash -ne $hash) { throw "Slot 1 changed in $Directory" }
}
