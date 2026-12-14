#Requires -Version 7.0
[CmdletBinding()]
param(
    [switch]$List, [string]$TestExe, [string]$Viewer,
    [string]$Game=$env:KQ8_GAME_DIR, [string]$Slot, [string]$OutputRoot,
    [string]$From='Paddle', [string]$Through, [switch]$Fast,
    [ValidateRange(1,86400)][int]$TestTimeoutSeconds=900
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot '../m6-test-process.ps1')
# Each row is the destination, input variable stem, test and exact sequence of created slots.
$table=@'
Paddle DEAD_CITY_ARRIVAL entrance_archers_and_paddle FirstHallPaddle FirstHallReload
Pedestals DEAD_CITY_PADDLE four_paddle_pedestals_open_the_death_hall FirstPedestal SecondPedestal ThirdPedestal HallOpened
Tiles DEATH_HALL opened_doors_to_tile_floor TileEntry
MazeKey TILE_ENTRY restored_letter_sequence_earns_deaths_key TileD DeathMazeKey MazeKeyReload
Equipment DEATH_KEY hall_combat_drops_replace_the_axe_and_reload HallEquipment HallEquipmentReload
Gate HALL_EQUIPMENT equipped_connor_defeats_the_three_maze_guards ArmedMazeGate MazeSentries MazeGuardsReload
Corner MAZE_GUARDS gate_drops_and_northwest_passage_reload NorthMazeCorner NorthCornerReload
Junction NORTH_MAZE_CORNER northern_mace_guard_and_archers_reload NorthMazeGuards NorthJunctionReload
Supplies NORTH_JUNCTION northern_drops_equip_mace_and_heal_before_the_cell_gate NorthRoadSupplies NorthSuppliesReload
OuterGuard NORTH_SUPPLIES outer_mace_guard_retreats_after_running_and_reloads OuterMaceGuard OuterGuardReload
Corridor OUTER_GUARD first_hall_supplies_heal_the_return_to_the_outer_corridor HallHerbs RestockedCorridor CorridorSuppliesReload
WesternPatrol CORRIDOR_SUPPLIES supplied_western_patrol_victory_and_award_reload WesternContact WesternPatrol WesternPatrolReload
RiverWeeper WESTERN_PATROL_RELOAD earned_crossbow_defeats_the_river_weeper_and_restores_its_award RiverWeeper RiverWeeperReload
BoathouseGuard RIVER_WEEPER earned_mace_clears_the_boathouse_guard_and_reloads BoathouseGuard BoathouseGuardReload
Ferryman BOATHOUSE_GUARD four_ferryman_topics_earn_knowledge_and_reload FerrymanTopic1 FerrymanTopic2 FerrymanTopic3 FerrymanTopic4 FerrymanKnowledgeReload
WesternRock FERRYMAN_KNOWLEDGE western_archers_and_rock_survive_reload WesternRock WesternRockReload
FirstSylphBlock WESTERN_ROCK first_sylph_block_lights_its_tower_and_reloads FirstSylphBlock FirstSylphBlockReload
SylphSummoned FIRST_SYLPH_BLOCK all_four_sylph_plates_summon_her_once_and_reload SylphSummoned SylphSummonedReload
Sylph SYLPH_SUMMONED three_sylph_topics_award_experience_once_and_reload SylphTopic1 SylphTopic2 SylphTopic3 SylphKnowledgeReload
SouthernPassage SYLPH_KNOWLEDGE sylph_to_southern_passage_preserves_campaign_and_reloads SouthernPassage SouthernPassageReload
PassageWeeper SOUTHERN_PASSAGE passage_weeper_with_earned_crossbow_survives_reload PassageWeeper PassageWeeperReload
SecondRock PASSAGE_WEEPER second_placed_rock_is_picked_up_and_reloaded SecondRock SecondRockReload
SylphWell SECOND_ROCK earned_return_to_sylph_well_heals_through_visible_clicks_and_reloads SylphWellHealed SylphWellReload
CentralGuards SYLPH_WELL central_passage_guards_with_earned_mace_survive_reload CentralPrepared CentralGuards CentralGuardsReload
CentralSupplies CENTRAL_GUARDS central_guard_drops_heal_and_preserve_supplies_after_reload CentralSupplies CentralSuppliesReload
WesternPassage CENTRAL_SUPPLIES western_passage_guard_uses_earned_strength_and_reloads_after_expiry WesternPassageGuard WesternPassageReload
GraveyardEntrance WESTERN_PASSAGE graveyard_entrance_preserves_earned_state_and_reloads GraveyardEntrance GraveyardEntranceReload
GraveyardWell GRAVEYARD_ENTRANCE graveyard_return_to_the_well_heals_and_preserves_campaign GraveyardWell GraveyardWellReload
HealedGraveyard GRAVEYARD_WELL healed_return_to_graveyard_preserves_health_and_earned_state HealedGraveyard HealedGraveyardReload
WesternPlateHeld HEALED_GRAVEYARD healed_graveyard_zombie_and_western_plate_survive_reload WesternPlateHeld WesternPlateHeldReload
WesternPlateReleased WESTERN_PLATE western_plate_release_disables_portal_and_reloads WesternPlateReleased WesternPlateReleasedReload
WesternPlateRock WESTERN_PLATE_RELEASED earned_rock_holds_western_portal_open_after_reload WesternPlateRock WesternPlateRockReload
WesternPortal WESTERN_PLATE_ROCK earned_rock_opens_the_western_portal_and_first_crossing_reloads WesternPortalApproach WesternPortalCrossed WesternPortalCrossedReload
SkullWesternArcher WESTERN_PORTAL earned_crossbow_defeats_the_western_skull_archer_and_reloads SkullWesternArcher SkullWesternArcherReload
SkullReturnWell SKULL_WESTERN_ARCHER skull_return_portal_and_sylph_healing_preserve_the_earned_victory SkullReturnPortal SkullReturnWell SkullReturnWellReload
SkullEasternArcher SKULL_RETURN_WELL healed_return_defeats_the_eastern_skull_archer_and_reloads HealedSkullChamber SkullEasternArcher SkullEasternArcherReload
SkullRiver SKULL_EASTERN_ARCHER original_blocks_and_jumps_cross_the_skull_river_and_reload SkullLowerBlock SkullHigherBlock SkullRiverCrossed SkullRiverCrossedReload
GoodSkull SKULL_RIVER_CROSSED earned_good_skull_and_its_shelf_replacement_survive_reload GoodSkull GoodSkullReload
SkullChamberPotion GOOD_SKULL skull_chamber_potion_is_earned_and_reloaded_with_the_good_skull SkullChamberPotion SkullChamberPotionReload
SkullReturn SKULL_POTION carry_good_skull_back_across_the_river_and_reload SkullReturned SkullReturnedReload
'@
$prev='DeadCityReload'
$stages=foreach ($line in ($table.Trim() -split '\r?\n')) {
    $name,$var,$test,$labels=$line.Trim() -split '\s+'
    # Equipment has an independent reload check. The gate takes the
    # original equipment save, matching the Rust test's own return value.
    $output = if ($name -eq 'Equipment') { 'HallEquipment' } else { @($labels)[-1] }
    [pscustomobject]@{
        Stage=$name; InputLabel=$prev; OutputLabel=$output
        EnvVar="KQ8_${var}_SLOT"; Test="dead_city::$test"; Labels=@($prev)+@($labels)
    }
    $prev=$output
}
if (!$Through) { $Through=$stages[-1].Stage }
$fromId=[array]::IndexOf($stages.Stage,$From)
$toId=[array]::IndexOf($stages.Stage,$Through)
if ($fromId -lt 0 -or $toId -lt $fromId) { throw 'Unknown or reversed stage selection. Use -List for exact names.' }
$stages=@($stages[$fromId..$toId])
if ($List) { $stages | Select-Object Stage,InputLabel,OutputLabel,EnvVar,Test; return }
function Get-NormalSlot([string]$Path,[string]$Label) {
    $s=Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json -AsHashtable
    $j=$s.journey
    if ($s.label -cne $Label -or $s.world -cne 'DeadCity' -or $j.combat_level -ne 1 -or
        $j.ai_off -isnot [bool] -or $j.ai_off -or $j.god_mode -isnot [bool] -or $j.god_mode -or
        $s.connor_dying -isnot [bool] -or $s.connor_dying -or $j.stats.stats[0] -le 0) {
        throw "Not a live Normal Dead City slot labelled $Label at $Path"
    }
    [pscustomobject]@{file=$Path;label=$Label;world=$s.world;hp=$j.stats.stats[0];lvl=$j.stats.level;xp=$j.stats.stats[4];normal=$true;sha256=(Get-FileHash -LiteralPath $Path).Hash}
}
foreach ($key in 'TestExe','Viewer','Game','Slot') {
    $v=Get-Variable -Name $key -ValueOnly
    if (!$v) {throw "Supply -$key"}
    Set-Variable -Name $key -Value (Resolve-Path -LiteralPath $v).Path
}
if (!$OutputRoot) { throw 'Supply a new -OutputRoot directory' }
if (Test-Path -LiteralPath $OutputRoot) {throw 'Choose a new output directory.'}
$prev=Get-NormalSlot $Slot $stages[0].InputLabel
$options=Join-Path $Game 'Options.cs'
$optionsHash=(Get-FileHash -LiteralPath $options).Hash
$OutputRoot=(New-Item -ItemType Directory -Path $OutputRoot).FullName
Write-Host "Output $OutputRoot"
foreach ($stage in $stages) {
    $log=Join-Path $OutputRoot ($stage.Stage+'.log')
    $dir=(New-Item -ItemType Directory -Path (Join-Path $OutputRoot $stage.Stage)).FullName
    Write-Host "Running $($stage.Stage) from $($prev.label) at $($prev.hp) HP"
    $psi=[Diagnostics.ProcessStartInfo]::new($TestExe)
    $psi.WorkingDirectory=$dir
    foreach ($key in @($psi.Environment.Keys)) {
        if ($key -like 'KQ8_*_SLOT' -or $key -in 'KQ8_SKULL_RIVER_CHECKPOINT','KQ8_TEST_REPLAY_CLOCK') {$null=$psi.Environment.Remove($key)}
    }
    $psi.Environment['KQ8_GAME_DIR']=$Game
    $psi.Environment['KQ8_EARLY_VIEWER']=$Viewer
    $psi.Environment['KQ8_EARLY_OUTPUT_DIR']=$dir
    $psi.Environment[$stage.EnvVar]=$prev.file
    if ($Fast) { $psi.Environment['KQ8_TEST_REPLAY_CLOCK']='1' }
    foreach ($arg in @($stage.Test,'--ignored','--exact','--test-threads=1')) {$psi.ArgumentList.Add($arg)}
    try {
        $result=Invoke-LoggedTestProcess $psi $log $TestTimeoutSeconds
    } finally {
        if ((Get-FileHash -LiteralPath $options).Hash -ne $optionsHash) {throw "Options.cs changed during $($stage.Stage)"}
        if ((Get-FileHash -LiteralPath $prev.file).Hash -ne $prev.sha256) {throw "Source save changed during $($stage.Stage)"}
    }
    if ($result.ExitCode -ne 0 -or $result.Report -notmatch 'test result: ok\. 1 passed; 0 failed') {
        throw "Failed $($stage.Stage). Inspect $log"
    }
    $folders=@(Get-ChildItem -LiteralPath $dir -Recurse -Directory -Filter slots)
    if ($folders.Count -ne 1) {throw "Expected one slots directory under $dir"}
    $slots=$folders[0].FullName
    if (@(Get-ChildItem -LiteralPath $slots -Filter 'slot-*.json' -File).Count -ne $stage.Labels.Count) {throw "Unexpected slot count in $slots"}
    $records=for ($i=0;$i -lt $stage.Labels.Count;$i++) {
        $rec=Get-NormalSlot (Join-Path $slots "slot-$($i+1).json") $stage.Labels[$i]
        if ($i -eq 0 -and $rec.sha256 -ne $prev.sha256) {throw "Wrong input copy in $slots"}
        $rec | Select-Object *,@{Name='copied';Expression={$i -eq 0}},@{Name='stage';Expression={$stage.Stage}},
            @{Name='sidecheck';Expression={$rec.label -eq 'HallEquipmentReload'}}
    }
    $prev=$records[[array]::IndexOf($stage.Labels,$stage.OutputLabel)]
    $checkpoint=Join-Path $OutputRoot ($prev.label+'.json')
    [IO.File]::Copy($prev.file,$checkpoint)
    if ((Get-FileHash -LiteralPath $checkpoint).Hash -ne $prev.sha256) {throw "Copy changed at $checkpoint"}
    $records | Export-Csv -NoTypeInformation -Append -LiteralPath (Join-Path $OutputRoot 'verified.csv')
    Write-Host "Verified $($prev.label)  $($prev.hp) HP  level $($prev.lvl)  XP $($prev.xp)"
}
