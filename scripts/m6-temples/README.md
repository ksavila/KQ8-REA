# M6 Temple replays

The main PowerShell 7 runner for Windows starts at the Temple 2 entrance,
solves the Hall of Light and Hall of Order, then revisits Temple 2 for
the fifth mask piece. It returns through Temple 3 to meet the Archon
in Temple 4 and place all five pieces on the altar. The default replay
ends after 69 saves at `Altar116`. Add `-Through Ending` to play the
final battle, movie and credits. The linked route has 71 saved stages.
Use `-List -LinkedRoute` to see its checkpoints.

The runners use a matching Rust save, the viewer executable and the GOG
installation. Configure `KQ8_GAME_DIR` and the chosen segment's input
path before starting. All gameplay and checks run unattended. The fixture contains walking routes, targeting and key
inputs, and timing limits. It includes no saves or game files.

There are two possible starting points in the retained tests.

- The original Temple 2 archive starts at run 1586. Its earlier
  Temple 1 test selected the sword through a closed door. Only
  progress from the Temple 2 entrance counts for that archive.
- The [corrected Temple 1 route](../../docs/m6-region-evidence.md#barren-return-through-temple-2-entry)
  starts with Tablet 0, opens the Truth Door through the Archon, earns
  the Truth Key and unlocks the sword room. It then uses the sword,
  opens the exit and enters Temple 2. It has 22 recorded stages.

## Run from the repository root

Open PowerShell 7 in the project folder. Build the viewer once if needed.

```powershell
cargo build --locked --release -p kq8-viewer --bin kq8-viewer
$runner = './scripts/m6-temples/Invoke-Temples.ps1'
& $runner -List
```

### Starting at the Temple 1 entrance

Run the entrance check from the earned `IceWorldTempleEntryNormal`
save. It jumps the first spear, breaks the pot and verifies all
three Crystal pickups. In the first linked run, the saved health
rose from 41 to 160.

```powershell
$env:KQ8_TEST_REPLAY_CLOCK='1'
./scripts/m6-temples/Invoke-TempleApproach.ps1 -Game $game -Viewer $viewer `
    -Slot $earnedTempleEntry -OutputRoot ./target/m6-temple-approach
```

Set `$earnedTempleEntry` to the `slots/slot-2.json` from the
Ice World replay's `IceWorldTempleEntryNormal` directory. The
approach writes its own `verified.csv` and saves. Use `-List` for
the supported checkpoints.
### Starting in Temple 1

Use the matching Tablet 0 checkpoint from run 1476, at 75 health with
three Crystals. The separate Temple 1 runner accepts the same path
parameters and inclusive stage names as the main runner.

```powershell
$truth = @{
    Viewer     = './target/release/kq8-viewer.exe'
    Game       = $env:KQ8_GAME_DIR
    Slot       = $env:KQ8_TABLET0_SLOT
    OutputRoot = './target/truth-replay'
}
& ./scripts/m6-temples/Invoke-Truth.ps1 @truth
```

The resulting `Entry27/slots/slot-2.json` has 55,000 more experience
than the older archive. The extra pickups also change internal item
numbers. For this continuation, use `-TruthRoute` with the Temple 2
runner, including when resuming a stage. The switch adjusts the healing
schedule and recorded targets. It never edits the save. Timing, health and drop positions
can still diverge. See the region report for the last verified stage.

```powershell
& $runner -Game $truth.Game -Viewer $truth.Viewer `
  -Slot './target/truth-replay/Entry27/slots/slot-2.json' `
  -OutputRoot './target/truth-to-book' -TruthRoute -Through 39TurnPush
```

### Continuing from the linked Temple 2 entrance

The final approach checkpoint, `Temple2LinkedEntryNormal`, has the
Temple Sword, Tablet 1, four Mask pieces and two Elixirs. The
Temple runner reads the generated item-number starting point from
the value supplied by the caller. Keep using that same value if
resuming from a later checkpoint.

```powershell
$env:KQ8_TEST_REPLAY_CLOCK = '1'
$entry = Get-Content -LiteralPath $earnedTemple2 -Raw | ConvertFrom-Json
./scripts/m6-temples/Invoke-Temples.ps1 -LinkedRoute -EntryItemNumber $entry.journey.next_no_name `
    -Game $game -Viewer $viewer -Slot $earnedTemple2 -OutputRoot ./target/m6-linked-temples `
    -Through Ending
```

Set `$earnedTemple2` to the saved slot from the Temple 1 approach.
The ending requires FFmpeg through `KQ8_FFMPEG` or next to the
viewer.

An unsuccessful leg leaves its logs and the last verified save.
Resume at the failed stage with `-From`, supplying that last
verified save and a fresh output directory. Reuse the entry
item number from the original Temple 2 entrance. The final
battle can be restarted with `-From Ending` and the verified
`Altar116/slots/slot-2.json`. The film and credits run on their
original clocks, so allow a few minutes for the closing check.

```powershell
$finale = @{
    LinkedRoute     = $true
    EntryItemNumber = $entry.journey.next_no_name
    Game            = $game
    Viewer          = $viewer
    Slot            = './target/m6-linked-temples/Altar116/slots/slot-2.json'
    OutputRoot      = './target/m6-linked-finale'
    From            = 'Ending'
}
./scripts/m6-temples/Invoke-Temples.ps1 @finale
```

A passing run prints the final score and confirms the return
to Main after all 25 credits cards.

### Starting in Temple 2

For the full route, use the matching two-elixir Temple 2 entry checkpoint
with four mask pieces, Temple Sword and Marble Tablet 1. The output directory
must be new and outside the GOG installation.

```powershell
$run = @{
    Viewer     = './target/release/kq8-viewer.exe'
    Game       = $env:KQ8_GAME_DIR
    Slot       = $env:KQ8_TEMPLE2_SLOT
    OutputRoot = './target/temple-replay'
}
& $runner @run
```

To include the ending, run `& $runner @run -Through Ending` instead.
The viewer needs `ffmpeg.exe` beside it, on PATH or selected with an
absolute path in `$env:KQ8_FFMPEG`. To check the ending alone, use
the `Altar116` output in a new directory.

```powershell
$run.Slot = './target/temple-replay/Altar116/slots/slot-2.json'
$run.OutputRoot = './target/ending-replay'
& $runner @run -From Ending
```

For **only the book cutscene and Light Key**, use the preceding
`37Archon` save labelled `T237Archon`. Replace the slot and output
in the settings above, then run this command.

```powershell
$run.Slot = './target/temple-replay/37Archon/slots/slot-2.json'
$run.OutputRoot = './target/temple-book-check'
& $runner @run -From 39TurnPush -Through 39TurnPush
```

Both endpoints are inclusive. Omitting `-Through` runs to the last stage
in the fixture. For any other starting stage, supply the
output of the stage immediately before it in `-List` order. For example,
the book check produces `39TurnPush/slots/slot-2.json` under its output
root. That file can start `Return40` in a new output directory. A matching
label alone cannot establish an identical position, inventory order or
combat history. A partial run verifies only its selected stages.

## What counts as a pass

Leave the window and input devices alone during replay. Each stage copies
its input into a private slot 1, loads through the menu, plays windowed
with sound off and saves to slot 2. The supplied file stays untouched.
The runner stops on the first failed check or a five-minute stage timeout.
The ending has a six-minute limit. Gameplay stops before the movie, so
there is no further save. The runner closes only its own viewer after
the main menu draws and checks the logs for the following events.

- Two hits staggered Lucreto backward and he entered the vortex.
- The ending scene completed and the decoder produced 774 pictures.
- All 25 credits cards appeared in order. The score matched the level
  and experience in the input save. The theme faded and Main returned.

The saved stages have their own checks.

- Every saved stage requires a successful restore and exit, positive health,
  Normal combat, AI enabled and god mode off. Only listed input types
  are accepted. Route fights use the viewer's regular attack handler.
- `39TurnPush` requires both Light doors open, the completed book and
  one Light Key. `Armor50` requires Temple Armor and Marble Tablet 2.
- `Portal55` enters Temple 3 with the Hall of Order doors closed. The
  Archon opens the entrance at `Order58`. After 17 pushes in order,
  `OrderKey65` requires the solved board, open key room and Order Key.
  `Back66` checks that Connor left the puzzle room. Every save from
  `Portal55` onward checks both panels and the quest flag for each
  doorway, including saves in Temples 2 and 4.
- `Grail80` requires the Grail and Marble Tablet 3. `Unlock88` opens both
  exit doors. `Revisit92` takes Connor back to Temple 2.
- `Torch97` opens both vault doors. At `Guard98` the guard can retreat
  alive. The route continues forward without requiring a kill.
- `Vault102` requires all five pieces, the fifth mask icon and control
  returned to Connor. `Again106` checks the portal back to Temple 3, the
  same inventory, open doors in both temples and the solved board.
- `Portal108` enters Temple 4. `Archon109` requires the Archon encounter
  complete, control restored and zero pieces placed.
- Each `Altar*` stage adds one placement. The runner checks the altar
  count and remaining inventory against the order **1, 2, 5, 4, 3**.
  The first three placements each require the corresponding fight to
  be over. Later saves must retain those victories.

Inspect a failed stage's `kq8-artifacts/logs/viewer.log`, `doors.log` and
`fight.log`. Resume from the last verified slot with a fresh output root.

## Refresh the inputs

Supply successful stage directories **in play order**. Each must contain
`args.txt` with one argument per line and `route.json`. The directory
name gives the stage ID, with an optional `m6-light-` prefix removed.
Use unique alphanumeric IDs and unique save labels. Each menu save
must use the exact ID or the ID prefixed by `T2`, including case.
The importer omits the installation path and reads neither logs nor saves.

For Temple 4, reserve IDs beginning with `Altar` for successful
placements. The runner counts them in file order, so skipped numbers
are fine. Give ordinary movement or supply stages other names. They
must preserve the altar count and inventory of mask pieces. Use the
usual walk route, camera targeting (`--aim`), key inputs (`--key`) and
menu save for every stage.

```powershell
$fixture = './target/updated-stages.jsonl'
Copy-Item -LiteralPath './scripts/m6-temples/stages.jsonl' -Destination $fixture
$more = @($env:KQ8_NEXT_STAGE_DIR)
& $runner -Fixture $fixture -ImportStages $more -Append
& $runner -Fixture $fixture -List
```

To append several stages at once, set `$more` to an array of directories
in play order. To replay just those stages, set `$run.Slot` to the
previous last stage's slot 2, choose a new `$run.OutputRoot`, then run
`& $runner @run -Fixture $fixture -From $firstNewId` with `$firstNewId`
set to the first appended ID.

To rebuild instead, omit the copy and `-Append`, supply all stage
directories through at least `Archon109` in order, and select a new file.
Import checks inputs and stage order only. Verify the replay and review
the changes before replacing `stages.jsonl`.
