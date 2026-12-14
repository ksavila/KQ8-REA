# M6 Dead City replays

## Supply detour and Skeleton King

From an earned `DC39` save, this 28-stage replay keeps a Crystal
in the jail, saves and reloads on the first tower rope, collects
supplies and returns to the bridge. It verifies both guards, all
four archers and the Skeleton King defeat on Normal. It collects
the King's drops, reveals the altar doorway and retrieves Azriel's
Hammer after the altar scene and spirit crossing.

```powershell
$check = @{
    Game = $env:KQ8_GAME_DIR
    Viewer = './target/release/kq8-viewer.exe'
    Slot = './target/campaign-01/DC39/DC39/slots/slot-2.json'
    OutputRoot = './target/king-approach-01'
    Fast = $true
}
& ./scripts/m6-dead-city/Invoke-KingApproach.ps1 @check
```

Set `KQ8_GAME_DIR` to your GOG installation and use a `DC39` save
from the main campaign output for `Slot`. The replay writes
verified stages and save hashes to `verified.csv`.
Use `-List` to see the stages, or `-From` with the previous verified
save to resume.

## From the King's loot to Swamp

Run this sequence from the earned `DC77` save produced by
`Invoke-KingApproach.ps1`. It uses Normal difficulty, with enemies
active, and completes without manual input. Run from the project root
in PowerShell 7, using a fresh output directory.

```powershell
& ./scripts/m6-dead-city/Invoke-AltarExit.ps1 -Game "../../../King's Quest 8 GOG" -Viewer ./target/release/kq8-viewer.exe -Slot ./target/m6-king-loot-verified/DC77/slots/slot-2.json -OutputRoot ./target/m6-altar-exit-recheck -Fast
```

Expect 26 `Passed` lines ending with `SwampReload` and a
`verified.csv` with matching save hashes between stages. The last
save is alive in Swamp with the Hammer, King Sword and first Mask
piece. `-List` shows the stages. To resume, use `-From` with the
next stage ID and give `-Slot` the preceding stage's verified save.

## Prophet Tree departure

Use the `SwampReload` save to check the conversation and the
reported movement problem. The five stages speak to the tree, pay
11 coins through the game's HUD, reload, and verify that Connor
walks away with the camera following again.

```powershell
& ./scripts/m6-dead-city/Invoke-Campaign.ps1 -Swamp -Game "../../../King's Quest 8 GOG" -Viewer ./target/release/kq8-viewer.exe -From SwampProphetEast -Through SwampProphetDeparted -Slot ./target/m6-altar-exit-verified/SwampReload/slots/slot-2.json -OutputRoot ./target/m6-prophet-recheck -Fast
```

Expect five passed stages and a final `SwampProphetDeparted` save
with positive health, 39 coins and 54,790 experience.

## Hearing Horn and Whispering Weeds

Start with the campaign's `SwampReload` save. The replay gathers supplies,
clears access to the Horn, picks it up and reloads before going to the
Whispering Weeds. Expect 23 passed stages ending at `SwampWispEastRing`
with the secret learned and the Horn spent. The launcher writes
`verified.csv` with the save hashes. Use PowerShell 7 and a new output
directory.

```powershell
$game = $env:KQ8_GAME_DIR
$swamp = (Import-Csv ./target/campaign-01/verified.csv | Where-Object Stage -eq SwampReload).File
& ./scripts/m6-dead-city/Invoke-SwampHorn.ps1 -Game $game -Viewer ./target/release/kq8-viewer.exe -Slot $swamp -OutputRoot ./target/swamp-horn-recheck -Fast
```

An earned `SwampWispFarBank` save can also run the nine checks from
the plant channel through the Wisps and the flower. This includes
saving during the introduction, completing it after reloading, and
then reloading again with the protection and moving away.

```powershell
$farBank = './target/m6-normal-swamp-wisp-far-bank-north/SwampWispFarBank/slots/slot-2.json'
& ./scripts/m6-dead-city/Invoke-SwampHorn.ps1 -Game $game -Viewer ./target/release/kq8-viewer.exe -Slot $farBank -OutputRoot ./target/swamp-wisps-recheck -From SwampWispPlantChannel -Through SwampPoisonProtectionReload -Fast
```

The protected return checks visible sword swings, the full-health level
increase and the trip back through the central crossing. Expect eight
passed stages through `SwampProtectedSouthernShore`.

```powershell
$protected = './target/m6-normal-swamp-wisps-immunity-reload/SwampPoisonProtectionReload/slots/slot-2.json'
& ./scripts/m6-dead-city/Invoke-SwampHorn.ps1 -Game $game -Viewer ./target/release/kq8-viewer.exe -Slot $protected -OutputRoot ./target/swamp-return-recheck -From SwampWispBasinPlantSafe -Through SwampProtectedSouthernShore -Fast
```

