#Requires -Version 7.0
# Replay the first Temple 1 steps from the earned Snowexit arrival.
[CmdletBinding(DefaultParameterSetName='Replay')]
param(
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Slot,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Game,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$Viewer,
    [Parameter(Mandatory,ParameterSetName='Replay')][string]$OutputRoot,
    [Parameter(ParameterSetName='Replay')][string]$From,
    [Parameter(ParameterSetName='Replay')][string]$Through,
    [Parameter(Mandatory,ParameterSetName='List')][switch]$List
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../m6-replay.ps1')

$legs=@(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'approach.jsonl') |
    ForEach-Object { $_ | ConvertFrom-Json -AsHashtable })
$names=@(foreach ($leg in $legs) { Test-StageInputs $leg.replay -AllowStationary })
if (!$names.Count -or ($names | Select-Object -Unique).Count -ne $names.Count) {
    throw 'Empty Temple approach or duplicate checkpoint'
}
if ($List) { $names; return }

$first=if ($From) {[array]::IndexOf($names,$From)} else {0}
$last=if ($Through) {[array]::IndexOf($names,$Through)} else {$names.Count-1}
if ($first -lt 0 -or $last -lt $first) { throw 'Choose consecutive checkpoints from -List' }
$previous=(Resolve-Path -LiteralPath $Slot).Path
$exe=(Resolve-Path -LiteralPath $Viewer).Path
$install=(Resolve-Path -LiteralPath $Game).Path
$root=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputRoot)
$relative=[IO.Path]::GetRelativePath($install,$root)
if ((Test-Path -LiteralPath $root) -or
    (![IO.Path]::IsPathRooted($relative) -and $relative -notmatch '^\.\.([\\/]|$)')) {
    throw 'Choose a new output directory outside the GOG installation'
}

function Read-ApproachSave([string]$Path,[string]$Label) {
    $save=Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $j=$save.journey
    $world=if ($Label -ceq 'Temple2LinkedEntryNormal') {'temple2'} else {'temple1'}
    if ($save.label -cne $Label -or $save.world -cne $world -or $j.combat_level -ne 1 -or
        $j.god_mode -ne $false -or $j.ai_off -ne $false -or $j.stats.stats[0] -le 0 -or
        $save.connor_dying -or $save.combat_death -or $save.conversation.hands_off -or
        $save.view_flags.script_locked) {
        throw "$Path expected a living Normal $world save with control restored and AI active"
    }
    foreach ($piece in 1..4) {
        if (!($j.items | Where-Object { $_.kind -ceq "INVITEM_Piece$piece" -and $_.quantity -eq 1 })) {
            throw "$Path missing Mask piece $piece"
        }
    }
    $save
}
$label=if ($first -eq 0) {'IceWorldTempleEntryNormal'} else {$names[$first-1]}
$null=Read-ApproachSave $previous $label
$null=New-Item -Path $root -ItemType Directory

for ($i=$first;$i -le $last;$i++) {
    $leg=$legs[$i]
    $name=$names[$i]
    $dir=Join-Path $root $name
    Invoke-Stage $leg.replay $dir $previous
    $log=Get-Content -LiteralPath (Join-Path $dir 'kq8-artifacts/logs/viewer.log') -Raw
    $run=Get-Content -LiteralPath (Join-Path $dir 'run.out') -Raw
    if ((Test-ReplayDeath $log) -or $run -notmatch '(?m)^RESULT: PASS' -or
        !$log.Contains('save restored in temple1 ')) {
        throw "$name did not finish after loading the previous Temple 1 save"
    }
    foreach ($pattern in $leg.log) {
        if ($log -notmatch $pattern) { throw "$name missed a required gameplay event. See $dir." }
    }
    $inputHash=(Get-FileHash -LiteralPath $previous).Hash
    $previous=Join-Path $dir 'slots/slot-2.json'
    $s=Read-ApproachSave $previous $name
    foreach ($kind in $leg.items.Keys) {
        $quantity=($s.journey.items | Where-Object kind -ceq "INVITEM_$kind" |
            Measure-Object quantity -Sum).Sum
        if ([int]$quantity -ne $leg.items[$kind]) { throw "$name unexpected quantity of $kind" }
    }
    foreach ($object in $leg.gone) {
        if ($object -cnotin $s.kept.temple1.gone) { throw "$name expected $object to stay gone" }
    }
    [pscustomobject]@{
        Stage=$name; InputSHA256=$inputHash; World=$s.world; File=$previous
        HP=$s.journey.stats.stats[0]; XP=$s.journey.stats.stats[4]
        SHA256=(Get-FileHash -LiteralPath $previous).Hash
    } | Export-Csv -LiteralPath (Join-Path $root 'verified.csv') -NoTypeInformation -Append
    Write-Output "Passed $name with $($s.journey.stats.stats[0]) health"
}