From the earned west-ridge save, six more stages test the Witch
fight. The replay uses cover and visible Hammer throws, then saves
with the Witch defeated and her experience awarded.

```powershell
$westRidge = './target/m6-normal-swamp-witch-west-ridge-clear/SwampWitchWestRidge/slots/slot-2.json'
& ./scripts/m6-dead-city/Invoke-SwampHorn.ps1 -Game $game -Viewer ./target/release/kq8-viewer.exe -Slot $westRidge -OutputRoot ./target/swamp-witch-recheck -From SwampWitchWallCover -Through SwampWitchDefeatedNormal -Fast
```

Continue from an earned `SwampBowGroveRidge` save with the Witch
defeated to test the Bow pickup, gate and first tower ramp. The
replay checks the 25,000 experience gate reward, walks through the
gate after a reload and jumps the middle arrow lane without damage.
To continue, set `-Through SwampHenchmanHandEarnedNormal`. The
additional stages disable the tower plate, open the chest, defeat
the Henchman across a reload and pick up the Hand. This segment
uses the named melee diagnostic for the Henchman duel.

```powershell
$grove = './target/m6-normal-swamp-bow-grove-ridge/SwampBowGroveRidge/slots/slot-2.json'
& ./scripts/m6-dead-city/Invoke-SwampHorn.ps1 -Game $game -Viewer ./target/release/kq8-viewer.exe -Slot $grove -OutputRoot ./target/swamp-tower-recheck -From SwampShortBowEarnedNormal -Through SwampPlateApproachNormal -Fast
```

From the first Fiend tower rope, the next segment checks both climbs,
the Hand door, every tile jump and the Golden Ladle reward.

```powershell
$rope = './target/m6-normal-swamp-hand-fiend-rope-tree-bypass/SwampHandFiendRopeFoot/slots/slot-2.json'
& ./scripts/m6-dead-city/Invoke-SwampHorn.ps1 -Game $game -Viewer ./target/release/kq8-viewer.exe -Slot $rope -OutputRoot ./target/swamp-fiend-room-recheck -From SwampFiendFirstRopeTop -Through SwampGoldenLadleEarnedNormal -Fast
```

## Unattended run from New Game

Use PowerShell 7 in the repository root on a Windows machine with
graphics and your GOG copy. Set `KQ8_GAME_DIR` to the installation
folder before running. No existing save, manual gameplay or
interactive prompt is needed. A working Rust toolchain is required.

```powershell
cargo build --locked --release -p kq8-viewer --bin kq8-viewer
if ($LASTEXITCODE) { throw 'Viewer build failed' }
$campaign = './scripts/m6-dead-city/Invoke-Campaign.ps1'
& $campaign -Swamp -List
& $campaign -Swamp -OutputRoot ./target/campaign-swamp -Fast
```

The Swamp route has 238 stages. It follows the main route through the
Round Key, takes the tower supplies to the Skeleton King, then runs
the altar and bridge checks. It ends at `SwampReload` in the same
campaign. Pass `-Swamp` on subsequent resume commands for this route.
The default 191-stage route ends after the two bridge guards at
`DC56`. See the [report](../../docs/m6-region-evidence.md) for the
save continuity checks.

Omit `-OutputRoot` to use a new folder under `target`. A run can end
early with `-Through DC05`, for example. The runner compiles the
integration test when needed, or accepts a prebuilt `-TestExe`.
It stops on failure and writes `failure.txt` with the failed stage.
`-TestTimeoutSeconds` sets the deadline for each Rust integration
test. The default is one hour in the combined launcher and 15 minutes
in the standalone hall runner. A timeout stops the test process tree
and keeps its output. Only passes appear in the root `verified.csv`. Each subsequent input
must match its predecessor byte for byte. To continue a stopped run,
pass its report. The launcher verifies each recorded save and starts
with the next stage in a new output folder.

```powershell
& $campaign -ResumeFrom ./target/campaign-01/verified.csv -Fast
```

Keep the original report and saves together. Use `-Through` to stop
at an earlier checkpoint. Use `-List` with `-ResumeFrom` to preview
which checks will run.

## Individual sections

The following examples use earlier outputs from the automated run.
Run only the section you need, with a fresh destination.

### Normal campaign

`Invoke-NormalRoute.ps1` chains the Windows integration tests. It
starts with the Rust `DeadCityReload` save from the end of Daventry.
Use `-List` for the available stages and required input labels. A
listed test can still fail. [Recorded results](../../docs/m6-region-evidence.md)
show how far a linked campaign has actually reached.

Run in PowerShell 7 at the repository root. The following builds the
test program and runs the first hall through the letter puzzle. For
a shorter check, supply a matching later input and select that stage
with `-From` and `-Through`. Always use a new output directory.

```powershell
$messages = cargo test --locked --release -p kq8-viewer --test daventry_cottage_shield --no-run --message-format=json
if ($LASTEXITCODE) { throw 'Test build failed' }
$test = $messages | ForEach-Object { $_ | ConvertFrom-Json } |
    Where-Object { $_.target.name -eq 'daventry_cottage_shield' -and $_.executable }
$route = @{
    TestExe = $test.executable
    Viewer = './target/release/kq8-viewer.exe'
    Game = $env:KQ8_GAME_DIR
    Slot = (Import-Csv ./target/campaign-01/verified.csv | Where-Object Stage -eq NewGame).File
    OutputRoot = './target/dead-city-first-hall'
}
& ./scripts/m6-dead-city/Invoke-NormalRoute.ps1 @route -From Paddle -Through MazeKey
```

Each test loads a copy of the previous slot through the menu. The
runner checks the file hashes, difficulty, health, AI, game settings
and output labels. It stops on a failure and retains the logs.
Only successful stages enter `verified.csv`. The equipment test
checks both the pickup and its reload, then uses the original pickup
save for the spike gate.

The default clock runs at normal speed. The optional `-Fast` switch
uses two drawn frames per simulated 15 Hz update for these muted
tests. A faster replay can change camera or enemy timing slightly.
Use the normal clock to check a suspected timing issue.

The 40th stage, `SkullReturn`, starts at `SkullChamberPotionReload`.
It checks the running jump to the south bank, portal six, inventory,
the plate rock and the first reload after returning. A passing
`SkullReturnedReload` places Connor back in the central area. The
later Square and Round Key replay needs a different starting save.

## Central chamber and eastern plate

Start with the `SkullReturnedReload` output of the Normal campaign.
The next replay returns to the Sylph's well, defeats the eastern
guards and zombies, and throws a carried rock onto the fourth plate.
A reload checks that the rock is still there and both portal triggers
are active. The game decides where the rock lands.

```powershell
& ./scripts/m6-dead-city/Invoke-CentralRoute.ps1 -List
$central = @{
    Viewer     = './target/release/kq8-viewer.exe'
    Game       = $env:KQ8_GAME_DIR
    Slot       = (Import-Csv ./target/campaign-01/verified.csv | Where-Object Stage -eq SkullReturn).File
    EarlyShield = $true
    OutputRoot = './target/central-dead-city'
}
& ./scripts/m6-dead-city/Invoke-CentralRoute.ps1 @central -Through RockPlateReload -Fast
```

Expect 25 stages through `RockPlateReload`, level 12 and 4,330
experience. The December 13 return save with 55 health finished this
section with 46 health. Combat outcomes can vary. The runner stops
if a checkpoint fails. Use `-From` with the preceding stage's
`slots/slot-2.json` and a new output folder to resume. The
[travel report](../../docs/m6-region-evidence.md) records which
later stages have been verified.

For the newer 63-health return from the skull chamber, add
`-EarlyShield` when starting this route or resuming through
`ObeliskGap`. In that run the guard followed Connor
around the bend while the archers were still active. The alternate
route uses his earned Shield potion sooner and fights the guard
before walking back. It also waits for the next eastward turn to
finish, for the third zombie's experience to arrive, for a longer
visit to the well and for two bridge landings. At the Mold ridge it
starts the fight before the guard moves behind the obelisk and
allows time to recover from a hit on the return. On the shield trip
it turns south sooner and moves on promptly at the two exposed bends.
Both approaches require the same first three defeats and 800 experience.
Always resume from the preceding save in the same playthrough.

### Feather and scales

Continue the previous example in the same PowerShell session.
Use the existing `$central` paths and a fresh output folder.

```powershell
$central.Slot = Join-Path $central.OutputRoot 'RockPlateReload/slots/slot-2.json'
$central.OutputRoot = './target/central-scales'
& ./scripts/m6-dead-city/Invoke-CentralRoute.ps1 @central -From ReturnNorth -Through ScalesReturn -Fast
```

Expect another 48 stages. Connor visits the bridge twice, trades the
Good Skull, picks up the feather, then moves the rock to plate three.
At the scales, the feather goes on the right and Connor stands on the
left. The next load starts during his exit. Expect `ScalesReturn` in
the central chamber at level 13, 130 health and 1,250 experience.
The Mold is available in the world and the camera follows Connor.
The [campaign report](../../docs/m6-region-evidence.md) separates
verified stages from the remaining recorded inputs.

### Bring the Mold to the Sylph

Continue from the scales in the same PowerShell session.

```powershell
$central.Slot = Join-Path $central.OutputRoot 'ScalesReturn/slots/slot-2.json'
$central.OutputRoot = './target/central-mold'
& ./scripts/m6-dead-city/Invoke-CentralRoute.ps1 @central -From MoldCentral -Through PostMoldSylph2 -Fast
```

Expect 28 stages. The rock goes back to plate four, Connor retrieves
the Mold, returns around the western side of the pillar and heals
at the well. The first offer keeps both the Mold and the Mask piece.
The second hands over the Mold. Expect level 13, 130 health,
7,750 experience and control restored after the conversation.
The shield exchange comes later.

### Retrieve and rust the shield

```powershell
$central.Slot = Join-Path $central.OutputRoot 'PostMoldSylph2/slots/slot-2.json'
$central.OutputRoot = './target/central-shield'
& ./scripts/m6-dead-city/Invoke-CentralRoute.ps1 @central -From RustShieldWestRidge -Through EarnedRiverRust -Fast
```

Expect 14 stages. Connor picks up one Broken Shield in first person.
The river changes it into a Rusted Broken Shield and awards 2,000
experience. Two running jumps on the approach helped Connor leave
the river with 77 health, level 13 and 9,750 experience.

### Return the shield and check the spell

```powershell
$central.Slot = Join-Path $central.OutputRoot 'EarnedRiverRust/slots/slot-2.json'
$central.OutputRoot = './target/central-spell'
& ./scripts/m6-dead-city/Invoke-CentralRoute.ps1 @central -From WestBank -Through PostSylphWellReload -Fast
```

Expect ten stages. Connor jumps west at the ridge, returns the rusted
shield and gains five protection and 5,000 experience. The well restores
him to 130 health. After reloading, expect 17 protection, 14,750 experience,
no shield in inventory and the Sylph's spell still active.

### Reach the key corridor

```powershell
$central.Slot = Join-Path $central.OutputRoot 'PostSylphWellReload/slots/slot-2.json'
$central.OutputRoot = './target/central-corridor'
& ./scripts/m6-dead-city/Invoke-CentralRoute.ps1 @central -From CentralSouth -Through SquareKeyNorthEast -Fast
```

Expect five stages. The last save is
`./target/central-corridor/SquareKeyNorthEast/slots/slot-2.json`.
The four fight-room panels should still be closed, the guard alive
and both keys still to collect. Use this save for the next replay.

## Square and Round Keys

This Windows PowerShell 7 replay covers the stretch from the northeast
corridor through the Square Key chest, fight room and Round Key to the
Sylph's well. It uses the same isolated [replay launcher](../m6-replay.ps1)
as the [Temple replay](../m6-temples/README.md).

Start with the matching Rust save from the northeast corridor at
approximately (163804, 113824), before receiving the Square Key. The
recorded route starts with 94 health, the Mace and small crossbow on
Normal. The replay finds the Round Key in the current save and uses
the health remaining after combat to calculate how many times to
drink. An unrelated save can still have a different camera direction,
guards or quest state. Only player inputs are included.

Run from the repository root with a local GOG installation and a new
output directory.

```powershell
cargo build --locked --release -p kq8-viewer --bin kq8-viewer
$run = @{
    Viewer     = './target/release/kq8-viewer.exe'
    Game       = $env:KQ8_GAME_DIR
    Slot       = (Import-Csv ./target/campaign-01/verified.csv | Where-Object Stage -eq SquareKeyNorthEast).File
    OutputRoot = './target/dead-city-replay'
}
& ./scripts/m6-dead-city/Invoke-DeadCity.ps1 @run
```

Each stage loads a copy of the previous slot and saves into a new folder.
Use `-List` to see all 17 stages. The standalone key runner defaults to
the first eight and stops at DC26. To replay a single stage, pass
its name to both `-From` and `-Through` with the preceding slot and a
fresh output directory.

The runner checks location, life, difficulty, AI, inventory, fight-room
panels, the guard's defeat and every visible well click. The archived
run needed 20 drinks to go from 32 to 130 health. The linked replay
reached the well with 12 health and needed 24 drinks.
Success ends at DC26 with 130 health and one Round Key. This is an
intermediate checkpoint.

## Round Key door and jail

To continue after the well, run these checks in the same session as
the standalone key replay.

```powershell
$run.Slot = Join-Path $run.OutputRoot 'DC26/slots/slot-2.json'
$run.OutputRoot = './target/round-door-switches'
& $campaign @run -From DC31 -Through DC52 -Fast
```

The nine stages check that both Crystals drop and enter inventory,
the Round Key opens all four panels, five cells open and the bridge
finishes lowering. The key is spent exactly once. Connor uses one
Crystal near the levers and the other on the way to the bridge.
The verified checkpoint has 19,250 experience and 74 health.
Health can vary. The runner checks survival, controls, quest flags
and the location west of the gate.
