# STATUS

## 2026-12-14 — M6 main campaign verified

An automated Normal run linked New Game through all 12 regions,
Lucreto, the ending and all 25 credits cards. The save audit matched
880 handoffs including the finale. The Temple 2 book and Temple 3
exit also passed separate reload checks. Some optional routes and
original Windows fidelity comparisons still need coverage.

See the [campaign report](docs/m6-region-evidence.md) and
[automated replay instructions](scripts/m6-temples/README.md).

## 2026-11-26 M6 estimate: ~97% in the local working copy

Automated play earned the Ice Crossbow and Fire Gem in one continuing campaign state, completed Archon's scene, returned through solved Barren routes, and saved at bridge 3's south bank with both items. The latest local run reports `RESULT: PASS`. Ice World's remaining puzzles, later quests and the ending remain unfinished, so ~97% is a rough phase estimate, not overall game completion. These latest M6 implementation changes and test artifacts are local and have not been published to GitHub main. The M6 goal is paused at the user's request.

## 2026-11-21 M6 Black Diamond offered in Barren (~78%)

The earned Barren save retained the Dragon's Black Diamond and 25
Silver Coins. With Connor inside the tradepost, the ordinary quest bar
selected the Black Diamond and a camera ray hit Weirdling first.
`tw_weird.cs` accepted the item, played its two-line exchange and
removed the diamond. The in-game save at
`target/m6-barren-live/20-diamond-offer/slots/slot-2.json` records
`Barren::Seller::puzzleState=diamondonly`; a fresh process loaded the
save in Barren (`RESULT: PASS`). The authored Barren script scan also
passed and established the remaining chain: the seven-gong puzzle
awards the Stone of Order, returning it to the hill altar sets
`Barren::Stone::Returned=True`, and Shaftman then gives the Metal Shaft.
None of those three later steps has been earned yet. This branch still
inherits diagnostic god mode. M6 is estimated at ~78%; no manual
gameplay test or original-file edit occurred.

## 2026-11-21 M6 Barren Weirdling reached (~77%)

From the earned post-Sage Barren save, ordinary movement with AI and
collision active reached the two Crystal pickups on the trail. Both
were selected by visible camera rays and carried into the next saves.
Guessed approaches to Weirdling stopped at a geyser, steep terrain,
and the tradepost wall. The installed tradepost collision diagnostic
then measured a route around its south and west sides. A live replay
entered the building; its authored trap ran `tw_weird.cs`, took control
of Connor, and played all ten opening conversation lines. Control
returned at update 1263. Earlier timed save attempts at updates 270,
720, and 1180 were blocked by `handsOff`, as intended.

An in-game save at
`target/m6-barren-live/18-weirdling-route/slots/slot-2.json` records
`Barren::Seller::metConnor=1`, position (142465, 131366, 1745), and
two carried Crystal items. A fresh viewer process loaded that slot in
Barren (`RESULT: PASS`). The ignored installed-data route diagnostic
passed. This exploratory chain inherited diagnostic god mode, so it
does not establish normal-damage survival. The Black Diamond and Metal
Shaft have not been acquired, the Pike has not been forged, and the
Basilisk and later campaign remain. M6 is estimated at ~77%. No manual
gameplay test or original-file edit occurred.

## 2026-11-21 M6 post-Sage Gnome-to-Barren transfer (~76%)

The earned post-Sage exploration save was replayed through the solved
bridge, down the lower eastern ramp, through the third-Rock corridor and
up to Gnome's teleport pad. Ordinary movement and King Sword swings
defeated the three corridor blockers; enemy AI and collision remained
active. This branch retained diagnostic god mode, so it does not prove
full-route survival with normal damage. At the in-game pad save
`target/m6-barren-post-sage-bridge/34-pad-on/slots/slot-2.json`, both
Gnome and Barren teleport marks remain earned, and `Teletrap.cs` ran
`onTeleport`.

A fresh-process load exposed that `map_install` replaced the map after
the snapshot restored pad occupancy. The installed map now reconciles
the saved live trap before its first update. The Barren page lit Go;
clicking Go opened the original Portal prompt, and Yes transferred
Connor to Barren with `teleportup`. An in-game Barren save at
`target/m6-barren-post-sage-bridge/39-barren-save/slots/slot-2.json`
retains the Gnome world and Sage mark. A fresh viewer process loaded
that slot in Barren without replaying Begin (`RESULT: PASS`). The
focused trap test passed, and the release viewer was rebuilt. M6 is
estimated at ~76%; later Barren quests, other regions, ending and
normal-damage full-route verification remain. No manual gameplay test
or original-file edit occurred.

## 2026-11-21 M6 Gnome teleport pad reached (~74%)

From the earned third-Rock checkpoint, an installed floor and building
search found a lower-to-upper ramp route to Gnome's teleport pad. The
search's 397 short steps were sampled into ordinary movement landmarks.
Live replay climbed from z=12355 to z=17475, defeated one SprigDude and
two Manta enemies that physically blocked narrow halls, earned Gnome's
own teleport mark by entering its original trap, and reached the pad.
`Teletrap.cs` ran `onTeleport` at update 77. The in-game save at
`target/m6-barren-pad-live/16-pad-on/slots/slot-2.json` stands on the
pad at (127044, 108949, 17475); enemy AI and building collision stayed
active. This older branch had inherited diagnostic god mode and predates
Sage's Lodestone handoff, so Barren is not earned in that save and no
Barren transfer has occurred.

Separately, the post-Sage save was replayed back through the three
rolling-rock lanes, middle buildings and opened brick wall to an in-game
save at (99750, 109404, 17475):
`target/m6-barren-teleport-return/12-open-wall/slots/slot-2.json`.
This exploration copy turned on diagnostic god mode; the normal-damage
Sage proof remains untouched. Both same-height and floor-aware searches
from the opened wall stopped around x=109750, short of the pad. A direct
eastward live try struck `gnome01`. The next route must return across
the solved bridge and join the lower eastern ramp; copying Barren flags
into the older pad save would not prove campaign progression.

The ignored installed-data diagnostic
`gnome_open_wall_to_teleport_pad_route` now asserts that the lower
third-Rock branch regains the upper floor and reaches the pad. It passed.
The first fresh-process pad load exposed that saved trap occupancy
prevented another On event while the map's temporary `on_pad` bit reset.
The loader now derives that bit from a restored live teleporter trap
holding Connor. A focused test passed, and a new release viewer loaded
the earned pad slot with `disk restore: Connor remains on the
teleporter pad` in `map.log` (`RESULT: PASS`). This preserves the saved
trap membership and applies to other teleporter-pad scripts too.
M6 is estimated at ~74%; full Barren travel, later regions and ending
remain open. No manual gameplay test or original-file edit occurred.

## 2026-11-21 M6 normal-damage Sage return (~73%)

An automated replay switched diagnostic god mode off before the Gnome
open-wall return and left enemy AI enabled. Connor followed the measured
middle-building turns, crossed all three rolling-rock tracks, and ran
continuously past the Sage-side ranged enemy into Sage's room. He arrived
with 53 health and the earned Lodestone. The ordinary quest bar and Sage
click completed the original handoff; the in-game save at
`target/m6-normal-return-efficient/sage-handoff-save/slots/slot-2.json`
has `god_mode=false`, `ai_off=false`, `Gnome::Sage::Met=2`, the Lodestone
gone, and Barren's teleport mark earned. A separate viewer process
loaded that save successfully (`RESULT: PASS`). Earlier replay attempts
lost health during idle waits, struck a rock on mistimed crossings, or
died to SageRock while stopping outside the door; the successful route
used earlier saves and a continuous final sprint.

This verifies the open-wall checkpoint through the Sage handoff under
normal damage. The earlier Gnome arrival-to-altar segment and complete
12-region campaign remain unverified with normal damage. M6 is ~73%.
No manual gameplay test or original-file edit occurred.

## 2026-11-21 M6 Sage received the Lodestone (~72%)

An automated return from the earned Gnome altar save followed the
original open-wall ramp, middle-building turns and three timed rolling
rock crossings. Connor entered Sage's room with the Lodestone carried.
The normal quest bar selected it, and a camera-visible click on Sage
completed his original handoff scene. The in-game save at
`target/m6-gnome-lodestone-sage-handoff-save/slots/slot-2.json` retains
`Gnome::Sage::Met=2`, the consumed Lodestone and Barren's earned
teleporter. A fresh viewer process loaded the slot successfully. The
return needed a precise west corridor turn and a north alignment before
rock 3; earlier direct routes hit building walls or a moving rock.
The route inherited diagnostic god mode from Gnome's arrival save;
enemy AI was active. Full-route survival with ordinary damage remains
unverified. A separate handoff replay switched god mode off before
Sage's interaction, saved the same quest result to
`target/m6-gnome-lodestone-sage-handoff-normal-save/slots/slot-2.json`,
and passed a fresh-process load with god mode and AI suppression both
off. This is the continuation slot for later campaign work.

M6 is now estimated at ~72%. The remaining Gnome branch, later
regions, ending, exact building activation and broad save audit remain.
No manual gameplay test or original-file edit occurred.

## 2026-11-21 M6 Lodestone return reached lower passage (~70%)

The earned altar save returned through the Dragon chamber, crossed the
broken wall, and followed the former boulder passage using ordinary
movement. The in-game checkpoint at
`target/m6-gnome-lodestone-return-lower-north-save/slots/slot-2.json`
is at (106214, 93927, 17475). It still carries the Lodestone, Crystal
Pyramid and Black Diamond, with Dragon and Young Man gone and both
boulder flags set. A direct reverse Dragon bend initially hit
`gnome13`; the measured east-side turn passed it without a collision
rule change.

An installed floor/building search from this lower passage found no
route to rope 3 bottom (2,558 states) or the bridge's south bank (2,571
states). It omits live objects and scripted transitions, so the exit
remains to be found. Sage has not received the Lodestone. M6 stays
~70% under the recalibrated estimate; later regions, ending, exact
building activation and broad save audit are still open. No manual
gameplay test or original-file edit occurred.

## 2026-11-20 M6 Gnome Lodestone obtained; estimate recalibrated (~70%)

An earned post-Dragon save triggered the Young Man's original spirit
scene and kept his quest flag through an in-game save. A first direct
walk toward the separately placed Lodestone stopped on the chamber
wall. The installed building search found an altar route; live logs
then exposed a wall light omitted by that search and a turn accepted
too early by the route driver. A measured east lane and tight turn
reached the crystal altar with normal movement. Three separate
camera-visible clicks ran the original `templode.cs`: introductory
remark, Crystal Pyramid pickup, then Lodestone pickup. The checkpoint
`target/m6-gnome-altar-lodestone-save/slots/slot-2.json` has both items
carried, the Dragon and Young Man gone, and `FirstClick=false`,
`Pyramid=none`, `LodeStone=false`, `FirstLode=false`. A fresh viewer
process loaded it. Returning to Sage, the ShardFuse branch, later
regions, ending, exact building activation and broad save audit remain.

M6's previous ~99.8% estimate was too high for a phase defined as the
complete 12-region campaign and saves. The current coarse estimate is
~70%: core world/save systems and several earned regions work, but
most of the later integrated campaign and ending are not verified.
This percentage correction does not undo completed work. No manual
gameplay test or original-file edit occurred.

## 2026-11-20 M6 Gnome Dragon defeated and Black Diamond saved (~99.8%)

The prior placed-origin-only building fix was incomplete. On a longer
earned route it switched `gnome13` and `gnome14` floors out, dropping
Connor and Dragon to terrain z=0. The viewer now keeps a building near
when either its placed origin or its `.dig` box middle passes the
distance test. This two-centre coverage is a temporary stand-in:
`object-lighting.md` rule 40 names the origin, and Q223 asks the study
session to establish the exact original exception.

The automated replay continued the earned Gnome boulder and broken-wall
save through the chamber turns, keeping Connor and Dragon at z=14915.
Normal sword combat defeated Dragon; its death spawned a Black Diamond.
An unarmed, camera-visible click collected the Diamond, and a fresh
process loaded the in-game save with Dragon gone and the Diamond carried.
The checkpoint is
`target/m6-gnome-diamond-pickup-unarmed-save/slots/slot-2.json`.
The ShardFuse route, Lodestone, later campaign, ending, exact building
activation rule and broad save audit remain unfinished. M6 remains
~99.8% under the existing phase estimate; this checkpoint does not
establish end-to-end campaign completion. No manual gameplay test or
original-file edit occurred.

## 2026-11-20 M6 Dragon floor activation corrected (~99.8%)

The building distance test now matches the traced original: a `.dig`
building keeps its box-derived radius but measures from its placed
origin. `gnome14` therefore remains solid when Dragon starts moving.
An automated replay loaded the earned pre-fall Gnome save, followed
its ordinary movement route, and reached Dragon's first mover update
at update 30. Dragon remained at z=14915 through update 180, where
the old build had fallen to terrain z=0. Shadow receiver bounds still
use the geometry's box middle. All 83 non-ignored viewer unit tests
passed. The previous saves in which Dragon already fell remain
historical records; the quest must continue from an earned pre-fall
save. The ShardFuse route, Dragon fight, Lodestone, later campaign,
ending, and broad save audit remain unfinished. M6 stays ~99.8%
pending a new quest checkpoint. No manual gameplay test or original
file edit occurred.

## 2026-11-20 M6 Dragon floor activation diagnosed (~99.8%)

Ordinary movement reached an earned in-game save beside the living
Dragon at `target/m6-gnome-dragon-contact-save/slots/slot-2.json`.
The Dragon could not engage because it had already fallen from its
installed z=14901 to terrain z=0. Its first gravity update occurs
while Connor is still about 27,000 units away; `gnome14`, the actual
floor beneath the Dragon, has its collider switched out until Connor
approaches. An installed-geometry diagnostic confirmed that `gnome14`
supports the Dragon at z=14890. This is a collision timing defect in
the recreation, not a missing quest flag. The next code step is to
keep an active character's nearby floor available to its own mover
while preserving distance-switched collision for Connor. The
ShardFuse route, Dragon fight, Lodestone, later campaign, ending, and
broad save audit remain unfinished. M6 stays ~99.8%; no manual
gameplay test or original-file edit occurred.

## 2026-11-20 M6 Dragon approach reached; fuse source identified (~99.8%)

From the earned broken-wall save, ordinary walking crossed the new
opening, descended to the lower chamber floor, and followed the east
and north bends. The in-game checkpoint at
`target/m6-gnome-dragon-west-turn-save/slots/slot-2.json` is near the
Dragon, which remains alive. Installed scripts show that breaking
`gemclmp` at (139835, 106405, 12354) produces the ShardFuse used by
the Dragon chamber's fusebox. It is not yet carried. The height-aware
walk-only search from the current chamber and prior entry checkpoints
does not reach that gem room, so its authored route must be identified.
The earlier lower Rock-room and east-turn searches also found no
walk-only connection. Installed scripts require the gem clump's death
and its spawned piece's normal pickup; the Old Man stands in that
room and is still unmet in the earned save.
M6 remains ~99.8%; the fuse, Dragon, Lodestone, later campaign, ending,
and broad save audit are unfinished. No manual gameplay test or
original-file edit was used.

## 2026-11-20 M6 Gnome brick wall opened (~99.8%)

Starting from the earned dropped-boulder save, Connor used normal
empty-hand pushing to move the lower boulder southeast, south, and
southwest along the installed collision route. Its final push entered
`bouldtp2`; the authored `brikwall` cutscene ran to completion, deleted
the boulder, and restored controls. The in-game save at
`target/m6-gnome-brickwall-break-save/slots/slot-2.json` has
`Gnome::Boulder::Dropped=1`, `Pushed=1`, and `brikwall` hidden. The
next route passes through that opening toward the Dragon Wyrm and
Lodestone. M6 remains ~99.8%; those encounters, later campaign,
ending, and broad save audit remain unfinished. No manual gameplay
test or original-file edit was used.

## 2026-11-20 M6 Gnome boulder dropped (~99.8%)

From the earned Sage save, Connor crossed the three rolling rocks
eastbound, returned through door 4 and the turned bridge, and took the
shorter branch to rope 3. Normal sword combat cleared five Mantas and
the ramp Rock Demon. His carried RopeAndHook completed the full climb;
the top checkpoint restored with rope status Top. Connor then walked
the upper passage, put his sword away, and physically pushed the
boulder into the original `bouldtrp` trigger. The full drop cutscene
ran and an in-game save at
`target/m6-gnome-boulder-angled-push-save/slots/slot-2.json` records
`Gnome::Boulder::Dropped=1`, `Pushed=0`, and the lower boulder at
(101950, 91915, 17470). The next action is the second physical push
to break the brick wall. M6 remains ~99.8%; the wall, Dragon Wyrm,
Lodestone, later campaign, ending, and broad save audit are unfinished.
No manual gameplay test or original-file edit was used.

## 2026-11-20 M6 Lodestone route identified (~99.8%)

Installed Gnome scripts show the Lodestone lies beyond the breakable
wall and Dragon Wyrm, not behind the nearby `gnome11` wall. The
boulder must enter `bouldtrp` to drop, then `bouldtp2` to start the
wall scene. A supported route from Gnome's original entry reaches
rope 2's lower end; from its upper end, a route reaches the boulder
approach. The Sage-to-boulder static search cannot cross the
previously turned bridge because it omits live script state. These
are route diagnostics, not completed quest interactions. The earned
Sage checkpoint is intact. M6 remains ~99.8%; the boulder, wall,
Dragon Wyrm, Lodestone, later campaign, and ending remain unfinished.
No manual gameplay test was used.

## 2026-11-20 M6 Gnome Sage met and saved (~99.8%)

The installed rolling-rock animation and live movement logs identified
safe crossing windows for all three tracks. Connor crossed each using
ordinary movement and the Run key, with in-game saves after each one;
none invoked `rollside.cs`. The final rock save is
`target/m6-gnome-sage-rock3-save/slots/slot-2.json`.

Connor reached door 5, clicked it through the visible camera ray, and
both leaves opened through `door05.cs`. Normal movement crossed the
door and triggered its music traps. Connor saved inside Sage's room,
then a visible click started the full first Sage conversation. All
nine authored lines ran through its natural finish at update 1297;
the post-conversation in-game save at
`target/m6-gnome-sage-met-save/slots/slot-2.json` has
`Gnome::Sage::Met=1`. A fresh process restored that checkpoint, the
opened door, and no active conversation. The next authored objective
is the Lodestone at (81791, 145754, 14920). The saved campaign still
inherits diagnostic god mode. No original files changed and no manual
gameplay test occurred. M6 rises to ~99.8%; the Lodestone, later
campaign, ending, and broad save audit remain unfinished.

## 2026-11-20 M6 Sage upper-corridor checkpoint (~99.7%)

From the crossed door-4 save, ordinary movement followed the measured
north and west Gnome passages. The two live Sage Mantas blocked the
route; normal King Sword combat defeated them, and an in-game save at
(69358, 103592, 17475) retained the result. A broad west turn stopped
against `gnome03`; a measured tighter arrival radius passed it. Connor
then went around the middle building and saved at (59521, 106507,
17475). The latest safe checkpoint is
`target/m6-gnome-sage-upper-save/slots/slot-2.json`.

Two attempts to continue west failed. The first encountered the
`gnome03` wall immediately; the corrected north alignment reached
the authored `rrock1` rolling trap, whose `rollside.cs` repeatedly
played Connor's knockback animation. A measured Run-key crossing also
met the moving rock on update 47. The three logs are retained under
`target/m6-gnome-sage-long-hall*` and
`target/m6-gnome-sage-rock-sprint`. The next step is to compare both
moving boxes through a complete 54-update rock cycle before another
ordinary crossing attempt.
The latest checkpoint inherits diagnostic god mode. No original
files changed or manual gameplay test occurred. M6 remains ~99.7%;
the Sage encounter, later campaign, ending, and broad save audit
remain unfinished.

## 2026-11-20 M6 Gnome iron lock cleared; door 4 opened (~99.7%)

The measured east corridor carried Connor from the north bridge
passage to the iron lock. A saved approach survived reload. The lock's
projectile-immune flag correctly rejected a Short Bow arrow. From
melee range, a normal King Sword swing broke it; the original scripts
spawned and removed the replacement animation, dropped the Iron Lock
item, and set `Gnome::Lock::Locked=0`. Connor visibly clicked door 4
to open both leaves and picked up the dropped item. An in-game save at
`target/m6-gnome-door04-open-save/slots/slot-2.json` retains the open
doors, carried Iron Lock and unlocked flag; a fresh-process run loaded
it without replaying Gnome Begin.

Two live crossing attempts slid to opposite sides of the doorway. The
detailed collision log identified the moving `sprigsurprise` creature
as the contact; `gnome02` in the summary was the floor. Normal King
Sword combat defeated the creature, after which Connor walked through
door 4. An in-game save at (78291, 100355, 17475) and fresh-process
reload retained the crossed doorway and defeated creature:
`target/m6-gnome-door04-cross-save/slots/slot-2.json`. A direct north
continuation then met a real `gnome02` wall at (78387, 102359); the
Sage route must turn around it. Ignored evidence is under
`target/m6-gnome-door04-*`. No original files changed and no manual
gameplay test occurred. Diagnostic god mode remains inherited. M6
rises to ~99.7%; Sage, later campaign, ending, and broad save audit
remain unfinished.

## 2026-11-20 M6 north Gnome passage checkpoint (~99.6%)

From the solved bridge save, ordinary movement reached the north
passage. An in-game save at (82608, 82114, 17475) and fresh-process
reload retained solid footing, `Turned=opened`, both side plates open,
and `Solved=true`. The checkpoint is
`target/m6-gnome-north-passage-save/slots/slot-2.json`.

The direct route toward the authored iron lock hit the `gnome02` wall
at (82280, 83904). Replaying the earlier sampled corridor went through
its first northwest turn, then met `gnome02` again at (80142, 91340),
about 780 units before the next waypoint. These are two failed lock
routes; neither damaged the checkpoint or advanced the lock quest.
Logs are under ignored `target/m6-gnome-ironlock-route-*`. A focused
local collision study is needed before another route attempt. No Rust
or original files changed, and no manual gameplay test occurred.
Diagnostic god mode remains inherited. M6 stays ~99.6%; the lock,
Sage, later campaign, ending, and broad save audit remain unfinished.

## 2026-11-20 M6 Gnome bridge solved and crossed (~99.6%)

The earlier plate-2 throw had struck a live bridge Manta. Normal bow
combat cleared it. Connor then threw the carried second Rock onto
plate 2, reclaimed the third Rock from plate 4, and threw it onto
plate 3 before the rotation reset. Both bridge sides and the turned
deck were open. In-game saves and fresh-process reloads retained these
states. A visible click on the bridge side set `Solved=true`.

The first crossing exposed a save bug: script `setHidden` changes to
the bridge deck were lost on load, leaving its collision absent. The
Rust save now retains visibility overrides, and older turned-bridge
slots recover the authored deck visibility. A focused test, viewer
replay from the older slot, full walk to the far bank, save, fresh
reload, and return walk onto the deck passed. The latest far-bank save
is `target/m6-gnome-bridge-cross-complete/slots/slot-2.json`; a later
reload proof is in `target/m6-gnome-bridge-cross-reload`. No original
files changed and no manual gameplay test occurred. These campaign
runs inherit diagnostic god mode. Later routes, ending, and broad
save audit remain unfinished. M6 estimate: ~99.6%.

## 2026-11-20 M6 Gnome bridge rotated; second Rock recovered (~99.5%)

From the earned third-Rock bridge-approach save, ordinary movement
reached rotation plate 4. A normal inventory selection and visible
throw placed the third Rock on it. The authored trap turned the bridge;
an in-game save and fresh-process reload retained `Plate4=opened` and
`Turned=opened`. Connor then walked back to the original second Rock.
His first visible click was interpreted as a sword swing because the
weapon was ready. After putting it away, a fresh-process run picked up
the Rock normally and saved it carried at (112856, 64081, 17475).
That save retains the turned bridge and third-Rock occupant. It is the
latest safe campaign checkpoint:
`target/m6-gnome-second-rock-recovery/slots/slot-2.json`.

Two plate-2 attempts did not advance the puzzle. A visible throw from
(84710, 63201, 17475) landed a new Rock at (84061, 64107, 19230),
above the pressure plate at z17475; `Plate2` and `SideOne` stayed
closed. A measured approach toward (84000, 65500) was blocked by
building collision at (84129, 63848), before any throw. Both failed
runs and their saves remain in ignored `target/m6-gnome-second-rock-*`.
Further aim or route variants require a collision and landing study.
No source behavior changed, no original files changed, and no manual
gameplay test occurred. M6 estimate: ~99.5%; bridge crossing and later
campaign work remain unfinished.

## 2026-11-20 M6 third Rock returned to bridge approach (~99.4%)

The return from the lower Rock room initially stopped at a live
`Swsprig`. The detailed contact log showed the creature blocking the
exit beside `gnome07a`; the simplified route search omitted creatures.
Normal sword combat defeated Swsprig, and a fresh-process reload kept
its corpse and `NoName271` carried by Connor. Ordinary walking then
reversed the lower corridors, saving and reloading at each major turn.
`SWHallManta1` blocked the uphill ramp approach; normal sword combat
defeated it and a reload kept that death. The first ramp climb met a
`gnome06` wall at (93442, 53705). A focused collision probe measured a
clear line west of x93250; the corrected replay climbed to z17475.
Normal walking continued through the upper west hall to the bridge
approach. The latest earned save and fresh-process reload are at
(88624, 62661, 17475), with `NoName271` still carried. Bridge plate
2/3/4, sides 1/2, and rotation are all closed; `Solved=false`.
`NoName270`, the second Rock, remains in the world at (114861, 60965).
Ignored logs and saves are under `target/m6-gnome-third-rock-return-*`,
`target/m6-gnome-swsprig-combat-*`, and
`target/m6-gnome-hall-manta-combat-*`. Diagnostic god mode is inherited.
No original files changed and no manual gameplay test occurred.
The bridge puzzle and later campaign remain unfinished. M6 estimate:
~99.4%.

## 2026-11-20 M6 third-Rock return blocked (~99.3%)

The earned save still has `NoName271` carried by Connor at
(137129, 70102, 12355). Two normal return replays stopped almost
immediately: the first diagonal toward the room exit at (137164,
70102), then a corrected straight-east attempt at (137139, 70102).
The detailed contact log identifies the `gnome07a` wall and a
`Swsprig` creature at the slide contact. A diagnostic using the
simplified Connor mover found an eastward route because it omitted
creatures; that route is not accepted as campaign progress. Stop
waypoint variants until normal combat clears the blocking creature.
The original earned save is intact. Ignored evidence is under
`target/m6-gnome-third-rock-return-*`. No original files changed and
no manual gameplay test occurred. M6 remains ~99.3%; the Rock has not
returned to the bridge.

## 2026-11-20 M6 Gnome third Rock earned (~99.3%)

From the verified lower-corridor save, ordinary walking reached the
third Rock's lower room. The first west setup from (122272, 49116)
stopped against `gnome06` at (121971, 49161); a focused collision probe
found the direct north path clear, and the corrected replay passed.
Further ordinary routes reached the eastern bend, north approach and
Rock room, saving and fresh-process reloading each reached position.
At (137129, 70102, 12355), a camera-visible click picked up authored
`NoName271` at update 30. An in-game save and fresh-process reload
retained `INVITEM_Rock` carried by Connor, with the Rock gone from the
world. Ignored logs and saves are under `target/m6-gnome-third-rock-*`.
The Rock has not yet been returned to the bridge; bridge crossing,
Sage, later regions, ending, and broad save audit remain unfinished.
This route still inherits diagnostic god mode. No original files
changed and no manual gameplay test occurred. M6 estimate: ~99.3%.

## 2026-11-20 M6 Gnome lower corridor checkpoint (~99.2%)

Normal movement descended the western ramp from the earned ramp-top
save to Gnome's lower floor at z=12355. A height-aware collision search
using Connor's mover found a route toward the third Rock; the search
excluded dynamic doors and creatures and remains diagnostic only.
Ordinary viewer replays reached the lower-floor mushroom corridor,
corrected two wall contacts, and saved at (122272, 49116, 12355).
A fresh process loaded and saved that same position. The previous
blocked routes at (105712, 52159) and (115159, 53121) remain logged.
The third Rock has not been picked up, the bridge has not been crossed,
and later campaign regions remain unfinished. These saves inherit
diagnostic god mode. Ignored logs and saves are under
`target/m6-gnome-ramp-*`, `target/m6-gnome-lower-*`, and
`target/m6-gnome-third-rock-*`. No original files changed and no manual
gameplay test occurred. The earned lower-floor checkpoint moves M6 to
~99.2%; this is an estimate, not a completeness claim.

## 2026-11-20 M6 Gnome west-ramp checkpoint (~99.1%)

A bounded search using Connor's existing mover and the installed
Gnome terrain/building colliders found a supported descent through
the western hall. The search simulated ordinary-sized walking steps,
gravity and fatal falls; it omitted dynamic doors and creatures, so
its route was diagnostic only. A normal-control replay from the earned
Gnome conversation save reached the proven west hall. The first
diagonal to the ramp met `gnome05` at (93646, 62588); a corrected
corner reached the ramp top, then stopped at (93385, 58888) before
descending. A shorter replay saved at (93453, 58984, 17475). A fresh
process loaded and saved the same Gnome position, 170 health and
inherited diagnostic god mode. The lower floor and third Rock remain
unreached. Ignored logs and saves are under
`target/m6-gnome-height-route-*`,
`target/m6-gnome-lower-west-ramp-*`, and
`target/m6-gnome-ramp-top-*`. No original files changed and no manual
gameplay test occurred. M6 stays ~99.1%; the earned checkpoint
advanced, but no new quest or bridge state was completed.

## 2026-11-20 M6 Gnome third Rock lower entrance diagnosis (~99.1%)

The installed Gnome `WorldInv.cs` places lower-floor mushrooms near
the first doorway, in the eastern corridor, and near the third Rock.
An ignored collision probe found `gnome06` floors at 12350–13200
beneath parts of the first doorway and `gnome07a` around the third
Rock. Bounded constant-height searches did not connect them; rounded
endpoints may obscure short final segments. Two normal attempts
from the earned Gnome conversation stopped at upper-floor walls near
(114893, 67440) and (113791, 59264). Two separate attempts from the
earned arrival stopped near (102512, 47857) and (102744, 49343), both
still at z17475. None reached the lower level; the bridge save remains
intact. The diagnostic test passed, with ignored logs under
`target/m6-gnome-lower-*`, `target/m6-gnome-first-lower-*`, and
`target/m6-gnome-east-boundary-probe.log`. Next find an actual
height-changing entrance before a third live route. No original files
were written and no manual gameplay test occurred. M6 remains ~99.1%;
the bridge crossing and full campaign remain unfinished.

## 2026-11-20 M6 Gnome bridge sides opened and reward saved (~99.1%)

The installed plate-4 script permits its Rock to leave while another
bridge side stays open. From the earned plate-2 hold, a camera-visible
click reclaimed the second Rock and left the bridge turned. Connor
selected that same carried Rock and visibly threw it onto plate 3.
The new world Rock pressed `triptrp3`; side two opened while Connor
held side one. The original side-two script granted the bridge map
icon and its first-time 50,000 experience. An in-game save and
fresh-process reload retained `Turned=opened`, `SideOne=opened`,
`SideTwo=opened`, `Plate2=opened`, `Plate3=opened`, `FirstTime=1`,
and level 18. `Solved=false`: the installed `brigtest.cs` sets it only
when Connor clicks a bridge side. Two normal camera-visible click
attempts from plate 2 hit other bridge geometry, so that approach is
paused. An ordinary northbound attempt released plate 2, closed side
one, and dropped Connor below the bridge before he could cross. A
separate plate-2 occupant is needed for traversal. The third Rock's
lower-floor area was sampled but not entered. Ignored automated runs are under
`target/m6-gnome-bridge-*`; no original files changed and no manual
gameplay test occurred. M6 is estimated at ~99.1%; the explicit
bridge click and traversal, Sage, later regions, ending, and broad save audit remain.
Diagnostic god mode is still inherited by this route.

## 2026-11-20 M6 Gnome second Rock and bridge side one (~99.0%)

An upper-floor collision probe corrected the earlier no-path result:
the direct segment from Gnome's conversation corridor to the second
Rock is clear, while the rounded grid endpoint was blocked. An
ordinary camera-visible click from farther down the corridor picked
up the second Rock. An in-game save and fresh-process reload retained
it. Connor then walked to the east bridge plate, selected the carried
Rock, and threw it onto `triptrp4`; the rotating bridge opened. A
second save/reload retained the Rock on that plate and the turned
bridge. Measured walking to plate 2 opened side one. Its save and
fresh-process reload retained `Plate2=opened`, `SideOne=opened`, and
`Turned=opened`, with `Solved=false`. Two earlier stop points carried
Connor off plate 2 during the stop animation and closed the side; the
final stop at (84000, 65500) held it. Ignored automated artifacts are
under `target/m6-gnome-second-rock-*`,
`target/m6-gnome-rotation-rock-*`, and
`target/m6-gnome-held-rotation-side1-*`. No manual gameplay test
occurred. M6 is estimated at ~99.0%; side two, the bridge solution,
Sage, later regions, ending, and broad save audit remain. Diagnostic
god mode is still inherited by this route.

## 2026-11-20 M6 Gnome first Rock recovered and door limit (~98.9%)

The prior two third-person reclaim attempts failed because the Rock was
behind the camera or below the gameplay viewport. A focused projection
log measured those conditions. From north of the first plate, the
normal F2 first-person view and ordinary turn keys placed `NoName279`
under the camera ray. Connor picked it up at update 192; `triptrp1`
released and `door01a/b` closed. An in-game save and fresh-process
reload/save retained the Rock carried by Connor at `(100794, 50040,
17475)`.

The first rethrow from y=50040 landed short at y=52839. Walking to
y=51275 before a visible click on `trip1` landed `NoName280` at
`(100758, 54062, 17450)` on `triptrp1` and reopened the doors. An
in-game save retained that plate occupant; a fresh process loaded it
and walked back through the first doorway to y=61887, then saved.
From the hallway, F2 enabled another visible pickup at y=58571, but
the plate released immediately and the closing door blocked the route
south. The resulting save holds the Rock on the north side of the door;
it is not a bridge checkpoint. The ignored logs and saves are under
`target/m6-gnome-rock-earned-v2/`, `target/m6-gnome-rock-rethrow-v3/`,
`target/m6-gnome-rock-return-hall/`, and
`target/m6-gnome-rock-carry-south-v2/`. Continue from the earned hall
save with the other authored Rocks and bridge controls; do not assume
the first Rock can be carried through the closing door. Diagnostic god
mode remains inherited. No manual gameplay test occurred. M6 is
estimated at ~98.9%; the bridge, Sage, later regions, ending, and broad
save audit remain.

## 2026-11-20 M6 Gnome Sage-route and Rock-access diagnosis (~98.8%)

The installed Sage-room `door05.cs` opens on a plain click, but the
earned save still has `Gnome::Lock::Locked=1` for middle `door04`.
Original-data script search found its unlock chain: `ironlock` dies,
loads `irnlckx`, and `irnlckx` dies to set the lock flag to 0. The
sampled same-floor building search found no path from west of door 2
to the Sage-room approach. It proposed a path from the bridge area
toward the iron lock, but normal movement fell from z=17475 to z=5187
before the upper bridge passage and stopped near `(83775, 76479, 5187)`.
The building-only path was therefore insufficient; no lock was hit or
Sage event earned.

Two ordinary camera-visible attempts to reclaim `NoName279` from the
first pressure plate stopped because the Rock was outside the gameplay
view: one from north of the open first door at `(100787, 59161)`, one
from just south at `(100777, 58510)`. The Rock remains on `triptrp1`;
neither attempt saved an altered campaign state. Logs are under
ignored `target/m6-gnome-reclaim-*` and
`target/m6-gnome-ironlock-first-leg/`. Stop this Rock approach after
two failed tries. Next identify an authored item-access and bridge
route without injecting items or moving Connor. Diagnostic god mode
remains in the earned saves. No manual gameplay test occurred; M6
stays ~98.8%.

## 2026-11-20 M6 Gnome western doorway reached (~98.8%)

From the rotating-bridge save, ordinary walking touched the west
rotation plate (`triptrp4`) and center plate (`triptrp2`) in separate
runs. Each opened or rotated its bridge part while occupied and
returned it to closed after Connor stepped off; both resulting saves
survived fresh-process reloads. The ignored building search then found
a south corridor toward `door02a/b`, and normal movement followed it
to the east side of that doorway while the bridge remained unsolved.

A camera-visible click on `door02a` ran the installed `door02.cs`,
opened both halves and removed their blocking collision. Connor walked
through to the west side. An in-game save and fresh-process reload/save
retained position `(64680, 60579, 17475)` and both door halves opened
with collision type `0x9001` (from `0x9021`). The bridge remains
unsolved; this route establishes passage through the south corridor,
not completion of its puzzle. All runs inherited diagnostic god mode;
no manual gameplay test occurred. The western Gnome quest, later
regions, ending and broad save audit remain. M6 estimate: ~98.8%.

## 2026-11-20 M6 Gnome rotating-bridge east plate (~98.7%)

The ignored sampled building search found ten turns from the saved
first-Gnome conversation toward `triptrp3`. Ordinary walking replayed
them through the installed terrain, interiors, actors, and scripts.
Connor entered the east plate at update 581, which ran `triptrp3.cs`
and opened `rbridge3`. He stepped off at update 596; the door finished
opening, then its script started closing, and it was closed by update
613. This verifies the plate's transient behavior, not the solved
bridge. An in-game save and fresh-process reload/save retained position
`(86402, 67074, 17475)`, the first Gnome dialogue flag, and closed
bridge state. The route inherits diagnostic god mode. No manual
gameplay occurred.

The bridge still needs its authored plate and rotation sequence. The
nearby second Rock remains without a verified access route. The later
Gnome quest, other regions, ending, and broad save audit remain. M6
estimate: ~98.7%.

A follow-up visible-click check after 130 simulation updates still saw
`gnome05` between the camera and `NoName270`; the camera origin remained
`(109000, 59380, 18389)`. Waiting did not expose this Rock. Its failed
log is under ignored `target/m6-gnome-second-rock-settled/`.

## 2026-11-20 M6 first Gnome conversation saved (~98.6%)

From the earned north-corridor checkpoint, Connor walked to within
735 units of the nearby `Gnome`. A normal camera-visible click invoked
the installed `gnometlk.cs` Do conversation. Three dialogue lines
finished, the script returned player control at update 332, and an
in-game save followed. A fresh-process reload/save retained position
`(113218, 62000, 17475)`, `Gnome::Dig::One=true`,
`Gnome::Dig::Conv=100`, 100,575 experience, and the Rock-held first
door. Both runs passed without manual gameplay. Diagnostic god mode
still carries through this route.

The installed `WorldInv.cs` places a second Rock (`NoName270`) nearby
at `(114861, 60965, 17460)`. A direct visible-click attempt from the
conversation save was hidden by `gnome05`. The sampled, building-only
grid search found no path within its bounded area at z=17475; it does
not prove the Rock unreachable by another floor or a door. Stop this
approach after those two failed checks. Next, use the authored Gnome
doors and level changes to identify its access route, or continue to a
quest-critical objective without the Rock if the scripts permit it.
The Gnome quest and later campaign remain incomplete, so M6 stays
~98.6% despite the saved dialogue checkpoint.

## 2026-11-20 M6 Gnome north corridor checkpoint (~98.6%)

The prior building search let a long sweep skip the wall that stopped
Connor. Its ignored diagnostic now checks each proposed segment in
50-unit pieces. The short sweeps report the early turn blocked by
`gnome05` and a clear north-opening route. Ordinary movement followed
that route through the corridor. An in-game save and fresh-process
reload/save retained Gnome position `(113221, 65603, 17475)`, 100,575
experience, the first hallway batmanta's corpse, and `NoName279` on
`triptrp1`. Both runs passed without manual gameplay. The checkpoint
still inherits diagnostic god mode.

The next normal approach stopped at `(112804, 60751)`, 725 units from
the nearby Gnome, against `gnome05`; the NPC was not clicked. The
sampled straight sweep to the NPC reports clear, but the live per-update
movement includes turns and wall slides. The next step is to compare
that actual motion with the alcove geometry before choosing a new route.
Gnome's quest, later regions, ending, and broad save audit remain;
M6 estimate advances to ~98.6% for the verified north-corridor save.

## 2026-11-20 M6 Gnome first hallway combat and next-route limit (~98.5%)

From the earned first-hallway save, ordinary hand-weapon attacks killed
`batmanta1`; its death at update 223 awarded 8,000 experience. An in-game
save and a fresh-process reload/save retained the corpse, deleted enemy,
100,575 total experience, and `NoName279` on `triptrp1` holding the first
door open. The fresh reload passed without manual gameplay. These
checkpoints still inherit diagnostic god mode, so the fight does not
establish unprotected campaign survival.

Two ordinary movement attempts toward the first nearby Gnome stopped at
`gnome05`: the direct eastward route at `(103871, 61783)` and a route
guided by a building-only collision search at `(108485, 65474)`. The
search returned turns through the interior, but the live route accepted
one turn 129 units early; the next segment hit `gnome05`. That early
acceptance may explain the mismatch, but it is not yet verified. Both
failed logs remain under ignored `target/m6-gnome-first-gnome*/`.
Stop this route after the two failures. Next, compare the exact live
position and next segment with the building sweep, then adjust route
waypoints only if that sweep proves a clear passage. Gnome quest and
later worlds remain incomplete; M6 stays ~98.5%.

## 2026-11-20 M6 Gnome first door and saved hallway (~98.5%)

The original-data building sweep found a start-room route around
`gnome05`. An ordinary camera-visible click picked up `NoName269`, the
nearby authored Rock, and an in-game save retained it. From that save,
normal movement reached the first pressure plate. Connor's entry
opened `door01a/b`, but they closed when he left, confirming the plate
needs another occupant. A normal left click on the Rock bar and a
camera-visible click on `trip1` ran `rockme.cs` and `ThrowRock`;
`rockHit.cs` placed a new world Rock (`NoName279`) in `triptrp1` at
`(100781, 54283, 17450)`. The trap opened both doors while Connor
remained outside. An in-game save and fresh-process reload retained the
Rock, trap occupancy, `Gnome::DoorOne::State=opened`, and both opened
door states. Connor then walked through the doorway to approximately
`(100749, 61884, 17475)`; another in-game save and fresh-process
reload retained that position and the Rock-held plate. Artifacts are
under ignored `target/m6-gnome-rock-*` and
`target/m6-gnome-first-hall-*`. This route inherits diagnostic god mode;
the remaining Gnome quest, later worlds, ending and broad save audit
remain. M6 estimate: ~98.5%. No manual gameplay test occurred.

## 2026-11-20 M6 Gnome first-room navigation (~98.3%)

The earned Gnome arrival reload remains playable. Unattended normal
movement toward the nearby Rock and first pressure plate stopped at
`gnome05`, the original start-room interior collider, without reaching
either objective. The route logs are in the ignored
`target/m6-gnome-first-rock/` and `target/m6-gnome-first-plate*/` cases.
A new ignored original-data collision probe samples Connor's actual
ball stack at four recorded stop points. It found the north doorway
clear, a west wall near `(102517, 47444)`, and a north wall near
`(103693, 52671)` with a clear first 900 units west. Following that
opening reached `(102785, 52678)` before the next wall. The next step is
to map the adjoining opening from that point, then continue the normal
Rock/plate/door route. This diagnostic changes no gameplay; M6 stays
at ~98.3%. The save still inherits diagnostic god mode. No manual test.

An additional original-movement probe followed the clear east side of
the north wall. It reached `(104718, 52672)` and also stopped against
`gnome05` when heading north. Both lateral approaches are now measured;
the next diagnostic should scan the building's collision boundary for
the authored doorway instead of trying more direct waypoints.

## 2026-11-20 M6 Swamp to Gnome transition (~98.3%)

From the earned post-kettle save, Connor walked into `skport4` and its
`swpgate5.cs` collision opened the original region-change question.
The automated Yes input played `Snail.anm/conspin`, handed control to
Gnome, played `poolport.anm/outgnmpool`, and returned control. The
in-game save `target/m6-swamp-to-gnome-accept/slots/slot-2.json` has
world `Gnome` and the prior Swamp `poisonOff=1`. A fresh-process reload
and new in-game save under `target/m6-gnome-arrival-reload/` retained
world `Gnome` and the Swamp flag. The initial prompt-only probe and an
accept attempt scheduled after the paused update made no transition;
the successful run supplies Yes on the collision update. The route
inherits earlier diagnostic god mode. Gnome's quest, later regions,
ending and broad save audit remain. No manual gameplay test occurred.

## 2026-11-20 M6 Swamp poison cleared (~98.1%)

The earned Golden Ladle checkpoint reached the Witch tower kettle. A
normal camera-visible click became possible after turning the camera
inside the tower. `kettle.cs` accepted the Ladle and ran Connor's stir,
but the first replay stopped because `loadKQ snail.kq` and the following
`KQMonster::setState Snail special Birthx` occurred before Rust handed
the animated Snail to the world. The loader now retains state requests
during that short handoff and applies them when the character arrives.
In the fixed replay, `Birthx` ended at update 371; King Mudge's seven
dialogue lines and exit animation completed; control returned at update
1698. The in-game save under `target/m6-swamp-kettle-scene-complete/`
records `Swamp::Tower::poisonOff=1`, `ToldSecret=2` and the Ladle gone.
The fresh-process save under `target/m6-swamp-kettle-reload/` retains
those values. This checkpoint inherits the diagnostic god mode used
earlier in the route; it does not prove an unprotected full campaign.
Later regions, the ending and broader save audit remain. On-monitor
appearance and manual gameplay: not tested.

## 2026-11-20 M6 Golden Ladle returned to Witch tower (~97.9%)

From the earned Swamp east checkpoint, Connor climbed down both Fiend
ropes with the normal inventory and movement controls, walked past the
Prophet Tree, and reached the Witch tower with the Golden Ladle. The
direct south approach stopped at terrain; the verified west-side route
and opened north gate reached the kettle's original test position. The
save `target/m6-swamp-ladle-kettle-use-inside/slots/slot-2.json` retains
the Ladle inside the tower. A camera click still selects the `wtower`
building ahead of the kettle. A diagnostic direct-object click proves
`kettle.cs` accepts the Ladle and starts the stirring sequence, but it
bypasses the visibility test and is not campaign acceptance. The kettle
click, completed scene/save, later regions and ending remain. No manual
gameplay testing occurred.

## 2026-11-20 M6 Fiend chains, lever and Swamp return (~97.8%)

The installed `pulchain.cs` requires both pull chains before it opens
the panel that hides `fienlvr.01`. From the earned Golden Ladle save,
Connor pulled the south chain, defeated `fiend18` and `fiend17` with
ordinary combat input, and pulled the north chain from within the
script's 2,000-unit distance. Both flags became 1 and `levrdor.01`
opened. A camera-visible click on the exposed lever fired the original
`fiendoor.cs` return scene and placed Connor on the west tile approach.
He crossed ten safe tiles in reverse; `swdoor.cs` exited Tile2 and
returned control east of the puzzle. The in-game save
`target/m6-swamp-return-east-save/slots/slot-2.json` retained one
Golden Ladle, both chain flags, open lever panel, defeated Fiends,
`Swamp::Tile::Connor=Out` and `inTileState=false`. A fresh-process
reload retained the opened panel and Swamp state. The route and reload
logs are under `target/m6-swamp-return-east-save/` and
`target/m6-swamp-return-east-reload/`. M6 is ~97.8%; use of the Ladle
at the Witch tower kettle, later regions, ending and save audit remain.
No manual gameplay testing occurred.

## 2026-11-20 M6 Golden Ladle earned and Fiend lever route (~97.6%)

From the earned Fiend room checkpoint, Connor approached `fienchst`
from its south aisle with his sword put away. A camera ray hit the
chest; the original chest interaction spawned `NoName217`, and a second
visible click moved `INVITEM_Ladle` into Connor's inventory. The in-game
`target/m6-swamp-ladle-save/slots/slot-2.json` has one carried ladle,
127,575 experience and an empty chest. A fresh-process reload retained
all three. Two ordinary lower-floor approaches toward `fienlvr.01`
stopped around (41812,100563,16530), and the hut intercepted a ray to
the lever. The next route requires analysis of the authored Fiend hut
geometry rather than more blind waypoint changes. The diagnostic logs
are `target/m6-swamp-ladle-pickup/output.log`,
`target/m6-swamp-ladle-reload/output.log` and
`target/m6-swamp-fiend-lever-aim/output.log`. M6 is ~97.6%; the Fiend
lever return, later regions, ending and save audit remain. No manual
gameplay testing occurred.

## 2026-11-20 M6 Swamp tile floor and Fiend room (~97.5%)

An earned save from the Witch and Henchman route carried the hand through
both Fiend tower rope climbs, across the upper bridge, and into the Swamp
tile doors. The hand was consumed by the original door interaction and
the Tile2 controller started. Its fresh-process reload retained the
floor state. The unattended `tile_jump` diagnostic now uses Tile2's
own grid and bound turn/Jump keys. All ten safe-tile jumps landed at
their named targets; the west exit fired `fiendoor.cs`, ended Tile2 and
returned control in the Fiend room. The in-game checkpoint
`target/m6-swamp-fiend-room-save/slots/slot-2.json` reloaded at
(40774,98560,16530) with no tile controller. The route and process
logs are under `target/m6-swamp-tile-floor/` and
`target/m6-swamp-fiend-room-reload/`. Viewer tests passed (82 unit
tests, 57 ignored). M6 is ~97.5%; the Fiend room quest, later regions,
ending and full save audit remain. No manual gameplay testing occurred.

## 2026-11-20 M6 older Swamp gate saves and hand return (~97%)

Older earned Swamp saves could have an open gate animation and the
`gateOpen=1` quest flag while missing the gate's zero collision override.
The loader now restores that exact state from the installed switch
script's result. Focused ordinary and original-data tests passed. The
earned Henchman-hand checkpoint then reloaded, saved with the gate at
zero collision, and Connor walked out of the tower and west of the
Prophet Tree. A fresh in-game save at (89416,94071,5900) retains one
carried hand and the open gate. The tile doors lie across an elevated
Fiend tower; a direct line reaches a steep cliff near x73700. The tower
route and tile-door interaction remain. M6 stays ~97%; no manual
gameplay testing occurred.

## 2026-11-20 M6 Swamp keep gate save continuity (~97%)

An earned open-gate save recorded `keepgate` with no collision, but a
later reload and save lost that override. The gate then looked open yet
blocked Connor's return from the tower. Restored scripted animated
objects now retain their saved collision type, including zero. A focused
Swamp data check passed; two successive fresh-process saves kept zero,
and unattended movement crossed the gate in both directions after the
second reload. Earlier hand checkpoints made before this fix remain
diagnostic snapshots; the Swamp tile-door route and later regions still
need completion. M6 stays ~97%. No manual gameplay testing occurred.

## 2026-11-20 M6 Swamp Henchman and hand item (~97%)

From the earned chest reward, ordinary movement approached the stationary
Henchman guard. Normal King Sword hits defeated him with AI and collision
active. His death awarded 50,005 experience, reaching level 16, then the
authored death scene placed `INVITEM_hmhand` and returned control.
The unattended route originally reported failure after his scripted
deletion because it expected a corpse; it now accepts a deleted combat
target only after observing that target alive in the same fight.

A camera-visible click in third person picked up the hand. An in-game
save and fresh-process reload retained one carried hand, both Mask
items, Henchman's absence, the open tower gate and level 16 with 27,575
experience. The ignored save is
`target/m6-swamp-hmhand-save/slots/slot-2.json`. The hand opens the
authored Swamp tile doors at approximately (65290,98300); the route to
them, later regions and full save audit remain. Test-only invulnerability
remains enabled. M6 stays ~97%. No manual gameplay testing occurred.

## 2026-11-20 M6 Swamp tower chest reward and reload (~97%)

From the earned open-gate checkpoint, ordinary movement climbed both
tower ramps. A Short Bow shot hit `clicker2`, dropping the original
plate trap. Fresh-process reloads retained the trap removal and the
upper-floor route. Connor reached `Chest1` and opened it with a normal
camera-visible interaction. Its original script granted Mask2, Piece2
and 50,000 experience, then revealed the Henchman.

The first replay stalled at the chest's scripted weapon movement:
`ConKng.ANM` contains `rise`, but late-loaded weapon banks omitted it.
The loader now includes `rise`. The replay recorded `Cue 300 rise`,
`Cue 4`, Connor's scripted walk and the return of player control at
update 407. An in-game save and fresh-process reload retained one
Mask2, one Piece2, `Swamp::Henchman::metConnor=1`, the open tower gate,
level 15 and 87,570 experience. The ignored checkpoint is
`target/m6-swamp-chest-reward-save/slots/slot-2.json`; the replay is
`target/m6-swamp-chest-rise-fix/output.log`. The Henchman fight and
later regions remain. AI and collision stayed active; test-only
invulnerability remains in the checkpoint. M6 stays ~97% until more
of the campaign and save audit passes. No manual gameplay testing occurred.

## 2026-11-20 M6 Swamp Witch and keep gate (~97%)

From the earned Short Bow checkpoint, ordinary movement passed the
mushroom grove, a rock and a tree, reaching the tower's south wall.
The original `wtower` building blocks a direct north crossing. A west
detour around it reached the Witch's side. Normal King Sword hits
defeated `Swmpwich`; her death awarded 50,000 experience and raised
Connor to level 15. An in-game save and fresh-process reload retained
her absence and the Short Bow. The ignored fight save is
`target/m6-swamp-witch-defeat-save/slots/slot-2.json`.

At the tower's north gate, Connor switched to the earned Short Bow and
first person view. A camera-visible arrow physically struck `switch01`
inside the tower. With the Witch gone, its original script opened
`keepgate`, removed `SwitchClick` and awarded 25,000 experience. An
in-game save and fresh-process reload retained `gateOpen=1`, the open
gate collider, one Short Bow and level 15 with 37,570 experience toward
the next level. Connor then walked through the open gate. The ignored
gate save is `target/m6-swamp-keepgate-open-save/slots/slot-2.json`.

The lower tower interior has walls near x156400 at y27100 and y31500
near x158000. The upper chest, Henchman sequence, later regions and
full save audit remain. AI and collision stayed active; the campaign
save still has test-only invulnerability. M6 remains ~97% until more
of the full campaign is verified. No manual gameplay testing occurred.

## 2026-11-20 M6 Short Bow return route (~97%)

Ordinary movement carried the earned Short Bow back through the
Mandragor gap to (155870,112315,5355). An in-game save and fresh-process
reload retained the bow, its cleared source and the Swamp state. A
direct north route met solid world geometry near y102000; shifting to
x160000 met another wall near y106000. The eastern approach at x165000
passed that section and reached (165081,100390,5355). A second in-game
save and fresh-process reload retained one Short Bow there. The ignored
checkpoints are `target/m6-swamp-bow-return-save/slots/slot-2.json` and
`target/m6-swamp-bow-north-save/slots/slot-2.json`.

The next direct north route stops near y96500, so the Witch and keep
approach still need a detour. AI and collisions stayed active; the
campaign save still has test-only invulnerability. M6 remains ~97%
because the main Swamp quests, later regions and full save audit are
unfinished. No manual gameplay testing occurred.

## 2026-11-20 M6 earned Swamp Short Bow (~97%)

From the saved Fiend defeat, ordinary movement went west around the
steep ridge, then south through the gap between the original Mandragor
groups and moss-tree colliders. In-game checkpoints retained the west
pass at (156064,124654,5355) and the bow approach near
(170262,158001,5245). With the weapon put away, a camera-visible click
hit `skltnbow` at 4,562 units, within the 4,700-unit interaction reach.
Its original script gave Connor the Short Bow, moved him to
(175260,162750), and awarded 10,000 experience. An in-game save and
fresh-process reload retained the bow, the cleared
`Swamp::skltnbow::full` flag, and 44,490 experience. The ignored save is
`target/m6-swamp-shortbow-save/slots/slot-2.json`. A repeat click after
fresh reload ran the script without granting another bow or experience.

The carried Azriel Hammer could be aimed at `mand3t` from outside the
root range, but its projectile hit dealt zero damage to that tree;
close sword swings were interrupted by root pushes. The terrain pass
provided a route to the bow without disabling AI or collision.
Test-only invulnerability remains enabled in the campaign save.
M6 stays ~97%: the Witch, keep gate, Henchman chest, later worlds and
full save audit are unfinished. No manual gameplay testing occurred.

## 2026-11-20 M6 southern Swamp checkpoint and Fiend (~97%)

From the earned Swamp arrival, ordinary movement reached the east-side
low-ground corridor through the narrow gap between original tree and
mushroom colliders. An in-game save and fresh-process reload retained
Connor at (168308,99816,5378), the carried Dead City items, and the
Swamp world. The ignored checkpoint is
`target/m6-swamp-east-corridor-save/slots/slot-2.json`.

With AI and collision active, the carried Skeleton King Sword defeated
`fiend12` near (169266,110561). Two later sword hits finished its
remaining health after a save/reload boundary. The in-game save gained
7,500 experience (26,990 to 34,490), and a fresh process did not load
the defeated actor; its corpse was restored. This checkpoint is
`target/m6-swamp-fiend12-complete/slots/slot-2.json`. Test-only
invulnerability remains on. The direct south path stops at a steep
terrain wall near y110600; routing around it toward the Short Bow is
next. M6 remains ~97% because the main Swamp quests, later regions and
full save audit are unfinished.

The optional Prophet Tree save is a separate branch. At its scripted
conversation position (128800,91400,6654), the Rust collision mover
repeatedly reports a zero-distance hit against `Protree`. An outward
southwest walk also made no progress. This is a reproducible movement
issue, not a verified original-game behavior; Q222 asks how the
original lets Connor leave. The main route continues from the earned
arrival save while it is investigated.

## 2026-11-20 M6 Prophet Tree paid dialogue complete (~97%)

From the earned first-conversation save, ordinary gold-bar selections
and camera-visible Tree aims completed all eleven paid follow-up
conversations. Each payment consumed one silver coin and awarded 500
experience, advancing `Swamp::Protree::metConnor` from 1 to 12.
The final unpaid click produced the Tree's no-more-prophecies line
without changing the stage, coins or experience. An in-game save and
fresh-process reload retained stage 12, 14 silver coins and 42,490
experience at (128800,91400,6654). The ignored checkpoint is
`target/m6-swamp-protree-complete-reload/slots/slot-2.json`.

M6 remains ~97% because this closes one optional Swamp dialogue branch;
the region's main puzzles and exit, later worlds and full save audit
remain. Test-only invulnerability is still enabled in the campaign
save. Manual play and normal-damage completion are not tested.

## 2026-11-20 M6 Swamp Prophet Tree introduction (~97%)

From the earned Swamp arrival, the automated walker descended the
arrival ridge and crossed the central low ground. A direct route
stopped at the original `swmp.280` mushroom collider; a south-side
detour passed it and reached the Prophet Tree's eastern approach.
With the Hammer put away, a camera ray hit `Protree` and started its
original ten-line conversation. Its final TalkComplete callback set
`Swamp::Protree::metConnor=1` and awarded 10,000 experience. An
in-game save and fresh-process reload retained that stage, 36,990
experience and Connor at (129236,91460,6630). The ignored checkpoint
is `target/m6-swamp-protree-reload/slots/slot-2.json`.

M6 remains ~97%: this verifies the first Swamp conversation and its
save boundary, while the region's puzzles, exits, later worlds and
full save audit remain. Test-only invulnerability remains enabled in
the campaign save; manual play and normal-damage completion are not
tested.

## 2026-11-20 M6 earned Dead City to Swamp handoff (~97%)

From the south-bank drawbridge save, Connor walked into the original
`port10tp` trigger near (123000,208000). The game's region-confirmation
popup opened, an automated Yes input accepted it, the portal sequence
completed, and Swamp loaded at its authored arrival. An in-game save
and fresh-process reload retained the Swamp world and Connor's position
near (177501,85956,8331), without replaying Swamp's Begin script.
The carried Azriel Hammer, Skeleton King Sword and Piece1 survived, as
did Dead City's completed scales quest, Ferryman stage 4 and lowered
drawbridge. The ignored checkpoint is
`target/m6-swamp-arrival-reload/slots/slot-2.json`.

This raises M6 from ~96% to ~97% for a verified earned region handoff.
The earlier route's test-only invulnerability remains in the save;
normal-damage completion and camera-visible interactions are still
unverified. Swamp's earned quests, later regions and the full save
audit remain unfinished.

## 2026-11-20 M6 drawbridge opened and crossed (~96%)

From the freshly reloaded Hammer checkpoint, Connor reached the north
bank at (119615,193893,864). A normal ranged Hammer throw struck
`tmblrcyl` after 8,590 units of flight. The original `lever1.cs`
awarded 10,000 experience, opened `lever1`, and lowered `Drawbg01`.
Its completion set `DeadCity::Reaper::ConDropedBridge=true` and replaced
the raised bridge with `drawbg02.kq`. An in-game save and fresh-process
reload retained the open bridge, Hammer and quest flag.

The first crossing attempt hit the `bridge.dig` west wall. Routing
around its north edge reached the middle approach. Ordinary movement
then rose onto the lowered bridge deck, crossed it and descended to
(122863,206879,1010). A fresh-process reload retained this south-bank
checkpoint and the bridge state. Enemy AI remained active and the
earlier test-only invulnerability remained enabled. The lever aim used
a diagnostic named target; camera-visible aim and normal-damage play
are not yet verified. M6 rises from ~95% to ~96%; the Reaper sequence,
later regions and full save audit remain unfinished.

## 2026-11-20 M6 Azriel Hammer and King bridge return (~95%)

The automated continuation found the original `doorway1` opening, crossed
the altar's lower ramp with an ordinary run jump, and reached `altar_a1`.
A diagnostic named click within reach ran its original script: Connor
received Azriel's Hammer and 4,000 experience, while the four altar
spirit traps were removed. Original trap damage reduced his health to 28
on the approach. A fresh-process reload retained the Hammer and altar
state. Ordinary King Sword swings defeated the altar guard `Skelhamr`;
its death awarded 10,000 experience. Test-only invulnerability remained
active for that fight.

Connor then walked out through the real ramp and opening, crossed the
opened jail and King gate, and saved near the drawbridge at
(123048,189811,864). A fresh-process reload and in-game save retained
the carried Hammer, defeated King and guard, and opened gate. The
drawbridge remains closed; its lever and the later campaign are next.
This raises M6 from ~94% to ~95%. Camera-visible altar interaction,
normal-damage combat and on-monitor appearance are not tested.

## 2026-11-20 M6 jail, Skeleton King and sword checkpoint (~94%)

From the earned Round Key save, an unattended route crossed the actual
`doorway2` opening. A fresh-process reload kept its four leaves open and
its building non-clickable. Connor reached `MSwitch2`, lowered `Cell24`
through `CSwitch4`, opened `Cell01`-`Cell04` through their switches, and
used `KSwitch` to lower `spmove2`. The saved gate state survived the
return route. Crossing the open gate fired the Skeleton King introduction;
the scene completed, returned control and awarded its 3,000 experience.

The continuation reached the King arena through ordinary walking and
used Mace swings with enemy AI active. The King's death completed its
script, spawned its corpse and drops, and awarded 20,000 experience;
Connor reached level 14. An in-game save and fresh-process reload kept
the King gone, the gate open and the corpse present. A diagnostic named
click picked up the dropped King sword within normal reach, and its new
save reloaded in a fresh process. The combat route used test-only
invulnerability, while named switch and sword clicks bypassed the
gameplay viewport. Normal-damage victory, camera-visible targeting and
on-monitor appearance are not tested. M6 rises from ~92% to ~94%; the
later campaign and full save audit remain unfinished.

The first southward route toward the arena lever reached its planar
waypoint but fell from z864 to z0 near `skwltrap.02`. It was not used as
an earned lever interaction. The installed script shows that the Hammer
is obtained at `altar_a1` in the western jail area; the next route must
reach that altar and then approach the lever from supported ground.
The King sword continuation returned through the open gate and cell
lane, then reached the west side of the jail. A direct approach stopped
at `doorway1`; a southern detour passed around it. Two approaches to
the altar then stopped at its surrounding steep terrain or interior
boundary. Neither reached the Hammer. The latest successful ignored
save is `target/m6-hammer-doorway1-bypass/slots/slot-2.json`; its
position is (60999,151607,864), south of the altar.

## 2026-11-20 M6 Round Key doorway and building state (~92%)

From the earned, freshly reloaded Round Key checkpoint, the automated
walker crossed Dead City's southern corridor and reached `doorway2`
with the key still in its quest inventory. Selecting that key and
clicking the doorway ran `doornew2.cs`: all four leaves opened, the
key was consumed, and Connor gained 2,000 experience. The resulting
save retained 35 health and 19,950 experience. This is a scripted
interaction check using a diagnostic click; it does not prove the
door is visible to the player or that Connor has crossed it.

The script's `KQObject::collisionType doorway2 -32` had been ignored
because the runtime omitted buildings from that command. It now changes
the active building's type from `0x28` to `0x08`, removing clickability
while keeping its solid bit. An automated check covers saving and
restoring the building type. The release viewer ran the saved Round Key
script and logged the expected bit change. The earlier attempt to walk
east into the building hit its solid west wall; route through the
actual opening remains to be verified. M6 rises ~91% to ~92% for the
Round Key script and building state fix. Manual playtesting and
on-monitor appearance: not tested.

## 2026-11-20 M6 fight-room key chain and reload (~91%)

From the saved Square Key diagnostic, an isolated automated run cleared
the two skeletons blocking the westbound exit, crossed Dead City through
ordinary terrain and building collisions, and reached the fight-room
door. The run used the test-only invulnerability switch during combat;
that protection is not evidence of a normal-damage campaign victory.
One intermediate leg accidentally turned the switch off and still
reached the northern corridor alive with 35 health.

Connor selected the carried Square Key through the normal quest strip.
A ray hit `doornw3a` from the loaded campaign state. `doornew3.cs`
consumed the key, opened all four door leaves, awarded 2,000 experience,
and completed its scripted camera, walk and speech scene before handing
control back at update 292. The in-game save after the scene retained
35 health, 17,450 experience, and no Square Key.

From that save, the normal hand-weapon input defeated `Skfight1` at
update 68. Its original death dropped a Round Key, which settled after
24 updates. An aim ray picked it up at update 12 of the next run. An
in-game save and fresh-process reload retained one Round Key, 35
health, 17,950 experience and the fight-room position. The key pickup
probe bypassed the gameplay viewport check. The ignored diagnostic
checkpoint is `target/m6-roundkey-earned-reload/slots/slot-2.json`.
M6 rises ~89% to ~91% for the verified door, scene, fight, drop and
save chain. The Round Key door, jail controls, Skeleton King and later
campaign remain open. Manual playtesting and on-monitor appearance:
not tested.

## 2026-11-20 M6 Square Key route and collider audit (~89%)

The original Dead City scripts establish the key order: the
`chstskey` chest creates the Square Key, which opens `doorway3` to
`Skfight1`; that skeleton drops the Round Key, which opens `doorway2`
on the way to the jail switches. The earlier west approach was steep
terrain, not a `DeadHall` building floor. The southern level corridor
reaches `doorway2`, where the original Round Key check stops Connor.

From the earned post-Sylph central checkpoint, ordinary movement under
active AI reached (163804,113824,864) and saved 94 health. The first
eastbound chest route stopped at the original `Obalisk0` collider near
(178650,112168). A southern detour passed it, then stopped at
`crate.10`, `crate.08` and `Obalisk1` near (183143,110087). The latter
position was saved with 94 health; the Square Key is not yet collected.
Original placements show `Obalisk1` at (185499,111790), and the two
crates shifted during the blocked attempt. A live southern lane at
y107000 passed the whole cluster and reached (198484,107800), near the
chest. Skeleton archers and two melee skeletons then killed Connor at
update 196; that dead save was discarded. A separate normal-ray
diagnostic reached the chest from the same route at update 138. The
original `chstskey.cs` spawned the Square Key, and `sqrekey.cs` gave
Connor one key at update 154. An in-game save and fresh-process reload
preserved the key, position and 54 health. This probe did not require
the target to be inside the gameplay viewport, so the camera-visible
interaction remains to be checked. M6 rises ~88% to ~89% for verified
key-script and save persistence; later campaign stages remain open.
Manual playtesting and on-monitor appearance: not tested.

## 2026-11-19 M6 post-Sylph central checkpoint and jail gate audit (~88%)

Connor returned from Sylph to her well through ordinary movement.
Nineteen camera-visible `well2` clicks restored 49 health to the
level-thirteen maximum of 130. The in-game save and fresh-process
reload kept the same position, stats, inventory and Dead City flags.
An initial eastbound route crossed Portal 4 and returned Connor to the
entrance; a waypoint north of its logged trigger bounds passed. The
earned route then reached (113299,130472,864) with 130 health. Its
in-game save and fresh reload retained 130 health, protection 17,
14,750 experience, items and quest flags. The canonical ignored
checkpoint is `kq8-artifacts/earned-deadcity-postsylph-central/slots/slot-1.json`.

The next southbound route met the original closed `spmove2` gate near
(123608,166356). The installed `KSwitch.cs` requires Cell24 down to
open that gate. `CSwitch4.cs` lowers Cell24 with main switch row 2, and
`MSwitch2.cs` selects row 2. The corresponding switches are at
(72982,148929), (77010,134338) and (155702,148300). No gate flag was
changed. The first route to the western jail controls stopped at a
steep terrain face near (80000,131000); a second route reached its
northern side but stopped at the same face near (77000,131000). The
measured normal Z is 0.599, below Connor's 0.8 walking limit. Further
route variations were paused for an original terrain and entrance
audit. An exposed north-approach checkpoint had only 46 health after
archer hits and was discarded. The subsequent audit found a level
southern corridor and the locked `doorway2` instead.

M6 rises from ~87% to ~88% for the earned healed return, fresh-reloaded
central checkpoint and identified gate dependency. The jail controls,
Skeleton King, later campaign stages and full recreation remain open.
Manual playtesting and on-monitor appearance: not tested.

## 2026-11-19 M6 earned Sylph's completed shield spell (~87%)

From the earned rusted-shield save at the river, Connor followed the
original floor west across the bank and south through the central ridge.
The first direct routes stopped at the original `Obalisk3` and
`flametow.08` colliders. Measured detours north of the obelisk and east
of the tower passed under normal AI and damage. The route then crossed
west of `block.08b` and reached Sylph's approach with 49 health.

Ordinary movement reached Sylph at update 21. The quest bar selected
the **earned** Rusted Broken Shield and a camera-visible click at update
60 ran `sylph.cs`. The script consumed the shield, set
`hasRustyShield=true`, completed its spell, added five protection and
5,000 experience, set `castSpell=true`, and returned control at update
379. An in-game save and fresh-process reload both retain 49 health,
protection 17, 14,750 experience, both Sylph flags and no carried
rusted shield. The canonical ignored checkpoint is
`kq8-artifacts/earned-deadcity-sylph-rusted/slots/slot-1.json`.

The Sylph shield quest is now complete on an earned route. M6 rises
~85% to ~87%; later campaign stages and overall recreation remain
unfinished. Manual playtesting and on-monitor appearance: not tested.

## 2026-11-19 M6 earned the Rusted Broken Shield (~85%)

From the earned Broken Shield save, Connor crossed the spike gate and
reached the eastern lane with 106 health. The west-bend slowdown was a
pushable `crate.07` driven into `crate.05`; a route north of the first
crate reached (187694,150046) with all 106 health. Two later routes
crashed into `Pillar.ma01` and `Pillar.ma07a`; measured floor detours
south and east of those pillars passed them. Connor took 31 damage
from skeleton57 but reached the final bank approach with 75 health.

Normal movement reached `rivercn2`'s bank at update 64. The quest bar
selected the earned Broken Shield and a camera-visible click at update
80 started its original dip. The scene returned control at update 162.
The in-game `EarnedRiverRust` save and a fresh-process reload both show
one carried Rusted Broken Shield, no carried Broken Shield, 9,750
experience, 75 health and `rivercn2::Used=true`. The canonical ignored
checkpoint is `kq8-artifacts/earned-deadcity-rusted-shield/slots/slot-1.json`.
The prior relocated fixture remains an isolated integration check; this
run completes the **earned** river step. Returning the rusted shield to
Sylph and the later campaign remain open. M6 rises ~83% to ~85%.
Manual playtesting and on-monitor appearance: not tested.

## 2026-11-19 M6 river and Sylph integration checked (~83%)

The earned Broken Shield checkpoint crossed the spike gate and reached
Dead City's eastern river lane with 106 health. Its in-game save and a
fresh-process reload preserve the carried shield and the moved crate.
The ignored checkpoint is `target/m6-river-continue/slots/slot-2.json`.
Two west-bend routes lost health rapidly to skeleton25 and skeleton58
(50 and 36 health at update 145); stopping to fight died at update 101
as skeleton23 joined. Further waypoint variations are paused. The earned
route has **not** reached the river bank.

An isolated integration fixture copied that earned save and relocated
Connor, his camera and trap sweep position to the bank. A normal quest
bar click selected the Broken Shield. A camera-visible ray hit
`rivercn2`; the full dip consumed the shield, created one Rusted Broken
Shield, awarded 2,000 experience and returned control at update 127.
An in-game save and fresh-process reload retain the rusted item, 9,750
experience and the `rivercn2::Used=true` award flag. The fixture is
ignored at `target/m6-river-bank-fixture/`; it is **not** an earned walk.

A second isolated fixture relocated that saved result to Sylph while
retaining the earned quest flags. A camera-visible click ran her original
script, consumed the rusted item and set `hasRustyShield=true`. Her
scene returned control at update 364. The in-game save and fresh-process
reload retain that flag, no carried rusted shield and 14,750 experience.
The ignored fixture is `target/m6-rusted-sylph-fixture/`. The interaction
and persistence checks raise M6 from ~81% to ~83%; the earned river
approach and later campaign remain open. No manual playtest was done.

## 2026-11-19 M6 RiverControl implementation started (~81%)

The four invisible Dead City river controls now load as clickable boxes
from their original `.kq` files. Connor's `river.anm` shield and lock
movements load with the world. A valid held item starts the staged river
interaction: speech, turn and camera, animation, rusted item creation,
and a once-per-box 2,000 experience event. The core conversion test and
the focused loader test against the installed GOG assets pass; `cargo
check -p kq8-viewer` also passes.

The existing earned Broken Shield save remains the campaign checkpoint.
An earned walk to the river, live click, and fresh-process save/reload
have not been completed yet. M6 rises from ~80% to ~81% for the verified
loader and core work; its full campaign remains open. No manual playtest
was performed.

## 2026-11-19 M6 earned the Broken Shield (~80%)

From the reloaded Sylph Mold handoff, Connor followed the verified
northern ridge and eastern corridor with normal AI and damage. The
short approach to the fallen warrior stopped against terrain near
x147,240. An offline floor route exposed a southern path, but the first
live attempt met closed Cell03. The established corridor around its
south end reached the far side, then the narrow passage east of Cell04
led north to the original `Deadwr1` at (171306,84104).

A camera-visible click ran `deadwr1.cs`, played `deadwr1x`, and made
one Broken Shield world item. The first two pickup rays hit `crate.03`.
Normal first-person input and movement around the crate reached a clear
northern view. A visible click picked up `NoName121` at update 85.
The in-game save and fresh-process reload retain the shield carried,
its world copy gone and 118 health. The ignored checkpoint is
`kq8-artifacts/earned-deadcity-broken-shield/slots/slot-1.json`.

The original RiverControl boxes are not yet loaded by Rust; their
scriptless item-dipping interaction, the return to Sylph and later
campaign remain open. M6 rises from ~77% to ~80%. On-monitor
appearance and manual playtesting: not tested.

## 2026-11-19 M6 returned the Mold to Sylph (~77%)

From the earned Mold pickup, Connor collected and used three original
Mushrooms, then returned through the southern maze and northern ridge
under normal AI and damage. A direct approach to the well met the
`wellcovr` building; the western approach succeeded. Twenty-four
camera-visible well clicks restored health to 130 without changing
texture quality or granting items. A previous route that paused near
the Mold died to skeleton49 and was not used.

Connor walked to Sylph, selected the Mold in quest slot two and used
a camera-visible click. The original `sylph.cs` took `NoName113`,
played its conversation and set `DeadCity::Sylph::hasMold=true` and
`metConnor=2`. An in-game save and fresh-process reload retain 130
health, the Mold gone, `hasMold=true`, and `hasRustyShield=false`.
The ignored checkpoint is
`kq8-artifacts/earned-deadcity-mold-sylph/slots/slot-1.json`.
The Rusted Broken Shield and later campaign remain open. M6 rises
from ~74% to ~77%. On-monitor appearance and manual playtesting:
not tested.

## 2026-11-19 M6 earned the Dead City Mold (~74%)

The original Dead City floor grid separates portal four's eastern
arrival from the Mold by a steep ridge. A terrain-only path from the
central maze reaches it through the southern passage. The first live
route reached that passage but idled under fire; the extended route
arrived with 123 health. Skeleton54 physically blocked the ridge and
was defeated with the earned Small Crossbow. Its original 500
experience was awarded once. A second terrain scan used Connor's
actual 0.8 walkable-normal limit and found the eastward ridge passage.

The continuous route from that guard victory reached the Mold without
pausing near the other guards. At update 610 a camera-visible click
hit the Scales-created `NoName113`; the normal pickup put one Mold in
Connor's inventory, removed its world copy and awarded 6,000
experience. Saving at update 620, before skeleton49 arrived, retained
31 health, level 13 and 7,750 experience. A fresh process loaded and
saved the same item, position, health and experience without repeating
the award. The ignored checkpoint is
`kq8-artifacts/earned-deadcity-mold-picked/slots/slot-1.json`.

Exploratory runs that idled at the south entry, ridge or Mold died to
guards; the 4-health eastbound save also died to a pursuing archer.
Those saves are not the canonical continuation. Returning the Mold to
Sylph, obtaining the other quest item and later campaign remain open.
M6 rises from ~70% to ~74%. On-monitor appearance and manual
playtesting: not tested.

## 2026-11-19 M6 reopened portal four after Scales (~70%)

From the earned Scales save, Connor stepped off the left dish, left the
Scales through portal seven and saved/reloaded at the central hub. Portal
four was closed despite its script flag: its plate lacked the Rock.
Ordinary movement crossed the verified maze to the Rock on plate three.
A camera-visible click picked up that original world item and its Off
event removed bit 4 from both portal-three triggers. Connor carried it
to plate four and threw it onto its centre. The On event added bit 4 to
both portal-four triggers. Normal AI and damage remained enabled.

The return route reached the hub and crossed open portal four. The
installed `portrap4.cs` moved Connor to (218304,192412,864). A second
portal route stopped on its `NineOn` result, avoiding movement toward
an obsolete waypoint after the transfer. The in-game save and fresh
process reload both retain 130 health, level 13, 1,250 experience, the
plate-four Rock and the Scales-created Mold in the world. The ignored
checkpoint is `kq8-artifacts/earned-deadcity-postscales-portal4/slots/slot-1.json`.

The first uphill maze return caught on a narrow entrance; adding its
measured entrance waypoint passed. Two eastern Mold approaches from
the portal reached steep ground around y190,500 and stopped. The
original terrain and collision route need study before another live
attempt. Mold pickup and the later campaign remain open. M6 rises from
~67% to ~70%. On-monitor appearance and manual playtesting: not tested.

## 2026-11-19 M6 earned and saved Scales completion (~67%)

From the earned Feather/Scales checkpoint, Connor selected the carried
Feather in the quest strip and clicked the camera-visible right dish.
The original `scalert.cs` placed a world Feather copy. Ordinary turn and
Forward input boarded the left dish. `scalcmpl.cs` marked the puzzle
complete; `scale.cs` awarded its 4,000 experience once, changed five
blood-height areas (39,704 surface vertices), switched five blood
animations and spawned one Mold item. Normal AI and damage remained on.
Azriel's scene returned control at update 740. The Save menu wrote
`ScalesSolved` at update 760. A fresh process loaded it and saved again:
both slots have 130 health, level 13, 1,250 experience toward the next
level, one Mold world item, the placed Feather copy, and identical five
height changes. `DeadCity::Scales::Complete=true` survived reload. The
canonical ignored slot is
`kq8-artifacts/earned-deadcity-scales-solved/slots/slot-1.json`.

The first save attempt at update 290 was correctly blocked by the scene;
the second at 700 was still before Azriel released control. A save at
760 initially failed because Connor was stuck on the dish's landing
frame. Allowing the controller's internal Land completion first replayed
an older pending Fall. Clearing requests refused during Scales at that
internal boundary let Land return to standing. A short run confirmed
Land -> Free at update 147 before the full replay and fresh load passed.
Collecting the Mold and the later campaign remain open. M6 rises from
~63% to ~67%. On-monitor appearance and manual playtesting: not tested.

## 2026-11-19 M6 earned Scales entry and saved movement (~63%)

From the earned Feather return, the verified northern ridge route reached
Dead City's east lane. Connor collected the actual Rock holding plate four,
then selected and threw it through normal gameplay onto `triptrp3` at
(120935,95925). Its On event added bit 4 to both portal-three masks. The
ordinary maze return and portal entry ran `portrap3.cs`, entered Scales,
and awarded 4,000 experience once. The earned save has 65 health, 17,730
experience, and one carried Feather. No god mode, debug teleport or
inventory grant was used. The save and route logs are in ignored
`target/m6-feather-*` and `target/m6-scales-*` folders.

The first Scales save restored the position but lost its movement controller:
Forward became an ordinary walk. The slot now retains the Scales step,
held-key edge, pose and current Special animation. A fresh process loaded
the earned ready save and started `conscale.anm/onscale1` with Forward. A
separate save at phase 0.416667 of `onscale1` restored at that phase,
finished `onscale2`, returned to standing, and reached Scales ready. The
last Special-to-Wait transition needed to pass the controller's own
state gate; the first implementation stayed on the last frame and
repeated its end request. The corrected automated reload passed. The
canonical ignored checkpoint is
`kq8-artifacts/earned-deadcity-feather-scales/slots/slot-1.json`.

At the distant central checkpoint, the saved Rock remains in the world and
both portal masks remain 4, but `triptrp3`'s saved `inside` list is empty.
The portal did work; whether that distant occupancy state affects a later
return is unresolved. The Scales puzzle and later campaign remain open.
M6 rises from ~58% to ~63%. On-monitor appearance and manual playtesting:
not tested.

## 2026-11-19 M6 portal-three access route, direct approaches blocked (~58%)

Two unattended normal-gameplay walks from the earned Feather return
reached the central Dead City lane. Both stopped at a solid boundary
near x94,000: one at (94038,109521,864) while aiming for the eastern
corridor, the second at (94191,99885,864) on the southern lane. Neither
reached the pressure plate; neither changed the earned save. The logs
are in ignored `target/m6-feather-east-rock-approach` and
`target/m6-feather-east-southlane`. Existing verified routes show the
northern ridge passage around this boundary to the east lane. Use
that passage, checkpoint it, then recover the actual world Rock from
plate four for the portal-three plate. M6 remains ~58%; on-monitor
appearance and manual gameplay are not tested.

## 2026-11-19 M6 Feather pickup and return on archer-clear branch (~58%)

An animated `loadKQ` copy now receives its original click box. The
Feather's `EndLoop fall` changes its collision type from 1 to 33, making
an ordinary visible click possible. The box follows a scripted move,
and its type survives a save and fresh-process reload. A focused core
test covers the click, movement, disk state, deletion and name reuse.

From the earned archer-clear statue save, a normal click picked up the
Feather. The in-game save and fresh-process reload retained one carried
Feather, 65 health and 13,730 experience:
`kq8-artifacts/earned-deadcity-feather-archerclear/slots/slot-1.json`.
Two ordinary running jumps returned across the bone bridge. Normal
movement then crossed portal nine, with skeleton19 still dead. The
fresh-process checkpoint at (77549,110436,1584) is
`kq8-artifacts/earned-deadcity-feather-portal-return/slots/slot-1.json`.

The first route to portal three reached its box but did not trigger it.
The installed `triptrp3.cs` shows why: its distant pressure plate at
(120935,95925) must add bit 4 to `portrap3` and `portrp3b`; both saved
masks are zero, even though `ThreeOn=true`. The earlier claim below
that portal three was already enabled was incorrect. Next: reach and
hold that original plate through gameplay, enter the Scales, and
continue the campaign. M6 rises from ~53% to ~58%. On-monitor
appearance: not tested; no manual gameplay testing was done.

## 2026-11-19 M6 archer-clear branch crossed bridge and placed skull (~53%)

From the earned full-health eastern portal-four checkpoint, Connor
crossed the bone bridge with two ordinary running jumps under normal
AI and damage. The in-game save at the dry south bank retained 81
health and 8,730 experience:
`kq8-artifacts/earned-deadcity-archerclear-southbank/slots/slot-1.json`.
The next ordinary route selected his carried Good Skull through the
quest inventory bar, clicked `skstattp` through the gameplay camera,
and ran the original statue scene. After the scene completed, the
Good Skull was consumed, a world Feather spawned, and 4,000
experience was awarded. The in-game save retained 65 health and
12,730 experience. A fresh process restored the Feather world copy:
`kq8-artifacts/earned-deadcity-archerclear-statue/slots/slot-1.json`.
This was the state before the animated-copy fix and later earned pickup.

An `--aim feather` pickup from the restored statue position met no
clickable object. A first-person, camera-visible route also failed
after a full turn; its initial ray met nothing, although the Feather
object and box were loaded. Stop blind pickup variants. Compare the
saved animation/collider state and click ray with the earlier earned
Feather pickup, where the ray did hit. The exploratory save named
`FeatherArcherClear` has no Feather and is not canonical. M6 rises
from ~50% to ~53% for the earned bridge and statue checkpoints.
On-monitor appearance: not tested; no manual gameplay testing was done.

## 2026-11-19 M6 archer-clear branch healed and returned east (~50%)

The earned `NorthArcherReturned` checkpoint reached Sylph's well with
normal AI and damage, but its third-person camera settled behind
`building_wellcovr`. Repeating the old eastern approach did not make
the well visible, and a direct trip east crossed portal four instead.
The first-person diagnostic revealed a route-input bug: its automatic
orbit moved the third-person camera while the first-person view followed
Connor's facing. The route now uses his ordinary turn keys in first
person. An automated run from the earned checkpoint switched view with
F2, aimed through visible gameplay pixels, hit `well2` first, and ran
the original well script. Health rose from 20 to 120. An in-game save
and fresh-process load retained 120 health, the Good Skull and
skeleton19's corpse. The ignored checkpoint is
`kq8-artifacts/earned-deadcity-northarcher-healed/slots/slot-1.json`.

The proven return path then crossed enabled portal four with normal
AI and damage. A first route incorrectly watched `FirstFour`, which
was already true and stopped before the portal; its exploratory save
does not count. The corrected route watched `NineOn`, which became
true at the portal's exit. The in-game save and a fresh process
restored Connor at (218304,192412,864), health 120, experience 8,730,
Good Skull carried, skeleton19 dead, and no Feather. The ignored
checkpoint is `kq8-artifacts/earned-deadcity-archerclear-portal4/slots/slot-1.json`.
M6 rises from ~47% to ~50%. Next: cross the bone bridge on this branch,
place the skull, take the Feather, return, and enter the Scales.
On-monitor appearance: not tested; no manual gameplay testing was done.

## 2026-11-19 M6 north archer defeated, portal return saved (~47%)

Starting from the earlier genuine 72-health `HealedBoneBridge` save,
Connor approached skeleton19 with normal AI and damage. The route
selected his carried Mace through the ordinary short-weapon HUD slot
at update 27. One original heavy swing killed skeleton19 at update
86; its death ended at update 101 and awarded 400 experience. Connor
kept 20 health. The first approach used an unreachable 180-unit fight
radius and never attacked; selecting the saved Crossbow also produced
no valid heavy swing. An earlier Mace selection delayed the kill until
after Connor had taken fatal damage. These failed runs are preserved
under ignored `target/m6-bonebridge-archer19-*`.

From the earned archer-clear save, ordinary movement and portal nine's
original script returned Connor to the central chamber with normal AI.
The in-game Save menu wrote `NorthArcherReturned`; a fresh process
restored the corpse and the checkpoint at
`kq8-artifacts/earned-deadcity-northarcher-returned/slots/slot-1.json`.
Its facts are health 20, experience 8,730, one carried Good Skull,
**no Feather**, `FourOn=true`, `NineOn=false`, `ThreeOn=true`, god mode
false and AI-off false. The preceding exploratory save had the
misleading label `FeatherReturnPortal`; it is not the canonical
checkpoint and no Feather was claimed. M6 rises from ~44% to ~47%.
On-monitor appearance: not tested.

The no-AI corridor map reached Sylph's well through a west detour.
Two normal-AI runs reached the well's vicinity but their automatic
camera aim could not see `well2` after a full turn; no healing event
fired and the later exploratory save still had 20 health despite its
`NorthArcherHealed` label. The old successful well route approached
from the east and its gameplay camera saw `well2` at update 351.
The portal-nine checkpoint's camera starts on the opposite side.
Stop blind route variants here; compare camera placement/occlusion
and plan a visible original input before attempting another click.

## 2026-11-19 M6 Feather return reaches north bridge (~44%)

Repeating the measured two-jump reverse crossing with ordinary movement,
normal AI and damage reached grounded north-bridge support at update 185.
The in-game Save menu wrote `FeatherNorthBridge` at update 186. A fresh
process restored the identical ignored checkpoint at
`kq8-artifacts/earned-deadcity-feather-north/slots/slot-1.json`:
(211870,192887,1371), health 23, experience 13,330, one carried
Feather, `NineOn=true`, `ThreeOn=true`, god mode false and AI-off false.
The earlier 43% Feather save remains available. M6 rises to ~44% for
this earned and reloaded return checkpoint. On-monitor appearance: not
tested. One earlier save attempt took a lethal skeleton18 arrow at
update 38; another reached the bridge but selected Load instead of
Save in the menu, producing no new checkpoint. The corrected save
sequence is the one reported above.

Original terrain measurements ruled out the apparent eastern ridge:
its uphill normal is 0.738, classified steep by Connor's movement.
The diagnostic route stopped at x221,074; no safe river bypass was
claimed. A no-AI geometry map from the north checkpoint reached return
portal nine via (211870,191400), (217800,191400), and
(217800,192412), then returned to (77549,110436). That map does not
count as earned campaign progress. With normal AI, skeleton19's shot
hit at update 7 (health 23 to 15), and another killed Connor at update
52 before the portal.

An earlier genuine bridge save has health 72. A normal-AI branch moved
within roughly 600 units of skeleton19, but the automatic fight point
kept a 180-unit arrival radius despite physical collision preventing
Connor from getting closer than about 230 units to its target. He
never drew the weapon and died under repeated arrows. Changing only
the approach radius was insufficient; the fight landmark needs a
reachable radius too. No archer defeat or portal crossing is claimed.
Evidence is in ignored `target/m6-feather-north-save-corrected`,
`target/m6-feather-north-reload`, `target/m6-east-ridge-map`,
`target/m6-north-portal-map`, `target/m6-north-portal-earned`, and
`target/m6-bonebridge-archer19-reach`. Plan the combat input before
another normal-AI attempt.

## 2026-11-19 M6 Feather return route study (~43%)

The earned Feather save has `NineOn=true` and `ThreeOn=true`. Original
Dead City scripts place return portal nine at (220728,192412); it leads
back to (77549,110436), near portal three at (79676,92402),
which enters the Scales state. This is the scripted campaign route to
the scales after `triptrp3` is held; no teleport or inventory grant is needed.

Two automated normal-AI attempts walked from the statue to the bone
bridge. The first crossed both spans, landed on the north bridge at
update 185, then skeleton19 arrows reduced health 23 to 15 at update
194 and killed Connor at update 228 before the return portal. The
second tried to jump immediately from the middle landing. The
`jumpstop` animation carried him off the narrow bridge at update 102;
`bbdgtrap` killed him at update 107. Both failures are in ignored
`target/m6-feather-return-probe` and `target/m6-feather-return-fast`
logs. No save or percentage gain is claimed. The next route must
account for the landing animation and archer exposure using original
timing and geometry before another live attempt. On-monitor appearance:
not tested.

## 2026-11-19 M6 Feather earned and reloaded (~43%)

The statue's spawned Feather remained in its `fall` movement after
the first save. On a fresh reload, `feather.cs` changed its collision
type to clickable at EndLoop fall, update 43. A camera-visible click
at update 50 hit `feather` first and ran its original ConnorAction:
the world object was deleted, Connor received exactly one
`INVITEM_Feather`, and pickup awarded 1,000 experience.

`kq8-artifacts/earned-deadcity-feather/slots/slot-1.json` reloaded
in a fresh process at (217153,205942,891) with health 23,
experience 13,330, one carried Feather, no carried Good Skull,
the statue flag true and no second pickup award. The world Feather
copy is gone. Scales and later campaign remain unfinished.
M6 rises from ~41% to ~43%. On-monitor appearance: not tested.

## 2026-11-19 M6 Good Skull statue and Feather spawn (~41%)

From the earned south-bank save, Connor followed supported ground
south of the pedestal's original box. A normal quest-bar click held
the carried Good Skull; a camera-visible aim hit `skstattp` first at
update 51. `skstat.cs` deleted that exact skull, set
`DeadCity::Skulls::StatHasGoodSkull=true`, played the statue sequence,
loaded one `feather` object and awarded 4,000 experience at Cue 4.
One `skeleton18` arrow reduced Connor from 36 to 23 health; AI and
damage stayed active. A previous route that aimed through the
pedestal's solid base is retained as a failed approach.

A fresh process reloaded
`kq8-artifacts/earned-deadcity-statue/slots/slot-1.json` at
(217153,205942,891), health 23, experience 12,330 and the statue
flag true. It restored one Feather object copy and gave no second
4,000-point award. The Feather has not been picked up, and the
scales remain ahead. An archer's projectile delivered a Die event to
the zero-statue object before the skull offer; the object persisted
and accepted the skull. Review that object-hit behavior for original
parity separately. M6 rises from ~39% to ~41%.
On-monitor appearance: not tested.

## 2026-11-19 M6 earned eastern bone-bridge crossing (~39%)

The original `bonebrdg.dig` has broken deck intervals. The authored
`bbdgtrap` covers x211714..213714, y194670..202170 and z889..1014,
below the raised deck; its On script deals a lethal 5,000-point hit.
A first running jump from y193738 hit a steep bridge face at y194124,
then Connor fell into the trap at update 81. That failed run is kept.

Moving the first takeoff back to (212722,193074,1337) cleared the
face. Connor landed on the middle platform at
(212475,199505,1938) on update 99. A second ordinary running jump
from (212561,199714,1938) landed on dry south-bank terrain at
(213089,206424,902) on update 131. No `bbdgtrap` or river-edge trap
On event fired in the successful run. Three original archer hits
reduced health from 72 to 36; AI and damage stayed enabled.

A fresh process reloaded the genuine save at
`kq8-artifacts/earned-deadcity-southbank/slots/slot-1.json` with
position (213089,206424,902), health 36, experience 8,330, the
carried Good Skull and supported terrain footing. The statue and
Feather have not fired. M6 rises from ~37% to ~39%.
On-monitor appearance: not tested.

## 2026-11-19 M6 healed eastern bone-bridge checkpoint (~37%)

From the earned `ReturnCentral` save, ordinary movement followed the
verified western corridor to Sylph's well. Nineteen visible `well2`
interactions fired nineteen original +5 health events and raised Connor
from 28 to his level-12 maximum of 120. A fresh process reloaded that
state with the Good Skull, the original Rock still on the portal-four
plate and portal mask 4. The reverse corridor needed the exact
`ReturnCentral` approach at (85170,109959) to clear `portsa4`;
the original `portrp4b` script then transferred Connor east and gave
the 4,000 experience award once. A fresh save reloaded in the eastern
room with 120 health, 8,330 experience and no repeated award.

From that earned eastern save, the measured west-then-north route
reached the bone bridge at update 129. Two ordinary `skeleton19`
arrows took 28 and 20 health. A normal save at
`kq8-artifacts/earned-deadcity-bonebridge/slots/slot-1.json`
reloaded in a fresh process at (212744,193519,1559) with 72 health,
8,330 experience, the carried Good Skull, `god_mode=false`,
`ai_off=false`, and `bonebrdg` as Connor's supporting surface.
The river crossing, statue, Feather and later quests remain ahead.
M6 rises from ~35% to ~37%. On-monitor appearance: not tested.

## 2026-11-19 M6 measured bone-bridge approach, ranged guard blocker (~35%)

The earned portal-four save remains the continuation. A sampled north
detour has flat floor z864, normal z1 and no water depth on all five
legs. The first live test hit `portsb9` at y191925: the original
`hafprite.kqs` box, placed at (220678,192412) and turned -1.57,
blocks x218248..221148 and y190882..191702 before Connor's radius.
`portsa9` blocks the opposite side of the arrival corridor. Moving
west first to (217800,192412), then north to y191400, cleared both
and the portal tower with ordinary movement.

That route reached the bone bridge's north landing at update 107 and
(212708,193498,1549) on the bridge at update 132. `skeleton19` hit
Connor for 28 at update 88, leaving health zero, then killed him with
another arrow at update 146. Starting the same route at update 1
instead of 25 still took two arrows and died at update 119, before
the bridge crossing. These are navigation evidence, not an earned
checkpoint. Stop live variants until the guard's line of fire and
survivable route or earned healing are planned from original data.
No new save was made; M6 remains ~35%. On-monitor appearance: not tested.

## 2026-11-19 M6 eastern statue approach blocked (~35%)

The portal-four destination save remains valid at
`kq8-artifacts/earned-deadcity-portalfour/slots/slot-1.json`:
(218304,192412,864), 28 health, one earned Good Skull and
`FirstFour=true`. The installed statue interaction is at
(217250,204900), guarded by `skeleton18` with 160 health. A straight
south route failed when the guard's arrow took 22 health and the
poisonous river dealt a fatal 1,000-point world hit. A westward route
stopped at the solid `porttow4.02` tower (x=215482..216502,
y=191892..192932). A measured south-side detour reached its first
waypoint, then an arrow hit Connor for 29 while he turned west and
ended that run. No statue or Feather event is claimed.

Live variations have stopped after these failures. The next candidate
passes north of the tower at y≈191400 before reaching the bone bridge
at x≈212714; its original floor and projectile clearance need a
numerical check before another run. M6 stays at ~35%.

## 2026-11-19 M6 Dead City portal-four crossing (~35%)

From the earned Rock-backed plate save, Connor retraced the original
floor corridor with ordinary movement, normal AI and damage. Fresh
processes reloaded each return leg with health 28 and portal mask 4.
The enabled `portrp4b` trap fired On at update 100. Its authored script
moved Connor to (218304,192412,864), set `FirstFour=true` at update
185, and awarded 4,000 experience once. A repeat run saved after the
transfer; a fresh process reloaded Dead City at the exact destination
with health 28, experience 8,330, `FirstFour=true`,
`god_mode=false`, `ai_off=false`, and no second award. The earned
checkpoint is `kq8-artifacts/earned-deadcity-portalfour/slots/slot-1.json`.

The original Rock remains a world item at its plate coordinates.
The distant plate's saved occupant list sometimes becomes empty after
the long return, although the enabled portal mask persisted and the
crossing worked. Track that persistence detail during the next route.
M6 rises from ~34% to ~35%. Statue/feather/scales and the later
campaign remain unfinished. On-monitor appearance and
original-executable parity: not tested.

## 2026-11-19 M6 Dead City portal-four plate held by Rock (~34%)

The earned route cleared `zombie7`, `zombie8` and `zombie9` with
ordinary crossbow shots; fresh saves restored all three corpses,
4,330 experience, 28 health, and normal AI and damage. The next
ordinary walking run reached `triptrp4` at update 124. Its On script
enabled both portal-four collision masks; walking off disabled them.
An active-plate save reloaded with Connor inside and the mask still 4.

From that save, Connor walked east off the plate and threw his carried
original Rock at its visible ground. `rockHit.cs` placed Rock
`NoName108` at (121049,108667,0), and `triptrp4` fired On for the Rock
at update 133. A fresh process reloaded the Rock as the plate's sole
occupant, with Connor outside, both portal masks 4, health 28,
`god_mode=false` and `ai_off=false`. This earned checkpoint is
`kq8-artifacts/earned-deadcity-rockplate/slots/slot-1.json`.
M6 rises from ~33% to ~34%. Portal-four crossing, statue/feather,
later campaign and original-executable parity remain unverified.
On-monitor appearance: not tested.

## 2026-11-19 M6 Dead City plate approach (~33%)

From the earned western-turn save, ordinary movement with AI and
damage enabled crossed the northern, western and southern floor
corridors. Each segment reached its logged landmark and a fresh process
reloaded its save. The best preserved checkpoint is
`kq8-artifacts/earned-deadcity-northeast/slots/slot-1.json` at
(119823,94420,0), 28 health, `god_mode=false`, `ai_off=false`.
The earlier west-bend, south-corridor, lower-turn, lower-west,
western-edge, western-north and northwest-turn checkpoints are also
preserved in ignored `kq8-artifacts/earned-deadcity-*` folders.
The route went down the original floor slope from z864 to z0 without
losing health. M6 rises from ~32% to ~33% for the longer earned and
reloaded route; the portal-four floor plate remains unpressed.

Two plate approaches failed. The direct south approach reached
(120736,103024) but `zombie9` hit Connor before the save, leaving
19 health; a reload showed it still attacking. A west detour from the
28-health checkpoint encountered `zombie7`, whose normal hits of 21
and 9 damage killed Connor at update 99. Continue from the preserved
28-health east-lane save with an ordinary combat or avoidance plan.
On-monitor appearance and original-executable parity: not tested.

## 2026-11-19 M6 campaign walking and Dead City western turn (~32%)

The three-process cottage → CastleD → cottage save test passed in
202.60 seconds, preserving mushrooms, the cottage door, chest and portal
state. It uses diagnostic moves and is not a full ordinary-control route.
The modern keyboard map had silently stopped unattended walking routes:
the runner sent old logical keys to the physical-key translator after it
ran. Route actions now enter the game-key state and remain held across
updates. A focused press/hold/release check and Windows release build
passed. From the genuine Dead City central-chamber save, Connor now
walks from (77701,110158) to (94200,109463), then stops at an original
steep terrain ridge. The original TRIPTRP4.CS requires its floor plate
to enable portal four; the existing route tried the inactive portal.
The earned windmill replay passed again with modern bindings: cutscene
ended at update 598, outward crossing at 608, live guard attack at 633.
The second, northward attempt reached (93807,123866,864) at update 435
and stopped against the south face of the installed `block.08b` building
at update 436. The earlier "terrain contact" diagnosis was wrong: the
`down_what=terrain` column described Connor's footing, while the detailed
event identified the building. Its box occupies x=92353..94913 and
y=124066..126370. A measured west detour passed it through ordinary
walking, reaching the northern passage at update 525. The run saved
`kq8-artifacts/earned-deadcity-north/slots/slot-1.json` at
(94786,128185,864) with 120 health. A fresh process loaded slot 1 in
Dead City at the same position;
the replay used no forced travel, invulnerability or disabled AI. The
next ordinary walk reached the eastern bend at update 689.
It saved at (143311,129165,867) with 120 health and reloaded there in a
fresh process. The next southbound segment reached (145314,108796,864)
at update 351. BowGuys9 and BowGuys10 began hitting Connor on that
segment. A late save left him at 27 health, so a replay saved at update
355 instead: (145402,108478,864), 82 health, restored at the same spot
in a fresh process. These runs used normal AI and damage. The M6 estimate
rose to ~30% for the new earned and reloaded campaign route, while
portal four's floor plate, transfer and statue/feather remain unverified.
From the 82-health south bend save, ordinary crossbow controls hit
BowGuys9 twice (updates 54 and 78) and killed it. A combined replay
killed BowGuys9 by update 94 and BowGuys10 by update 118, then saved at
(145492,108508,864) with 38 health. A fresh process reloaded that slot
with both archers gone, both corpses present, `god_mode=false`,
`ai_off=false`, and the original Invulnerable potion unspent. The new
ignored checkpoint is `kq8-artifacts/earned-deadcity-bowguys`; M6 is
now estimated at ~31%. The floor plate for portal four remains ahead.
The first walk west from the late archer save died at update 57:
`skeleton51` was already attacking 939 units away. Repeating the
archer fight and saving just after BowGuys10's death left 54 health
and 2,962 units of separation. An ordinary health-bar slot 5 key used
the original Invulnerable potion (protection 50); the first melee
attempt then failed because Draw selected the previous Crossbow and
never hit the skeleton. Selecting the Mace with the normal HUD click
landed two hits (80 and 269 damage), killed `skeleton51`, and saved at
28 health. A fresh process restored its death. From a save made soon
after that kill, ordinary walking reached the western turn at update
155, and a fresh process reloaded (136513,106308,864) with 28 health.
The potion has expired; `god_mode=false` and `ai_off=false`. The new
ignored checkpoint is `kq8-artifacts/earned-deadcity-westturn`; M6 is
now estimated at ~32%. Portal four's plate and transfer remain ahead.
The east bend and south bend saves are preserved in the ignored
`kq8-artifacts/earned-deadcity-eastbend` and
`kq8-artifacts/earned-deadcity-southbend` directories.
No manual gameplay test occurred.

## 2026-11-19 M8 anisotropic Off choice

Graphics now cycles Off, 4x, 8x, and 16x, with 4x still the default.
Off selects ordinary non-anisotropic sampling. Focused choice, menu,
sampler, and save checks passed, along with the Windows release build
and a 35-frame DX12 Daventry run. A menu route saved Off from 16x.
On-monitor appearance: not tested.

## 2026-11-19 M8 anisotropic filtering

Graphics now offers 4x, 8x, and 16x anisotropic filtering for 3D
surface textures, with 4x as the default. The setting persists in a
local viewer file and applies during play. Original game files and
image pixels are unchanged. Focused checks, the Windows release build,
35-frame DX12 Daventry runs at each level, and menu save/reload checks
passed. Current 3D textures have one mip level, so the visible benefit
may be limited. On-monitor appearance: not tested.

## 2026-11-19 M8 anti-aliasing

Graphics now has Off, SMAA, and FXAA. The selection persists locally and
changes the active 3D camera without a world reload. Off disables MSAA.
Automated menu, persistence, and camera checks passed; each mode also
completed a 35-frame DX12 Daventry run. An automated menu route saved
SMAA and then FXAA on the next run. On-monitor appearance: not tested.

## 2026-11-19 M8 keyboard defaults

With no saved local keyboard file, the viewer now shows and uses W/S/D/A,
R, Space, Q, C, E, and Z for the ten requested actions. Tab, Shift, and Alt
remain assigned to Map, Modify, and Put Away. A saved custom map still takes
precedence, and the original game files are unchanged. The default-key and
gameplay-translation checks passed, and the Windows release build passed.
On-monitor gameplay and menu appearance: not tested.

## 2026-11-19 M8 unavailable fullscreen startup

The saved 3440×1440 exclusive mode failed on DISPLAY17 because that
monitor did not advertise it, causing an immediate exit. A modern
fullscreen startup failure now retries once in a temporary 640×480
hardware-color window and retains the saved fullscreen preference.
The explicit original fullscreen diagnostic still fails when its mode
is unavailable. Two focused recovery checks, the Windows release build,
and a 40-frame startup on DISPLAY17 passed. The 640×480 host window
was accepted and the saved display file was unchanged. Monitor
appearance: not tested.

## 2026-11-18 M8 resolution presets

Graphics now includes the requested standard sizes for 4:3, 5:4,
16:9, 16:10, 21:9 and 32:9, plus a new 3:2 aspect ratio. The final
10240×2880 and 15360×4320 sizes are listed under 32:9. Windowed
choices fit within the native monitor size; exclusive fullscreen
choices must be advertised by Windows. Native pixel sizes only join a
ratio family when their shape matches it. Catalog, isolation and menu
navigation checks and the Windows release build passed. On-monitor
appearance: not tested.

## 2026-11-17 M8 slider percentages

The Mouse sensitivity percentage now sits immediately beside its bar.
Graphics Brightness and Options Music, Effects and Speech show live
percentages in the same position. Automated pixel and geometry checks
passed at 640×480 and 800×600. The Windows release build passed.
Visual appearance on the connected monitor: not tested.

## 2026-11-17 M8 faster mouse and clickable bars

Camera Sensitivity now applies 1.25 times the prior camera response at
every displayed percentage: 100% gives the old 125% speed. Clicking
the modern Graphics Brightness bar sets its value at the displayed
position, and the Mouse sensitivity bar now receives held movement and
release events for dragging. Focused checks and the Windows release
build passed.
Visual feel on the connected monitor: not tested.

## 2026-11-17 M8 Draw FPS and Mouse label

Graphics now offers Draw FPS choices of 15 (Original), 30, 60, 90 and
120. The saved default is 60, matching the prior common 60 Hz drawing
behavior. This caps drawing through the Windows event loop and leaves
game logic at 15 Hz; finite frame/update diagnostics remain uncapped.
VSync, display refresh and rendering cost may lower
the actual rate. The local choice saves in `kq8-artifacts/draw-fps.json`.
The Options entry and page heading now read Mouse. The focused menu and
preference checks, Windows release build, and three-frame startup check
passed. Visual feel on the connected monitor: not tested.

## 2026-11-17 M8 Mouse

Options now has a Mouse page with a Camera Sensitivity slider.
It ranges from 25% to 200% in 5% steps; 100% originally preserved the prior
right-drag camera response. Changes apply while the game is running and
save separately in `kq8-artifacts/mouse.json` on leaving the page.
Automated menu, preference, camera-gain and viewer-route checks passed.
The slider's visual feel on the connected monitor is not tested.

## 2026-11-17 mouse camera restored

The M8 half-strength mouse camera change was reverted after the user tested
on a monitor connected directly to the computer and found it too slow.
Right-drag camera input again uses the pre-change window normalization.
The original game update rate is unchanged.

## 2026-11-17 M8 fullscreen fallback correction

View Mode now selects the monitor's available fullscreen mode when the
current windowed aspect ratio has no exclusive fullscreen match. The
menu updates its Aspect Ratio and Resolution after the display change
is accepted. The label reads "Aspect Ratio." The current remote
display has no advertised 21:9 exclusive mode, so 21:9 windowed will
switch to its native fullscreen dimensions and native aspect ratio.
Nonstandard native dimensions are shown with their numeric ratio.
The automated Windows replay of 1920×800 windowed → 2580×1328
exclusive fullscreen passed and saved the new choice. Native
ultrawide output remains untested on this remote display.

## 2026-11-17 M8 display controls in progress (~90%)

The playable Graphics page now has View Mode, Ratio and Resolution in
place of the original device controls. It offers six ratio families and
standard sizes up to the monitor's native pixels. Fullscreen choices
require an advertised host video mode; unavailable ratios are visible
but do not send an invalid mode request. Accepted choices use actual
render/window pixels and persist in local `kq8-artifacts/display.json`.
The GOG folder remains read-only. A fresh copy starts in a 640×480
Direct3D window.

Automated original-data menu, catalog, runtime, persistence and
wide-menu-frame checks pass. Native Windows logs confirm live
1280×720→1280×800 windowed and 1280×720→2580×1328 exclusive fullscreen
changes, return to 1920×1080 windowed, and saved fullscreen restoration
after relaunch. The remote monitor advertises 2580×1328 at 32 Hz;
native 3440×1440/32:9 output and gameplay pointer alignment at those
ratios remain untested. No manual gameplay test occurred. M6 remains
~28%; M7 remains planned.

Build with `cargo build -p kq8-viewer --release`. Launch with
`target\release\kq8-viewer.exe --game "C:\Users\Robert\Documents\Codex\KQ8\King's Quest 8 GOG"`.

## 2026-11-17 M5 combat gate complete

M5 is complete against the grouped combat gate in `docs/DESIGN.md`.
The fighting/ranged rule maps, placed-enemy matrix and combat audit
link known distinct weapon, enemy, damage, terrain, death, reward,
save and game-over rules to automated core or GOG-data scenarios.
The separate Q209 study found that the shipped Mandragor tree has
ordinary hit reactions, no authored drop or script callback, 20,000
experience and a fixed corpse; root-down count does not gate its
death. The existing fresh-process tree encounter now asserts these
effects. Its first extended run revealed that three ordinary sword
hits can leave 36 health; a fourth click at update 165 was refused
during Connor's reaction. Moving that click past the reaction and saving
after death made the focused release test pass 1/1. No production code
or GOG file changed. M6 campaign routes and M7 original-runtime,
visual and native-save comparison remain open. No manual play occurred.

From the project root, set `KQ8_GAME_DIR` to the GOG installation and
run `cargo test -p kq8-viewer --release --test mandragor_tree_melee_checkpoint -- --ignored`.
Expect 1 passed, 0 failed.

## 2026-11-17 M5 progress audit correction

The prior Q141 check started the scripted walk before requesting a
weapon swap, the reverse of the installed `ax.cs` cue. The existing
controller matrix now requests the swap first, then the walk. It
serializes the pending state and weapon state, restores both, and
checks that the walk starts afterward with the same target and cue.
The focused release test passed 1/1. This is not a fresh-process disk
load or a full cutscene test. The M5 combat audit now has a bounded
closure queue; its ~90% number remains a qualitative estimate until
the remaining rule maps and special actors are reconciled. No manual
gameplay or original-runtime comparison was run.

Run `$env:KQ8_GAME_DIR="C:\Users\Robert\Documents\Codex\KQ8\King's Quest 8 GOG"; cargo test -p kq8-viewer --release --bin kq8-viewer original_weapon_assignment_selection_and_checkpoint_matrix -- --ignored --nocapture`
from the project root. Expect 1 passed, 0 failed.

## 2026-11-17 M5 scripted walk across weapon save

This entry describes the previous check, whose request order was
opposite to the installed `ax.cs` cue. The corrected check is above.
The existing one-process controller matrix checked a scripted walk
held behind a weapon swap, saved before the set switch and restored.
The walk stays queued throughout the resumed swap and then starts with
its original target and completion cue. The focused release test passed
1/1 using installed GOG item types; no graphics window, manual play or
original-runtime comparison was used. The M5 rule audit also linked an
already passing Lucreto finale test to its distinct `reactback` rule.
M5 is estimated at ~90%; its full completion gate remains open.

Run `$env:KQ8_GAME_DIR="C:\Users\Robert\Documents\Codex\KQ8\King's Quest 8 GOG"; cargo test -p kq8-viewer --release --bin kq8-viewer original_weapon_assignment_selection_and_checkpoint_matrix -- --ignored --nocapture`
from the project root. Expect 1 passed, 0 failed.

## 2026-11-17 M5 moving enemy attack deadline

An original-engine study closed the broad Move hurt-rule gap. A
surviving hit during chase, retreat or attack now repairs an interrupted
enemy attack deadline only when it selects a reaction, as in Wait. A
nonreacting hit keeps that deadline untouched; Move entry and natural
Attack completion still have their separate repair paths. The existing
grouped release core test passed 1/1 with reacting and nonreacting cases
in both states. No viewer or manual gameplay was run. M5 is estimated
at ~88%; the complete combat gate is still open.

Run `cargo test -p kq8-core --release a_standing_hit_repairs_the_attack_deadline_only_if_it_reacts -- --nocapture`
from the project root. Expect 1 passed, 0 failed.

## 2026-11-17 M5 first-person normal melee swings

The Q221 original-engine study established that first person forces
`Attack` after consuming the normal swing random draw; third person
uses that draw for `Attack` or `AttackB`, and Shift's `Attack2` does not
draw. All 13 installed first-person hand lists have `attack` but no
`attackb`. Rust now follows the selector, so a first-person plain click
cannot choose an absent movement. The existing one-process Dead City
`hand_weapon_matrix` check passed 1/1 after switching to first person
for the final three weapons: all 12 hits landed, the earlier third-person
swings included both variants, and the last three used their authored
first-person `attack` lists. No manual or original-runtime play was run.
M5 is now estimated at ~85%; the full combat gate remains open.

With `KQ8_GAME_DIR` set to the GOG installation, run
`cargo test -p kq8-viewer --release --test hand_weapon_matrix -- --ignored --nocapture`.
Expect one passed test and the Long Sword, Flame Sword and Temple Sword
`fp.anm/attack` hit lines in that run's `fight.log`.

## 2026-11-17 M5 Ice Dragon head chain material

The original-engine Q210 follow-up found that each Dragon Head's
animation start sets the colour-key/full-bright material flag on its
`chains.bmp` entries. Rust now gives each head's chain entries their
own material copy with that flag, without changing texture size or
other actors. The existing IceWorld `dragon_head_attack` release test
passed 1/1; its log shows eight affected entries on each head and no
shader error in stderr. The GOG copy was read only; no manual gameplay
or running-original visual comparison occurred. The body's separate
activation branch remains open. M5 is still approximately 80% because
the full combat completion gate has not yet been met.

Run `cargo test -p kq8-viewer --release --test dragon_head_attack -- --ignored --nocapture`
with `KQ8_GAME_DIR` set to the GOG installation; expect one passed test
and nonzero chain-material counts for `draglhed` and `dragrhed` in
`kq8-artifacts/logs/anim.log` for that run.

## 2026-11-17 M5 distinct Projectile death in Daventry

The existing three-enemy Daventry run now gives placed `sprigan1` a
Projectile lethal hit after its live Normal attack. It passed 1/1 and
asserts the installed `projdie` movement, `sp_dead8.KQS` corpse, six
Silver Coins and one seven-point reward, while preserving the other
two enemies' attacks and deaths. The combat audit now maps shared
death/drop mechanisms to existing scenarios, separating specialized
finalizers from repeated placement lists. The GOG copy was read only;
no manual gameplay or running-original comparison was performed.
M5 remains ~80% while specialized combat and save gaps remain.

## 2026-11-17 M5 team alarms respect the active enemy limit

The shared team alarm previously appended inactive teammates even
beyond the world's `MaxMonsters` limit. It now obtains a normal
active-list slot before alarming the teammate, including the existing
team-for-solo replacement rule. The focused core test passed 1/1, the
nine Mandragor core tests passed 9/9, the original-data Swamp root
timer test passed 1/1, and the existing active-list core check passed
1/1. No manual gameplay or running-original comparison was performed.
M5 remains ~80%; specialized save and presentation questions are open.

## 2026-11-17 M5 Dragon head combat resumes after rebirth

A temporarily defeated Dragon head could rejoin enemy AI but retain the
disabled attack deadline from an interrupted `Attack`. Rebirth now makes
its next attack due. The core save-boundary test passed 1/1, and the
unattended IceWorld check passed 1/1 after its existing encounter was
changed to defeat the head mid-attack and observe a later fire cue.
The first IceWorld attempt failed because its old assertion expected
the interrupted bite cue to finish; the check was corrected to require
the right head's completed bite and fire cues and the reborn left head's
fire cue. M5 remains ~80%; other distinct combat behavior is open.
No manual gameplay or running-original comparison was performed.

## 2026-11-17 M5 progress recalibration

The README's M5 estimate is now ~80%, up from a stale ~65%. The earlier
number did not reflect the added Dragon and Mandragor combat controllers,
elemental projectiles and effects, terrain hazards, combat save paths,
and the many installed-data encounters recorded below. This estimate
is qualitative, not a test-pass fraction or a completion claim. The
M5 audit now separates distinct combat-rule gaps from repeated
placement variants, M6 earned routes and M7 original-runtime parity.
No production code or original GOG file changed in this recalibration;
the documented M5 gate remains open. Documentation was inspected but
no test was run for this documentation-only change.

## 2026-11-17 M5 elemental enemy bow starts

The existing Barren and Ice World combat process now asserts that two
flame bow dwarfs and one orc bow guard use their installed `arrow` part
in frame 3 of `Attack` for the first shot and retain each launch offset
on later shots. The grouped original-data release test passed 1/1 in
29.61 seconds; Fire/Ice contact and health-loss checks still pass.
Artifact: `kq8-artifacts/elemental-enemy-attacks/1794873257679247400`.
The first two runs failed because Barren's Fire terrain killed Connor
before the bow contact. A stat-change command alone did not heal his
current health; the successful setup also used `setLevel` first, as in
the existing Pyrod test. No production code or GOG file changed.
Other character weapon launch frames remain open. M5 stays at ~65%.

## 2026-11-17 M5 held equipment stat categories

Two existing original-data encounter processes now assert that held
LongWeapon, armour and hand weapon items add their stats to enemies:
Small Crossbow +5 ranged, Leather Armor +2 protection, Skeleton King
sword +30 hand. The live Daventry variant fights and Skeleton King
death/drop checks still pass. Focused release tests passed 2/2
(44.11 and 11.99 seconds). No production code or GOG file changed.
No installed held item has a positive health bonus, so that branch
remains outside this original-data evidence. M5 remains incomplete.

## 2026-11-17 M5 Snowmane live Clarity fight

The original-data Snowmane check now leaves AI and incoming damage
on. Its own Normal attack lowered Connor's health at 350 hand damage
before Clarity and 200 afterward. In the same process Connor's two
Flame Sword hits used Snowmane protection 30 then 0. The focused
release test passed 1/1 in 15.11 seconds without god mode; a
test-controlled health ceiling kept Connor alive. No production code
or GOG file changed. The earned Ice World approach and
original-executable parity remain untested. M5 remains incomplete.

## 2026-11-17 M5 Swamp bubble live attack

The placed `swmpbb2a` in the existing combined Swamp test now leaves
its scripted `goHome` state after test relocation. It alarmed Connor
at update 192 and landed 25-point Normal `Attack` Do hits at updates
220 and 268, both reducing health. Its no-drop, no-corpse death and
10,000-experience reward still passed, alongside the fiend's live
hit and distinct death in the same process. The focused release test
passed 1/1 in 29.83 seconds. Artifact:
`kq8-artifacts/swamp-fiend-bubble-live/1794872166189363400`.
No production code or GOG file changed. The release is test-controlled;
earned Swamp progression and original-executable parity are untested.
M5 remains incomplete.

## 2026-11-17 M5 Temple 2 placement drop lists

The existing Temple 2 original-data fight test now links four more
placed enemy drop lists in the same process. The second spear carrier
and second bow guard each dropped two crystals; the latter dropped no
invisibility item. Script-parked `Mhench1` dropped strength, sacred
water and invulnerability; `Mhench2` dropped sacred water and
invulnerability. All four completed one Normal death and awarded
authored experience once, while the earlier three live combat families
still passed. The focused release test passed 1/1 in 19.42 seconds.
Artifact: `kq8-artifacts/temple-spear-live/1794871839263372800`.
No production code or GOG file changed. These are test-controlled
relocations, not earned summons; M5 remains incomplete.

## 2026-11-17 M5 Barren chest interaction to Henchman defeat

The existing original-data `barren_henchman_live` route now starts with
an in-reach Chest1 click instead of injected Cue 50/124. The original
script generated those cues at updates 70/145, completed dialogue and
released Henchman into ordinary combat. After live Normal health loss,
his controlled death delivered Chest1 Cue 30 once, the three authored
drops, corpse and 50,005 experience. The focused release test passed
1/1 in 37.65 seconds. Artifact:
`kq8-artifacts/barren-henchman-live/1794871543482674600`.
No production code or GOG file changed. Connor starts near the chest
under test control; earned travel and original-executable parity remain
untested. M5 remains incomplete.

## 2026-11-17 M5 ranged Control click

The installed Small Crossbow's held-Control click now has original-data
Rust evidence in the existing moving-shot save scenario. A test key
remained physically held across updates 35–49; the click at update 40
took the plain world-interaction path, and no third bolt fired. Two
ordinary moving shots, the saved cooldown and the run-return checks
still passed. The focused release test passed 1/1 in 28.66 seconds.
Artifact: `kq8-artifacts/moving-shot-checkpoint/1794871153793394700`.
No GOG file changed; original-executable parity remains untested and
M5 remains incomplete.

## 2026-11-17 M5 moving-shot start with lean

The existing original-data moving-crossbow save test passed 1/1 in
29.33 seconds. Connor's 0.150-radian lean at the `stoprun` shot changes
the installed `arrow` part's bolt origin by over 50 game units from a
heading-only calculation; the actual logged origin matches the full
turn within 3 units. The save, cooldown refusal, next release and run
return also passed in the same two-process scenario. Artifact:
`kq8-artifacts/moving-shot-checkpoint/1794870466826166200`.
No production code or GOG file changed. Original-executable parity is
untested; M5 remains incomplete.

## 2026-11-17 M5 Swamp Slime retreat save

The existing `swamp_slime_retreat` original-data test now saves during
the placed Slime's active retreat and restores in a fresh process. The
combined release test passed 1/1 in 24.87 seconds. Its saved actor was
in Move with active-list membership, running movement, a steering
target, `keeping_distance=true`, `must_flee=false` and monster tick
count 49. After reload it continued in Move; it stopped retreating at
update 34 when Connor was 15,235 units away, beyond the 15,000 limit,
then gave up at update 58 beyond its 6,000-unit chase radius. The
original shot/contact and first-process retreat checks still passed.
Artifact: `kq8-artifacts/swamp-slime-retreat/1794870023531898700`.
No production code or GOG file changed. This proves Rust save
continuation, not the original binary-save phase of `monTickCount`.
M5 remains incomplete.

## 2026-11-17 M5 Mandragor root waiting save boundary

The existing Swamp root fight and fresh-process save test passed 1/1
in 34.59 seconds. Its first save held the linked `mand3l` root in Die
with health 0, collision 0/0, one root down and tree turning blocked;
3.80 seconds remained before rebirth. A second save within the restored
process held the same state and 2.13 seconds remaining. The run then
completed Birth and restored collision 0x4042/0x201f. The matching core
checkpoint passed 1/1 and checks zero collision throughout Waiting
and Birth, then the final collision and tree count. Artifact:
`kq8-artifacts/mandragor-live-combat/1794869725510869800`.
No production code or GOG file changed. This proves Rust save
continuity for this phase; Q209's original-executable disk-load and
drawing/collision behavior remain unresolved. M5 remains incomplete.

## 2026-11-17 M5 active-list death coverage

The existing `elemental_ranged_death` Fire/Ice fixture now runs with
enemy AI enabled and passed 1/1 in 33.23 seconds. The placed Fire
target joined the active list at update 23 and left it on Fire death
at update 69; the Ice target joined at update 23 and left on Ice death
at update 67. The projectile, emitter, health, corpse and reward
checks stayed in the same two runs. Connor's Fire bolt was `bolt3`
because active enemies created earlier bolts; the test now follows
the name logged for Connor's shot. The Normal outhouse scenario gained
the same active-list assertion and passed 1/1 in 19.89 seconds.
Artifacts: `kq8-artifacts/elemental-ranged-tests/1794869142148331100`
and `kq8-artifacts/daventry-outhouse-live/1794869257553911500`.
No production code or GOG file changed. M5 remains incomplete.

## 2026-11-17 M5 Daventry outhouse encounter

The one-process `daventry_outhouse_live` release test passed 1/1 in
19.94 seconds. The original door script revealed the placed hidden
`sprdump` on update 8. Its `dump` EndLoop raised alarm, home and chase
radii from zero to 8,000 on update 88. Normal AI hits on updates 115
and 145 lowered Connor's health 10,000 → 9,993 → 9,982. A controlled
Normal kill at update 165 gave no drop; death completed on update 203
with `spd_deth.kqs` and 23 experience. No production code or GOG file
changed. Logs: `kq8-artifacts/daventry-outhouse-live/1794868788582917300`.
The running original executable was not compared. M5 remains incomplete.

## 2026-11-17 M5 Dead City Spirit source-backed resolution

The installed `spirit.anm` has one sound cue in its `attack` movement
and no `Do` hit cue. The expanded seven-fighter Dead City release test
passed 1/1 in 78.73 seconds. Placed `spirit1` started close-range
attacks at updates 887, 943, 999 and 1055 with no Connor hit; a
controlled 100,000-point Normal event at update 1000 caused zero loss
at its 100 protection, leaving health at 1,000. The two earlier failed
assumptions remain documented below. This resolves the Rust
original-data encounter expectation; original-executable gameplay
was not tested. M5 remains incomplete.

## 2026-11-17 M5 Barren Vulture zero-range behavior

The existing combined `barren_ant2_vulture_live` release test passed
1/1 in 19.65 seconds with new data-backed Vulture assertions. The
placed `vulture2` had authored zero alarm and attack distances, became
active and wandered by update 34, then made no attack or Connor hit
before its controlled death at update 130. The same process retained
the ant's live hit and both death/reward checks. This is a Rust
original-data observation; the running original was not tested. M5
remains incomplete.

## 2026-11-17 M5 Barren Henchman death-listener continuation

The extended original-data `barren_henchman_live` release test passed
1/1 in 37.26 seconds. The installed chest script's Cue `(20,124)` ran
at update 140; Henchman's final dialogue completed and set its quest
flag at 257. His controlled Die entry at 360 delivered Chest1 Cue 30
once and requested Connor's `attack3` aftermath. The existing live
125-point attacks, three original item drops, corpse and single
50,005-experience award still passed; death completed at 443. This
tests a controlled script continuation, not the earned chest opening
or running-original parity. M5 remains incomplete.

## 2026-11-17 M5 Dead City Spirit encounter deferred

Two unattended original-data extensions to the grouped Dead City test
failed to establish a Spirit hit. At 1,079 units, `spirit1` was outside
its 750-unit reach; at 479 units, it started four `Attack` movements but
logged no `Do` hit cue or Connor health loss. Its installed 100 protection
made a 100,000-point Normal event cause zero loss, leaving health at
1,000. The attempted test extension was reverted, preserving the
previous passing seven-actor run. Spirit attack movement cues and the
original encounter need study before a new implementation assertion.
The original executable was not tested. M5 remains incomplete.

## 2026-11-17 M5 grouped Swamp Witch and Henchman combat

The expanded original-data `swamp_witch_alarm` release test passed
1/1. At her installed placement, `Swmpwich` spoke both alarm lines,
fired `Prfire.kq` and made three Fire hits on living Connor before a
controlled no-drop, no-corpse death awarded 50,000 experience. The
off-map placed Swamp `Henchman` was relocated into the same process,
landed 75-point Normal hits, then completed a no-drop, no-corpse death
with 50,005 experience; `swhnchmn.cs` moved Connor for the aftermath.
The Witch lane deals continuous world poison damage, so the fixture
used a 500,000 health ceiling and asserted named enemy hits separately.
The earned Henchman reveal and original-executable parity are not
tested. M5 remains incomplete.

## 2026-11-17 M5 Temple 4 first Lucfight encounter

The original-data `temple4_lucfight_live` release test passed 1/1.
Altar Cue `(2,6)` staged Connor, the first placed `lucfight` actor and
the wall at their scripted positions. `Lucfight1` rose from Birth and
landed three 800-damage Normal attacks, lowering Connor's health from
10,000 to 9,679. Its controlled Normal death dropped nothing, left no
corpse and awarded 75,000 experience once. `lucfight.cs` removed the
wall, and its delayed altar cue ran 15 seconds later. This links the
distinct type but does not test the preceding puzzle, later two
placements or original-executable parity. M5 remains incomplete.

## 2026-11-17 M5 Lucreto ranged and close damage in one form route

The updated original-data `live_lucreto_forms` release test passed 1/1.
The installed altar still switched from far to near and back. In the
same process, `LucEndFar`'s `PrLuc.kq` bolt touched Connor and reduced
health 10,000→9,885; `LucEnd`'s Normal swing then reduced it to 9,821.
The earlier far bolt was blocked by the altar and god mode suppressed
the close hit's damage; this fixture uses a clear line and ordinary
damage. Earned campaign behavior remains untested. M5 remains
incomplete.

## 2026-11-17 M5 enemy reach while Connor holds Back

The existing seven-actor `deadcity_ordinary_variants_live` release test
passed 1/1 after adding a held-Back boundary. Placed `Skelhamr`'s second
Attack landed at distance 1,086, beyond its normal reach of 1,000 and
within the logged 1,250 reach while Connor held Back. The same process
retained all seven combat, death and reward checks. This is Rust
original-data evidence; running-original parity is not tested. M5
remains incomplete.

## 2026-11-17 M5 grouped Dead City ordinary variants

The expanded original-data `deadcity_ordinary_variants_live` release
test passed 1/1. In the same process as its four prior actors, placed
`Skelhamr` landed 50-damage Normal hits after its half-second start,
`wanderags1` (`zombie2`) landed 30-damage hits despite having no exact
movement box, and hidden `stinky` (`skelredo`) rose from Birth and
landed 20-damage hits. Their controlled Normal deaths checked distinct
no-drop or Mushroom outcomes, corpses and one experience award each.
All three were relocated to a measured lane; earned routes and
original-executable behavior remain untested. M5 remains incomplete.

## 2026-11-17 M5 grouped Swamp plant and small creatures

The original-data `swamp_plant_small_families_live` release test passed
1/1. Placed `crvplant8` rose after its authored three-second Birth
delay, landed Normal hits, then completed a no-drop, no-corpse death
and 2,000 experience. Placed `frog0`, `weed2` and `bat1` made no attacks
in the measured interval near Connor. The frog and bat completed
no-drop, no-corpse deaths with 500 experience each. The weed entered
Die and dropped nothing; its `weeds.anm` death movement repeats, and
no finalizer or one-experience award occurred by update 400. All four
were relocated for the check. Original-executable behavior and earned
routes were not tested. M5 remains incomplete.

## 2026-11-17 M5 Daventry ambient non-attack families

The original-data `daventry_ambient_families_live` release test passed
1/1. Placed `bat5`, `chicken1`, `chicken2` and `piggy1` loaded with zero
alarm and attack distances, made no attack during a 45-update
controlled interval near Connor, and completed one Normal death each.
All four dropped nothing and awarded zero experience. The bat left no
corpse, both chickens left `Chk_rded.KQS`, and the pig left
`pigdead2.kqs`. After the bat and `chicken1` deaths, `chicken2` alone
triggered the first-kill tutorial event. These actors were relocated;
their earned world routes were not tested. M5 remains incomplete.

## 2026-11-17 M5 Daventry Zombie and Spriggan variants

The original-data `daventry_enemy_variants_live` release test passed
1/1. The placed `zograv2` Zombie rose from Birth, landed Normal hits,
dropped two Mushrooms, then completed its corpse and 2-experience
award. A placed second bow Spriggan type fired its authored bolt into
Connor, then completed a no-drop death, corpse and 12-experience award.
The placed melee `sprigan1` landed Normal hits, dropped six Silver
Coins, then completed its corpse and 7-experience award. The prior
Zombie attempts ran after the bow death script moved Connor about
100,000 units away; putting the Zombie first resolved that false gap.
All three actors were relocated to a measured lane; earned approaches
remain untested. M5 remains incomplete.

## 2026-11-17 M5 Ice World crossbow click on icewater

The original-data `icewater_plain_click` release test passed 1/1. The
installed `ildorlok.cs` door action loaded the dormant `icewater`
object. After the cutscene returned control, Connor readied the Small
Crossbow; a click on `icewater` ran its plain `ConnorAction` script and
spoke a line, with no bolt fired. This closes the second installed
branch of ranged rule 15 in the Rust scenario matrix. M5 remains
incomplete.

## 2026-11-17 M5 installed bow Spriggan leads moving Connor

The expanded original-data `monster_friendly_fire` release test passed
1/1. Three stationary bow shots still intercepted the goblin. Connor
then moved during a fourth shot; the bow Spriggan led him using his
logged velocity and flight time. The aim was more than 300 units ahead
of his current position. This links the moving-target branch of ranged
rule 25 without another world load. M5 remains incomplete.

## 2026-11-17 M5 grouped Gnome Spriggan and Zombie combat

The original-data `gnome_spriggan_zombie_live` release test passed 1/1.
The placed Spriggan and Zombie each landed ordinary Normal attacks that
lowered Connor's health. Controlled deaths checked the Spriggan's 65
Silver Coins, `spdeath.kqs` corpse and 5,007 experience, and the
Zombie's no-drop, `zdead.kqs` corpse and 2,502 experience. Both actors
were relocated into the known open-door lane; the Zombie's home was
moved with it because its original pit was beyond its chase leash. The
earned approaches and other Gnome fight branches remain open. M5 is
incomplete.

## 2026-11-17 M5 grouped building and sky crossbow picks

The original-data `ranged_building_sky_picks` release test passed 1/1.
From the measured Cottage lane, an installed Small Crossbow click at
`goblin22` picked the Cottage first. Bolt 1 touched the Cottage and
caused no damage; the goblin took no hit. After the diagnostic camera
moved to open air, the second click picked the sky's far endpoint and
bolt 2 fired at the 32.7-degree steepness limit. The first attempt had
put the crossbow on the pointer rather than in the ranged slot and
left the sky line inside the Cottage; the corrected grouped test uses
the installed inventory command. M5 remains incomplete.

## 2026-11-17 M5 Barren chest Henchman fight

The original-data `barren_henchman_live` release test passed 1/1. The
installed `Chest1.cs` reveal cue showed the hidden Henchman, whose
`drip,taunt` Special list ended into Wait. His ordinary 125-point Normal
attack lowered Connor's health. A controlled Normal death checked one
strength, one invulnerability and one sacred-water drop, the
`hm_bded.kqs` corpse and 50,005 experience once. This shortcut did not
play the final speech, so it did not register `brnhench.cs`'s death
listener or verify its `Chest1` cue. A second attempt showed the
diagnostic console rejects `KQTalkMessageCompleteEvent`; that callback
remains **not tested**. The earned chest route is also open. M5 remains
incomplete.

## 2026-11-17 M5 Snow exit archon classified

Read-only original-data study shows the Snow exit Archon's script runs
dialogue and the portal scene. Its movement named `attack` is a standing
shape with an EndLoop cue and no `Do` damage cue. The separate placed
`archon1` row has no matching bounds box. The M5 enemy matrix now treats
this as a scripted guide rather than requiring a fabricated combat hit.
No runtime comparison or new code test was performed; its campaign
route remains M6 work. M5 remains incomplete.

## 2026-11-17 M5 Swamp fiend live hit and bubble death

The combined original-data `swamp_fiend_bubble_live` release test
passed 1/1. A placed fiend landed multiple 35-point Normal attacks
that lowered living Connor's health. Controlled Normal deaths checked
the fiend's no-drop, `Sf_death.KQS` corpse and 7,500 experience, plus a
placed swamp bubble's no-drop, no-corpse and 10,000-experience outcome.
The bubble's live attack is **not tested successfully**: two earlier
versions of this scenario moved it near Connor, and one also requested
Wait, but it resumed its authored patrol and made no attack. The
passing scenario claims only its death path. No third attack tactic
was attempted. M5 remains incomplete.

## 2026-11-17 M5 Ice World chest Henchman transition unresolved

Two unattended original-data diagnostics replayed the installed
`LRDCHEST.CS` chest cues. The final `cn_ims11` cue alone did not reveal
the hidden actor. Replaying `cn_ims09`, `cn_ims10` and `cn_ims11` did:
the Henchman became visible, was placed by the script, and received the
8,000-unit alarm radius. His Special list advanced through `hm_bod10`
and `hm_ice11`, then stayed on its repeating terminal `stop`. Rust kept
him in Special and inactive through the observed interval; no ordinary
attack occurred. The original-engine rule for a repeating last Special
item is not established by the existing study notes. No runtime change
or claimed fight coverage follows from these diagnostics. The authored
post-scene separation is about 2,810 units, above his 2,500 reach, so
a later resolved scenario must also approach him. M5 remains incomplete.

## 2026-11-17 M5 script-gated Ice World sword Griffin

The extended original-data `ice_melee_families_live` release test
passed 1/1. The installed Grysword completed `gry_ltgo`, its original
script raised alarm/chase/home radii to 8,000, and normal AI then
landed a 100-point Normal attack that lowered Connor's health.
Controlled death checked no drop, `gry_dead.kqs` and zero experience
once. The initial rescue trigger remains unverified. The installed
Icelord's script is a cutscene, so a forced kill would not prove a
combat rule. M5 remains incomplete.

## 2026-11-17 M5 Dead City ordinary melee variants

The combined original-data `deadcity_ordinary_variants_live` release
test passed 1/1. Four placed actor types ran in one process. The
`skeleton2` variant made zero-damage hit cues with unchanged Connor
health; the `skeleton3` and hidden `zombie3` variants made Normal hits
that lowered health, and the zombie completed its Birth. The `rat2`
variant did not attack in its short observed interval. Four controlled
Normal deaths verified distinct drops, corpses and experience once.
Actors were relocated, so their earned regional routes remain open.
M5 remains incomplete.

## 2026-11-17 M5 Dead City red bow and raised Weeper

The combined original-data `deadcity_redbow_weeperup_live` release
test passed 1/1. `sneezy11` fired `Prmonarw.kq` and two Projectile
contacts lowered living Connor's health. `weepy` used its missing-part
fallback to release `Prweeper.kq`; the link completed 12 health-drain
pulses. Controlled Normal deaths checked no drop, the distinct
`skbdead.kqs` and `weepdead.kqs` corpses and 500 experience once each.
Both actors were relocated from off-map script placements; the earned
summon sequence remains unverified. M5 remains incomplete.

## 2026-11-17 M5 Barren ant2 and vulture family deaths

The combined original-data `barren_ant2_vulture_live` release test
passed 1/1. Placed `ant11` (`ant2`) attacked through normal AI and
lowered living Connor's health. Controlled Normal deaths checked the
ant's Crystal drop, no corpse and 5,000 experience, and `vulture2`'s
no-drop, no-corpse and 500-experience outcome. Neighboring `ant10`
also landed Normal hits. The vulture made no live attack in this route;
its zero alarm/attack distances need review. M5 remains incomplete.

## 2026-11-17 M5 Barren Pyrod Fire hit

The original-data `pyrod_live_fire` release test passed 1/1. A placed
Pyrod's `Prpyrolv.kq` Fire bolt contacted living Connor and lowered his
health. Controlled Normal death then checked no item drop, no corpse
and 8,000 experience once. The test raises Connor's health cap and does
not establish an earned approach. Prior same-coordinate probes logged
fatal lava damage; this passing run had no world hit, with the cause
unresolved. M5 remains incomplete.

## 2026-11-17 M5 flying Griffin Ice shot and death

The combined Ice World release test passed 1/1 after adding a placed
flying Griffin. Two Ice arrows contacted Connor and lowered health;
the `Attack` frames lacked an `arrow` part, so the documented offset
fallback was used. A controlled Normal death checked no item drop,
zero experience and its `grf_dead.kqs` corpse. This is a relocated
original-data actor, not an earned encounter or original-executable
comparison. M5 remains incomplete.

## 2026-11-17 M5 Ice World Frosty, hammer Orc and axe Griffin

One original-data release test passed 1/1 for three placed Ice World
melee types in a measured lane. It asserts each named Normal attack
lowering Connor's health, then one controlled death, authored drop,
corpse and experience outcome per actor. Nearby Orc bow guards also
fired; their Ice hits are separate log sources. The three tested actors
were relocated, so this does not establish earned encounter behavior
or original-executable parity. Sword/flying Griffin, ice Henchman/Lord
and other regional variants remain open; M5 is incomplete.

## 2026-11-17 M5 Temple 3 enemy families

One original-data release test passed 1/1 for Temple 3's hammer
skeleton, both blue bow skeletons and both zombie placements. It asserts
their live hits, health losses, five death/drop/corpse outcomes
and experience once each. The zombies' type has no exact-case collision
box, so they do not move from their original locations in this Rust
route; both were explicitly moved within melee range for their combat
check. This verifies Rust behavior with installed data, not an earned
campaign approach or original-executable parity. M5 remains incomplete.

## 2026-11-17 M5 Temple 1 distinct combat families

The combined original-data Temple 1 release test passed 1/1 and
connects three placed
enemy types to live health loss: Water Demon melee, victim beast melee
after rising, and Shadow Monster's Fire projectile. It checks their
Normal deaths, one experience award each, their distinct corpse rules,
and the Shadow Monster's three crystals. The beast and Shadow Monster
were moved to a measured safe lane; `hench01` normally starts at the
world script's off-map holding point. This verifies Rust behavior with
installed game data, not original-executable parity or earned campaign
triggers. M5 remains incomplete.

## 2026-11-17 M5 three Temple 2 death and drop outcomes

The one-process Temple 2 release check now gives controlled fatal
Normal hits to the spear carrier and melee guard after their observed
attacks, then to the bow guard after its Ice arrow. It passed 1/1.
The three original actors leave the active list, drop 3/2/2 crystals
respectively, the bow guard also drops invisibility, and each awards
its authored 25,000/25,000/35,000 experience exactly once. Their held
Spear/Orc bow items are not in the drop lists and do not appear as
extra world items. No Normal corpse is produced for these three actors.
Other placements can have different drop lists; controlled fatalities
do not prove earned campaign progression or running-original parity.
No GOG file or production code changed. M5 remains incomplete.

## 2026-11-17 M5 Temple 2 bow guard in the same process

The previously passing Temple 2 spear/guard route now removes those
two actors after their asserted hits, moves the installed `henchbow1`
into the same upper-floor lane and checks its authored `PRorcycle.kq`
Ice arrow contacting Connor and lowering health. One release process
passed with all three Temple 2 type attacks. The first expanded test
failed on a test-only status assertion expecting the melee guard to
stand; it was actively moving, as the log showed. The corrected test
passed 1/1. Bow-guard death and drops remain untested. No production
code or GOG file changed; M5 remains incomplete.

## 2026-11-17 M5 placed-enemy inventory and Temple 2 fight

The read-only original-data inventory found 81 monster-stat types,
595 placed monster-list rows and 72 distinct placed type names across
12 regions. The new placed-enemy matrix lists those type families,
passing direct combat examples and remaining links. The Temple 2
`temple_spear_live` release test passed 1/1 in one process: a placed
`hencspr2` carrier launched two original `PRspear.kq` projectiles,
both contacted Connor and lowered health; the second shot retained the
first shot's spear-part offset. A placed `hencspr1` guard also landed a
Normal melee hit. The first Temple 2 probe failed to activate combat
because Connor was at terrain z=0 below the authored upper floor at
z≈6050; a 6050-unit lift resolved that setup.

Two Barren Pyrod probes are bounded diagnostics, not a passing damage
scenario. The first showed the installed `Prpyrolv.kq` Fire bolt contact,
but lava killed Connor first, so the dying guard ignored the hit. The
second location also triggered lava before any useful fight. Coordinate
guessing stopped. No production code, GOG file or manual gameplay changed.
M5 remains incomplete.

## 2026-11-17 M5 Normal death and plain-swing variants

The installed Dead City skeleton's Normal death now has direct saved-state
assertions for its `Die` movement and state, disabled gravity and cleared
collision. The same fixture confirms death completion after a fresh-process
load; the spawned rat checkpoint passes too. Both fixtures had stale frame
ceilings that stopped before their scheduled saves, and one still requested
exclusive fullscreen. They now use explicit update targets, sufficient
frame ceilings and windowed presentation. The existing one-process
12-weapon fight also passes with direct assertions that plain clicks use
both `Attack` and `AttackB` and no other movement. The grouped release
run passed 3/3. These checks do not establish original-executable parity,
and M5 remains incomplete.

## 2026-11-17 M5 first-kill and ordinary death evidence

The first-kill exclusion gap in the fighting coverage table was already
covered by the grouped `starting_help` core matrix: it asserts bat,
chicken and literal `checken2` exclusions, plus `chicken2` eligibility;
that focused core check passes in the current tree.
The existing native Dead City crossbow fight now also asserts that an
active skeleton's Projectile death removes it from the active list,
turns gravity off and clears both collision values. Its first test run
exposed a stale fixture limit: 190 render frames ended near update 30,
before shots scheduled from update 60. With 190 game updates and a larger
frame ceiling, the full native fight passed. The grouped elemental
fixture now also asserts that Fire and Ice deaths clear gravity and
collision; both original-data shots and deaths passed in one test. No
original-executable or manual gameplay comparison occurred. M5 remains
incomplete; Normal death and distinct enemy rules need direct scenario
links.

## 2026-11-17 M5 Q206 ontop hazard and goblin audio

The separate original-engine follow-up traced the `ontop` post-move
gate, exact −100/+250 bounds and one extra regular mover call with its
collision check disabled. Rust now turns off gravity and keep-on-ground
on acceptance, attempts the 15-unit descent below +250, and then queues
one shared world attack. Six grouped core cases pass, with one original
data case ignored. The native Barren fixture passes using the installed
lava/fire/ontop square at (10240,10240): Connor moves from z 1932 to
1917 with zero contacts and the Fire hit reaches combat. The next
ordinary update returns him to z 1932 before another descent. The
separate static original study predicts this shallow repeat at that
floor; running-original parity and automatic physics recovery are
untested. The first native attempt failed before gameplay because the
remote display could not create the saved exclusive fullscreen mode;
the windowed fixture passed. The existing native goblin combat test now
also asserts that the installed ouch clip resolves and dispatches at
the goblin's position; it passed. No manual gameplay or GOG write.
M5 remains incomplete.

## 2026-11-17 M5 Q206 on-fire terrain hazard

Separate original-engine study established that `lightOnFire` toggles
the moving object's saved group bit 0x1000. The hazard path uses poison
+ fire material even without liquid or 250-unit depth. Its `ontop`
branch requires Connor's live collision type 4, but recovery of gravity
and keep-on-ground remains unproven. Rust now reads the existing
on-fire bit for Connor's post-move hazard, initializes authored group
bits, dispatches a Fire world hit
through the shared armor/death path, and carries the bit through
Journey and kept-world saves. The focused terrain core suite passed
5/5 (one original-data case ignored); the final combined core run
passed 787 tests with 26 ignored, and viewer `cargo check` passed.
The first core attempt failed because a fixture expected one damage
point to kill a 39-health Connor; the corrected zero PoisonTime case
passed. No original runtime or manual gameplay comparison occurred.
M5 remains incomplete; the later `ontop` entry above supersedes that
earlier exclusion.

## 2026-11-17 M5 fighting-rule coverage and grouped core check

The new `docs/m5-fighting-rule-coverage.md` maps fighting rules 1–41 to
existing Rust scenarios and records the direct gaps. The audit found
that the Henchman save/retreat test already observes a post-Do miss and
the core hit test already checks the back-key reach and 90-degree
boundary. The existing character tests now also assert that a hit
during the death movement removes more health and that ordinary ouch
sounds are at least 15 updates apart. One combined core run passed:
786 passed, 26 ignored, 0 failed. This is Rust evidence, not an
original-executable comparison. M5 remains incomplete.

## 2026-11-17 M5 Q209 root death save boundary

The separate original-engine follow-up confirmed that ordinary save
fields retain a Mandragor root's configured collider and drawing
groups, while root death changes separate live collision and drawing
state. Deserializing the named death state does not itself prove that
its entry effects rerun. Root setup on every disk-load route,
tree-before-root registration and death-phase collision/visibility
reapplication remain unproven after the bounded static pass. The
behavior note and Q209 now state those limits. No Rust change or
manual gameplay occurred; M5 remains incomplete.

## 2026-11-17 M5 projectile removal evidence audit

The ranged rule-30 coverage table now cites existing original-data
Rock checks for the shared projectile `Die` callback. `rock_throw`
checks the contact recovery through `rockHit.cs`; the flight checkpoint
checks one callback after disk reload. This corrects an overstated gap
without a new test or gameplay run. A normal ranged bolt's
building-only miss remains open, and the Rock check does not establish
every possible scripted bolt. No production code or GOG file changed.

## 2026-11-17 M5 crossing projectile pair

The existing core bolt scenario now launches two ordinary level-1
projectiles on crossing paths. Both remain in flight after their swept
balls overlap, and event service adds no hit. Its shooter, floor,
range and start-inside checks remain in the same fixture. The focused
core test passed 1/1; the ranged coverage and M5 audit tables now
reflect this source-backed boundary. No viewer load, manual gameplay
or GOG file changed. M5 remains incomplete.

## 2026-11-17 M5 waiting crossbow turn cancellation

The crossbow checkpoint now restores its existing waiting-turn slot a
second time and presses a turn key before the first game tick. The
automatic turn cancels at update 1, the waiting shot is lost, and no
bolt releases. The targeted release test passed 1/1 in 81.08 seconds,
along with the previous resume and early-click cases. A frame-based
`--turn` attempt arrived at update 4, after the shot had begun; the
final check uses fixed-update `--hold` to cover the intended boundary.
The ranged coverage and M5 audit tables now reflect this result. No
manual gameplay or GOG file changed; M5 remains incomplete.

## 2026-11-17 M5 standing shot interruption boundary

The existing crossbow save/restore test now clicks the installed Dead
City skeleton at restored update 2 while Connor's saved standing attack
is still playing. It asserts refusal, exactly one eventual release and
hit, and the existing turn and both Do-cue checkpoint cases. The
targeted release test passed 1/1 in 73.08 seconds. Its harness now
uses windowed presentation and world-update limits: exclusive
fullscreen failed in this remote display, and frame limits ended the
restore during loading. An update-1 aim met Sylph before the camera was
initialized, so the final check uses update 2. Waiting-turn
cancellation remains open. No manual gameplay or GOG file changed.

## 2026-11-17 M5 Q209 Mandragor disk-load boundary

The separate original-engine study narrowed Mandragor root restoration.
Root setup makes one immediate matching-tree lookup and subscribes to
movement only when it succeeds; the saved root fields contain neither
the live link nor subscription. Saved fields precede inline Init and
objects load in recorded order, but this pass did not establish every
disk-load setup route, tree-before-root order, or death-state collision
and visibility restoration. Q209 and the behavior note now state these
limits. No Rust code, manual gameplay or GOG file changed; M5 remains
incomplete.

## 2026-11-17 M5 drawn-ground ranged aim

The existing Fire-arrow range/emitter Windows test now asserts the
drawn-ground fallback in `ranged-weapons.md` rule 16. The same run still
checks projectile range removal and the emitter's dying tail, and
passed 1/1 in 16.72 seconds after compilation. Building and sky aim
branches remain direct-test gaps. No production code, manual gameplay
or GOG file changed.

## 2026-11-17 M5 bolt start-inside contact

The existing core bolt test now pairs shooter exclusion with the
opposite boundary from `ranged-weapons.md` rule 29. A different
shooter's bolt launched inside the goblin contacted at zero travel,
was removed, queued one Projectile hit and lowered the goblin's health
when the event ran. The targeted core test passed 1/1. The remaining
projectile-to-projectile contact-detail case is tracked in the ranged
coverage table. No viewer load, manual gameplay or GOG file changed.

## 2026-11-17 M5 ranged rule coverage inventory

`docs/m5-ranged-rule-coverage.md` now maps each ranged rule 13–31 to
specific existing assertions and records direct gaps rather than
counting implementation alone as evidence. The inventory identifies
aim priority, waiting-shot cancellation, precise frame/lead cases and
projectile collision edges for compact follow-up checks. It adds no
production behavior and does not claim that the full M5 gate passes.
This documentation-only audit used source and test inspection plus
`git diff --check`; no gameplay run or GOG write.

## 2026-11-17 M5 Q212 emitter save boundary

The separate original-engine study checked the projectile and emitter
save-property sets. They include the projectile's emitter filename and
the emitter's follow, dying and dead-count fields, but no individual
particle ages, positions, velocity choices or random state. This does
not establish whether a native save restores the same emitter, rebuilds
it, or preserves particle phases through another path. Event delivery
versus deferred removal also remains open. Q212 and the behavior note
now state those limits precisely. This was static study only: no Rust
code, manual gameplay, original-runtime test or GOG write.

## 2026-11-17 M5 ranged Wizard click after a live fight

The existing one-process Daventry `goblin_live_combat` Windows test now
checks the installed Wizard after the goblin dies. Four crossbow hits
and one goblin death still pass; the ranged click at update 250 picks
Wizard (type 0xC021), takes the ordinary conversation path, and fires
no fifth bolt. The targeted release test passed 1/1 in 25.92 seconds.
Aim-priority and other ranged edge links remain open. No production
code, manual gameplay or GOG file changed; M5 remains incomplete.

## 2026-11-17 M5 Tower Skeleton fall without actor relocation

The revised original-data `tower_live_fall` Windows test passed 1/1 in
45.64 seconds. Its original `Skeltowr` actor chased test-positioned
Connor east and along a supported side corridor; no test command moved
the actor. One normal Small Axe hit at update 348 selected `reactback`;
the 400-behind probe found no support at 349. The complete teeter/die/
die2/fallend sequence, both speech lines, chain-mail drop, single
experience award, actor removal and input restoration completed by
update 510. Incoming damage stayed active, and GOG Options.cs was
unchanged. Connor's positions were controlled by the automated test;
uninterrupted player traversal and item pickup remain open. No manual
gameplay or original game file changed. M5 remains incomplete.

## 2026-11-17 M5 non-character hit receiver inventory

The separate original-engine study answered Q219 for 18 ordinary object
classes and the distinct `KQSwampTile` receiver. The tile ignores nonzero
hits; a zero hit creates gas only when both power switches are on and no
script is attached. The existing Rust swamp path follows that rule, and
seven grouped secondary-tile core checks passed in one command. The study
did not exhaustively cover attack contact masks, regional scripts or other
character receivers. This is automated Rust evidence, not an original
runtime comparison. M5 remains about 65% complete. No manual gameplay or
original game file changed.

## 2026-11-17 M5 runtime monster combat difficulty

The separate study answered the original-engine scaling question:
script-added monsters get the shared world-entry combat factor and a
second command factor, with an integer cut after each. Rust now applies
both when the world-entry switch is on and just the command factor when
it is off. One grouped Dead City rat core check passed for Easy,
Hard and switch-off. The existing Windows placed/unplaced test passed
at Hard (1/1 in 15.68 seconds): `testBigskel` scaled from 300 health,
50 damage to 675 health, 112 damage and hit Connor for 45. The first
core run found a stale fixture clock and was repaired before the pass.
This verifies Rust behavior against the documented rule, without an
original-runtime comparison. M5 remains about 65% complete; no
manual gameplay or GOG-file write occurred.

## 2026-11-17 M5 ordinary object damage rule and callbacks

The separate original-engine study answered Q139(e): ordinary objects
use the 75–125% damage roll already implemented in Rust, regardless of
combat level. Rust now also remembers zero-damage hit kinds, sends
ProjImmune before Die on an already broken scripted object, and repeats
Die after later hits below zero, even when protection blocks damage.
A grouped core check covers zero, negative and fully protected hits;
the existing door boundary check passes. The installed GOG tomb-door
save/reload route passed 1/1 in 23.36 seconds after its harness was
made windowed. Its first run could not enter gameplay because this
display lacks exclusive 640×480. Specialized object overrides and
original-runtime parity remain unverified; M5 is about 65% complete.
No manual gameplay or original game file changed.

## 2026-11-17 M5 unplaced type joins live combat

The combined original-data `available_monster_add` check now keeps
normal AI and damage active for Dead City's unplaced `bigskel` type.
The script-created actor joined the active list at update 26, began
its authored attack at update 38, delivered its `Do` hit at update 47
and lowered Connor's health 80 → 60. Daventry's placed-type check and
Dead City's absent-file rejection remain in that same passing test
(1/1 in 15.69 seconds). This supports live Rust combat for the newly
prepared type; it does not resolve the original engine's possible
double combat-level factor for dynamic additions. M5 remains about
65% complete. No manual gameplay or GOG-file write occurred.

## 2026-11-17 M5 all world-available monster types

The original `KQMonster::add` type lookup is global, but the type's
file must be in the current world. Rust now registers every such file
found in that world's patch/archive index, rather than only types
already placed or named in scripts. The installed character inventory
contains at most 20 distinct table files per world. One combined
release test passed 1/1 in 14.65 seconds: Daventry still creates and
draws a second `goblin2`; Dead City creates and draws an unplaced
`bigskel` with AI and combat state; Dead City rejects `goblin2` because
its file is absent. An initial Swamp `zombie` fixture did not create
an actor because its `.anm` file is missing there, and was replaced
with the complete Dead City asset. This is Rust coverage of the
documented command, not original-runtime parity. M5 remains about
65% complete. No manual gameplay or GOG-file write occurred.

## 2026-11-17 M5 Mandragor root disk continuation

The existing live Swamp fight now saves while `mand3l` is in its
temporary down-root waiting state. The first process records three
ordinary sword hits, its Die movement ending at update 172, and a
slot with positive rebirth time, a linked root and one down root in
the tree. A fresh process restores that slot without replaying Begin;
the root's saved timer fires at update 57, its 250 health returns and
its collision is restored at update 76, without another death request.
The focused release check passed 1/1 in 31.77 seconds. This establishes
Rust save continuation for one linked root; Q209's original-engine
disk-load ordering and other Mandragor interactions remain open.
M5 remains about 65% complete. No manual gameplay or GOG-file write
occurred.

## 2026-11-17 Unrelocated Tower Skeleton route handoff

This earlier straight-route handoff was superseded by the supported
side-corridor route recorded above.

An unattended Dead City probe kept the installed `Skeltowr` actor at
its original placement and moved only Connor. Cue 201 activated the
actor. Connor moved east to (188000, 123776, 9593) at update 190; the
skeleton walked east from (185481, 124053, 9593) and reached
(187187, 123712, 9593) by update 236. Connor moved west to
(186100, 123776, 9593) at update 268. The skeleton turned and walked
west; Connor's update-283 Small Axe swing hit at update 288 and selected
`reactback`, but the actor stayed on supported ground. It was at
(186971, 123719, 9593) by update 309 and did not start the tower fall.
The 400-update process exited PASS, meaning the viewer ran, not that
the M5 fall gate passed. Logs are in the ignored
`kq8-artifacts/tower-natural-probe-2` directory. A shorter scouting run
with a 2,100-frame cap stopped before its scheduled swing and is in
`kq8-artifacts/tower-natural-probe`.

The earlier rope-side unrelocated swing also found support, so avoid
more timing guesses. A separate original-data collision map passed
1/1: at y=123712, 123776 and 124053, `Tower2` supports the top from
x=182600 through 188000 (sampled every 200); x=182400 and 188200 have
no support within 1,000 below z=9593. The actor's x=187187 chase stop
and x=186971 stagger both leave its 400-behind probe on this platform.
The 1,000-ahead walking guard makes a straight eastward lure insufficient
to reach the 400-unit cliff band. Installed `monsters.kq` places
`Skeltowr` at (185481, 124053, 9814); its `.kq` has no script field
that moves it toward the cliff. Before another viewer route, identify
a supported side approach or an authored displacement that reaches the
band. The temporary diagnostic test was removed after recording its
results; its ignored output remains in
`kq8-artifacts/tower-support-profile-test.log`. No production code,
manual gameplay or GOG file changed.

## 2026-11-17 M5 placed monster type additions

The first Daventry Rock probe exposed a Rust loader gap: `goblin2` was
defined in the installed `Monstats.mtl` and used by placed goblins, but
the later `KQMonster::add` command could not create it. The loader now
prepares the dynamic recipe from those placed actors. A focused release
test passed 1/1 in 7.11 seconds, recording a new `testGoblin` with live
AI and combat state and ten drawn model parts. This is a Rust check,
not original-runtime parity. Types referenced by neither a placed
monster nor an authored add command remain unprepared; that broader
console/modding case is open. M5 remains about 65% complete. No manual
gameplay or GOG-file write occurred.

## 2026-11-16 M5 ammunition and miss evidence

The M5 audit now records that original ranged ammunition is unlimited,
so there is no depletion behavior to implement. Existing automated
checks cover repeated Small Crossbow shots, a player hit/miss/dead-air
decision and a Henchman miss. These were source and test-code checks,
not new test runs or original-runtime comparisons. Other M5 gaps
remain; no manual gameplay or GOG-file write occurred.

## 2026-11-16 M5 Rock hit and recovery in one encounter

The original-data Rock test now uses one Dead City launch to verify its
HUD selection, authored throw cue, Normal contact with `skeleton1`,
health 60 → 47 and recovery at the impact point. The release test
passed 1/1 in 12.39 seconds without god mode. The existing three-process
Daventry checkpoint still covers wall/floor landing and flight-save
continuation, so no extra world load was added to the focused Rock
suite. A chest-height aim overshot because the Rock path clips its ray
at terrain; the actor's ground point gave the calculated contact.
This is a controlled Rust check, not original-runtime parity. M5
remains incomplete at about 65%; no manual gameplay or GOG-file write
occurred.

## 2026-11-16 M5 completion evidence and Rock contact handoff

`docs/m5-combat-completion-audit.md` now maps the M5 completion gate to
recorded automated scenarios and lists the remaining distinct rule gaps.
Two unattended Rock enemy-contact probes did not reach an enemy hit:
Daventry rejected an unavailable monster type in the first, while the
installed goblin moved out of the second throw's path before launch and
the Rock met a wall. The existing Rock throw/recovery still worked in
both runs. No further timing or coordinate variations were attempted.
The next check requires a collision-backed open path and actor bounds.
M5 is incomplete at about 65%; no manual gameplay or GOG-file write
occurred.

## 2026-11-16 M5 script-created monster combat

One unattended Dead City encounter now checks two script-created
original types under normal AI, without god mode. A rat takes a normal
axe hit, dies, leaves its corpse and awards one experience; a skeleton
then attacks and lowers Connor's health while he survives. The new
`spawned_monster_combat` release check passed 1/1 in 18.58 seconds.
The first test run attempted the axe hit before Connor had finished
readying it; the corrected encounter includes that ready request.
This is an isolated encounter, not the karma script or full campaign.
M5 remains about 65%; no manual gameplay or GOG-file write occurred.

## 2026-11-16 M5 combined ranged-weapon combat check

The original-data ranged matrix now runs five bows and crossbows in
one continuous Dead City encounter instead of five game launches.
Each selected its installed projectile, contacted the same skeleton,
and dealt one Projectile hit while the target stayed alive. The
release check passed 1/1 in 30.82 seconds; the old five-launch result
was 224.38 seconds. Enemy AI is disabled only for this isolated weapon
matrix, with separate live fights covering ordinary attacks. M5
remains about 65%; no manual gameplay or GOG-file write occurred.

## 2026-11-16 M5 combined hand-weapon combat check

The original-data hand-weapon test now runs all 12 weapons in one
continuous Dead City encounter instead of 12 game launches. Each
weapon becomes ready, lands one hit with its installed damage and
Normal or Fire kind, and reduces the same skeleton's health. The
release check passed 1/1 in 56.20 seconds without god mode. Its first
run had all correct hits but looked for ready changes in the wrong
log; the corrected inventory-log check passed. Enemy AI is disabled
for this isolated weapon matrix; separate live fights cover it. M5
remains about 65%; no manual gameplay or GOG-file write occurred.

## 2026-11-16 M5 combat help with ordinary damage and healing

The combined Daventry combat-help route now uses an original Mushroom
through inventory slot 1 instead of god mode. Connor takes ordinary
goblin hits, heals from 3 to 8 health, lands four normal crossbow
shots and defeats the goblin once. The four combat-help pages still
open in order; health-item help also appears. The release check passed
1/1 in 36.40 seconds. Two earlier attempts exposed an empty-slot key
and a shot refused during Connor's flinch, both corrected from logs.
This remains a controlled encounter with a supplied crossbow. M5 is
still about 65%; no manual gameplay or GOG-file write occurred.

## 2026-11-16 M5 Mandragor tree fight without god mode

The existing unattended Swamp tree fight and fresh-process save check
now runs without god mode. Both linked roots deal ordinary damage;
Connor survives with 107 of 150 health, lands three King's Sword hits,
and kills the tree. The corpse, linked root deaths and experience
survive a fresh-process restore. The combined release test passed 1/1
in 27.80 seconds. The first attempt stopped before its scripted save;
the second stopped while restoring the world. Both were test frame
limits, now corrected. The route still starts Connor beside the tree
with a supplied late-game sword. M5 remains about 65%; no manual
gameplay or GOG-file write occurred.

## 2026-11-16 M5 Gnome Dragon victory with ordinary incoming damage

The existing Gnome Dragon boss and fresh-process save regression now
runs with god mode off. Connor uses the original Invulnerable item
through the inventory key, takes seven ordinary Dragon hits, survives
with 12 health, defeats the Dragon with the supplied Temple Sword,
then retains the Black Diamond, experience, map icon and lights state
through a fresh-process save. The combined release test passed 1/1 in
46.06 seconds. The authored approach and normal Gnome equipment path
remain open. M5 is still about 65%; no manual gameplay or GOG-file
write occurred.

## 2026-11-16 M5 Barren hammer-dwarf camera fight

An unattended original-data Windows regression now verifies
`hidwarf`'s ordinary sight and melee, shielded damage to Connor,
three camera-selected Temple Sword hits, normal death, Sacred Water
and War Hammer drops, corpse and one 30,000-experience award. The
release test passed 1/1 in 17.24 seconds. The earlier line failure
was caused by starting Connor below a building layer; the corrected
route places him on the dwarf's side of its wall. This is a controlled
fight, not an earned Barren campaign path. M5 remains in progress at
about 65%; no manual test or GOG-file write occurred.

## 2026-11-16 M5 Barren ant camera-selected fight

The controlled original-data Barren fight now uses the ordinary
camera-selected Flame Sword ray. Connor starts within the ant's alarm
radius but far enough away that `ant1` walks clear of `anthill.01`.
The one combined release regression verifies Birth, movement, an
ordinary hit on Connor, two sword hits, Fire death, Crystal drop and
one 5,000-experience reward. It passed 1/1 in 19.09 seconds. A
position diagnostic established that the earlier target point was
correct; the ant had remained within the hill's box. The separate
hammer-dwarf camera route is still open. M5 remains about 65%; no
manual test or GOG-file write occurred.

## 2026-11-16 M5 Barren ant controlled fight

An unattended Barren run now verifies `ant1`'s Birth, movement, melee
damage to Connor, two-hit Flame Sword defeat, Crystal drop and single
5,000-experience reward. The release test passed 1/1 in 18.58 seconds
with normal AI and damage enabled. Its named swing helper skips the
camera ray; the camera-selected route remains blocked by the authored
anthill. A separate hammer-dwarf probe's camera line hit a building,
so its live fight is also open. M5 remains about 65%; no manual test
or GOG-file write occurred.

## 2026-11-16 M5 Barren ant target-line handoff

An unattended original-data probe made Barren's hidden `ant1` rise at
update 19, move toward Connor and deliver ordinary melee hits. Two
sword routes could not test its defeat: each named aim selected
`anthill.01` from the camera instead of the moving ant, and a changed
Connor heading left the camera line at the hill. The ant death, Crystal
drop and reward are not tested. The next step needs a source-backed
camera/target-line setup rather than more timing guesses. M5 remains
incomplete; no manual gameplay test or GOG-file write occurred.

## 2026-11-16 M5 ordinary weapon movements

One unattended original-data Windows process now checks all 22 real
weapon animation banks through walking, running and backing: 66 drawn
clip selections passed in 138.14 seconds. This extends movement
coverage without changing game logic. Other authored movements,
campaign routes and original-executable parity remain open. M5 is
still about 65%; no manual gameplay testing was performed.

## 2026-11-16 M5 weapon walking banks

The live loader now brings in each acquired weapon's ordinary movement
list even when startup had already loaded its attack/swap clips. In one
unattended original-data Windows run, Connor drew the mapped `walk`
animation for all 22 hand and ranged weapon banks. The focused release
check passed 1/1 in 54.17 seconds. Other movements, earned campaign
routes and original-executable parity remain open. Two affected loader
tests also passed. M5 remains about
65%; no manual gameplay testing was performed.

## 2026-11-16 M5 combat help delivery

One unattended Daventry fight now verifies first-hit, low-health and
first-kill help delivery together. Original 500.MSG cases 140, 130,
137 and 149 opened and were acknowledged in order after an unarmed
goblin hit and the goblin's ordinary crossbow death. The combined
release check passed 1/1 in 36.39 seconds. This is a controlled Rust
route, not an original-executable timing comparison. M5 remains about
65%; no manual gameplay testing was performed.

## 2026-11-16 M5 Gnome Dragon save continuation

The unattended Dragon route now saves its completed victory and reloads
it in a fresh process. A second save retains the Black Diamond and its
script, the map icon, Gnome lights, both removed objects and the same
experience. The combined Windows release check passed 1/1 in 42.96
seconds. This does not establish the authored approach or normal Gnome
equipment path. M5 remains about 65%; no manual gameplay testing.

## 2026-11-16 M5 Gnome Dragon defeat

An unattended original-data route now covers Gnome's Dragon at its
authored location. The fuse-box light Cue changes its collision type;
the Dragon attacks and speaks, then ordinary weapon hits finish its long
Die animation. The Black Diamond, experience, map icon and defeat script
appear once. The focused Windows test passed 1/1 in 29.48 seconds. It
uses a strong later-game sword and god mode; a normal Gnome approach,
equipment path and saved encounter remain open. M5 remains about 65%.
No manual gameplay testing was performed.

## 2026-11-16 M5 Gnome ranged enemy coverage

One unattended Windows test now checks both a Gnome batmanta melee hit
and `Rock2` firing its original Demon Rocks projectile into Connor.
Both lower health through ordinary AI and combat rules. The check passed
1/1 in 20.57 seconds. It uses a controlled encounter position; the
authored Gnome route and its Dragon boss remain open. M5 is still about
65%. No manual gameplay testing was performed.

## 2026-11-16 M5 Gnome enemy coverage

An unattended original-data check now covers one Gnome batmanta waking
from PreBirth, finding Connor, attacking through its AI, and lowering
Connor's health. The installed-data character audit found no unrecognized
placed monster class; its 24 reports are mostly skipped source entry
numbers, plus an unplaced Swamp zombie animation reference. The Gnome
route, other enemy families and the continuous campaign remain untested.
M5 remains about 65%; no manual gameplay testing was performed.

## 2026-11-16 M5 Skeleton King speech command result

The separate original-engine study resolved Q216: the eight-word
`KQMonster::speak` call in the King's Die script prints usage, returns
zero and queues no speech. Rust already rejected the line without
speaking but returned one; it now returns zero. One focused core test
passes for the short command, usage note and empty speech queue.
This is static original-engine evidence, not an original-runtime death
test. No manual gameplay ran. M5 remains about 65%.

## 2026-11-16 Q203 disk-save Rock contact

Disk loading now prepares saved trap names before world construction and
reattaches matching saved items through their actual stationary collider
registration. Connor and other occupant classes retain the existing bulk
restore path. An earned Dead City Rock save passed a windowed,
fresh-process pickup/reload route: one saved item registered before Init,
the Rock caused no second On, and its later pickup caused the plate's
Off event. The 811-case core suite passed 785 with 26 ignored. The
first automated Windows attempt could not enter fullscreen on this remote
display; windowed diagnostic mode passed. Original-executable timing and
manual gameplay are not tested. M5 remains about 65%.

## 2026-11-16 Q203 saved-item contact mechanism

A new core check passes for a saved stationary item reattaching to a
trap through the ordinary active registration queue without a second On
callback. It uses synthetic items and a trap. At that checkpoint, the
disk loader still copied saved trap membership after world construction;
the production integration and fresh-process replay are recorded above.
No production code changed in this earlier checkpoint; no manual gameplay
ran. M5 remained about 65%.

## 2026-11-16 M5/M6 last-item Rock handoff and ordinary drop edges

Three focused core checks now cover Q203's last-carried-item edge. The
last Rock returns its old identity to world ownership at the stored
origin, enters an origin trap, then creates a distinct landing Rock that
enters a second trap; the landing callback still sees the old
`NewInvItem` until it returns. A last non-Rock enters and leaves the
origin trap as the same identity, with no new destination On. A larger
non-Rock stack loses one unit and remains carried. All 10 item-removal
checks passed in 0.01 seconds after an 11.09-second build. The existing
Windows Rock-flight checkpoint already checks two final Rock records
through a fresh-process reload; it was inspected, not rerun. No
production rule or GOG file changed. Saved trap-name reattachment and
other Q203 paths remain open; no manual gameplay ran. M5 remains about
65%.

## 2026-11-16 M5 monster projectile friendly fire

An unattended Daventry check used the installed bow spriggan, goblin,
animations and `Prscbolt.kq`. With both actors' AI enabled, the
spriggan acquired Connor and fired three ordinary shots. Each bolt
travelled 561 units, hit the goblin once as Projectile damage, and
reduced its health from 15 to 9; none reached Connor. The regression
passed 1/1 in 13.07 seconds and the GOG `Options.cs` file was unchanged.
Initial diagnostics exposed a Cottage sight obstruction and a goblin
overlapping the launch point; the final test uses a clear in-flight
intercept. This is controlled placement, not an earned encounter or
original-executable trajectory comparison. No manual gameplay ran.
M5 remains about 65%.

## 2026-11-16 M5 live Bossprig combat path

An unattended original-data Daventry check now fights the installed
`bossprig` with its AI enabled and normal sword-click attacks. It saw
Connor, pursued and landed repeated attack cues. The sword reduced its
health to exactly zero without killing it, then the next ordinary hit
started its normal death. Four authored items were thrown, its
`spdeath.kqs` corpse kept the alternate skin, and seven experience were
awarded once. The test passed 1/1 in 38.58 seconds; the GOG `Options.cs`
file was unchanged. The actor was moved to open ground, a late-game sword
was supplied and Connor used the test-only god switch. This does not
prove the earned Bossprig encounter or original-executable visual parity.
No manual gameplay ran. M5 remains about 65%.

## 2026-11-16 M5 bow-spriggan crossbow drop on normal and fire death

An unattended two-process Daventry check used the installed `sprgnbow`
actor and animation files. Normal death kept its crossbow until the
94-frame movement ended, then laid it on the named part and left a
corpse. Fire death threw the crossbow at once and left no corpse. Both
awarded experience exactly once. The check passed 1/1 in 74.58 seconds;
the GOG `Options.cs` file was unchanged. These were controlled deaths
with AI off, not earned fights or original-executable comparisons. No
manual gameplay ran. M5 remains about 65%.

## 2026-11-16 M5 ordinary Bossprig death reaches its corpse

The existing four-process corpse-skin check now lets the installed
`bossprig` finish its normal death movement before saving. A controlled
console kill at update 10 ended at update 50; the viewer drew the
`spdeath.kqs` corpse with the authored alternate bitmap, and the saved
corpse survived a fresh-process reload. The check passed 1/1 in 165.49
seconds. This uses a controlled kill and disabled AI, so an earned
Bossprig fight and original-executable visual parity remain unverified.
No manual gameplay ran. M5 remains about 65%.

## 2026-11-16 M5 alternate skin on combat corpses

Generated corpses now retain their monster's authored skin and current
scripted bitmap replacement, including through a Rust disk save. An
unattended four-process Daventry check used the installed `bossprig`
and `spdeath.kqs`: the replacement material was selected on death and
after fresh-process reload, a script could replace it, and `normal`
restored the authored skin. The test passed 1/1 in 163.60 seconds;
780 active core and 66 active viewer unit tests passed; the existing
plain Mandragor corpse save/reload check also passed in 85.10 seconds.
The first Bossprig check used `Die now`; the subsequent ordinary-death
check above covers its death movement. Original-executable visual parity
and manual gameplay remain untested. M5 is still about 65%.

## 2026-11-16 M5 combat corpses survive Rust saves

Generated combat corpses now remain in a saved world. Script-loaded
named shapes keep their existing object path, and older slots still
load without a corpse field. An unattended original-data Swamp test
used four normal King's Sword cues to defeat `mand3t` with its AI on;
both linked roots died, the tree awarded 20,000 experience once, and
its `mt_dead.kqs` corpse was drawn after a fresh-process reload. A
second slot kept the corpse and the same 20,010 experience total. The
two-process test passed 1/1 in 95.50 seconds and the save-format unit
check passed 1/1. Connor was protected by the test's god switch, so
this is not an earned campaign fight. Original binary-save matching
and manual gameplay remain untested. M5 is still incomplete.

## 2026-11-16 M5 Dragon fire after a Rust save

An unattended IceWorld save/reload check now captures both original
Dragon heads during `attack2`, before their Fire cues. In a fresh
process, each head's side-specific effect starts once, follows its
changing animated `fire` part, and its pending attack cue fires once.
The two-process check passed 1/1 in 65.44 seconds; the uninterrupted
head-attack regression passed 1/1 in 38.48 seconds after its stale log
labels were corrected. No gameplay code or GOG file changed. Rust
rebuilds fresh particles here; original saved particle ages and binary
save matching remain unverified. No manual gameplay ran. M5 remains
incomplete.

## 2026-11-16 M5 elemental bolt effects across a Rust save

An unattended four-process GOG-data check now saves a flying Fire and
Ice bolt and resumes each in a fresh process. Both slots retain the
original effect filename after flight update 7; each restored bolt
continues at update 8 with one attached effect, reaches range removal,
and leaves a particle tail that expires. No attack cue replays. The
Ice save also covers the animation-end boundary: Connor has returned
to Free stance while the finished shot awaits its next cleanup step.
The validator now accepts that state and the restore clears it on the
next update. The regression passed 1/1 in 145.87 seconds; 64 active
viewer unit tests passed. The GOG `Options.cs` file was unchanged.
This checks Rust saves, not original saved particle phases or exact
event/removal ordering. No manual gameplay ran. M5 remains incomplete.

## 2026-11-16 M5 Swamp slime live fight

The previously unreliable slime fight now has an unattended two-run
regression. A new test-only aim input waits for Connor's Flame Bow draw
to finish before sending one ordinary world click. With original GOG
data, enemy AI and incoming damage enabled, `slime1` hit Connor once
in each run. Connor's Fire arrow then hit and killed the slime; its
authored death awarded 5,000 experience once. The test passed 1/1 in
54.82 seconds, and GOG `Options.cs` was unchanged. This is a controlled
Swamp start with a supplied weapon, not an earned campaign fight or an
original-executable comparison. No manual gameplay ran. M5 remains
incomplete.

## 2026-11-16 M5 controlled Tower Skeleton fall

An unattended original-data test now completes the Tower Skeleton's
scripted fall with normal enemy AI and incoming damage. Connor takes
two hits and lands two ordinary Small Axe swings; the second selects
`reactback` after the actor is moved near the tower edge for this
isolated geometry check. The unsupported ground probe starts `teeter`,
both speech lines and all four fall movements finish, chain mail is
thrown, camera and controls return, 4,000 experience is awarded once,
and the actor is removed. The test passed 1/1 in 59.32 seconds; GOG
`Options.cs` was unchanged. The earlier rope-side attempt without
relocation landed `reactback` but had support and did not fall.
The earned player route and item pickup remain unverified. No manual
gameplay or original-executable comparison ran. M5 remains about 65%.

## 2026-11-16 M5 visible PreBirth rise

The installed Dead City Tower Skeleton has both `Birth` and `PreBirth`.
Its visible `PreBirth` state previously could not pass Rust's hidden-only
rise gate. The actor now plays `PreBirth`, takes its Cue 201 alarm and
enters Wait with `birth` at update 131 when Connor is clear; `walk`
begins after that animation. The same-position probe before the change
remained in Birth through update 191. The unattended original-data
regression passed 1/1 in 37.35 seconds; all 780 active core tests passed.
No full tower fight, fall, chain mail drop or reward was verified.
The GOG installation was read-only and no manual gameplay ran. M5
remains about 65%.

## 2026-11-16 M5 tower skeleton disk checkpoint

The specialized Dead City tower controller now saves its move deadline,
save-only run time, greeting, stagger pause and in-progress fall alongside
the placed character. A focused core test restored a fall at a different
world time, continued its second scream, and loaded an older slot without
the new field. All 780 active core tests passed; the viewer builds with
six existing warnings. The original-data tower encounter is still open:
no earned fight, fall, chain mail drop or reward has been verified.
No manual gameplay or original-executable comparison ran. M5 remains
about 65%.

## 2026-11-16 M5 tower skeleton encounter handoff

The GOG character verifier counted 595 monster-list lines across all
worlds and one specialized `KQTowerSkeleton` file in Dead City. No
original-data tower combat test exists yet. Two unattended viewer
probes reached `Skeltowr` at its authored tower position. A studied
Cue 201 enabled `realAlarm` 5,000; in the second probe the actor
noticed Connor and became active from Birth, but remained in Birth
through update 176. Connor's balls were logged inside its collision
cylinder. The first probe's initial `--at` position was replaced by a
scripted Dead City movement, leaving Connor about 105,000 units away.
No tower fight, fall sequence, chain mail drop or reward was verified.
The next route must keep Connor on the platform outside the birth
collider and use the original actor and scripts. GOG files were
read-only; no manual gameplay or original-executable comparison ran.
M5 remains about 65%.

## 2026-11-16 M5 Swamp slime live-fight timing handoff

A local original-data probe with ordinary AI and damage showed
`slime1` shooting Connor for 3 health on Easy. A supplied Flame Bow
then killed it, and its ordinary Fire death awarded 5,000 experience
once. This was observed once in a release probe and once in a debug
test. The debug regression was not repeatable: the scheduled aim landed
one update later in two repeats, after the slime had begun moving, and
the arrow missed. An earlier aim entered during Connor's
uninterruptible bow draw and did not fire. The failed test was removed;
no live-fight regression or M5 completion is claimed. The separate
slime shot/retreat/leash test remains. GOG files were read-only; no
manual gameplay or original-executable comparison was run. M5 remains
about 65%.

## 2026-11-16 M5 Henchman projectile refusal and melee contrast

An unattended two-run original-data check passed 1/1 in 70.44 seconds.
The Small Crossbow bolt contacted the original Daventry Henchman, whose
collision type `0x4042` made its damage zero and kept health 300. His
installed `henchman.cs` received `ProjImmune`, played `laugh` and reached
its end callback. In a separate run, an ordinary Small Axe swing landed
and lowered his health from 300 to 281. The first melee probe began
outside Connor's reach; the closer placement used in the test landed.
GOG `Options.cs` was unchanged. This is a controlled Rust encounter
check, not a new earned victory route or an original-executable
comparison. No manual gameplay was run; M5 remains about 65%.

## 2026-11-16 M5 live Daventry fight across a disk save

An unattended two-process original-data check now saves the active
`goblin22` fight with the goblin at health 6 and its attack movement
under way. The fresh process restores Connor's health 8 and Small
Crossbow; the goblin's pending `Do` lands at restored update 7. Two
ordinary shots then reduce the goblin's health 6 to -4, and its death
finishes once with two mushroom drops and 3 experience. AI and incoming
damage remain enabled. The test passed 1/1 in 83.29 seconds and left
GOG `Options.cs` unchanged. An initial restore aim at update 70 was
refused while Connor flinched; the later input at update 85 succeeded.
The probe's frame cap stopped before the death animation ended; the
test runs to 140 game updates and verifies that end. This is a Rust
checkpoint for one local fight, not an original binary-save comparison
or the earned Daventry route. No manual gameplay was run; M5 remains
about 65%.

## 2026-11-16 M5 live Daventry goblin encounter

An unattended original-data Daventry fight now passes from the
authored `goblin22` location with normal AI and incoming damage. The
goblin's melee attacks reduced Connor's health 10 to 6; four ordinary
Small Crossbow shots reduced the goblin's health 15 to -5. Its death
ended once, dropped two mushrooms and awarded 3 experience. The test
passed 1/1 in 42.29 seconds and left GOG `Options.cs` unchanged. The
first probe used the wrong inventory slot and was blocked by the cottage;
the corrected north-side probe established the exchange before the
fourth shot completed it. Connor's position and weapon are supplied by
the test, so this is a local encounter, not the earned Daventry route
or an original-executable comparison. No manual gameplay was run; M5
remains about 65%.

## 2026-11-16 M5 Dragon projectile contact and protection

A focused core test passed both first-contact orders with the Dragon
body and head using their studied collision types and bounds. An
unattended two-launch GOG-data IceWorld test passed 1/1 in 63.86
seconds: a Fire arrow stopped on the original head with zero damage;
a separate moved-body fixture recorded a start-inside Fire contact,
with the body's 100 protection preserving its 300 health. Both bolts
were removed, and GOG `Options.cs` was unchanged. A travelling shot
against the body's authored position is still unverified because the
tested camera routes encounter cave geometry. No manual gameplay was
run; M5 remains about 65%.

## 2026-11-16 M5 Snowmane Clarity controls combat and visibility

The original IceWorld Clarity script now changes Snowmane's near and far
group masks as well as its combat protection. A focused core test and an
unattended live Flame Sword fight passed; the first hit used protection
30 and the second 0. A two-process save test passed 1/1 in 125.17
seconds, retaining masks 1097/1088 while revealed and restoring 9/0
after Clarity expired. The renderer logged the corresponding hidden to
drawn and drawn to hidden transitions. The script-coverage list was
regenerated. Numeric object-ID lookup and native first-frame reload
timing remain open. No manual gameplay was run; M5 remains about 65%.

## 2026-11-16 M5 original player hand-weapon matrix

The twelve hand weapons listed in the GOG `Invinfo.itl` each readied,
ran an authored swing cue and hit an original Dead City skeleton once.
Every hit used the expected item damage bonus; Flame Sword used Fire
and the others Normal. Target health fell in all twelve cases. The
unattended GOG-data test passed 1/1 in 370.15 seconds and left
`Options.cs` unchanged. Target AI was off and Connor was protected, so
these are controlled hits rather than complete encounters. No manual
gameplay test was run; M5 remains about 65%.

## 2026-11-16 M5 Invisible potion drives original goblin AI

An unattended GOG-data Daventry check follows `goblin22` through a
chase, an Invisible potion and its expiry. It alarmed at update 19,
lost sight after the potion began at 45, and gave up after 45 unseen
updates at 93. The potion expired at 270. A controlled move put it
back in sight; it alarmed again at 289. The test passed 1/1 with AI
enabled and god mode protecting Connor; Options.cs was unchanged.
This verifies the visibility and timer path, not an uninterrupted
natural encounter or original-executable comparison. No manual play
was run; M5 remains about 65%.

## 2026-11-16 M5 Strength potion changes real melee hits

An unattended Dead City run now uses the original Strength item and
Mace against the Skeleton King. Through the normal inventory key,
Connor's hand damage rose 65→97 while ranged damage stayed 19. The
authored Mace hit once with 97 damage input; after the 20-second
expiry it hit with 65. The King's health fell 800→729→681. The GOG-data
test passed 1/1, with Options.cs unchanged. AI was disabled to keep
the target in place, so this is a controlled potion/combat check, not
the full boss encounter. No manual test was run; M5 remains about 65%.

## 2026-11-16 M5 laid-weapon obstacle rule corrected

The placed-weapon line after an enemy death now follows the studied
0x1/0x8 obstacle filter. Core checks distinguish ordinary monsters
and loose items from solid scenery, and the original-data Skeleton
King death route still completes with its weapon and rewards. The
focused checks passed 3/3; the GOG-data route passed 1/1. This does
not establish every enemy death placement or the original executable's
rendered pose. No manual gameplay test was run; M5 remains about 65%.

## 2026-11-16 M5 Mandragor tree route stopped for Q209 timing

An unattended Swamp probe landed three SkelKingSword hits on the
`mand3t` tree and reached its 20,000 experience award, authored corpse
and both linked roots' permanent deaths. Two later save-route attempts
did not repeat that outcome. In the first, the moving roots redirected
three `mand3t` aims to `mand3l`. In the second, with supplied Flame
Sword and Invulnerable item, all six aims at updates 60–210 were
refused because repeated root proximity responses kept Connor in
`reactback` Special. The original tree-to-root notification timing
remains open in Q209; no combat rule was changed to force a pass. No
passing save-route test was retained. The GOG install was read only and
no manual gameplay test was run. M5 remains about 65%.

## 2026-11-16 M5 live Dragon fight survives a disk checkpoint

An unattended IceWorld fight defeated the left Dragon head with two
real Flame Sword hits, saved while Connor and the right head remained
alive, then resumed in a fresh process. Connor took normal Dragon
damage in both processes, defeated the right head with two more sword
hits, and the Dragon body finished its special death sequence. The
two-process GOG-data check passed twice, finally 1/1 in 80.19 seconds,
without god mode, AI suppression or console kills. The sword was
supplied after IceWorld startup and camera aims were scheduled, so this
is a controlled fight, not an earned campaign route or original binary
save comparison. GOG Options.cs remained unchanged; no manual gameplay
test was run. M5 remains about 65%.

## 2026-11-16 M5 Lucreto form survives a disk checkpoint

An unattended original-data run saved the close-range Temple 4
Lucreto fight and loaded it in a fresh process. The slot retained both
actors at the same place, with the close form shown and the ranged form
hidden. After reload, the close form attacked; moving Connor beyond its
2,000-unit change distance switched to the ranged form, which fired a
projectile. The two-process check passed 1/1 in 61.53 seconds. God mode
kept this isolated fixture alive, so incoming damage, earned campaign
entry and original binary-save compatibility were not tested. The GOG
Options.cs bytes stayed unchanged. No manual gameplay test was run;
M5 remains about 65%.

## 2026-11-16 M5 final Lucreto trap victory

An unattended original-data test passed 1/1 in 74.80 seconds with enemy
AI and Connor damage enabled. The shipped Temple Sword made real hits;
two `reactback` staggers carried Lucreto into the vortex trap, whose
script advanced through the finale animations to `killGame`. An
Invulnerable item protected Connor. This is a controlled fight fixture:
it supplies the item and corrects Connor's position after knockback.
The last correction is now before trap contact: two tighter reruns
passed in 76.99 and 78.35 seconds, with the vortex firing at update 291
after the final placement at update 171. This does not prove an earned
campaign route, visual parity, movie playback or credits. FFmpeg is
unavailable on this host. The first
shorter test failed when Connor died without a second stagger; the
strengthened route passed twice. No manual gameplay test was run; M5
remains about 65% because other combat families are open.

## 2026-11-16 M5 live Temple 4 Lucreto form cycle

An unattended original-data run passed 1/1 in 31.53 seconds. The final
altar cue activated ranged Lucreto, Connor's move within 2,000 units
switched to melee Lucreto, a melee cue hit him, and moving away restored
the ranged form and projectile attacks. God mode was used to keep the
form sequence running; damage, original-executable projectile contact,
boss victory and saved continuation remain open. No manual gameplay
test was run; M5 remains about 65%.

## 2026-11-16 M5 Skeleton King victory survives a fresh process

An unattended original-data test now defeats the Skeleton King with
Temple Armour and normal AI/damage, saves after the drops settle, and
loads the victory in a new viewer process. The King stays gone, his
five drops remain in the world, Connor's health and equipment return,
and a second saved slot retains the Dead City bridge flag. The test
passed 1/1 in 105.42 seconds. Its earlier fixture counted unrelated
crystals, stopped the restore during loading, and tried a console echo
that did not expand the variable; those test errors were corrected.
This verifies a controlled Rust checkpoint, not an earned route to the
boss or original binary-save compatibility. No manual gameplay test
was run; M5 remains about 65%.

## 2026-11-16 M5 Skeleton King drops and progression flag

The unattended Temple Armour boss fight now checks the King's sword,
25 coins, two crystals and Invulnerable potion drop once and complete
their throws, and that the Die script sets Dead City's Reaper bridge
flag. The original-data route passed 1/1 in 56.89 seconds. The installed
script has an eight-word `KQMonster::speak` line; Q216 was later resolved
as a usage error, recorded at the top of this status file. No manual
gameplay test was run. M5 remains about 65%.

## 2026-11-16 M5 Temple Armour weapon actions and live boss fight

Temple Armour remaps Connor's weapons to new animation lists after
pickup. The viewer loaded those lists but omitted their attack and
put-away movements, leaving the armoured Flame Sword unable to swing.
The late loader now includes authored weapon actions. An unattended
original-data Dead City fight passed 1/1 in 56.08 seconds: Connor took
normal Skeleton King damage, survived with Temple Armour and the
Invulnerable shield, and defeated the King with live Flame Sword hits.
The King's Fire death awarded experience once. Three original-data
Temple Armour loader/refresh checks also passed. The first regression
run failed because a scheduled swing fell during Connor's hit reaction;
the final fixture admits that normal interruption. The GOG Options.cs
bytes stayed unchanged. This is an isolated fight with supplied boss
state and equipment, not the authored intro or campaign route. The
King's Die script rejects an eight-word `KQMonster::speak` line, as the
original does (Q216).
No manual gameplay test was run; M5 remains about 65%.

## 2026-11-16 M5 live combat difficulty

An unattended original-data Dead City check now runs the same live
crossbow fight at Easy and Hard. The bow skeleton's health and ranged
damage scale from 50/10 to 33/6 or 75/15, while protection and
experience stay at 10/150. Connor took normal arrow damage and survived;
the skeleton died from two player hits on Easy or five on Hard, each
time producing one reward and its corpse. The test passed 1/1 in
84.30 seconds and left GOG Options.cs unchanged. The test isolates the
combat factor through the command-line option; it does not repeat the
menu difficulty selection or an earned campaign encounter. No manual
gameplay test was run; M5 remains about 65%.

## 2026-11-16 M5 live Small Crossbow fight

An unattended original-data Dead City encounter now readies Connor's
regional Small Crossbow and defeats a bow skeleton through three normal
projectile hits, with enemy AI and incoming damage enabled. The skeleton's
arrows lowered Connor's health while he survived; its death produced two
mushrooms, 150 experience and the authored corpse. The test passed 1/1 in
41.02 seconds and left GOG Options.cs unchanged. The original crossbow
has unlimited ammunition. The fixture places the target near Connor and
schedules named aims, so it does not cover an earned campaign route or
physical mouse targeting. No manual gameplay test was run; M5 remains
about 65%.

## 2026-11-16 M5 game over from live enemy attacks

An unattended original-data Swamp run now lets both Mandragor roots
attack Connor with normal AI and damage until a root's hit lowers his
health below zero. His Normal death movement finishes, the scripted
hold ends, and the title menu opens once. The frame-limited GOG-data
test passed 1/1 in 62.30 seconds and left Options.cs unchanged. An
earlier update-limited diagnostic could not exit after the menu stopped
the world clock; it was terminated and replaced. This verifies a live
enemy-to-game-over path, not all damage kinds or a campaign fight.
No manual gameplay test was run; M5 remains about 65%.

## 2026-11-16 M5 Skeleton King death callback

The installed Dead City `skelking.cs` uses a lowercase spelling of
`clearstateChangeNotify` that Rust previously rejected. A GOG-data
probe reached the boss's Die callback and logged that unknown command.
Rust now accepts the authored spelling. The unattended original-data
route passed 1/1 in 41.22 seconds: the King removed his own listener,
laid the Skeleton King Sword once, awarded 20,000 experience once, and
left the original corpse. The full core suite passed 776 active tests;
regenerated script coverage marks the command built. This isolated
route supplies a lethal hit with AI off and god mode on, so it does not
verify the campaign fight. No manual gameplay test was run; M5 remains
about 65%.

## 2026-11-16 M5 shield protection during live combat

An unattended original-data Swamp run applied the Invulnerable shield
through the inventory key with monster AI and damage enabled. Both
Mandragor roots hit Connor while the shield raised protection from 21
to 50. Its 20-second timer expired at update 325, and later hits used
the restored protection of 21. Connor survived; the check passed 1/1
in 50.84 seconds and left GOG Options.cs unchanged. The potion was
given after regional startup, so this does not cover earning it in the
campaign. No manual gameplay test was run; M5 remains about 65%.

## 2026-11-16 M5 live Mandragor root fight

An unattended GOG-data Swamp run now fights a root with the regional
SkelKingSword and normal AI and damage. The first scheduled aim is
blocked by Connor's hit reaction; the later camera picks select the
nearer left root, which takes three actual sword cues, falls, and
rebirths with restored health and collision. Both roots damage Connor,
who survives. The isolated route passed 1/1 in 53.73 seconds and did
not change the GOG Options.cs file. It does not prove an earned campaign
approach or physical mouse targeting. No manual gameplay test was run;
M5 remains approximately 65%.

## 2026-11-16 M5 original projectile hit queue

The Q212 original-engine study establishes that Fire and Ice bolt
contact queues a targeted hit at current simulation time before the
bolt moves to the contact point, runs its `Die` hook and requests
deferred deletion. Rust now queues conventional projectile contact
through its existing attack-event service. The focused core test
confirms damage waits for service, and all 776 active core tests pass.
The GOG-data Fire and Ice impact route passed 1/1 in 72.98 seconds
after the queue change. Immune victims now receive their callback
after delivery of the zero-damage event; the final core rerun passes.
The viewer build and focused Weeper contact check also pass.
The original service order against removal and the first particle-tail
update is still unestablished. No manual gameplay test was run; M5
remains ~65%.

## 2026-11-16 M5 isolated Dragon Flame Sword fight

An unattended GOG-data IceWorld run now defeats both Dragon heads
through four camera-ray picks and real Flame Sword swing cues, with
enemy AI and Connor damage enabled at Easy combat level. Both heads die permanently,
the body enters Die and loads the post-fight box, and Connor takes
real head hits before surviving the fight. The camera rays picked both
heads through their hand-weapon collision type. The test passed 1/1 in
38.24 seconds. It supplies the sword after the regional start script
and names the aim targets, so physical mouse pixel input and an earned
campaign route remain open. The first diagnostic gave the sword before
startup, and IceWorld replaced it with a Long Sword; the corrected
timing passed. No manual gameplay test was run; M5 remains ~65%.

## 2026-11-16 M5 Dragon collision bounds

The IceWorld Dragon study resolved the original bounds lookup: the
body and both heads use their monster types to find three distinct
collision boxes. Connor can physically contact all three, select only
a head for a hand strike, and an incoming projectile can contact either
actor. A head's projectile-immunity bit makes that contact deal zero
damage. The unattended GOG-data Dragon load check now asserts all
three active collision shapes and masks; it passed 1/1 in 27.07
seconds. The exact winner for overlapping projectile shapes, earned
Flame Sword fight and original binary save continuation remain open.
No manual gameplay test was run; M5 remains approximately 65%.

## 2026-11-16 M5 earned Henchman route

An unattended route from a previously earned Windmill save now passes
through Henchman with normal AI and damage. The first supplied save
lacked the shield and mushrooms; a properly supplied save reached the
test but exclusive fullscreen failed on the current display. Windowed
presentation and update-based test limits let the rerun pass 1/1 in
92.26 seconds. Four Small Axe `Do` hits killed Henchman once, his Die
script opened the west yard, and a fresh process saved WestYard after
the guard. This checks a scripted big-swing tactic, not all Henchman
combat or the full campaign. No manual gameplay test was run; M5
remains approximately 65%.

## 2026-11-16 M5 earned windmill route regression

The automated wizard-checkpoint-to-windmill route again passes with
ordinary AI and damage. A frame-count limit ended a first run at game
update 438, before its scheduled saves. The helper now stops by game
update; the rerun passed 1/1 in 112.13 seconds. It reached the archer
at update 1077, logged Fists hits and death, collected the Small Axe,
saved Windmill at update 1380 and checked a fresh-process reload.
This run reused an already earned Wizard slot. No manual gameplay test
was run. M5 remains approximately 65%.

## 2026-11-16 M5 Mandragor alarm distance sample

The tree's alarm now reads a stored 3D Connor distance. Each in-range
monster refreshes its sample before its own state update; the initial
value is 1,000,000 units, so a teammate's alarm before the tree's first
update leaves its target point unchanged. Rust checkpoints retain the
sample, and older checkpoints use the initial value. The focused
prior-sample check and 775 active core tests pass. Unattended GOG-data
Swamp tree alarm and team-root-rise routes pass. Exact original
movement-notice timing, cross-actor notification order and binary save
continuation remain open. No manual gameplay test was run; M5 is still
approximately 65%.

## 2026-11-16 M5 Swamp Mandragor tree standing AI

The 11 trees now keep the shared monster AI that their class inherits.
The special tree alarm has no random reaction delay and copies Connor's
position only when the tree has a team and Connor is within its alarm
radius. Shipped trees remain stationary: they can turn and play Attack,
but the animation has no `Do` cue to deal hand damage. An unattended
original-data Swamp route passed and logged `mand3t` activating,
alarming, turning, attacking and rotating its linked roots. A team
alarm now also queues the original Unborn-to-Wait birth event for each
root. Focused original-data rise and root `Do` attack/rebirth checks
pass. Seven of eight serial release Mandragor routes passed; the
release checkpoint route never opened its automated Save menu, but the
same route passed alone in the debug build, including fresh-process
rebirth. The core suite passed 774 active tests. The original's
stored-distance phase in team alerts, within-update root notifications
and binary save continuation remain open. No manual
gameplay or original-executable comparison was run. M5 remains ~65%.

## 2026-11-16 M5 IceWorld Dragon shared fighter state

The Dragon body now retains its original fighter statistics and shared
monster AI. A scripted 5,000-point hit reached it but 100 protection
kept health at 300; its hit bookkeeping ran. The second permanent head
now enters the body's shared Die state, setting health to zero and
running the ordinary entry checks. The body-specific finalizer keeps
the final pose and box; it does not award the body's listed 50,000 XP
or create a separate corpse, as the original-engine study confirms.
Six focused core checks and three unattended GOG-data Dragon checks
passed. The first core reruns failed on literal `Die`/`die` assertions;
case-insensitive assertions passed. Exact physical contacts, an earned
body attack, and original binary save ordering remain open. No manual
gameplay or original-executable comparison was run. M5 remains ~65%.

## 2026-11-16 M5 IceWorld Dragon body death callback

After the second permanent head defeat, the post-fight box still loads
before the body finishes dying. At the end of that movement, the body
now receives `dragwall.cs` and runs its `Init`, matching the original
engine study. A focused core check passed 1/1, and both unattended
GOG-data Dragon routes passed 2/2, including a restored first-head
defeat. The initial focused run failed because the synthetic body was
outside active range; the corrected fixture passed. Physical contact
details, ordinary body hit bookkeeping and original binary save order
remain open. No manual gameplay or original-executable comparison was
run. M5 remains about 65%.

## 2026-11-16 M5 ranged retreat and due-shot priority

The original-engine study found that each monster has its own 15-update
phase for sight and ordinary retreat checks. A forced retreat bypasses
that phase and the normal distance and chase-radius gates. Retreat wins
when a shot is due on the same update, and it needs no current sight.
The Rust controller now follows those rules. Focused core checks cover
continuation of a forced zero-radius retreat. The full core release
suite passes 773 active tests, and the unattended original-data Swamp
slime shot/retreat/leash route still passes. The
previous focused test first failed because it expected forced retreat
to wait for global update 15; its expectation was corrected. Exact
original off/dying update gates and binary save continuation of the
counter remain unverified. No manual gameplay or original-executable
comparison was run. M5 remains about 65%.

## 2026-11-16 M5 enemy alarm battle cries

Enemies now use the original keyed alarm line once or, when eligible,
select a built-in cry from the studied skeleton, orc, dwarf and
henchman ranges. Both paths respect the shared combat speech limit.
The GOG monster type check passed, as did the full core (771 active)
and data (159 active) release suites. An unattended Dead City run
queued skeleton5's built-in line, started its original voice, and
blocked two teammates during the three-second limit. The first data
check looked for the type in a character file rather than the monster
list and failed; the corrected check passed. A first live run drew no
cry by chance, and a second location entered a scripted scene; the
controlled group route passed. Exact original RNG order, native save
continuation and unusual overlapping speech remain open. No manual
gameplay or original-executable comparison was run. M5 remains ~65%.

## 2026-11-16 M5 unseen-hit enemy surprise lines

Surviving hits on enemies with authored `Surprise` lines now use the
last sight result, choose one original line with the studied weighting,
and share a 20-second speech limit. The six Dead City skeleton files
passed the GOG parser check. The unattended Windows route hit
`skeleton1` at update 39, before its update-45 sight sample, then
started its original voice line and caption. The core and data release
suites passed. An initial Windows fixture clicked while Connor was
still drawing the axe, so no hit occurred; the corrected fixture passed.
The separate unkeyed alarm cry (Q213), unusual overlapping speech and
native save continuation remain open. The same-process disk-load carry
path compiled but was not exercised by an automated slot scenario.
No manual gameplay test or original-executable comparison was run.
M5 remains about 65%.

## 2026-11-16 M5 settled weapon save and reload matrix

An unattended Windows matrix saved and restored each of the 22 real
weapon banks from the installed GOG `Connor.kq` in a fresh process.
Every case retained its ready item, hand or ranged mode and mapped
movement bank, and no fresh weapon switch started on load. The release
test passed 1/1 in 572.45 seconds; GOG `Options.cs` bytes were unchanged.
An initial count included the `NoRanged` placeholder and failed; the
matrix now excludes it. This checks settled equipment, not every
mid-animation save or the original executable's appearance. No manual
gameplay test was run. M5 remains about 65%.

## 2026-11-16 M5 Fire and Ice projectile trails

The original Fire and Ice projectile files' `emitter` references now
reach live Rust bolts and disk records. The viewer prepares the shipped
particle models and creates a separate effect for each elemental bolt,
including a bolt that hits in its launch update. While a bolt flies,
the effect follows its position and turn. After removal, its existing
particles finish and the effect disappears. No texture assets changed.

The unattended GOG-data Fire/Ice attack and Fire range tests passed
2/2 in 34.81 seconds. The range run compared the bolt and effect
positions at update 90 and checked the dying tail. The enemy Fire/Ice
attack regression passed 1/1 in 26.65 seconds, and the live-bolt disk
record check passed 1/1. The earlier attack fixture stopped after 130
rendered frames before the shot cue; changing it to 180 game updates
made the attack route complete. The original executable's in-flight
emitter save state and precise impact/removal order remain open in Q212. These
are controlled Rust checks, not original-executable comparisons. No
manual gameplay test was run. M5 remains about 65%.

## 2026-11-16 M5 first-person weapon put-away matrix

An unattended original-data Windows matrix now covers Alt put-away for
all 13 hand weapons and nine ranged weapons, including the Azriel
Hammer. All 22 cases used their first-person movement bank and returned
to the base list: Fists played `undraw`; other items played `away` then
base `out`. The release test passed 1/1 in 313.76 seconds, and GOG
`Options.cs` bytes were unchanged. This checks the put-away path, not
all movement variants or original-runtime visual timing. No manual
gameplay test was run; M5 remains about 65%.

## 2026-11-16 M5 first-person Azriel Hammer throw

The first-person Hammer throw now starts without turning Connor, as
specified by the original behavior study. An unattended GOG-data
Dead City test passed 1/1: his heading stayed fixed through the throw,
the Hammer hit once, returned and was caught. The existing third-person
hit/return/save test also passed 1/1 after its rendered-frame cutoff was
changed to a game-update cutoff; the earlier fixture ended at update 5
before the throw. The GOG `Options.cs` bytes were unchanged by the new
test. No manual test or original-executable comparison was run. Other
Hammer save cases and campaign fights remain; M5 is still about 65%.

## 2026-11-16 M5 first-person weapon attack matrix

An unattended original-data Windows matrix now checks all 13 hand
weapons and eight conventional bows/crossbows in first person. Each
uses its mapped movement list and lands one attack or authored
projectile with the expected damage kind. The grouped test passed
1/1 across 21 fresh-process cases in 302.61 s; the GOG `Options.cs`
bytes were unchanged. The first attempt pressed F2 while Mace's `out`
still held input, and the second omitted the Fists pickup after the
Dead City start script equipped Small Axe. Both were test-fixture
errors, corrected before the passing run. The Azriel Hammer's special
throw route has a separate check; other weapon movements and full
campaign fights remain.
No manual gameplay or original-executable comparison was run. M5
remains about 65%.

## 2026-11-16 M5 outgoing elemental enemy attack regression

An unattended original-data Windows test now covers the Barren Flame
Bow dwarf's Fire arrow and IceWorld Orc Bow guard's Ice bolt without god
mode. Both lower Connor's health; a separate Barren arrow stops at a
building without hitting him. The IceWorld run reaches Connor's
`dropweapon` and `icedie` sequence once. The test passed 1/1 in 26.42 s;
the GOG `Options.cs` bytes were unchanged. This is Rust encounter
coverage, not an original-executable comparison or complete campaign
combat. No manual gameplay test was run. M5 remains about 65%.

## 2026-11-16 M5 Temple 4 Lucreto fire effect

The original altar script's `loadKQ lucfire.kq` can now start a Rust
particle effect on Lucreto's animated `Box01` part. An explicit delete
removes it, a later same-name load restarts it, and loss of Lucreto lets
the existing particles expire. The effect's original model and particle
count are unchanged. The GOG-data loader test passes for both a new
world and a saved runtime copy. Three unattended Windows routes passed;
the moving route logged different part positions from animation frames
6 through 51, and the target-loss route removed the effect at update 75.

The read-only engine study now confirms that explicit deletion hides
all particles immediately and destroys them after the script event;
the next Cue creates a fresh emitter. These are controlled Rust checks,
not the entire altar script, a disk save/reload run, or comparison
against the original executable. Q215 retains the altar save and live
particle restoration questions. No manual gameplay test was run. The
GOG install was read only. M5 remains approximately 65%.

## 2026-11-16 M5 Dragon save continuation and surprise-line audit

An unattended two-process IceWorld test now saves after one permanent Dragon
head defeat, verifies the Flame Sword and still-living body in the disk slot,
restores in a fresh process, defeats the other head and reaches the body's
death, original box and post-fight speech. The final test passes 1/1 in
82.63 seconds. This is a controlled Rust checkpoint, not an earned fight or
comparison with an original game save. No manual gameplay test was run; the
GOG installation was read only.

A read-only scan of 176 world/character-file pairs found `Surprise` lines in
six Dead City files and nowhere else in that set. `fighting.md` states the
unseen-hit trigger and 20-second shared limit, but leaves selection and
speech scheduling unspecified. Q214 now records the missing original rule;
the Rust surprise response is still unimplemented. M5 remains about 65%.

## 2026-11-16 M5 Dragon two-head finish

When both IceWorld heads are permanently defeated, the Dragon body now starts
its authored death movement, the installed `dragdbox.kq` appears, and both
heads and `dragwall` are removed. A core test restores the first permanent
head before defeating the second; a temporary defeat leaves the body alive.
The unattended IceWorld test confirms the body movement, box drawing and
collision, and the post-fight `dragwall.cs` speech after placing Connor beside
the box. Core passes 766 active tests, data 159 active, viewer compilation
passes, and the original-data Dragon test passes 1/1. The first box-click
attempt was out of reach because Connor stood below its authored height; the
fixture now moves him beside it. No manual gameplay test or original-executable
comparison was run. The exact original body-finalizer schedule and independent
body damage remain open under Q210; M5 remains approximately 65%.

## 2026-11-16 M5 Dragon fire follows both animated heads

The IceWorld Dragon heads now start their authored `draglfir.kq` and
`dragrfir.kq` emitters when `attack2` begins. Each uses the unchanged
`flame.kqs` model and follows the moving `fire` part of its head. When
the attack or part ends, its particles finish their current lives and
the emitter is removed. The original-data route shows both effects
within the near draw group, with 56 and 63 drawable particles at update
35, then records their clean removal. Startup emitters remain separate.

Core passes 764 active tests and data 159 active. The installed GOG
fire-file check and unattended IceWorld attack check each pass 1/1.
The GOG installation was read only; no manual gameplay test or original
executable comparison was run. The later Rust save check above restores
fresh effects; original saved particle ages remain unknown. M5 remains
approximately 65%.

## 2026-11-15 M5 Dragon head bite and fire attacks

Both IceWorld heads now take part in ordinary sight and team alarm,
remain stationary under their authored chase mode, and choose bite or
fire attacks. Their `Do` cues use separate three-dimensional ranges
and send Normal or Fire damage without an extra facing test. The
unattended original-data attack route passes 1/1 for both movement
kinds on both heads and a reborn head rejoins; focused core passes 3/3, full core 762 active,
data 158 active, and the GOG head-data check 1/1. The fire emitter's
visual effect, two-head body/wall transition, and saved live attacks
remain open. The existing defeat route also passes 1/1.
No manual gameplay test was run; the GOG copy was read only. M5 remains
about 65%.

## 2026-11-15 M5 earned Fists and Small Axe route

The unattended original-data wizard-to-windmill route now passes 1/1
with ordinary enemy AI and damage. Connor's Fists `Do` hit defeats the
windmill archer; he pushes the bale, collects the Small Axe, saves,
relaunches, and saves again with the bale and axe positions retained.
The test also verifies help popups are acknowledged without overriding
question dialogs. Its replay exposed and fixed a combat save bug: a
post-load hit used the continuing world clock for Connor's local ouch
timer, making the hit checkpoint invalid. Core passes 761 active tests;
no manual gameplay test was run and the GOG copy was read only. M5
remains about 65% because later encounters and combat rules are open.

## 2026-11-15 M5 Dragon head defeat and rebirth

The follow-up original-engine study in `docs/behaviour/dragon.md`
establishes inherited Connor sight/alarm targeting, stationary
`none` chase, a nominal 25% bite/75% fire attack choice, and the
permanent-death gate: Connor must be in melee mode with Flame Sword
equipped at head death entry. Body contact, frame-exact callbacks,
mask-zero collision and original disk-load ordering remain Q210.

Both IceWorld heads now load their authored 600-health stats and
three-second rebirth pause. A lethal hit takes a head out of collision;
without Connor's melee mode and Flame Sword hand slot it plays `lopt`
and rebirths at full health, while with both it plays `synge` and stays permanently
defeated. The unattended original-data route passes both console-driven
outcomes 1/1 after the melee/slot correction, and a focused Rust checkpoint roundtrip preserves a
waiting timer. Core passes 761 active tests, data 158. Automatic Dragon
attacks, Fire/Bite cue damage, the two-head body/wall transition, and a
fresh-process saved encounter remain open. No manual gameplay test was
run; the GOG installation was read only. M5 remains about 65%.

## 2026-11-15 M5 IceWorld Dragon visual actors

The Dragon body and both heads now load as separate animated characters
with their authored IceWorld model families and positions. An unattended
GOG-data check passes 1/1 for all three actors; the data library passes
158 active tests. Generic AI and combat are intentionally off for this
visual step. Head bite/fire attacks, temporary rebirth, permanent Flame
Sword defeat, body completion and saved continuation remain open. No
manual gameplay test was run, and the GOG installation was read only.
M5 remains about 65%.

## 2026-11-15 M5 Fists combat evidence; windmill route open

An unattended original-data Daventry run from an earned wizard slot
reached the windmill archer with ordinary AI and damage. The current
fight log records four `confists.anm/attack2` `Do` hits and the archer's
Normal death at update 1030. This verifies Fists contact and damage in
that encounter. The larger earned-axe route did not pass: attempts met
a host fullscreen refusal, an outdated help-deadline assertion, then
unacknowledged help cases 140 and 137. The test-harness experiments
were restored; no code or original game data changed. Axe pickup,
saved return and first-person Fists remain open. No manual gameplay
test was run. M5 remains about 65%.

## 2026-11-15 M5 Mandragor root proximity move

The linked Swamp roots now read their original 700-unit proximity radius
and 800-unit push distance. A tree move or root rebirth checks Connor's
horizontal distance and Special state, then sends an absolute move event
through Connor's normal mover and requests `reactback`. The helper does
not directly change health. Three focused proximity checks and the
existing two root checks pass; the unattended original-data Swamp route
passes 1/1 in 22.05 s with the corrected animation loader and records
Connor's requested move from (161000, 140100) to (160204, 140520).
The installed Connor movement
lists include `reactback`; the viewer now loads it from the active
normal, weapon or first-person list, and the Swamp route plays it.
The event is queued in the root's update and applied by the viewer on
the following update; the
original immediate ordering is still open. Wall/terrain outcomes, other
notification triggers, and original binary save continuation remain
open. Core passes 759 active tests, data 158 and viewer 64. The
generic Special missing-name fallback to movement zero is also open.
The final grouped Mandragor Windows checks pass 7/7 in 298.41 s.
No manual gameplay test was run; the GOG installation was read only.
M5 remains about 65%.

## 2026-11-15 M5 ordinary hand-weapon matrix

Ten installed hand weapons beyond the separately checked Small Axe and
Flame Sword now pass one grouped original-data Dead City check: Dagger,
Broad Sword, Mace, Lake Sword, Skeleton King Sword, Battle Axe, War
Hammer, Pike, Long Sword and Temple Sword. Each used its authored
animation, landed one `Do` contact on an original Skeleton and applied
one Normal hit. The unattended matrix passes 1/1 in 400.02 s. This
checks shared dispatch, not every damage amount, first-person
attack or earned campaign route. The GOG install was read only and no
manual gameplay test was run. M5 remains about 65%.

## 2026-11-15 M5 Mandragor tree-death overlap

An unattended original-data Swamp run killed `mand3r` and then its tree
while that root waited to rebirth. The tree's Die transition detached
both roots. The left root died permanently; the down right root finished
its pending `birth` and then entered permanent Die. Both were removed.
The tree awarded 20,000 experience and left `mt_dead.kqs`. The focused
Windows check passes 1/1 in 36.74 s. This verifies the Rust route with
installed GOG data, without a manual gameplay test or original-runtime
comparison. The GOG installation was read only. M5 remains about 65%.

## 2026-11-15 M5 Mandragor root combat and rebirth

The Swamp roots now use their authored combat stats and shared attack
cue. In an unattended original-data route, `mand3r` hit Connor for hand
damage 15. Lethal hits made both roots non-solid; the right root waited
four seconds and the left five after `die`, then each played `birth`,
regained health 250 and restored collision `0x4042/0x201F`. No root
corpse was made. A fresh-process disk slot saved `mand3r` while down
and restored its remaining timer, health, collision and its tree's
down-root count. Focused checks cover tree death during rebirth. Core
passes 756 active tests and data passes 158; the grouped Mandragor
Windows check passes 5/5 in 250.34 s. The original binary's exact save-load listener
sequence, tree attack effect and root proximity push remain open.
No manual gameplay test was run; the GOG installation was read only.
M5 remains about 65%.

## 2026-11-15 M5 Mandragor tree death

All 11 Swamp trees now load their authored combat stats. A tree hit by
Normal, Projectile, Fire or Ice damage uses its death movement and leaves the same
`mt_dead.kqs` corpse while awarding experience once; its specialized
finalizer does not call the ordinary monster Die-script helper. A focused
four-kind Rust check passes, the original-data Swamp fire-death check
passes, the grouped Mandragor Windows checks pass 3/3, and the core suite
passes 753 active tests. The first fire probe crashed on an active-list
assumption about attack AI; a guard fixed it and the rerun passed.
Tree attack decisions, root combat/rebirth, and saved continuation remain
open. This was automated Rust verification, without manual gameplay or
an original-runtime comparison; the GOG installation was read only.
M5 remains about 65%.

## 2026-11-15 M5 Mandragor root attachment and birth

The 22 authored Swamp roots now load as animated characters beside
their 11 trees. Each uses its tree's position and turn to place its
right/left offset, while keeping its own orientation world aligned
when the tree moves. A scripted quarter-turn moved `mand3r/l` to
their expected positions; a stationary tree no longer resets their
turns each update. The inherited rise path made `mand3r` visible and
solid with collision type `0x4042` and mask `0x281F`, turning gravity
on. The ignored original-data Windows check passes 2/2 in 34.23 s;
the focused pose check passes 1/1, and core/data suites pass 752/158
active tests. Specialized hits, root rebirth, tree death and save
continuation remain unimplemented; this is not a complete encounter.
No manual gameplay was run and the GOG installation was read only.
M5 remains about 65%.

## 2026-11-15 M5 ordinary ranged item matrix

An unattended original-data Windows matrix now passes all five ordinary
player bows and crossbows beyond the already checked Small Crossbow:
`SmCpndCBow`, `ShortBow`, `LongBow`, `CrossBow` and `CpndCrossbow`. Each
launches its authored projectile, contacts one original Dead City
skeleton and applies one Projectile hit. The grouped test passes 1/1 in
224.38 s. Its first assertion expected the wrong `Normal` label; the
logged hit was correctly `Projectile`, and no production code changed.
This checks shared dispatch, not every aim/save/moving-shot or campaign
route. No manual gameplay was run, and the GOG install was read only.
M5 remains about 65%.

## 2026-11-15 M5 Swamp Mandragor tree visual load

The 11 installed Swamp `KQMandragorTree` actors now load their authored
animation lists and draw as characters instead of plain markers. In an
unattended route, `mand3t` draws `mt_stop.kqs`; its linked `mand3r/l`
roots remain markers while Q209's pose and combat rules are studied.
The ignored Windows `mandragor_tree_load` test passes 1/1 in 21.72 s;
the data library suite passes 158 active tests, 0 failures, 5 ignored.
No manual gameplay or original-executable comparison was performed for
this implementation. M5 remains about 65%: the family is not yet
combat-complete, and the GOG installation was read only.

## 2026-11-15 M5 authored alarm speech for Swamp Witch

Characters with explicit `Alarm…` keys now queue their authored line run
on first alarm, including alarms spread from teammates or a hit. The two
installed GOG key sets (Swamp Witch and Dead City SKEL3) pass a data
check; a synthetic check covers one queue and older AI snapshots. The
unattended Swamp route passes 1/1: at update 15 the Witch starts its
first line, and Connor's reply starts at update 36. The full core suite
passes 751 active tests, 0 failures, 26 ignored; the data suite passes
158 active tests, 0 failures, 5 ignored. The GOG install was read only.
Random battle cries without keys remain open in Q213. This is not an
original-executable comparison or manual gameplay test. M5 remains
about 65%; specialized actors and other combat routes are still open.

## 2026-11-15 M5 enemy flinch pause boundary corrected

The shared hit path no longer starts a second flinch at exactly the
previous flinch's pause deadline. Damage still applies; one 15 Hz update
later the reaction can start. A four-case synthetic check covers the
ordinary 2 s pause and the Tower Skeleton's 1.2 s moving-stagger pause.
`cargo test --locked -p kq8-core --lib -- --quiet` passes 750 active
tests, 0 failures, 26 ignored. This is a rule-based Rust check, not an
original-runtime comparison or manual gameplay test. M5 remains about
65%; other weapon and enemy families, specialized bosses and campaign
encounters remain open.

## 2026-11-15 M5 Flame Sword Fire death in original-data route

An unattended GOG-data Dead City check passes 1/1. Connor uses
`confswd.anm/attack` to hit `skeleton2` once with Fire damage; the
original `firedie` movement finishes and the skeleton leaves no corpse.
With `KQ8_GAME_DIR` set, `cargo test --locked -p kq8-viewer --test
flame_sword_death -- --ignored --nocapture` passes in 35.98 s. The initial
probe and the permanent check both passed. Q212 asks the study session to
establish the separate projectile-attached fire/ice emitter lifecycle; that
effect was not implemented or visually tested. This is an isolated combat
route, not a full earned encounter or original-executable comparison. No
manual gameplay was run; M5 remains about 65%.

## 2026-11-15 M5 original-data Flame Bow and Ice Crossbow routes

An unattended two-case Windows check passes 1/1 using the installed GOG
weapon and Dead City monster data. Flame Bow launches `Prfarrow.kq` as
Fire, kills `skeleton2` with `firedie` and leaves no corpse. Ice Crossbow
launches `PRicycle.kq` as Ice, kills `skeleton1` with `icedie` and leaves
`skmided.kqs`. Both projectiles use their data's 6,000-unit/s speed and
12,000-unit range. Dead City's start script replaced an initial `--item`
Flame Bow during the first probe; the check now gives each weapon after
the start script. With `KQ8_GAME_DIR` set, `cargo test --locked -p
kq8-viewer --test elemental_ranged_death -- --ignored --nocapture` passes
1/1 in 70.14 s. This is isolated original-data coverage, not an earned
campaign encounter, emitter visual check or original-executable comparison.
No manual testing was run. M5 remains about 65%.

## 2026-11-15 M5 Swamp slime retreat in original-data route

The installed `Swamp/kq/monsters.kq` places `slime1`–`slime13`; the
earlier Gnome label in project notes and the last user update was wrong.
An unattended windowed GOG-data route near `slime1` now passes 1/1: it
fires a `Prslime.kq` bolt, retreats from Connor inside its 2,000-unit
too-close distance, stops beyond 15,000, then gives up beyond its
6,000-unit chase radius. The ordered integration test uses 120 world
updates and leaves the GOG `Options.cs` unchanged. A first probe failed
at presentation because the remote display lacks exclusive 640×480;
`--windowed` then passed twice, followed by the permanent test twice.
This is an isolated original-data route, not the earned campaign
encounter or an original-executable comparison. No manual gameplay was
run. Q211's shot/retreat same-update priority remains open; M5 remains
about 65%.

## 2026-11-15 M5 ranged enemies keep their distance

Ranged characters with a chase radius now use their saved `mustFlee`
state and the original `likelyToFlee`, `tooClose` and `farEnough` values
to run away from Connor and stop at the authored distance. The rule 37
synthetic matrix passes forced and chance starts, cooldown tick, custom
distance, guard exclusion, stop and save-field compatibility. Read-only
GOG data confirms Swamp slimes have this behavior (reach 5,000, ratios
0.4/3.0 and `likelyToFlee` 0.75). The full core suite passes 749 active
tests, 0 failures, 26 ignored. Q211 remains open on shot/retreat priority
when both are due on one update; a full Swamp encounter and manual
gameplay were not tested. M5 remains about 65%.

## 2026-11-15 M5 unboxed returning-character hit

An unboxed character returning home now applies its hand damage directly
when Connor is visible, in reach and its attack is due. It keeps heading
home, uses a Normal hit, and waits its `attackDelay` before another hit.
The focused synthetic check passes 1/1, contrasting the boxed character's
ordinary chase; the full core suite passes 748 active tests, 0 failures,
26 ignored. No original-data encounter or manual gameplay was run. M5
remains about 65%; the other weapon, enemy and boss families remain open.

## 2026-11-15 Core regression suite restored

The last core failure came from a trap Lookup notice written to the
general log after Init. It now goes to the trap log with the other trap
activity. The assertion prints any future general-log leak. `cargo test
--locked -p kq8-core --lib -- --quiet` passes: 747 passed, 0 failed,
26 ignored. Trap behavior and game files were not changed; no manual
gameplay test was run. This restores the core gate for further M5 work.

## 2026-11-15 M5 specialized actor study gates identified

The read-only original-data audit found 11 Swamp Mandragor tree/root
triplets and IceWorld's Dragon body plus two heads. The files have
specialized classes absent from the Rust character loader; the
`character-verify` "not a character" label describes its current parser,
not a bad GOG asset. Questions Q209–Q210 now request the original
creation, combat, death and save rules before implementation. No boss
behavior was guessed, no game files were changed, and no manual testing
was performed. M5 remains about 65% and these families remain open.

## 2026-11-15 M5 combat tutorial checks corrected

Two long-standing combat tests expected obsolete tutorial log text. They
now check the scheduled empty-hands hit notice and consumed first-hit bit,
and the first-kill event queued on ordinary death entry with its consumed
bit. Both focused tests pass 1/1. The full core suite improves from 744
passed/3 failed to 746 passed/1 failed; the remaining failure is the
separate trap-log test `a_trap_gets_init_on_and_off_with_its_name_and_connors`.
Production behavior and game data were not changed, and no manual testing
was performed. M5 remains about 65%; this restores trustworthy combat
regression coverage rather than closing an enemy or weapon family.

## 2026-11-15 M5 monster walk-slope limit applied

`KQMonster::walkSlope` now changes the character mover's walkable landing
and ground checks. The default is still 0.8; a 90-degree setting accepts
a synthetic steep surface. The focused checks pass 2/2, the mover group
passes 46/46, and `cargo check --locked -p kq8-viewer` passes in 2m09s.
The full core suite reports 744 passed and three failed. A separate clean
worktree at published `21448a8` reports the same three failures (742
passed before the two new checks), so this patch did not introduce them:
`a_character_dies_then_gives_experience_a_corpse_and_goes`,
`a_trap_gets_init_on_and_off_with_its_name_and_connors`, and
`its_swings_hurt_connor_until_he_dies`. No original-data native monster
route or manual gameplay was run for this change. M5 remains about 65%;
specialized bosses, other weapon/enemy families and integrated encounters
remain open.

## 2026-11-15 M5 post-impact Weeper drain regression restored

The existing three-process Weeper drain test now runs windowed and removes
only the two Dead City intro traps' Connor collision bits before its
teleport. It passes 1/1 in 135.27s: a pulse-4 save resumes pulses 5–12,
ends once, restores the beam links and sound loop, and retains the older
slot's animation-restart behavior. The assertions and production code did
not change. Exact command: `cargo test -p kq8-viewer --test
weeper_drain_checkpoint -- --ignored --nocapture` with `KQ8_GAME_DIR` set
to the GOG install. No manual testing. M5 remains approximately 65%.

## 2026-11-15 M5 Hammer hit, return and menu lock

An original-data Dead City Windows check now exercises Azriel's Hammer
against `skeleton1`. It hits once (Skeleton health 60 to 23), turns back
on contact, returns to Connor and completes `catch` at update 76. The
menu is blocked at update 63 while `handsOff` is active; a save at update
80 succeeds with the Hammer ready, one shot counted and no live projectile.
The focused check passes 1/1 in 34.54s. The earlier idea of saving during
flight was dropped because the game's throw controller prevents opening
the menu then. Exact command and limits: `docs/hammer-hit-return.md`. AI
was disabled for the target; no production code or game assets changed,
and no manual testing was performed. M5 remains approximately 65%.

## 2026-11-15 M5 Weeper flight continues through a disk save

The installed Dead City Weeper now has a three-process automated checkpoint.
Slot 1 holds `bolt1` at flight update 2 before impact. A fresh process loads
it, creates eight drain links at collision, applies exactly twelve health
pulses and one drain end, and saves Connor at 68 health. Its final combat
state matches an uninterrupted route at the same world update. The check
passes 1/1 in 122.81s. The first test run failed on a `3.0` versus `3`
JSON assertion; the corrected assertion passed. Exact command and limits:
`docs/weeper-flight-checkpoint.md`. This verifies Rust continuation with
original game data, not the original executable's save behavior or a full
campaign fight. No production code or game assets changed; no manual testing.
M5 remains approximately 65%; other projectile/weapon families, bosses and
integrated encounters remain open.

## 2026-11-15 M5 Rock flight survives a fresh-process save

The original-data Daventry Rock route now has a three-process automated
checkpoint. At update 61, slot 1 holds one live `rock1` at flight update 2
with its authored arc and falling phase. A fresh process resumes flight
updates 3–6 and runs `rockHit.cs` once. Its final Rock item records, one
shot, empty projectile list and next item counter match an uninterrupted
run from the same input. The separate original-data throw/recovery check also
passes in 54.33s; the new checkpoint passes in 111.72s. Exact commands are
in `docs/rock-projectile-recreation.md`. These are isolated Windows routes
with AI disabled and god mode on, not an earned campaign encounter or an
original-game runtime comparison. No manual testing was performed. M5
remains approximately 65%; hammer and Weeper flight saves, weapon/enemy
families, bosses and integrated fights remain open.

## 2026-11-15 M5 PreBirth visibility exception

The scripted Unborn fix now follows the loader's existing `PreBirth`
exception: that movement stays visible and keeps its eligible collider.
The focused zombie scenario passes both forms of the command after the
natural rise/sink cycle (1 passed). No native encounter or original-runtime
comparison was run for this follow-up. M5 remains approximately 65%.

## 2026-11-15 M5 scripted Unborn transition

`KQMonster::setState Unborn` now marks the actor underground when it enters
Birth. The existing live-visibility and collision paths therefore hide it and
remove its Connor collider. The focused core zombie scenario passes: it rises,
chases, sinks and rises again, then a scripted Unborn request removes its live
collider on the same update. Exact command: `cargo test -p kq8-core
a_zombie_rises_chases_and_sinks_back -- --nocapture` (1 passed). No native
Windows encounter or original-runtime comparison was performed for this
scripted transition. M5 remains approximately 65%; other weapon/enemy
families, bosses, exceptional damage and integrated campaign fights remain
open. No manual testing was performed.

## 2026-11-15 DX12 animated-geometry regression corrected

The shared Windows executable now passes the instance index explicitly
from the vertex entry point to the animation helper. A confirmed DX12
compiler issue otherwise selected another part's pose. The regression
uses the actual production shader functions/call: nine GPU pose readbacks
pass, and all three renderer checks pass in 0.29s. Release rebuild passes
in 1m42s. At identical saved Daventry state, the corrected default DX12
thumbnail matches Vulkan at 99.885% of pixels, versus about 32.5% before.

No visual inspection was performed; full-resolution raster identity,
full campaign and a separate opening-cutscene capture are not tested by
this correction. The first indirect-count hypothesis was rejected because
Bevy already bypasses it; its redundant setting change was removed.
Evidence, exact commands and limitations: docs/geometry-rendering-regression.md.
M4's menu/fullscreen evidence remains valid within its original scope;
M5/M6 remain paused. No original installation or player saves were modified.

## 2026-11-08 M4 complete — final production fullscreen check passes

M4 is **100% complete against its planned implementation and automated
acceptance checks**. M5/M6 remain paused at approximately 65%/28%; full
campaign and final original-game comparison are still unfinished.

Windows game Auto now uses DX12 with DirectComposition when no backend
override is supplied. Explicit API and environment choices are retained.
Native requests/restorations also require a fresh matching acquired frame
submitted for presentation; matching camera dimensions alone cannot accept
a mode. Exact physical fullscreen requirements are unchanged.

Final release build PASS in 2m47s. New grouped checks PASS 3/3 in 0.01s;
affected original-data frontend PASS 1/1 in 0.41s. With renderer environment
overrides absent, the final native route PASS in 3.68s (child route 3.23s):
actual Exclusive/window/monitor/camera 640x480 → 800x600 → 640x480 and
submitted frame epochs 1/2/3; repeated 800 is a no-op; Options/Main/Quit
finish normally; isolated Glide640 preferences and original Options bytes
are correct. No viewer remains and the desktop is restored to 2560x1440.
Evidence: `kq8-artifacts/live-display-native/1794119657462978500/` and
`kq8-artifacts/logs/m4-final-default-native.log`. Exact commands and all
earlier failures: docs/graphics-runtime-completion.md.

The Vulkan and DX12 HWND paths failed on this host and remain explicit
diagnostic overrides, not the production default. Failed Vulkan mismatch
restoration is recorded; Winit internal-panic recovery is not tested. This
does not claim original-driver pixel fidelity or GPU scanout verification.
No manual playtesting or repeated unrelated passing checks were performed.

## 2026-11-08 Connected-monitor fullscreen failure under investigation

M4 remains approximately 98%; M5/M6 remain paused. The hardware blocker is
removed: console session 2 now exposes DISPLAY2 with a connected VG27A and
both 640x480 and 800x600 modes. The first supported native run acknowledged
640, then its 180-frame fixture ended before the pending 800 request's
five-second deadline. The fixture now finishes through ordinary Quit/Yes,
retaining its 45-second parent deadline and all exact-mode assertions;
the fixture-only build passed in 1.96s.

The corrected bounded run FAILED in 11.89s. Startup acknowledged exact
640x480; the 800 request retained an Exclusive/800 mode token but actual
window and monitor dimensions returned to 2560x1440. Requested restoration
to 640 similarly retained a mode token without restoring actual dimensions,
and the viewer exited with a reported failure. No child remains; desktop
dimensions are 2560x1440. Evidence:
`kq8-artifacts/live-display-native/1794118345306277000/` and
`kq8-artifacts/logs/m4-fullscreen-completion-native.log`.

Changed-state diagnostics then built in 2m16s and failed in 12.07s
(`1794118605829582400`): actual800 is reached before the camera updates,
then actual desktop dimensions return as the renderer changes size. Focus
remains true and minimized false in each captured state. An existing DX12
override failed in 1.46s at initial swapchain creation with0x887A0001, before
any800 request (`1794118672782384000`); it is not a working alternative.
Locked Bevy overlaps old-frame rendering and new-frame native updates.
The single serial-render diagnostic is now building to isolate that overlap;
its result is not tested. No default backend, deadlines or acceptance
requirements were changed. No manual gameplay or visual inspection.

## 2026-11-08 Shared controller and list corrections pass

M4 is approximately 98%. Forced Choice cleanup, shared Talk exit and
camera aim, camera input reset, current-equipped list selection, Swap input
locks and duplicate-load prevention pass the grouped checks. The first build
failed on a private helper call; using its existing public wrapper corrected
that error. Shared release build: 2m41s. Core: 2/2 in 0.00s. Viewer: 7/7 in
1.31s. Evidence and commands: docs/controller-exit-completion.md. Retain the
first compile failure and earlier successful unrelated checks. No native
window or manual gameplay test was run. The bounded M4 audit found no further
concrete implementation family; original-size exclusive fullscreen on a
supported display remains the identified acceptance gate. M5/M6 remain paused
at approximately 65%/28%. M4 is not complete until its remaining gate passes.

After the final checks, read-only host enumeration at 2026-11-08 03:14 UTC
still shows RDP session 2, one attached DISPLAY193 and only 3600x2096 at
32 Hz in both normal and raw mode lists. Neither required original mode
is exposed. The same host condition has persisted across the preceding
goal turns; source work is now verified and only this external acceptance
gate remains. No identical native failure was rerun. Script coverage was
regenerated after the final build (45.98s). Completion requires the existing
unattended fullscreen harness in a session exposing 640x480 and 800x600;
no manual gameplay test is required.

## 2026-11-08 Weapon admission and TempleArmor matrices pass

Review follow-up is in progress and **not tested**: select view/list
mappings from the current mode and equipped item after repeated armor
changes, and deduplicate legacy/dynamic late bank loads. A's completed
study rejects the initial proposal to preserve an old drawn-item identity;
the current implementation is being corrected from that source evidence.
The results below describe
the initial batch. M4 remains at the last reported 95% until this correction
passes its affected checks.

M4 is approximately 95%. Shared release compilation passes in 4m04s;
the viewer group passes 9/9 in 5.70s. Core checks pass 8/8 across the
initial 7/8 run and one focused TempleArmor retry. Its fixture used an
instance where dropItem requires a type; correcting only the command gives
1/1 in 0.01s after a 1m11s rebuild. Retain the failure and the seven
unrepeated core successes. Evidence: docs/weapon-admission-completion.md.

Shared weapon admission, optional/raw requests, required-mode correction,
pending checkpoint payloads and TempleArmor's persistent animation mappings
are implemented with grouped checks. Ordinary forced Choice still needs
the source-proven exit cleanup for dedicated puzzle/climb/throw controllers
and the full Talk exit path. Static study is now ready in characters.md;
this is remaining M4 work, not deferred fidelity polish. Arbitrary reentrant
callback effects remain unestablished. Original-size exclusive fullscreen
still needs a display advertising the original modes; the current RDP host
does not. M5 remains approximately 65%, M6 approximately 28%; both paused.
These are scope estimates, not measured completion fractions or time estimates.
No manual or native gameplay run was performed for this batch.

## 2026-11-08 Weapon-assignment selection and checkpoints pass

M4 remains approximately 95%. The shared release build passes in 4m02s;
the grouped assignment lifecycle and affected legacy conversation-slot
check pass 2/2 in 0.04s. Held items clear once at actual ordinary assignment,
including delayed swaps and saved continuation. Internal list refreshes
retain selection. Evidence: docs/weapon-selection-completion.md. No manual
or native replay was run and unrelated passing checks were retained.

The bounded completion audit found another concrete inventory omission:
TempleArmor's animation-set change still logs "not done". The ordinary
loader does not supply that missing change. Separate A study has now
documented its persistent third-person mappings, immediate refresh and
unchanged first-person mappings in inventory.md8. Implementation is pending. Shared
weapon-controller admission, including scripted preparation and pending
Swap payloads, is the next implementation batch. Original-size exclusive
fullscreen remains blocked by the current RDP display's advertised modes;
no identical native attempt is planned. M5/M6 remain paused.

## 2026-11-08 Inventory, popup and client-edge checks pass

M4 is approximately 95%. The corrected shared build passes in 1m21s;
the selection clock matrix passes 1/1 and the new original-data inventory,
popup geometry and client top-bar matrices pass 3/3 in 0.12s. The popup
matrix checks 48 CPU renders across both resolutions and all popup kinds.
The first shared compile rejected an unnecessary private-field write in a
fixture; removing that line left production code unchanged. Preserve both
build logs and prior fixture failures. Successful checks were not repeated.
Evidence: docs/inventory-popup-completion.md.

The next implementation family is held-item clearing at the actual ordinary
weapon-swap assignment, with pending-origin save continuity. Source study also
distinguishes scripted mode requests from unconditional controller bypass;
that admission boundary must be audited rather than silently marked complete.
Original-size exclusive fullscreen acceptance remains open because the current
RDP display has no 640/800 modes. M5/M6 remain paused; no manual testing.

## 2026-11-08 Dialogue phase retry passes; inventory follow-up underway

M4 is approximately 93%. The corrected airborne phase matrix passes;
all 20 selected dialogue/core checks now pass across their initial run and
one focused retry, and all three viewer dispatch/save matrices pass.
The 19 initial core successes were not repeated. Core follow-up build:
1m12s; `m4-selection-core-build.log`.

The grouped follow-up run passes 3/4: the dialogue phase retry, original
equipment replacement placement, and its affected equipment regression.
The new selection/rope-lock matrix fails at its serialized speech-queue
assertion and is being diagnosed; keep the result in
`kq8-artifacts/logs/m4-selection-and-phase-core.log`. Do not rerun the
three successes without an affected change. Popup and client threshold
viewer checks await their shared build. The RDP fullscreen gate below
remains open; no native retry was made.

## 2026-11-08 Dialogue and graphics checks pass; fullscreen host gate open

M4 is approximately 92%. Shared release compilation passes in 3m56s
(`m4-final-admission-graphics-build.log`). The viewer group passes 11/11
in 0.76s, including three dialogue admission/save matrices, five graphics
policy matrices, the real frontend live/restart path, corrected original
Software palette restoration and Portal/help navigation sound. Log:
`kq8-artifacts/logs/m4-final-admission-graphics-viewer.log`.

Core checks pass 19/20 in 0.11s. The new phase fixture skipped the entire
flight but left Mover's constructor contact flag grounded; its two synthetic
airborne setups are corrected. Production code and assertions are unchanged.
Only that failed matrix awaits a focused retry; retain the 19 successes and
the initial failure in `m4-final-admission-core.log`.

The exclusive fullscreen native check failed in 1.26s before switching mode:
the current RDP session exposes only DISPLAY193, Microsoft Remote Display
Adapter, with 3600x2096 at 32Hz. There is no attached 640/800 target in this
session; raw-mode enumeration supplies no 640 mode either. No selection bug
is established, so do not repeat this launch or substitute borderless output
as evidence. The original-size fullscreen gate remains open. Evidence:
`kq8-artifacts/logs/m4-exclusive-display-native.log`,
`kq8-artifacts/live-display-native/1794101649164562000/` and the read-only
`kq8-artifacts/graphics-host-inventory.json`.

The next source group implements newly studied inventory-selection and
equipment-placement edges, fixed client top-bar thresholds and dynamic
Portal/help geometry. These follow-up changes are not tested yet. All game
installation data remains read-only; no manual testing was performed.

## 2026-11-08 Help, cursor/map and Graphics lifetime checked

M4 is approximately 91%. The corrected shared release build passes in
4m26s. Grouped core checks pass 13/13 in 0.01s; viewer checks pass 5/6
in 0.91s. Original tutorial clocks/receipt sources, cursor/map geometry,
Help/Main/Return behavior and retained Graphics focus/pointer handling
now have evidence in docs/help-cursor-lifecycle.md. Successful checks
will not be repeated without an affected change.

The remaining viewer failure was a fixture assumption: Daventry's
reserved palette colors equal Windows static colors, so an inequality
assertion was invalid. Correcting that assertion and its focused retry
are part of the active graphics-runtime batch. Preserve the failure in
`kq8-artifacts/logs/m4-help-map-surface-viewer.log`.

Talk admission's final completion guards and pending-save migration,
logical graphics profiles, live/restart routing and actual exclusive
fullscreen acceptance remain unverified. No manual or new native game
run was performed for the completed component batch. M5/M6 remain paused.

The current M4 audit also identifies a bounded inventory follow-up: the
new original study says Scroll clears selection before its speech gate;
Rock selection is refused in Tile, Tile3 and Scales (not Tile2); generic
selection clearing must not run the rope's separate put-back/view-unlock
action. Those rules are now in inventory.md but are not implemented by
this validated batch. Held-item lifetime, scripted equipment replacement
placement and native top-edge/popup coordinate questions remain under study.
Portal focus navigation lacked its original click cue; that narrow fix and
its shared help/prompt check are ready for the next build.

## 2026-11-08 Earlier shared batch preparation (superseded above)

M4 remains approximately 90%, based on the published verified HUD/focus
batch at c587049. The active worktree adds original tutorial receipt/stage
timing, one-slot conversation admission, cursor/map display coordinates,
Software surface palettes and retained Graphics screen/pointer handling.
These connected viewer changes are **not tested** yet and are not published.

The new Software data matrix passes 1/1 after a 10.71s build; two affected
hardware-palette checks pass 2/2. The first shared core/viewer test build
stopped at a private `Placement` import in a new fight test. That test-only
import is corrected; no second build has run. Retain
`kq8-artifacts/logs/m4-admission-help-surface-build.log` as the initial failure.
The palette logs are `m4-software-palette-data.log` and
`m4-software-palette-affected.log`.

Before retrying the shared build, the Talk owner is adding bounded Rust-save
continuity for the pending request and applying A's strong-request priority
and hammer/Wait completion clarifications. Other source owners are frozen.
The pending snapshot must preserve controller/gate context, distinguish a
new empty slot from legacy Asked saves, and avoid resurrecting replaced Talk.
This is Rust-format continuity, not proof of original save-queue equivalence.

Runtime graphics still needs an explicit logical compatibility profile,
active-device and fullscreen action routing, startup validation, accepted
restart persistence/exit and fullscreen acceptance. The Software palette
adapter alone does not identify the original active window device from a
saved fullscreen name. No original assets or installation settings changed;
no manual or new native game run was performed.

## 2026-11-08 M4 inventory and Graphics-focus families verified

M4 is approximately 90%. The shared release test build passes in 2m37s;
five core checks pass first attempt in 0.40s, and the original-data HUD
render/dispatch matrix passes first attempt in 0.05s. Armor/weapon identity,
count text, picture thresholds, observed blink phases and held-item category
selection now use the separated original study. Graphics focus, disabled
targets and keyboard activation pass the affected component checks.
See docs/inventory-hud-completion.md and docs/graphics-device-controls.md.

Next: integrate device controls and software palette behavior into the viewer,
replace per-update Talk retry with original request arbitration, and deliver
the remaining tutorial triggers. Those sources are being developed separately;
they are not included in the successful HUD/focus build. No new native or
manual test, and no successful pickup/film/credits route was repeated.

## 2026-11-08 M4 input, movie failures and F2 recovery verified

The active objective is M4 only, approximately 89%. Work is isolated in
`target/m4-completion`; unfinished loader changes in the original checkout
are preserved. Original-data Q200 check passes 1/1, six affected movement
checks pass 6/6, and the shared top-bar/movie-error matrices pass 2/2 first
attempt. One native 40-update F2 run proves transition/replay/held-run recovery;
its endpoint-distance assertion was corrected offline from retained logs,
with the original FAIL preserved and no native repeat. See
docs/f2-transition-completion.md, docs/interface-input-completion.md and
docs/movie-failure-completion.md.

The graphics device policy passes; its original-data UI/modal check passes
after correcting a fixture that expected placeholder warning text. Runtime
device inventory/action routing and software palette/backend parity remain
open. See docs/graphics-device-controls.md. The next source-backed families
are HUD item/count/blink selection and ordinary hand/category dispatch;
separated help/admission notes now clarify further shared interface gates.
No manual testing and no successful film/credits/campaign replays.

## 2026-11-07 Authored Rock behavior verified in core; loader work continues

The Rock asset/numeric/dispatch matrix passes in 0.13s after two fixture
corrections; the affected existing recovery and projectile-save tests
also pass. Full part transforms, original aim/range/arc/contact rules and
Die-time recovery replace the approximate trajectory. Viewer hooks compile;
its full away/throw/out runtime is not tested. Safe handling of undefined
original falling behavior and incompatible older in-flight arc snapshots
is explicit in docs/rock-projectile-recreation.md. Shared saved-world core,
trap contacts and actor constructors are published separately. The live
ordered asset provider/registration path is the current unfinished work.
No manual testing. Estimates: M4 about 88%, M5 about 65%, M6 about 28%.

## 2026-11-07 Pending trap contacts verified; actor recipes shared

The pending trap-name, silent contact attachment and elevator-command core
matrix passes 1/1 first attempt. Current script coverage now recognizes
both trap commands. The shared viewer build passes in 1m53s, and the three
affected actor-constructor original-data checks pass 3/3 in 4.22s. These
are component checks: the live ordered world loader, original elevator
consumers and production disk/regional integration remain unfinished.
Evidence: docs/saved-trap-contacts.md and docs/ordered-world-loading.md.
No manual or new native check. M4 about 88%, M5 about 64%, M6 about 28%.

## 2026-11-07 Shared saved-world core verified; ordered loader still open

Core clock, persistent event selection, saved/Init merge order, receiver
lifetimes, deferred listeners and chronological startup service pass 3/3.
The broader core run retained 705 successes; 13 failed fixtures were corrected
and pass 13/13 on their targeted retry. A further original study establishes
unconditional post-Init trap lookup posting with optional callback delivery;
the corrected existing matrix passes 2/2. No broad or native rerun was used.
Evidence: docs/saved-world-core.md. The production loader must still adopt
these phases at their original world/object lifecycle boundaries. This is
not full disk-save or regional-return parity. Current estimates remain
M4 about 88%, M5 about 64%, M6 about 28%.

## 2026-11-07 Live original resolution changes verified on Windows

The single unattended native resize flow passes first attempt, 1/1 in
6.16s. Real Window/camera acknowledgements confirm 800x600 revision1,
then 640x480 revision2; selecting 800 twice adds no request. The normal
Options/Main return succeeds, isolated preferences end at 640 and the
original Options.cs bytes are unchanged. No world loads in this check.
The grouped headless matrix already verifies loaded HUD, caption and
game-state retention, so it is not repeated. Evidence and commands:
docs/live-display-transitions.md. Original driver/profile selection,
software palette parity and broader M4 branches remain unfinished.
Estimates remain M4 about 88%, M5 about 64%, M6 about 28%.

## 2026-11-07 Tile pending effects complete; live display matrix passes

The tile batch now saves pending completion, reward, bridge, exit, music
and projectile-restoration effects independently of the active controller.
A grouped real Snapshot/production-dispatch matrix passes first attempt,
1/1 in 0.02s, including once-only dispatch and older slots. It reuses the
same viewer test executable as the live 640/800 presentation matrix,
which passes first attempt, 1/1 in 0.23s after a shared 1m58s build.
No prior core/data/material/native successes are repeated.

The display matrix covers controlled window/camera acknowledgement and
retained menus/HUD/captions/state; real Windows resize acceptance is not
yet tested. One bounded unattended resize flow is being prepared. Shared
clock/queue restoration, Portal refusal and last-carried-item activation
remain separate unfinished groups. Estimates: M4 about 88%, M5 about 64%,
M6 about 28%. These are rough engineering estimates, not code counts.

## 2026-11-07 Tile continuation checks and eastern portal prerequisite

The grouped Swamp/Barren data and material checks pass. Their unattended
Windows mid-jump save/restore fixtures also pass once: Swamp 24.32s and
Barren 22.84s. These isolated setups are not earned campaign completion.
Final audit found pending controller effects can be lost between the
controller and script updates; the ordered snapshot/dispatch fix is in
progress. Portal requests still need the shared state-refusal path.

The first earned skull/statue chapter attempt stops at the central
portal on update 238, before the bridge or statue. Original triptrp4.cs
shows the prerequisite that the route missed: pressure plate four must
remain occupied to enable portrap4/portrp4b. The earned save correctly
has FourOn=true with both masks zero. No engine mismatch is established
by that failure, and no quest flag or save has been changed. The attempt
is retained under earned-skull-statue-chapter/1794057001439. The next
route must first earn the held plate; it also encounters the known
last-carried-Rock lifecycle gap, now being audited as a shared item rule.

Study A's saved-world-events.md establishes the shared clock, selected
event queue, merge/order, receiver and deferred-listener rules. DESIGN
now specifies the disk and regional integration with the Q201 loader
work. Implementation and full save fidelity are not yet complete.
Current estimates: M4 about 86%, M5 about 63%, M6 about 27%.
No manual testing; successful earlier routes are not repeated.

## 2026-11-07 Ending edge study and eastern-chamber preparation

Study A confirms New's existing-game warning requires both a started
game and available gameplay, matching the retained-ending implementation.
Missing movie files return directly; existing-file Windows media errors
may acknowledge and have no universal clean-return guarantee. Rust's
bounded acknowledgement return remains a documented safeguard.

The offline collision-derived route clears the arrival props and two
running jumps clear the broken bridge's low lethal trap. Its last north-
bank waypoint cannot be reached because of terrain; a separate front-
of-statue approach from the reached far-bank position passes. No new
native campaign run has occurred. A diagnostic idle interval is added
for the statue's authored timed sequence, and the integrated earned
portal/bridge/skull/feather harness is prepared. The shared viewer test
compile caught its borrow error, now corrected. Native behavior remains
pending the shared production build; no prior river/well run is repeated.
Estimates remain M4 about 86%, M5 60%, M6 about 25%.

## 2026-11-07 Ending lifetime retained through movie and late credits score

The ending now disables gameplay while retaining Connor and the world.
Credits reads the live retained stats on its final card; exiting and
reopening credits does not make the completed game playable. Confirmed
New Game owns cleanup. A grouped headless original-data matrix passes
1/1 in 0.17 seconds after the shared viewer test build passes in 72s.
The initial unrelated renderer test compile error remains documented.
Missing-movie continuation is covered; the existing-file decoder/setup
failure and post-ending New Game warning predicate remain unverified.
No prior successful native/movie checks were replayed. Shared compilation
included pending tile work; this publication contains the isolated ending
change and its test fixture. [Evidence](docs/credits-completion.md)
Estimates: M4 about 86%, M5 60%, M6 about 25%. No manual testing.

## 2026-11-07 Eastern bridge approach requires collision-aware planning

Two offline controller routes from the eastern portal stop at original
scenery: the direct westward path hits the arrival tower, and the north
detour hits portsb9 at (218378,191925,864). Neither route reaches the
bridge; no new native campaign run has been started. Stop waypoint
variants and derive the approach from the recorded oriented colliders
and original building geometry. The next numerical check must include
the bridge's low lethal trap and both river-edge traps along the mover's
actual swept path. The earned central-room save remains the continuation
source; completed river/well gameplay is not repeated. Evidence is in
skull-east-bridge-controller.log and skull-east-bridge-guarded-controller.log.
Estimates remain M4 about 85%, M5 60%, M6 about 25%.

## 2026-11-07 Earned return and healing saved; ending lifetime corrected by study

The eastern portal approach clears the pillar. The integrated native run
returns through por trap 6, heals at the well, and writes a genuine save
with level-12 stats [120,85,27,11,2474] and unchanged carried inventory.
The viewer passes, but the wrapper's expected eastern-room award fails:
NineOn was already true in the source, so the diagnostic route accepts its
final waypoint before actually entering portal 4. The saved position is
(77701,110158,1584), still in the central chamber. Its generated label
SkullReturnMetalRoom is inaccurate; do not use it as proof of arrival.
Continue from earned-skull-return-chapter/1794054386566/slots/slot-2.json,
not by replaying the successful crossing and healing. FirstFour is still
false, providing a distinct first-use condition for the next continuation.
Original Options and source hashes remain unchanged; god/AI modifiers
are off. [Evidence](docs/skull-river-access.md#return-route-diagnostics)

Study A corrects the ending lifetime: original killGame disables resume
but retains the separate game-started flag and Connor through movie and
credits. Current immediate teardown is therefore incorrect. The next M4
implementation preserves those resources and keeps the late score read.
Tile persistence and generic Cue500 projectile rules are also documented;
tile object/controller/save and render adapters are being implemented.
Estimates remain M4 about 85%, M5 60%, M6 about 25%. No manual testing.

## 2026-11-07 Original credits presentation completed

Credits now uses all 25 original cards, authored mixed-font rows and
output-pixel layout, real-time deadlines, no key/click skipping, a final
photograph and late level/experience scoring. Escape and final expiry
fade the menu theme for one second and return to Main. Both grouped
core matrices pass; the viewer target compiles and one native
Options → Credits → Main route passes in 12.14 seconds without retry.
The two original-data assertion failures and their corrections remain
recorded. Successful clock/movie/interface checks are not repeated.

The ending's existing EndGame teardown makes late scoring see no active
Connor; whether that original lifetime boundary is faithful remains
assigned to study A. Audible fade quality and full campaign ending are
not tested by the sound-off native route. No manual testing.
Estimates: M4 about 85%, M5 60%, M6 about 25%.
[Commands, results and limits](docs/credits-completion.md)

## 2026-11-07 Arrival-driver cause isolated; tile implementation started

The original-list Walker/Mover probe reproduces the small-radius orbit:
radius 25 never becomes jump-ready in 360 updates and comes no closer
than 30.86 units. Radius 40 becomes ready after 29 updates, inside the
earlier launch matrix's position/heading ranges, without dangerous depth.
Only the diagnostic radius changes for the next integrated native run;
that corrected run is not tested yet. The successful jump and corridor
matrices are reused. [Evidence](docs/skull-river-access.md#return-route-diagnostics)

The two distinct Swamp/Barren tile controllers are planned together with
their object hazards, platform lifecycle and Rust save continuation.
Implementation has started; Cue500 and remaining original persistence
details stay assigned to study A. Q201's separate loading-order audit
identifies why name-only trap handlers cannot finish saved elevator
recovery. Credits core matrices now pass after correcting two test/data
assumptions; its representative native check remains pending.
Estimates remain M4 about 83%, M5 60%, M6 about 25%.

## 2026-11-07 Earned skull return: two failed approaches; native retries stopped

The original SkullChamberPotionReload checkpoint remains unchanged.
The first integrated return route crosses deep poison before takeoff:
at update 118, depth 256.8 causes a normal protected hit and death.
Numerical inspection then identifies a higher-bank corridor with 837
sampled points, no dangerous depth and 57.6 units of depth margin.
The second route reaches that bank but circles the 25-unit jump waypoint
at roughly 35–39 units and stops at update 344 before requesting a jump.
Connor remains alive; there is no new earned checkpoint.

Stop native variants after these two failures. Inspect the diagnostic
arrival rule against the ordinary walking step before retrying. The
27-case launch perturbation matrix passes at (27000,201550), using the
shared mover and trap check; that is numerical planning evidence, not a
live crossing. The prior (27000,202000) candidate failed 18/27 and is
retained as rejected. Both native attempts use the prior hazard viewer,
not the new interface/scripted-character source. Original Options and
the source checkpoint pass the harness's unchanged-hash checks.
[Evidence and limits](docs/skull-river-access.md#return-route-diagnostics)

## 2026-11-07 Scripted preparation and health batch completed

preSpecial now makes current playback interruptible and remembers Stop
without replacing the actual animation, phase or controller. reduceHealth
queues a sampled whole-health delta through ordinary stats handling,
including the original minimum rounding and strictly-negative death rule.
Four grouped checks pass, including actual Henchman and altar callbacks;
viewer release compilation passes. The initial private-field compile
error is retained and fixed through the existing accessor. Successful
checks are not repeated. Numeric object IDs and transient preparation
save/reload remain open; no native or manual run is claimed for this batch.
Estimates remain M4 about 83%, M5 60%, M6 about 25%.
[Commands and evidence](docs/scripted-character-preparation.md)

## 2026-11-07 Shared original-resolution interface completed

The six menu families and HUD now resolve authored parent-relative
rectangles at 640x480 and 800x600 with the original integer conversion,
fixed glyph sizes and native/stretched picture rules. Save/Load keeps
its centered controls and original thumbnail size. Review also fixes the
separate Main-menu warning image and button drawing path.

The geometry/raster checks pass 7/7; the six-menu resize matrix and
modal matrix each pass 1/1. Viewer release compilation passes. Successful
checks are not repeated; no native launch or manual inspection is claimed.
Live window/device switching, pointer projection and credits remain open.
Estimates: M4 about 83%, M5 60%, M6 about 25%.
[Commands, results and limits](docs/original-interface-resolutions.md)

## 2026-11-07 Next shared interface batch has original reference rules

Graphics and credits studies now replace earlier assumptions. Interface
work can use original parent-relative rectangles, fixed glyph sizes,
picture rules, 640/800 art and the Save/Load centering exception.
Credits must use the original line-count timing, mixed fonts, final
photo and level/current-experience score. The authored 25-card sequence
was initially counted as 134 lines/129 seconds. Study A subsequently
corrected the terminal-newline counting error to 132 lines/128 seconds;
see the credits evidence. At this entry's date the Rust presentation
changes were still pending.

The refreshed script audit identifies genuine remaining preSpecial,
reduceHealth, trap membership/removal and Tile2/Tile3 behavior. The
incorrectly capitalized clearstateChangeNotify is an original-script
spelling issue, not permission to invent an alias. Study continues on
shared combat/control commands. M4 about 80%, M5 60%, M6 about 25%.
No manual tests, and no completed milestone is claimed.

## 2026-11-07 Ordinary liquid damage completed; display rules established

Poison, fast poison and swamp now share the original amount, clock,
depth and immunity rules and dispatch ordinary world attacks. Armor,
reaction, sound and death remain in the existing combat path. Three
grouped core checks pass. The twelve-region data matrix and one native
Dead City fixture pass 2/2 on the first run in 49.15 seconds, checking
zero-loss protection, poison-sound cycling and fatal damage through the
normal death menu. Original Options.cs is unchanged. No successful
native run is repeated; earned campaign saves remain untouched.
The regional command audit catches a study-note naming error:
addImmunity is registered; addImmune is only the original usage-message
typo. The command handler and affected checks are corrected before
publication; arithmetic and native integration evidence are reused.
The corrected command matrix and original Wisp callback pass 2/2;
that script grants swamp immunity while leaving poison eligibility.
[Commands, evidence and limits](docs/terrain-liquid-damage.md)

The original-data script report first regenerates unchanged, then the
44.58-second rebuild after the naming correction marks addImmunity
built and reduces Swamp's missing commands from eight to seven. Its
acceptance/name-presence statuses are hints, not completed behavior.
The new graphics study establishes shared 640/800 layout, font, picture,
background and Save/Load rules; implementation and device switching
remain incomplete. Original ontop/special-status hazards and native save
semantics also remain open. Estimates: M4 about 80%, M5 60%, M6 about
25%. No manual testing.

## 2026-11-07 Shared quest-item application lifecycle completed

Applying a quest item now unapplies other applied quest items before
adding its own effects. One grouped matrix covers permanent/timed
replacement, statistics, timers, icons, holding, repeat application,
serialized continuation, dropping and expiry. All 16 existing inventory
tests pass. The new matrix first fails because its drop command lacks
the required namespace; after that test-only correction it passes all
four cases. Successful existing checks are not repeated. No native or
manual run is needed for this shared-core rule. Original campaign
application triggers remain untraced. Estimates remain M4 about 80%,
M5 60%, M6 about 25%.
[Commands, results and limits](docs/inventory-application.md)

## 2026-11-07 Inventory behavior fixed; remaining work grouped

The shared GUI item lookup now leaves an empty-cell right click silent
and retains normal left-click return of a held quest item. The bug was
reproduced in 10.62 seconds. The post-fix native flow completes in
11.02 seconds; its stale log-text assertion is corrected and checked
against the existing logs/save, then the target compiles. No successful
native sequence is repeated. [Evidence](docs/inventory-empty-slot.md)

The north-bank Invulnerable potion is earned through a normal camera
ray and survives reload alongside the GoodSkull and shelf replacement.
The 29.74-second test completes both native processes, then incorrectly
expects the removed-object list to remain identical. It should gain
NoName49 when that potion is picked up. The corrected condition and
remaining state checks pass on the existing saves; corrected source
compiles in 16.13 seconds. The final Options byte assertions in both
recorded tests were not reached, and remain not tested for these runs.

Newest campaign save: earned-skull-chamber-potion/1794048357391220700/
slots/slot-3.json, SkullChamberPotionReload at (32656,204036,864),
level-12 stats [39,85,27,11,2474]. The potion is carried, not consumed.
The direct return crosses deadly fast-poison; new original-engine
prose supplies the missing ordinary damage rules for implementation.
A wider numerical search finds a western-edge jump avoiding deep
liquid, but native return is not tested. Preserve this earned checkpoint.

Following the user's update, development proceeds by shared behavior
groups, combined checks and integrated chapter routes. Individual
objects get separate checks only for a distinct rule or failure.
Current groups: inventory input, ordinary terrain hazards, original
graphics modes, then broader campaign progression. Estimates remain
M4 about 80%, M5 60%, M6 about 25%. No manual testing.

## 2026-11-07 Earned good skull and shelf replacement survive reload

The native route from SkullRiverCrossedReload passes once in 37.41
seconds, following a 14.86-second compilation. At update 104 the
ordinary camera ray hits skull.22 first. Its original GSKULL.CS cue
runs once at update 110, removes the shelf skull and grants one
GoodSkull. SkullMsg advances to 1. The dynamically created clicker
NoName100 stays at (31583,206637,994), with identical identity and
placement after the fresh-process reload. No BadSkull is carried.

Newest earned save: earned-good-skull/1794047529603851200/slots/
slot-3.json, GoodSkullReload at (31469,204559,864). Level-12 stats
[39,85,27,11,2474], other inventory, both archer deaths, portal flags
and the Rock-held plate are preserved. Original Options.cs is unchanged.
Evidence: good-skull-earned-native.log. The successful river jumps and
archer fights were not repeated. Next establish the return route and
reach the statue with this earned skull. No manual testing. Estimates
remain M4 about 80%, M5 60%, M6 about 25%.
[Commands and limits](docs/skull-river-access.md#earned-good-skull-and-shelf-replacement)

## 2026-11-07 Original skull-river jumps and saved crossing verified

Normal standing jumps reach block.32 at update 149, feet 1779, and
block.31 at update 60 of the next leg, feet 2689. The new diagnostic
running_jump option presses ordinary Run, Forward and Jump keys; the
running jump lands across the river at update 68, (34744,202931,864).
No gameplay physics or animation distances change. Health stays 39.

The three native legs pass and save, but the overall test initially
fails after 68.49 seconds: it incorrectly requires the final save to
remain above y=202900. The original walk-stop animation carries Connor
from the reached flat-bank target onto the safe slope at
(35363,202274,662). The corrected assertion uses the actual bank/hazard
boundary and is checked against that existing save. The continuation
then verifies only the outstanding fresh-process reload, passing once
in 10.96 seconds after a 14.57-second test compilation. No jump repeats.

Newest earned save: earned-skull-river-crossing/1794047351774964100/
slots/slot-2.json, SkullRiverCrossedReload. Stats [39,85,27,11,2474],
level 12, items, both archer deaths, portal flags and the held Rock
persist. Original Options.cs is unchanged. Evidence: the initial
skull-river-crossing-native.log and passing skull-river-crossing-reload.log.
Next recover the original good skull. No manual testing. Estimates:
M4 about 80%, M5 60%, M6 about 25%.
[Commands and limits](docs/skull-river-access.md#original-block-and-jump-crossing)

## 2026-11-07 Both skull-chamber archers defeated; reload passes

The healed portal revisit, eastern-archer encounter and fresh-process
reload pass once in 87.51 seconds, following a 12.15-second compilation.
Portal5 returns Connor to the chamber at update 239 without repeating
its 4,000-XP award. Ordinary Small Crossbow shots defeat skeleton16;
its death completes at update 218 of the encounter leg, awarding 400 XP.
A final incoming arrow leaves 39 health. Both deaths, inventory, quest
flags, the held Rock and stats [39,85,27,11,2474], level 12, survive reload.
Original Options.cs preservation passes. Evidence:
skull-eastern-archer-native.log.

Genuine continuation:
earned-skull-eastern-archer/1794046057966712000/slots/slot-4.json,
SkullEasternArcherReload at (36280,193254,864), first person, weapon
stowed. Slot-2 is HealedSkullChamber; slot-3 is the earned victory.
The western fight and well healing were not repeated. Next establish
the original block/jump route across the damaging river, then recover
the good skull. Runtime rules are unchanged. No manual testing.
Engineering estimates remain M4 about 80%, M5 60%, M6 about 25%.
[Commands and limits](docs/skull-river-access.md#healed-return-and-eastern-archer)

## 2026-11-07 Earned return-portal healing and reload pass

The continuation from the genuine SkullReturnPortal save passes once
in 40.30 seconds. Normal F2 selects third person while standing, then
the reached well route and 14 visible clicks heal 52 to 120. A fresh
process restores level-12 stats [120,85,27,11,2074], unchanged inventory
and quest flags, skeleton17's completed death, skeleton16 still present,
the Rock-held plate and the patched return-portal flags/masks.
Original Options.cs preservation passes. Evidence:
skull-return-well-third-person.log.

Genuine continuation:
earned-skull-return-well/1794045759136946000/slots/slot-3.json,
SkullReturnWellReload at (66544,104638,1584). The successful portal leg
was not repeated; its corrected Cue 5 assertion was checked against the
existing trap log (one occurrence). The log-selection failure and the
first-person aim failure below are retained. Next return through portal5
and defeat skeleton16 before the river crossing. No runtime changes or
manual testing. Estimates remain M4 80%, M5 60%, M6 25%.
[Commands and limits](docs/skull-river-access.md#return-portal-and-earned-healing)

## 2026-11-07 Well reached; first-person target selection failed

The resumed route reaches the original well approach at update 114,
(67035,105055,1584), but its automated aim cannot see well2 after a full
camera turn. It exits after 21.61 seconds without healing or a new save.
Evidence: skull-return-well-resumed.log and
earned-skull-return-well/1794045670622607100/SkullReturnWell.

The original return portal's paired setThirdPerson calls correctly
restore the preceding first-person preference (camera.md rule 7).
Earlier successful well routes used third person. The next check uses
the normal F2 key while standing after loading the genuine return save,
then follows the same reached path and visible clicks. No camera or
gameplay rule is changed; this is one failed well-view attempt. The
already successful portal leg is not repeated. M4 80%, M5 60%, M6 25%.

## 2026-11-07 Northwest return portal saved; assertion used the wrong log

The original patched portrap6 sequence returns Connor at update 161 to
(63691,110436,1584), with unchanged [52,85,27,11,2074] level-12 stats.
The native viewer reports PASS and writes SkullReturnPortal in
earned-skull-return-well/1794045576576558000/slots/slot-2.json. The test
then fails after 36.86 seconds because its Cue 5 assertion inspected
doors.log; the callback appears once in traps.log at update 161.

The assertion now reads the trap log. Resume from this genuine return
save for the well leg; do not repeat the successful portal traversal.
Evidence: skull-return-well-native.log and the run's trap/viewer logs.
No runtime rule changed. M4 80%, M5 60%, M6 25% remain estimates.

## 2026-11-07 Earned western skull archer and reload pass

After the projectile-path audit below, the revised encounter passes
once in 48.14 seconds, with an 11.66-second compilation. The earned
Small Crossbow kills skeleton17; its death completes at update 195,
awarding 400 XP. The saved and freshly restored level-12 stats are
[52,85,27,11,2074], at (33253,192808,864). Inventory, quest flags and
the Rock-held plate persist; original Options.cs is unchanged. The
other archer remains. Evidence: skull-western-archer-native.log.

Genuine continuation:
earned-skull-river-guards/1794045168852782700/slots/slot-3.json,
SkullWesternArcherReload. Do not repeat this successful encounter.
Next inspect earned healing via the return portal and Sylph's well,
then the second archer and block/jump crossing. The abandoned lethal
floor-only skull route is retained as a local prototype, not a working
test. Runtime rules were unchanged. No manual testing. Engineering
estimates remain M4 about 80%, M5 60%, M6 about 25%.
[Commands and limits](docs/skull-river-access.md)

## 2026-11-07 Skull-river guards: second attempt exposes blocked bolt path

The cover attempt compiled in 11.94 seconds and failed after 20.26
seconds, with Connor entering Die at update 238. Skeleton16 did not
damage Connor at this position, but skeleton17 did. The camera's ray
selected skeleton17 correctly. Every fired crossbow bolt instead hit
block.31 after 712 units, starting with bolt106 at update 113. Thus
camera visibility did not establish a clear projectile path. Neither
guard died and no new save was written. Evidence:
skull-river-guards-cover.log and
earned-skull-river-guards/1794044813029029800/SkullRiverGuards.

Two actual combat attempts have now failed. Stop native route variants
at this obstacle. The next required evidence is a numerical sweep of
the original projectile's spawn, radius and path against the oriented
block, plus the return shot paths. Keep both failures and the earlier
river-wall death. No gameplay rule was changed and no successful test
was repeated. M4 about 80%, M5 60%, M6 about 25% remain estimates.

## 2026-11-07 Skull-river guards: exposed ranged attempt failed

The first ranged attempt compiled in 11.77 seconds and failed after
16.90 seconds. From (30948,193885,864), Connor's normal camera rays and
crossbow projectiles hit skeleton17, but both archers hit him. He died
at update 190 before either enemy died. No new save was written.
Evidence: skull-river-guards-native.log and
earned-skull-river-guards/1794044546535599600/SkullRiverGuards.

The monster-list columns add to the type's stats: each guard has 160
health and awards 400 XP, not 100/200. Original block.31 is tall enough
to shield a south-bank position from skeleton16 while leaving a ray to
skeleton17. A revised route will test that cover, then address the
remaining archer from east of the block. This is one failed combat
attempt; the earlier river-wall death is a separate route obstruction.
No successful test was repeated. M4 80%, M5 60%, M6 25% remain estimates.

## 2026-11-07 Good-skull route: river-wall failure, prerequisites identified

The first native skull attempt compiled in 11.49 seconds and failed
after 12.90 seconds. It reached rivrtrap.01 at update 132, position
(27006,196473,703); the original 5,000-damage event killed Connor.
Skeleton16 and skeleton17 were also shooting across the river. No skull
pickup or new save was produced. Evidence: good-skull-native.log and
earned-good-skull/1794044067750593900/GoodSkull.

The original files put the bone bridge in the eastern chamber. The
northwest chamber's river-wall triggers and central fast-poison terrain
were absent from the earlier static route's eligibility checks. The next
action is an earned ranged encounter from the dry bank, then crossing
planning using the original jump arcs and authored blocks. Keep hazards
and combat active. This is one failed native attempt, not two; no new
crossing attempt has run yet. M4 about 80%, M5 60%, M6 about 25% remain
engineering estimates. No manual testing.

## 2026-11-07 Earned western portal crossing and reload pass

The revised three-process route passes once in 264.89 seconds. Connor
walks from the Rock-held plate to the well, saves WesternPortalApproach,
then enters portrap5 through ordinary movement. The original portal
sequence returns control at (29021,192412,864). Its one-time 4,000 XP
award produces level 12 and stats [120,85,27,11,1674]. A fresh process
restores that destination, inventory and flags without another award.
NoName98 still occupies triptrp5; all three involved portal masks are 4.
Original Options.cs preservation passes. Genuine continuation:
earned-western-portal/1794043427585987500/slots/slot-4.json,
WesternPortalCrossedReload. Slot-2 is the approach; slot-3 is the crossing.

The first route failure below is retained. Full segment planning fixed
the route without changing runtime collision, scripts or engine rules.
No successful native test was repeated. Only campaign test/documentation
code changed; no unrelated core suite was rerun. The separate reload-only
entry point compiled but was not run, because the full route already
includes a passing fresh-process reload. [Commands and limits](docs/western-portal.md)

Next is the good-skull shelf, then the statue/feather/scales and remaining
Sylph/campaign branches. M4 about 80%, M5 60%, M6 about 25% remain
engineering estimates, not checklist ratios. No manual testing.

## 2026-11-07 Western portal approach: first route stopped near the well

The first earned route reached the well at update 2879 but its next
waypoint collided head-on at (66735,105404,1584), update 2899. The replay
reported no progress at update 3078 and exited; no portal callback ran
and no new save was written. Evidence: western-portal-first-crossing.log
and earned-western-portal/1794043032595147200. This is a real failed run,
not a completed portal crossing. No engine behavior was changed.

The first plan sampled only approach endpoints. Full original static
terrain/building segment planning now identifies an approach via
(67250,105750), then (64000,110000) and (62500,110436), avoiding the
failed collision. The revised test saves at the well before attempting
the short approach, and accepts that genuine checkpoint for future
continuation. The revised route and portal/reload now pass as recorded
above. M4 80%, M5 60%, M6 25% remain engineering estimates. No manual testing.

## 2026-11-07 Earned Rock pickup releases the plate through reload

The normal visible pickup from WesternPlateRockReload passes once in
28.75 seconds. NoName98 merges into the existing carried stack; triptrp5
receives Off before the world identity is destroyed. Both portal masks
become zero and carried Rocks return to two. A fresh Windows process
preserves that state without another departure. Other inventory, stats,
quest flags and original Options.cs are unchanged. New genuine checkpoint:
earned-western-plate-rock-pickup/1794042294163512500/slots/slot-3.json,
WesternPlateRockPickupReload. The earlier hold route was not repeated.

Deletion requests retain names/transforms until occupied-trap callbacks
finish. Non-merged pickup retains identity at the origin and uses stay
checks; origin overlap can remain. Seven focused lifecycle cases pass
once each, including the spirit-trap handler added during final review.
The remaining core run has 706 passes and 17 ignored, plus one old raw
interpreter fixture corrected to complete the event and passing separately.
The first test build's type errors and that fixture failure are retained.
Final release viewer test-target compilation passes in 19.71 seconds.

Q203 remains partial: last-unit/non-Rock drops, saved-contact reattachment,
other registration paths and overrides remain. Q202/Q205 are open. No
manual testing. Estimates remain M4 about 80%, M5 60%, M6 about 25%, not
measured checklist ratios. [Commands and limits](docs/item-removal-traps.md)

## 2026-11-07 Earned Rock holds the western plate through save and reload

The previously failed earned-Rock route passes once in 46.00 seconds.
The ordinary throw consumes one of the two carried Rocks. Recoverable
world Rock NoName98 occupies triptrp5, enabling both portal masks to 4,
and a fresh Windows process restores that same membership and state.
Other carried items, stats and quest flags remain unchanged. Checkpoint:
earned-western-plate-rock/1794039587261976800/slots/slot-3.json,
WesternPlateRockReload. Earlier failure evidence is retained.

Fresh item registration now uses its oriented ball stack and invokes
eligible trap callbacks synchronously, preserving command-local final
NewInvItem values through nested creation. Existing item moves remain
stay-only. Nine registration cases pass, plus one chest-event-boundary
case. The remaining core suite passes once (697 passed, 17 ignored),
before the chest-only correction; successful cases were not repeated.
Final release viewer check passes. [Commands and limits](docs/item-registration-traps.md)

Q203 is partly implemented: pickup/deletion, last-unit/non-Rock identity
rules and broader registration/restore paths remain. Q202 aim/arc is
still open. No manual testing. Engineering completion estimates remain
M4 about 80%, M5 60%, M6 about 25%; these are not measured checklist ratios.

## 2026-11-07 Q203 studied; recoverable Rock implementation still pending

The original projectile does not occupy the plate: its collision-detail
pair with a trap is excluded. Rock-category dropItem always creates a
fresh quantity-1 world item, even for the last carried Rock. Registering
that active item's collision shape checks stationary overlaps and runs
ordinary trap entry synchronously. Existing-collider script placement
still has no destination entry probe. Callback/NewInvItem ordering,
pickup/deletion release and silent saved-name reattachment are now in
[traps.md](docs/behaviour/traps.md#recoverable-rock-registration-and-removal-q203-2026-11-07)
and [items.md](docs/behaviour/items.md). Q203 is answered, not implemented.
The last carried Rock has an additional original edge: the old identity
also enters world ownership at its stored carried placement before the
fresh landing Rock is created, with no cleanup found in this command
chain. Do not simplify that case into a pure replacement. Registration
rotates the local ball centres by the item's full orientation.

Static original study and installed-data arithmetic only; original
runtime/native save tests **not tested**. No Rust or campaign result
changed. The earned Rock check below remains a real failure. Next work
must implement the eligible-registration distinction and lifecycle from
the notes, then recheck that failure. Original aim/arc remains Q202.

## 2026-11-07 Script-moved props notify occupied traps after the event

Script placement now updates the prop's logical position immediately and
checks existing trigger occupancy after the outer script finishes. It
does not sweep the jump or enter destination triggers. Removed masks do
not suppress departure. Each trigger sees position/deletion changes from
the preceding callback; saved occupants rebuild their shape on loading.
The viewer also applies callback requests in the same update.

The final original Gnome boulder integration passes once in 2.30 seconds:
its actual trigger callback, departure, camera/Connor requests and cues
are correct, and serialized boulder placement survives a fresh original
data load. Model/collider positions agree, the Dropped flag remains set,
and the original absence of a click target is preserved. The loader now
registers the still KQBoulder class for saved prop positions. The release
viewer test target builds successfully; no successful test is repeated.

Eleven focused cases pass once each. The remaining core suite passed
once (686 passed, 17 ignored, eight focused cases excluded), before the
final overlap review correction. The three failed original-data runs are
retained: name capitalization, missing boulder save registration, and an
incorrect assumption that the original boulder has a click target. The
save failure was recorded before source inspection identified the class
filter; the test's save requirement was kept. A focused test's initial
string-type compile error is also retained. These are not counted as passes.
[Commands and exact limits](docs/scripted-prop-traps.md)

M4 remains approximately 80%, M5 60%, M6 20-25%. These are engineering
estimates, not a measured feature inventory. M4-M6 are not complete;
the earned Rock puzzle remains unresolved and no manual test was used.

## 2026-11-07 Physical pushes reach puzzle triggers; original book callback passes

Physical pushes now retain their actual collision path and notify
traps with their original box or ball-stack shape. Logical and saved
positions update before the script callback. Traps can resolve their
own position for checkDistance, which the original book, boulder and
girl scripts require.

Eight focused core checks now pass. Review removes an unsupported change
to the old logical-centre rule; only that revised case is rerun and
passes. The remaining core checks pass once (678 passed, 17 ignored).
The installed Temple2 book callback and controller-init integration
passes once in 1.74 seconds, disabling the trap, deleting the book,
creating pushbk2 and requesting the opening Special animation.

The final review adds a check for a callback changing the next prop's
type before its collider refreshes. The dispatcher now reads the live
type, and this eighth case passes once. The final viewer release check
passes; the successful Temple2 asset check is not repeated.

Earlier compile diagnostics (private field access, array-size inference)
and the incorrect zero-test module filter are retained and not counted
as passing evidence. The original-data check is an isolated push with
other obstacles omitted, not a campaign route. Exact mid-pass callbacks,
script-placement/removal occupancy and the asymmetric-box centre rule
(Q204) remain incomplete. Q203 is now studied above, but its
implementation remains pending; M4-M6 are not done.
[Commands and evidence](docs/pushed-object-traps.md)

## 2026-11-07 Tossed-item movement reaches the trap dispatcher

Seven focused synthetic checks pass for shaped item entry/exit along
the real mover path, wall clipping, masks, callback order, multiple
occupants and settled serialized occupancy. Ordinary placed items
still do not enter. The initial compile-only failure was a private
test import; the public import fixed it. The native earned Rock
puzzle remains the failure below, pending Q202 and implementation of
the now-studied Q203. Pickup/deletion
release and native campaign use of this new integration are not tested.
[Commands and limits](docs/tossed-item-traps.md)

The seventh case (wall sliding) initially expected the wrong contact
position, omitting the existing 25-unit pull-back. Its corrected
expectation passes without a physics change. The other six cases
were not rerun. The remaining core regression passes once (671
passed, 17 ignored), and the viewer release check passes.

## 2026-11-07 Earned Rock lands inside the plate; portal stays closed

The first native Rock attempt fails in 41.93 seconds. The visible
ground click at gameplay pixel (814,417) starts ThrowRock normally.
On update 80 the original rockHit.cs drops one recoverable Rock at
(114047.86,108670.29,0), inside the plate footprint. Carried Rocks
change from two to one, but triptrp5 has no occupant and both portal
masks remain zero. Save and reload processes finish; the assertion
requiring mask 4 fails. Evidence: kq8-artifacts/western-plate-rock-native.log
and earned-western-plate-rock/1794035062532059200. This is one real
failed attempt, not a successful puzzle check.

The new route diagnostic aims through an on-screen gameplay pixel,
rejects nearer aimable objects and checks the drawn-ground hit.
No projectile or trap rules changed in that attempt. Q203 is now
answered by the study above: a fresh eligible collider's registration
can enter without flight, unlike placement of an existing collider.
Its implementation remains pending; Rock aim and flight fidelity remain
Q202. Do not bypass the contact/mask/detail conditions with forced On,
or alter the pressure box to make this test pass.
The earlier passing campaign checkpoint remains WesternPlateReleasedReload.
[Command and limits](docs/dead-city-progression.md#earned-rock-placement-failure)

## 2026-11-07 Graveyard zombie and western plate On/Off verified

The ordinary return around the cleared roads and fresh reload pass
in 242.61 seconds. Fifteen visible well2 clicks on updates 2736-2750
run the original five-health event, restoring 39 to 110. There is no
incoming damage on the return. GraveyardWellReload ends at
(66728.32,104706.875,1584), with [110,80,25,10,7512], both Rocks,
unchanged items/quest flags/prop placements and all cleared guards
still gone. Evidence: earned-graveyard-well/1794033520956824200/slots/slot-3.json
and graveyard-well-native.log under kq8-artifacts.

The ordinary return to the graveyard and fresh reload also pass, in
242.48 seconds, without damage or other state changes.
HealedGraveyardReload ends at (111066.125,100055.83,0), with
[110,80,25,10,7512]. Evidence:
earned-healed-graveyard-return/1794033787998345400/slots/slot-3.json
and healed-graveyard-return-native.log. The earlier failed approaches
remain below.

The prepared encounter defeats zombie6 without damage: six normal
Mace hits, death on update 164 and the original 402 experience on
199. The first test fails in 69.79 seconds because its final
position expectation assumed Connor would stop outside the plate.
His unchanged stopping animation reaches (113745.9,108677.2,0),
activating triptrp5 on update 314. The original script enables both
portal masks, lowers the plate and adds the map icon. The failed
position assertion is retained in
earned-healed-graveyard-zombie/1794034064579530000 and
healed-graveyard-zombie-native.log. No new engine change is needed.

The corrected encounter and held-plate reload pass in 69.41 seconds.
WesternPlateHeldReload retains [110,80,25,10,7914], both Rocks,
Connor inside triptrp5 and both portal masks at 4. The reward and On
event do not repeat on reload. Evidence:
earned-healed-graveyard-zombie/1794034224062657900/slots/slot-3.json
and healed-graveyard-plate-native.log.

Walking off and reloading pass in 30.77 seconds. On update 51 the
original script clears both portal masks, raises the plate and
removes the restored map icon. The final WesternPlateReleasedReload
is at (112108.76,108774.945,0), with unchanged full health, experience,
inventory and quest flags; the plate is empty and both masks are 0.
Off does not repeat on reload. Evidence:
earned-western-plate-release/1794034374631528600/slots/slot-3.json
and western-plate-release-native.log. Leaving a Rock on this plate,
using its portal, the skull and later quests remain unverified.
M4-M6 remain incomplete.
[Commands and limits](docs/dead-city-progression.md#earned-graveyard-preparation-and-western-plate)

## 2026-11-07 Graveyard entrance passes; two zombie attempts stopped

The ordinary winding entrance and fresh-process reload pass in
109.36 seconds. GraveyardEntranceReload is at (111013.625,99472.47,0),
with unchanged [39,80,25,10,7512], both Rocks and all quest state.
Evidence: earned-graveyard-entrance/1794032840475660800/slots/slot-3.json
and graveyard-entrance-native.log under kq8-artifacts.

The first zombie6 attempt fails in 19.66 seconds. One attack misses,
but three subsequent hits take health 39 to 29 to 3 to -4. Connor
enters Die on update 239; zombie6 still has 179 health. The existing
retreat driver holds Back at those hits, extending the zombie's
900 reach to 1125; it did not withdraw far enough before the cue.
No victory, reward, plate arrival or new save is claimed.
Evidence: earned-graveyard-zombie/1794032972112326600 and
graveyard-zombie-native.log. This is the first real graveyard combat
failure; the entrance checkpoint remains valid.

The second attempt, using the earned Small Crossbow from 4861 units
away, fails in 22.72 seconds. No shot is dispatched: the normal
gameplay ray cannot target zombie6 and the camera search exhausts
its full turn. Native logs show Birth, not active, not drawn and
collider out throughout. character-movement.md rule 30 explains
that it rises only after seeing Connor within its 3000 alarm radius.
The earlier clear terrain/building sight line did not imply a live
target. Evidence: earned-graveyard-zombie/1794033128236711700 and
graveyard-zombie-crossbow-native.log.

Combat retries are stopped after these two failures. The retained
ignored zombie test is currently failing; only the entrance is
verified. No game-engine bug is established. The next independent
preparation is an ordinary return to the Sylph well, healing through
its existing interaction, and a fresh reload before returning.
graveyard-well-return-plan.log records a possible long cleared-road
route; that return is not tested. Any later ranged attempt must first
respect the original emergence condition. Plates and later quests
remain unverified. M4-M6 remain incomplete.

## 2026-11-07 Follow-up graveyard threat correction

The local proximity diagnostic had a numeric overload error:
PowerShell selected an integer Math.Clamp overload from bounds 0/1,
rounding projections onto route segments. Explicit double arguments
correct it. The old planned graveyard line passes within 690 units
of zombie6 at (113515,103640,0), with 410 health and alarm radius 3000.
The previously listed nearby enemies were not a complete assessment.
Evidence: graveyard-after-western-threat-audit.log. This corrects an
offline diagnostic; the published central/western native results
remain unchanged. No graveyard native attempt has started yet.

## 2026-11-07 Central and western passages verified

The independently healed SylphWellReload supports the central
encounter. The cleared approach, three guard deaths and fresh-process
reload pass in 179.31 seconds. CentralGuardsReload retains 23 health,
the original combined 500 experience once (7112 total), both Rocks
and unchanged inventory/quest state. The seven actual guard drops,
four Mushroom uses and another reload pass in 96.07 seconds.
CentralSuppliesReload retains [43,80,25,10,7112], 25 coins, one unused
Strength potion and both Rocks. Evidence: prepared-central-guards-native.log,
central-supplies-native.log, earned-prepared-central-guards/1794031235820492500
and earned-central-supplies/1794031529033744000 under kq8-artifacts.

Fourteen terrain sight-line samples block MaceBoy1/2 from the northern
bend. Native traversal reaches the western guard approach without
their damage. The first skeleton52 attempt fails in 45.22 seconds:
the potion correctly raises hand damage 80 to 120 on update 430,
but stationary charged attacks allow five ordinary hits. Health
drops below zero on 598; the final charged hit kills skeleton52 on
614, and pending Die starts on 622. No successful continuation or
reward/reload is claimed from that run. Evidence:
earned-western-passage-guard/1794031852408072000 and
western-passage-guard-native.log.

The retreat/counterattack attempt passes with a fresh-process reload
in 89.47 seconds. The guard misses at distances 1430 and 1370 against
his 1300 reach; three normal Mace hits defeat him, with only four
health lost by Connor. The original 400 experience is awarded once
on update 590. Strength starts on 430 and expires on 730, exactly
20 seconds later; hand damage returns from 120 to 80 and its empty
item leaves the inventory. No combat rules or source save values were edited.

Latest checkpoint: WesternPassageReload at
(107494.71,117003.98,192), level eleven [39,80,25,10,7512], with both
Rocks and 25 coins. Evidence:
earned-western-passage-guard/1794031981737135600/slots/slot-3.json
and western-passage-retreat-native.log under kq8-artifacts.
The graveyard floor, zombies, portal plates, skull and later quests
remain ahead. M4–M6 remain incomplete.
[Commands and limits](docs/dead-city-progression.md#prepared-central-and-western-passage)

## 2026-11-07 Earned return to the Sylph well and healing verified

The independent ordinary-input return from SecondRockReload passed
with a fresh-process reload in 169.75 seconds. Ten visible clicks on
well2 ran the original sylphwel.cs health event on updates 1176-1184,
restoring 61 health to the level-eleven maximum of 110. Both Rocks,
other inventory, quest flags and moved blocks remain unchanged.
The defeated Weeper stays gone; no healing event repeats on reload.
GOG Options.cs is unchanged and AI/damage cheats remain disabled.

The healed checkpoint is SylphWellReload at (66725.86,104720.02,1584),
level eleven stats [110,80,25,10,6612], in
earned-sylph-well/1794030725771876400/slots/slot-3.json under
kq8-artifacts. Evidence: sylph-well-native.log. The offline approach
uses (67000,105000); its first farther-east target was unreachable
and was not replayed. This verifies healing, not the central guard
encounter below. M4–M6 remain incomplete.
[Command and limits](docs/dead-city-progression.md#central-passage-combat-and-the-sylph-well)

## 2026-11-07 Central passage combat: two attempts failed; route stopped

The ordinary walking approach reached the eastern bend, but the
Small Crossbow attempt died on update 790 after defeating skeleton2.
Connor began with 61 health, lost 32 before his first successful
crossbow hits, and died to skeleton3. The same-team skeleton1 joined
the encounter; its authored zero-damage hits still interrupted shots.
Evidence: earned-central-archers/1794030315905121300 and
central-archers-native.log (56.40 seconds). No continuation save is
claimed. This was the first real failure of this section.

The Mace attempt also failed in 62.19 seconds. It defeated skeleton1
on update 796 (the heavy swing dealt 207 actual damage); its original
200-point reward completed on 811. Connor then died to an archer on
877 while still approaching skeleton2. Evidence:
earned-central-guards/1794030484043099000 and central-guards-native.log.
The route was stopped after these two real failures. That failing
test revision remains in commit 8fff486; the healed update passes above.
SecondRockReload remains the last verified checkpoint before these
attempts; the later independent well continuation is recorded above.

The numeric audit shows ordinary running after the first kill, with
archer hits interrupting the approach; it does not establish an engine
defect. MONSTERS.KQ lines 14-16 and the earned save identify all three
team members. Connor entered with only 61 of 110 maximum health and
no carried healing items. Original sylphwel.cs supplies five health
per ordinary ConnorAction, which prompted the independent healing
check above, followed by the successful healed continuation.
No combat rule or saved state was changed to alter either outcome.

## 2026-11-07 Southern approach, passage Weeper and second Rock verified

Three earned continuations and their fresh-process reloads pass:

- SylphKnowledgeReload to SouthernPassageReload: 136.28 seconds,
  arrival near (100150.47,70869.45,864), with unchanged stats and items.
- SouthernPassageReload to PassageWeeperReload: 69.48 seconds. Ordinary
  Small Crossbow shots defeat weeper16; its death finishes on update
  291 and awards the original 500 experience once, with no health loss.
- PassageWeeperReload to SecondRockReload: 62.28 seconds. A visible
  click on the original NoName44 Rock succeeds on update 272. Connor
  retains two Rocks after reload, with every other item unchanged.

The latest verified save is SecondRockReload at
(112862.055,70938.58,864), level eleven stats [61,80,25,10,6612].
Sylph topic 3 and her presence persist; the Weeper stays defeated,
its reward does not repeat on reload, and GOG Options.cs is unchanged.
All routes retain ordinary damage/AI and use no grants or teleports.

Evidence under kq8-artifacts: earned-southern-passage/1794029366147771600,
earned-passage-weeper/1794029563826960700 and
earned-second-rock/1794029819717808900. Logs are southern-passage-native,
passage-weeper-native and second-rock-final-native (.log).
The first Rock test completed pickup/reload but failed at 63.15 seconds
because its assertion read count instead of the saved quantity field.
That harness error is retained in second-rock-native.log and
earned-second-rock/1794029717660383500; the corrected full rerun passes.

The access investigation changed direction. Even with all obstacles
omitted, the terrain search cannot walk onto the western high plateau.
It can reach the graveyard floor through a winding ground-level route.
A navigation lead in RESEARCH prompted that distinction. Replacing
whole-building boxes with real collision sweeps for 25 matching original
placements finds the approach; the old broad-box search gave a false
unreachable result. Unmatched bounds, objects and closed doors remain
obstacles. The helper still uses terrain heights, so it is not a full
bridge-floor or live-mover proof. Only the sections above are verified
in gameplay. No original engine rules changed.

The graveyard, its four portal plates, skull, feather, scales and later
branches remain incomplete. M4–M6 are still active.
[Commands and limits](docs/dead-city-progression.md#southern-passage-and-second-rock)

## 2026-11-07 Earned Sylph conversations verified

The three original introductory conversations and final fresh-process
reload passed in 252.41 seconds, starting from SylphSummonedReload.
The route walks around the portal structures and clicks Sylph through
the gameplay camera. Her original final TalkComplete callbacks run
once per topic: cases 10/11/12, sequences 2/5/3, on updates 593/320/150.
The second topic awards 3000 experience once; the third and reload
repeat neither that award nor the appearance award.

SylphKnowledgeReload retains metConnor 3, isIn true, all four plates
up, unchanged moved blocks and inventory, and level eleven stats
[61,80,25,10,6112]. Connor is at (70721.22,107156.445,1351.8123).
God mode and AI-off remain false; GOG Options.cs is unchanged.
Evidence: earned-sylph-topics/1794028407978349500 and
sylph-topics-native.log under kq8-artifacts.

The first offline approach band had 86 excluded samples out of 1197;
it was not replayed. The subsequent search used a 1000-unit obstacle
margin and found the western detour used by the passing native test.
No game-engine rules changed. Her item quest remains **not tested**:
the original scale.cs spawns Mold only during the scales completion.
[Automated command and result](docs/dead-city-progression.md#the-sylph-conversations)

The follow-up at that point was to investigate actual building floors
on the graveyard approach; the subsequent result is recorded above.
An archive audit finds 856 distinct Dead City script/object names,
all in kq.vol, with no duplicates in the other three volumes; an
alternate archive copy does not explain the unresolved access route.
The original Dedtower model gives upward floor contacts along its
long western span, rising to Z5170, which the terrain-only planner
excluded as one large obstacle. This is geometry evidence, **not a
verified traversal**. The wider terrain search toward the bridge
still stops near (93750,102500), 5251 units short. Audit that approach
and the building collision surface before a native route. Evidence:
deadcity-text-copy-audit.log, dead-tower-floor-audit.log and
sylph-to-tower-plan.log. M4–M6 remain incomplete.

## 2026-11-07 All four Sylph plates and the appearance reward verified

The route clearance audit resolved the final-block approach without
changing movement or collision rules. The old driver heading remained
within its 0.13-radian tolerance while the long leg carried Connor
into torch.dt4. The revised route crosses at Y82500, using closer
marks beside the torches. Its 791-sample terrain/static-bound check
has no excluded samples; the subsequent live run passes the crossing.

The full continuation and fresh-process reload passed in 125.28
seconds from the genuine FirstSylphBlockReload. Block14 clears on
update240, block13 on670 and block12 on1054. The last plate's original
callback summons Sylph and awards 2000 experience exactly once.
SylphSummonedReload preserves all four B flags up, empty plate
triggers, moved blocks, Sylph's home at (70662,105677,1584), isIn and
FirstTime true, and metConnor 0. Final stats are level eleven
[61,80,25,10,3112]; inventory, AI/damage settings and GOG Options.cs
are unchanged. No reward is repeated on reload.

Evidence: earned-sylph-summoned/1794027970800884800,
sylph-summoned-audited-native.log and sylph-corridor-audit.log under
kq8-artifacts. The two earlier failed routes remain documented below.
SylphSummonedReload was the verified campaign boundary for this
step; the subsequent conversation check is recorded above. Her item
quest and the remaining Dead City campaign are still incomplete.
[Automated command and checkpoint](docs/dead-city-progression.md#the-sylph-pressure-blocks)

## 2026-11-07 First Sylph plate verified; full route remains open

The first block and fresh-process reload passed in 52.94 seconds
from WesternRockReload. Bound movement keys physically push block15
off trptrp15. Its original Off callback raises trip15, sets B15 up
and creates flame.port501. FirstSylphBlockReload retains the moved
block at (56803.633,120754.625,950), an empty plate trigger and the
tower flame. The other three B flags remain down; Sylph is absent
and no appearance reward is given. Stats [61,80,25,10,1112], inventory,
AI/damage settings and GOG Options.cs are unchanged. Evidence:
earned-sylph-first-block/1794027010744231100,
sylph-first-block-final-native.log.

The first test draft, 1794026925710997100, completed and saved the
push but failed at 43.45 seconds on incorrect expected log wording.
The corrected test checks the actual plate animation event and
saved flag. This was a harness error, not a failed push.

The remaining-three-block continuation has two real failures:

- 1794027170136062000, 64.90 seconds: block14's plate was released,
  but the departure path kept pushing it down the road until higher
  ground stopped the object. No continuation save was produced.
- 1794027397345330500, 73.42 seconds: sideways departure cleared
  blocks14 and13. The approach to block12 then repeatedly hit
  torch.dt4 head-on, ending on update1043 near (69650,80390,1248).
  The offline planned line missed the torch, but the live running
  path drifted into it. No continuation save or appearance award
  was produced.

Stopped native retries after these two failures and marked the
full-puzzle regression known failing pending a steering/clearance
audit. At that point FirstSylphBlockReload was the latest verified
save. The audit and subsequent successful continuation are recorded
above; no engine rules were changed in either step.
[Commands and evidence](docs/dead-city-progression.md#the-sylph-pressure-blocks)

## 2026-11-07 Earned western Rock and three archers

The two-process continuation passed in 155.92 seconds from the
genuine FerrymanKnowledgeReload. Connor exits the boathouse, uses
the earned Mace against BowGuys16, 15 and 17, then visibly clicks
the Rock placed by WORLDINV.CS at (56446,125813). Each archer awards
200 experience once, on updates 421, 525 and 621; pickup is on 886.
WesternRockReload retains one Rock, both weapons, the three defeats,
Ferryman topic 4 and KnowAboutFeather, with level eleven stats
[61,80,25,10,1112]. No Feather is granted. God mode and AI-off are
false, and GOG Options.cs is unchanged. Evidence:
earned-western-rock/1794026411163329300 and western-rock-final-native.log.

The first attempt, 1794026311032000700, failed after 46.32 seconds.
It killed BowGuys16, then tried to approach within 300 units of
BowGuys15's center and stopped against its body at distance 575.
The correction uses a 900-unit arrival radius for the two actor-center
marks, beginning normal attacks outside their colliders. Combat
and movement rules were not changed. The failed trace remains in
western-rock-native.log.

The original startup script explicitly loads trip5/triptrp5, and
rockme.cs accepts Rock for these pressure plates. This establishes
their presence, not a reachable route. The offline search was
extended to the full 262144-unit terrain domain with the documented
walkable slope limit. It still stops 7742 units from the trip5
approach and 15917 from the skull approach. These are numeric
diagnostics only: they do not prove that ordinary play cannot reach
either place. No portal or plate solution is claimed.
[Exact automated command](docs/dead-city-progression.md#the-western-rock)

## 2026-11-07 Installed regional patches now take priority

The original GOG installation's 22 regional patch files were being
bypassed by archive-only lookups. Both named reads and script/object
enumeration now select the installed correction first. The script
coverage tool uses the same folder index and includes GAME/patch.
The asset regression failed on all 22 selections before the fix and
passes after it, including Dead City's return callback reactivating
all four outward portals. The first draft of this test had a missing
String conversion; it was corrected before running the red check.

All 878 standard workspace tests pass. The native loading regression
passed in 57.95 seconds across all 12 regions, each rendering 30
frames. Logs: world-patches-before.log, world-patches-after.log,
world-patches-workspace.log, world-patches-regions.log and
world-patches-coverage.log in kq8-artifacts; native runs under
region-tests/23456-*.

Coverage now exposes KQConner::inTrap and removeFromTrap as missing
in the patched Barren elevator and IceWorld world scripts. Barren's
startup logs the former as unknown. Q201 asks the separate study
session for exact membership, return-value and removal behavior.
These elevator cases are **not verified**; the loading success does
not establish campaign correctness. Separate study remains unavailable
because its agents report the provider usage limit. No guessed engine
semantics were added.

The skull approach audit found a steep ridge rather than just an
overly conservative path cutoff: relaxing the offline planner to the
documented walkable normal still stops about 15,917 units short.
No new native skull route was attempted, no collision rules changed,
and no campaign state was granted. The last earned checkpoint remains
FerrymanKnowledgeReload; the portal/plate access route remains open.
[Source and exact automated commands](docs/world-file-selection.md)

## 2026-11-07 Ferryman introduction, knowledge and description lookup

The final earned five-process sequence passed in 319.03 seconds.
Connor enters the boathouse, clicks Ferryman through visible
gameplay rays and completes all four
introductory topics. Each ends through its original final line.
The first awards 2000 experience once; the third sets
KnowAboutFeather; the fourth awards 3000 once and raises Connor to
level eleven. FerrymanKnowledgeReload retains [110,80,25,10,512],
both weapons and metConnor 4. No Feather item is granted. AI and
damage remain enabled, and GOG Options.cs is unchanged. Evidence:
`earned-ferryman-topics/1794024289590037100`.

The earlier third-topic run rejected `invClick Feather` because Rust
required the full type name. Items rule 2 already defines the short
name, so this command now uses the existing prefix helper. The
script-dispatch regression failed before the fix and passes after
it; all 878 standard workspace tests pass. The final native check
also verifies the accepted original command on update 366. Its
message stays '76 0 0 1', the installed default. The earlier baseline
`1794023765220707000` passed the quest sequence in 317.13 seconds
before this command correction. Script coverage regenerated unchanged.

The initial sequence `1794023646379767500` completed and saved topic
one but failed a test assertion with the wrong log wording. Its
86.70-second failure was in the harness, not the conversation.
Later dialogue branches, item offers and the actual skull/feather
route remain open. The portal/plate source audit is diagnostic only;
it has not established the next playable route.
[Exact commands](docs/dead-city-progression.md#the-ferrymans-introductory-topics)

## 2026-11-07 Earned boathouse guard victory and reload

The two-process check passed in 72.82 seconds from RiverWeeperReload.
Connor changes view while standing, readies the earned Mace through
the melee HUD slot and follows the cleared road to skeleton38. One
ordinary Shift-click hit defeats the guard on update 282. Death
completes on 317 and awards 300 experience once. BoathouseGuardReload
retains level ten, stats [94,75,23,9,632], both weapons, third-person
view and the three defeated river-road enemies. AI and damage remain
enabled, and GOG Options.cs is unchanged. Local evidence:
`earned-boathouse-guard/1794023435988353000`.

This adds an earned campaign regression, with no engine-rule changes.
The Ferryman topics and the remaining Dead City quest are still open.
[Exact command](docs/dead-city-progression.md#the-boathouse-guard)

## 2026-11-07 Earned crossbow clears the river Weeper

The two-process campaign check passed in 76.51 seconds. From the
genuine `WesternPatrolReload` save, Connor selects the Small Crossbow
through the normal HUD, turns toward weeper15 in first person and
shoots through visible gameplay rays. Ten ordinary projectile hits
defeat it on update 395. Its death completes on 415 and awards 575
experience once: level nine becomes ten, health 11 becomes 100,
and the remaining experience is 332. The fresh `RiverWeeperReload`
retains stats [100,75,23,9,332], both weapons, first-person view and
the defeated Weeper, without another award. God mode and AI-off are
false, and the GOG Options.cs is unchanged. Evidence is local
`earned-river-weeper/1794022916871220500`.
All 877 standard workspace tests pass after the final input changes.

The new ranged route uses the normal ranged HUD slot and existing
shot path. Its visibility check needed the ranged aim mask; the
plain interaction mask excludes ordinary enemies. In first person,
the replay must turn Connor before requesting the visible shot.
Original damage, collision, animation and enemy rules are unchanged.

Earlier attempts never fired: third-person preflight encountered
doorway2 and used the wrong target mask; F2 during stoprun stalled
movement; standing F2 reached the firing point but the same mask
rejected the enemy; the corrected-mask run needed an ordinary turn
to bring it on screen. Logs remain in `dead-road-riverweeper`
(`1794022218511`, `1794022339903`, `1794022499420`) and
`earned-river-weeper/1794022717757448500`.

The mid-transition F2 case remains open as Q200. Forward stays active,
but the current Rust refresh replays stoprun after its transition
finishes and holds the last frame. The existing Q193 note is not
precise enough to change that behavior without study. This route
switches view while standing; it does not fix that separate case.
The reliable western-patrol replay and the boatman, skull, feather
and scales still remain open. [Route and command](docs/dead-city-progression.md#the-river-weeper)

## 2026-11-07 Western patrol victory, reload and repeat failures

The supplied exploratory encounter defeated skeleton55 on update 556;
its death completed on 591, awarding exactly 500 experience. The
genuine `WesternPatrol` save has 11 health and 2317 experience at
level nine. Its independent fresh-process reload passed in 10.14
seconds and retains both weapons without another award. The GOG
Options.cs remains unchanged. The verified saved checkpoint is now
`WesternPatrolReload`, but a reliable replay of this fight is open.

Two canonical encounter checks failed. Plain-swing retreat ended in
death on update 592 with the enemy at 15 health. The documented
Shift-click big swing was then checked through the existing input
path: two hits left the enemy at 10 health, but Connor's health fell
below zero on 586 and the route observed Die on 590. Stop further
melee variations. These do not establish an engine defect. Audit
ordinary ranged combat or a specific input issue before another
encounter attempt. The ignored route regression is explicitly
marked known failing; the reload test is a separate passing check.

Local evidence: successful exploratory route
`dead-road-suppliedpatrol/1794021424532`; failed canonical cases
`earned-western-patrol/1794021520583052600` and
`1794021685168491800`; passing reload
`western-patrol-victory-reload/1794021785994312500`.
[Checks and exact commands](docs/dead-city-progression.md#the-western-patrol)

## 2026-11-07 Boatman approach and input handoff

The supplied river run reached its final waypoint at update 1044
with 11 health, then waited for a save scheduled at 1500. A pursuing
skeleton38 killed Connor on 1108 during that idle wait. The process
was stopped after the recorded death; no new checkpoint was earned.

Two continuous boatman attempts reached the real Ferryman click and
his original 2,000-point award, restoring 100 health at level ten.
The first then timed out swinging at skeleton38, who had stayed at
his authored position 16,341 units away. The next used that original
road, but stopped at the talking spot: a scripted camera turn cleared
turn intent while the test kept holding Right. Original movement
rules require a release and re-press. Stop blind variations of these
routes; validate this specific input correction in a focused
conversation fixture before resuming. These runs are local
`dead-road-ferrymanroad/1794020163924` and `1794020324535`.
Neither completed the first topic or produced a campaign save.

The focused turn-input correction passed in 12.35 seconds. It
releases the held turn on update 13, leaves the conversation area
on 47 and sends TalkExit once on 85. The fixture positions Connor
at Ferryman and starts the original conversation directly. It uses
ordinary key events thereafter, with normal AI and damage. Its first
run reached the movement result but selected Options instead of
Save because Load was disabled in the empty save directory. The
corrected fresh-slot menu sequence passed and preserved GOG options.
All 877 standard workspace tests pass. The earned campaign
continuation has not passed yet.
The final focused rerun passed in 12.75 seconds.

The post-fix campaign run ended earlier on the river road: two
skeleton55 hits left 22 of the starting 47 health, and weeper15's
two drains killed Connor on update 753. It did not reach Ferryman.
The saved, verified boundary remains `CorridorSuppliesReload`.
Stop running-route variations. A supported next plan must address
the road enemies, using the earned weapons and the existing combat
studies, before claiming a reliable boatman continuation. The
Small Crossbow is carried, but a ranged encounter with these enemies
is **not tested**. Preserve the logs in
`dead-road-ferrymanroad/1794020859531`; no enemy rule was changed.

## 2026-11-07 First-hall supplies recovered

The three-process regression passed in 166.50 seconds. It uses
ordinary movement and visible clicks to recover the four remaining
Mushroom drops, saves in the hall, then consumes each on the return.
The final `CorridorSuppliesReload` has 47 health, level nine and
1,817 experience. The Mace and Small Crossbow remain carried; the
Mushrooms are gone and Cell04 stays closed. The GOG Options.cs is
unchanged. [Route and exact command](docs/dead-city-progression.md#recovering-the-remaining-first-hall-supplies)

The first southbound attempt hit flametow.10 repeatedly and stopped.
Original prop and door bounds identify the narrow west-side gap.
Walking through it at x 161885 with a 90-unit waypoint radius passed
in the subsequent exploratory run and the canonical regression.
No collider or combat rules changed. The river route with these
recovered supplies is the next check; the prior fatal route remains
documented below.

## 2026-11-07 River approach stopped by low health

The distinct running route toward the boathouse started from the
latest verified `OuterGuardReload` (27 health). It passed skeleton55
without attacking, but two hits on updates 403 and 420 left 2 health.
At the western turn, weeper15's bolt began draining Connor on update
607. Pulses on 611, 615 and 619 reduced health to 1, 0 and -1, then
requested death. The route did not reach the boatman or create a new
earned checkpoint. Evidence is local
`kq8-artifacts/dead-road-boathouse/1794019064701`.

The current save carries the Mace and Small Crossbow but no healing
items or active potion. Four uncollected Mushroom drops remain in
the already-cleared first hall, providing a possible ordinary supply
route before another river attempt; recovering them and continuing
is **not tested**. The northern side of the patrol is not an established
detour: the conservative offline planner cannot reach (105000,155500)
and stops at y 153250. Do not infer a route from its closest-point
output. Further western melee variations remain stopped as recorded
below. Enemy rules and health values were not changed.

Original reaper.cs gives 2,000 experience once on first interaction
and advances four conversation topics toward the Feather quest.
Ferryman is at (57071,193699,1050) in reaper.kq. The planner's solid
building bounds cannot establish the boathouse's real entrance.
That entrance, the conversations and their fresh-process save/reload
still need automated coverage. The campaign boundary is unchanged.

## 2026-11-07 Outer guard input audit and victory

The failed retreat approaches inherited the road’s enabled Run
toggle. The movement log shows running throughout the intended
walking approach. The replay now presses the configured Run key to
switch to walking before retreat input begins.

The distant approach then timed out following the guard. MONSTERS.KQ
assigns it a patrol, and its walking speed exceeds Connor’s. The
closer approach intercepts that patrol. The corrected exploratory
run defeated skeleton56 with all 27 starting health. The subsequent
two-process regression passed in 66.37 seconds and restored the
victory at 16 health, level nine and 1,817 experience. It verifies
missed enemy attacks, the Mace hits, one 450-point award and a fresh
reload. The original failed runs remain documented below.
[Check and route](docs/dead-city-progression.md#the-outer-mace-guard)

The next audit found that retreat input assumed every enemy hit at
halfway through its attack. It now waits for the actual `Do` cue in
the loaded animation. With both input corrections, the outer guard
regression passed in 66.89 seconds and restored all 27 starting health,
level nine and 1,817 experience. These changes affect the unattended
player, not the engine's damage or animation timing.

Two western patrol attempts from the earlier 16-health
`OuterGuardReload` ended in death. The first counterattacked before
skeleton55's actual hit cue and died on update 511, with the enemy
at 127 health. After the cue correction, more enemy attacks missed,
but two hits still killed Connor on update 616; the enemy had 28
health left. Stop variations of this encounter. Its original-runtime
comparison is **not tested**; these failures do not establish an
engine defect. Local `dead-road-westernpatrol` logs preserve both
attempts. The campaign boundary remains `OuterGuardReload`.
All 877 standard workspace tests passed after both input corrections.

## 2026-11-07 Junction equipment and the closed cells

The two-process equipment check passed in 36.12 seconds. Connor
takes the Mace and all three Mushroom drops, consumes each Mushroom,
and reloads with 27 health and melee strength 70. His broadsword
is on the ground where the Mace lay. Cell04 remains closed.

The first westward route stopped at Cell04. The offline planner had
omitted animated doors. Original ASwitch4.cs opens this gate from
a switch across the maze. Including the current save’s 59 closed
doors in the local planner found an outer northern route. The direct
Weeper route remains unverified. [Equipment check](docs/dead-city-progression.md#junction-equipment-and-the-closed-cells)

Two outer-corridor combat attempts failed. From the genuine
`NorthSuppliesReload` save, the first reached skeleton56 and
counterattacked, but Connor’s health fell below zero before the guard
died. The second started its approach on foot earlier and died on
update 142. The guard has 225 health, 15 hand damage and a 0.5-second
attack delay in the original data. Connor entered with 27 health.
The current replay’s retreat controller was built for the stationary
Daventry spear guard. Its earlier success provides limited evidence
for this pursuing enemy.

Stop variations of this encounter under the two-attempt rule.
The verified campaign ends at `NorthSuppliesReload`. Before another
attempt, audit the live input and movement record against the existing
combat notes and establish a distinct, supported plan for this enemy
or another route. Original-runtime comparison of this fight is
**not tested**. The failures are in local `dead-road-outerguard`
and `dead-road-outerguard2` logs. All 877 standard workspace tests
passed after the equipment check.

## 2026-11-07 Northern maze junction

The next group is a mace skeleton and two archers. The exploratory
run defeated them with 36 health left. The first canonical replay
died after circling outside an archer waypoint under fire. Its log
records repeated distances of 323–329 units against a 235-unit
arrival radius. Raising the three combat radii to 400 units allows
the player to start attacking earlier.

That two-process check passed in 66.44 seconds. It consumed the two
earned Mushrooms, awarded the group’s 650 experience once, and
reloaded all three enemies as defeated. The final save has 12 health
and 1,367 experience toward level ten. The Mace and three Mushrooms
they dropped are available for the western route. All 877 standard
workspace tests passed. [Route and command](docs/dead-city-progression.md#the-northern-junction)

## 2026-11-07 The three guards beyond Death’s gate

Two Windows processes verified that taking the first hall’s dropped
broadsword equips it, puts Connor’s Small Axe where the sword lay and
increases melee strength from 60 to 62. The crystal and exchanged axe
survived reload. The test passed in 28.98 seconds.

The equipped route clears both swordsmen and the archer. Connor uses
the crystal once, reaches level nine, and a third process restores
all three enemies as defeated with 80 health and 717 experience
toward the next level. The release test passed in 84.55 seconds.
The two-process continuation takes the guards’ two Mushrooms and
reloads at the northwest passage at the same 80 health. It passed in
47.97 seconds. All 877 standard workspace tests passed before this
additional replay. The two earlier fatal attempts
are documented below. The next northern junction has a separate group of
guards. [Automated route](docs/dead-city-progression.md#the-three-maze-guards)

## 2026-11-07 Beyond the spike gate

From the earned maze key, the two-process spike gate regression
passed in 90.29 seconds. `AcrossMazeGate` saves Connor on the far
side at y 105245 with 40 health. Two longer attempts to reach the
northern junction ended in combat, so that stretch remains unverified.
In the first, Connor killed the archer but was caught farther north.
In the second, the two melee skeletons and archer killed him near
the gate. The earlier hall fights left a healing crystal and a
broadsword available in the earned key save. [Test and route](docs/dead-city-progression.md#crossing-the-spike-gate)

## 2026-11-07 Death's hall saves and maze key

The first hall’s four pedestals open the doors to the letter tiles.
In the eight-launch regression from `FirstHallReload`, Connor
activated all four, saved in the hall, jumped to D, reloaded and
finished E, A, T and H. Death’s key sequence ran and a new process
restored the awarded key. `MazeKeyReload` has 80 health, level eight
and 1,197 experience. The regression passed in 740.44 seconds.

Before this fix, restoring an earned tile-entrance save left Connor
walking normally across the start strip. The disk format now retains
his tile controller and rebuilds its 64 stone references from the
restored world. A save during the jump holds both the puzzle state
and its playing movement. The compatibility path recognizes the
exact initial hall position in older saves. Later letter and jump
progress cannot be inferred in general from those older files.
The half-jump, original older entrance save and two-phase teleport
checks passed in 64.97, 36.27 and 98.67 seconds. All 877 standard
workspace tests passed. A single from-New invocation through the
maze key remains untested.
[Commands and evidence](docs/dead-city-progression.md)

## 2026-11-07 Dead City entrance archers and Paddle

The two-launch campaign replay passed in 158.21 seconds from
`DeadCityReload`. It restored one Paddle and both defeated archers,
with Connor at level seven, 58 health and 137 experience. The first
run walked back after the entrance script had already moved Connor
forward, and the archers killed him. The corrected route waits for
the conversation and fights from the script’s actual endpoint.
The road past the hall reached a locked spike gate. Original
`spmove.cs` requires the Key to Death’s Maze, supplied later by
`keycycle.cs`. The paddle pedestals and Death's hall come before
the skull on this route. [Commands and evidence](docs/dead-city-progression.md)

## 2026-11-07 Ring of Light and Dead City arrival

Five Windows launches from `AshesReload` verified the return portal,
the road back to the Wizard, the four casting movements and a
freshly reloaded Ring of Light in 396.95 seconds. The castle exit
first stopped short when its route relied on coasting into the
trigger. The passing regression crosses it with the normal forward
control. With the ring, the original tomb script sets its travel flag
and offers the Dead City portal. Dead City's `ShadBat.cs` removes the
earned ring and records the Shadow's defeat. The initial test wrongly
expected the ring to remain in Connor's inventory. The tomb approach,
gate crossing and fresh Dead City load passed in 214.44 seconds across three
Windows launches. The reloaded save has 60 health and 257 experience.
All 876 standard workspace tests passed. A single invocation from
New Game through Dead City remains untested. The campaign evidence combines a fresh Normal
start with its earned disk saves.

Dead City's good skull, the statue that produces the feather, and
the scales are the next campaign checks. The optional Daventry and
castle branches, later regions and complete ending remain open.
[Commands and evidence](docs/daventry-progression.md#return-the-ashes-and-earn-the-ring-of-light)

## 2026-11-07 Earned Castle Daventry entry and Ashes

The waterfall save now continues into CastleD through the cave and
the original region prompt. The three-process entry check passed in
203.98 seconds. The CastleD replay operated the outer light, waited
for the fireplace passage to open, collected one Ashes and reloaded
it in a fresh process. It passed in 118.38 seconds. The final
`AshesReload` save has 60 health and 207 experience. The Wizard
is still waiting for delivery. All 876 standard workspace tests passed.

The first approach reached the fireplace while its door was opening
and stayed pressed against it. Loading after it opened allowed passage.
A stone corner stopped the next route, which passed with greater
clearance. Neither issue required changing collision or disabling
enemies. Earlier Normal campaign saves supply the starting state.
A single default invocation from New Game through the Ashes remains
untested. [Campaign commands and original scripts](docs/daventry-progression.md#enter-castle-daventry-and-collect-the-ashes)

## 2026-11-07 The village fountain and the waterfall puzzle

Continuing the Wizard's two-ingredient save, Connor healed from 5 to
60 at the fountain. A second process restored his full health. The
road from there crossed the large bridge and entered the waterfall
rope trap. He climbed the rock face, pushed the bricks, gained 50
experience and regained control. A fresh load preserved 157 experience
and the change of waterfall. The three unattended checks passed in
135.27, 114.65 and 148.73 seconds. The route beyond the falls into
Castle Daventry and the return with the Ashes remain open in campaign
play. [Reproduction commands and inputs](docs/daventry-progression.md#the-waterfall-road-to-castle-daventry)

## 2026-11-07 Earned Shadow encounter and Wizard deliveries

The ordinary route from the urn now reaches the Shadow. In five
Windows launches Connor climbed out of the church, defeated the
archer and completed the twelve-movement encounter. The resulting
save had 46 health and 82 experience. A crossbow pickup assertion
initially counted two log lines for the same pickup. It now counts
the inventory event, and checks the saved crossbow quantity.
The first walking route out of the graveyard also exposed a real
in-game death at the hands of two zombies. Using the bound Run key
took Connor to the Wizard with 34 health and 107 experience in the
265.47-second two-process regression. From an earned
Wizard save the three-launch delivery and reload check passed in
239.54 seconds. All 876 standard tests passed.

The next required campaign segment goes through the waterfall cave to
Castle Daventry for the Ashes. The roof ambush variant, the Lake Sword
variant of the Shadow encounter, the Ring of Light and ordinary entry
into Dead City remain unverified. The continued campaign uses real
disk saves between processes. A single from-New invocation through
both deliveries has not been run. [Campaign route and commands](docs/daventry-progression.md#the-shadow-and-the-wizards-ingredients)

## 2026-11-07 Original menu selection masks

The installed main menu mask changes pixels only in the selected row,
wraps after 16 frames and uses a 100 ms real-time frame interval.
Four Windows launches covered Main, Options, Graphics and Keyboard.
The initial check missed the Graphics update because it logged only
timer-driven redraws. Checking the actual redraw path also covers
changes painted while an input event is being handled. The native test
passed in 15.54 seconds. [Menu details](docs/FEATURES.md#menu-selection-masks)

## 2026-11-07 Original HUD frame timing

The church Candle level-up now plays the installed flame and equipment
flashes at ten frames per second. The 17-frame effects show frame zero
again at 1700 ms and hide at 1800 ms, reproducing the original's final
interval. The Windows replay observed the first draw after expiry at
1846 ms. All 876 standard workspace tests passed. [Frame behavior](docs/FEATURES.md)

## 2026-11-07 Church urn opens the tomb door

The next two Windows launches continued the fresh campaign's Candle
save through the urn and a fresh-process reload. The door was open,
Connor retained the Candle and the urn award raised his experience
from 12 to 47. The test passed in 108.96 seconds. The next Daventry
checkpoint is the Shadow encounter. [Command and evidence](docs/daventry-progression.md#church-urn-and-tomb-door)

## 2026-11-07 Fresh Normal New Game through the church Candle

The default church regression passed in 1493.97 seconds. All 18 actual
Windows launches used only saves earned during this run. The final
`CandleReload` slot contained the dead hero’s ring, Rope and Hook and
Candle. Connor had 60 health at level 6. [Campaign evidence](docs/daventry-progression.md#church-candle)

## 2026-11-07 Earned the church Candle

From the earned church roof, Connor used the second rope to descend,
picked the Candle through the normal camera and kept it on a fresh
launch. The four-process test passed in 180.60 seconds. His save
contained the Candle, Rope and Hook and dead hero’s ring, with 60
health at level 6. The next story check is pushing the urn and opening
the route into the tomb. [Evidence and command](docs/daventry-progression.md#church-candle)

## 2026-11-07 First-person camera and combat

F2 selects the original actor-relative camera and movement lists.
Daventry's earned Small Axe struck the coffin lid with its first-person
animation. A separate Dead City weapon fixture fired one Small Crossbow
bolt with the first-person attack cue. Changing views while a script
owns a movement can leave its outgoing model active until the movement
ends. A menu save now retains both pieces of state. A church climb
started in first person forced third person and restored the original
view after a fresh-process dismount.

An integrated weapon-draw replay initially opened the menu three
updates later than requested while the renderer was busy. The outgoing
movement had already ended by then. Timed menu replays now allow at
most one simulation update per rendered frame, so the scheduled save
can inspect the intended animation. Near clipping, other weapons
and specialised controller branches remain open.

The five first-person Windows regressions passed in 367.63 seconds.
The standard workspace suite passed 875 tests. Three additional
original-file checks passed, and the release executable opened
New Game on Normal, entered Daventry and rendered 80 frames.
The earned Daventry scenarios use campaign saves. The crossbow
scenarios are focused fixtures with supplied equipment.
The commands are in the [README](README.md#automated-checks).

## 2026-11-07 Resumed a saved church climb and reached the roof

The original throw keeps the menu closed until Connor can accept input.
Once hanging, Connor saved on frame 22, restarted, advanced to frame 23
and climbed out onto the church roof. A first build resumed the motion
but triggered the upper trap while he was stationary. Retaining the
previous trap check position delayed that trigger until his actual move.
Two Windows launches passed in 82.10 seconds. The Candle remains ahead.
[Command and evidence](docs/daventry-progression.md#church-roof)

## 2026-11-07 Earned rope at the churchyard

The Windows test reached the churchyard from the previously earned mill
save with AI and damage enabled. A fresh process loaded the save made
inside the first church trigger. The upward hook appeared and the rope
could be selected. Two launches passed in 120.77 seconds. The earlier
build lost the active anchor at this point. Saving an active climb
and reaching the Candle are separate checks.
[Command and evidence](docs/daventry-progression.md#churchyard-rope-place)

## 2026-11-07 Fresh Normal New Game through the watermill rope

The unattended Windows test passed in 1405.41 seconds across 14 launches.
It earned every prerequisite from an empty save directory and checked two
ways of continuing after the tree fell. Connor collected the rope in the
running world and after loading a tree save. Both routes opened the mill
door, made the two jumps, entered the original rope trap and took the
placed rope through a visible click. Each route then reloaded the result
in a new process. Both final saves contained one rope and one dead hero’s
ring, with Connor at level 5, 35 health and 122 experience toward his next
level. The next campaign check is the church climb and the Candle.
[Command and evidence](docs/daventry-progression.md#watermill-rope-and-hook)

## 2026-11-07 From the hero’s ring to the watermill

A separate Windows regression took the fresh Normal campaign’s final
ring save to the mill in 131.20 seconds. Connor followed the northern
ridge and western descent, struck the tree with his Small Axe and
finished its scripted falling sequence. The resulting save has 50
health, the ring, the axe and the tree-down flag. The original script
loaded both fallen-tree objects and the dock. The Windows viewer now
registers their physical surfaces during play. The original-data test
matched both tree contacts and 375 walkable dock contacts against a
world reloaded with the same objects. The later rope test above covers
the mill door, stopped millstone and upper platform in play.
[Watermill route](docs/daventry-progression.md#watermill-tree)

## 2026-11-07 Fresh Normal New Game through the ring and disk reload

The full Windows regression passed in 951.45 seconds. It started with
an empty save directory and used nine viewer processes. The last one
loaded the ring save, saved again and exited through the menu. Connor
had one dead hero’s ring, 50 health at level 5, an open coffin, an
unlocked tomb door and the archer recorded as defeated. The game read
the supplied GOG installation throughout. Enemy AI and ordinary damage
were active. The original Options.cs passed the byte comparison.
[Route and reproduction command](docs/daventry-progression.md#verified-through-the-dead-heros-ring)

## 2026-11-07 Dead hero's ring earned and reloaded

Linked menu saves now cover Normal New Game through the dead hero's
ring. The original archer died in combat and the axe opened the
hero's tomb. From an earned HeroDoor save, Connor pushed the coffin,
clicked the ring from reachable ground and saved again. A fresh
process reloaded it at level 5 with 50 health. The ring, open coffin,
unlocked door and defeated archer all persisted. The [route and
command](docs/daventry-progression.md#verified-through-the-dead-heros-ring)
distinguish this campaign chain from the separate retreat diagnostic.
The Shadow, Candle, Ashes and Wizard exchanges still require their
own complete progression from this boundary.

## 2026-11-07 Fresh Normal New Game through the cottage Crystal and Wizard

The three-process garden regression passed in 399.88 seconds from a
fresh save directory. Connor earned the cottage shield, the Crystal,
eight mushrooms and then the original Wizard rewards. GardenWizard
held all three supplies. The Crystal provides a recovery item for
the hill archer. Two garden-only attempts had reached actual melee
range, but both ended in Connor's death before he earned the ring.

## 2026-11-07 Connor's original view-specific asset tables

The viewer's third-person base and weapon movement lists come from
the sections named by the installed Connor.kq. Automated checks also
resolved every first-person weapon file, the arm skin entries and
the authored idle and broadsword attack models from GAME/Common.
The README gives the source-check command. First-person camera and
controller integration remain open.

## 2026-11-07 Garden supplies through the windmill and Henchman

The GardenWizard save led to thirteen mushrooms at the hillside,
nine at the axe and two beyond the guard. The garden windmill test
and its fresh-process axe check passed in 215.34 seconds. The duel
and west-yard reload passed in 133.09 seconds. An independent run
from the earlier axe save passed in 132.91 seconds. Both loaded
WestYard with 40 health. The shield is now used at the outward
doorway after the last spoken line returns control.

## 2026-11-07 Eight mushrooms carried from the cottage to the Wizard

A two-process Windows test loaded the VillageShield checkpoint from
the verified Normal campaign. Connor opened Sarah's basket, picked
three more mushrooms outside, acknowledged the Jumping tutorial and
saved GardenMushrooms. A fresh process loaded it and walked to the
Wizard. The new save holds eight mushrooms, one shield, Piece1,
Mask1 and Magic Map. All three outdoor pickups stay gone. The test
passed in 327.90 seconds with damage and enemy AI enabled. The
[route notes](docs/daventry-progression.md#road-to-the-heros-tomb)
give the command. Carrying these supplies to the hero's tomb is open.

## 2026-11-07 Road from the windmill to the hero's tomb

Two automated runs loaded the WestYard slot earned from Normal New Game.
The first stopped against a pine. The second walked around it, made a
WestRoad menu save at 21 health and reached the hill below the tomb. The
archer killed Connor on update 982, before he reached the steps. The
hero's ring and the route into Dead City remain open. See
[the route notes](docs/daventry-progression.md#road-to-the-heros-tomb)
for the damage record and the original sources for more supplies.

## 2026-11-07 Earned Henchman defeat and west-yard reload

The two-process Windows test passed in 131.52 seconds. The prepared
windmill save contained a shield, four mushrooms, the Small Axe and
the map. Connor used the shield at 615, fought within the original
melee reach and exhausted the four mushrooms. The guard entered Die
at 817. At 907 his final animation ended, Connor received 30
experience and reached level 4, and the original script returned
control and removed clicker2. The GuardDuel menu save had 40 health.
A fresh process loaded it, walked beyond the guard at update 45
and saved WestYard with 40 health. The guard and click target stayed
removed. AI and damage stayed active and the GOG options byte check
passed. The two-process windmill acquisition and axe reload passed
in 178.21 seconds. The onward hero's ring route remains open.

The same duel test also passed without any supplied checkpoint in
640.92 seconds. Five Windows processes followed the original menu saves
from Normal New Game to WestYard, ending at level 4 with 40 health.
The guard entered Die at 813, completed at 903 and stayed removed
across the reload. This is the current verified campaign boundary.

## 2026-11-07 Post-Henchman save audit

The original death script completed, awarded 30 experience and created
hm_dead.kqs in the prepared duel. The old replay reported the removed
fighter as missing before saving. After using the recorded corpse,
the first integration still missed a 150-unit test waypoint and never
started its attacks. The guard's own position and Connor's melee reach
establish the correct encounter boundary.

At that boundary a second run defeated the guard, saved GuardDuel,
loaded it in a fresh process and crossed the west opening at update 46.
Both the guard and clicker2 stayed removed. The final assertion expected
identical health after standing in the yard. The original sprigwnd3
archer actually hit Connor five times, taking health from 40 to 23.
Verify the saved level, other stats and removal records, and account
for damage from the live world after loading. Save soon after crossing
instead of waiting in the archer's line of fire.

## 2026-11-07 Cottage basket and Wizard reward verified

The camera obstruction from the audit below is resolved. The walking
replay holds its click while the intended item is outside the viewport,
under a panel or behind another object. It uses the ordinary camera-drag
input until the normal pixel ray reaches the target first. In the
previously obstructed case the ray selected the stone mother at update
120, then the basket at 123. The original basket script gave five
mushrooms. The prepared Wizard slot kept them, one shield and the
original Wizard rewards. The two Windows tests passed in 391.26
seconds, covering the seeded continuation and the independent Normal
New Game shield pickup, fresh reload and timed expiration.

## 2026-11-07 Cottage basket replay audit

One uninterrupted supply route opened the basket, carried five mushrooms
and the shield to the Wizard, completed the original conversation and
saved the earned piece and map. The later windmill leg earned the Small
Axe and kept four mushrooms and the shield. The prepared run has not
passed on every fresh start.

The first attempted integration put the camera inside the petrified
mother's click box. The ray selected St_smom at distance zero, so the
basket remained full. A second western approach stopped at a real
cottage wall 355 units from its waypoint, before issuing the click.
Stop varying landmarks. The saved actor and camera traces from the
successful and failed runs, the original clickable boxes and cottage
BSP are available to locate a shared, visible pickup position. Only
count the branch after the normal on-screen ray and original basket
script succeed in a fresh run.

## 2026-11-07 Earned shield from Sarah's cottage

A Normal New Game route opened Sarah's door and collected the shield
in the east room. Both camera rays hit the intended object first.
The real menu saved the unconsumed potion. A fresh process loaded it
and used the normal slot-5 key. Protection rose from 0 to 50 at
update 12 and returned to 0 at 312. The three slots document the
earned potion, its active timer and its removal. The integrated test
passed in 146.04 seconds with damage and enemy AI on. The original
Options.cs byte comparison passed. The full four-supply detour and
the Henchman encounter remain open.

## 2026-11-07 West of the windmill

The two ordinary attempts to get past the stationary guard stopped.
The first jump hit the left fence. The second route crossed the
windmill doorway outward and continued towards a clear westward
opening. Three spear hits killed Connor before he reached that opening.
The hero's ring and its reload remain unverified. The campaign notes
record the two runs and the original village supplies that can be
earned before entering the windmill.

The separate four-item walking route stopped at the original cottage
door, then at an interior waypoint on the second run. Opening Sarah's
door and entering the east room are verified. Neither run clicked the
potion. See the Daventry campaign notes for its reach and visibility
check. Full encounter and campaign completion remain open.

## 2026-11-07 Ordinary combat death and delayed game over

Connor's pending death and his accepted death animation now survive
separate Windows processes. Equipped attacks and weapon swaps keep
their normal movement-end gate. The integrated two-process crossbow
and reincarnation check passed in 53.87 seconds. Temple 4's vortex
defeat regression passed in 48.69 seconds. Two Dead City cue schedules
verified whether a second hit arrives before or after Die has entered.
That final check passed in 48.21 seconds. The earlier failing
assertion is recorded in MODLOG.

657 core, 155 data, 7 audio and 41 viewer regular tests passed. The
ordinary and elemental death checkpoint tests also passed in the
implementation worktree. First-person exit, the remaining specialised
controllers and original Sierra save comparison are open.

## 2026-11-07 Pickup tutorial implementation

The integrated candle and watermill test passed in 66.11 seconds.
The first quest message opened 45 updates after pickup and the rope
message opened 68 updates after pickup. The original Dead City and
Temple 1 startup command ordering passed in 13.35 seconds. In a
separate three-process test, the cottage health tutorial opened at
401, exactly 45 updates after the mushroom receipt. All three saves
kept four remaining mushrooms and Connor's first-health flag across
the CastleD round trip. The portal test passed in 137.92 seconds.
The Normal New Game Wizard route passed in 229.76 seconds. It crossed
the farm after the help popup, received the quest piece during the
conversation, displayed the queued item and map help, and saved the map.

655 core, 155 data, 7 audio and 41 viewer regular tests passed.
The integrated viewer and its tests compile. Original runtime and
pending-event restore ordering are **not tested**. M4–M6 remain open.

## 2026-11-06 Integration build audit for pickup tutorials

The first combined cottage run loaded an older executable from the build
directory previously shared with the windmill worktree. Its slot had the
legacy flag but lacked the new help-history field. Rebuilding only the
local crates exposed a separate type error in an integration edit.
`world_build` owns an `Option<Box<Journey>>`. Two method-pointer forms
failed to compile. The implementation worktree's tested closure borrows
the boxed journey and calls its method through Rust's normal dereference.
That form is restored here. Keep the main checkout's build directory
exclusive to this checkout for subsequent tests.

## 2026-11-06 Daventry replay reaches the Henchman's attack

The earned-slot diagnostic passed in two independent Windows processes.
Both observed the original trigger and cutscene return, then crossed
west out of the doorway and reached the guard's first attack. A complete
integrated repeat passed in 138.50 s at updates 635 and 634. The full
duel and the onward hero-ring route remain open. Earlier attempts and
the original/source evidence for the separate branch around the guard
are recorded in MODLOG and docs/daventry-progression.md. No manual tests.

## 2026-11-06 Pickup tutorial source rules settled

Q196 establishes a three-second first-quest-item delay, the 4.5-second
rope delay, independent receipt and delivery gates, and stopHelp's
lasting effect on all seven flags. Development startup scripts actually
invoke that command. The earlier pickup prototype's immediate case 132
and seed-only suppression need correction before integration.

## 2026-11-06 Regional items survive travel and a Castle save

The two-process Windows test passed in 134.30 s. It starts on Normal and
finishes Daventry's original opening before leaving. A CastleD slot holds
six carried coins and seven coins left in Daventry under their original
name. A fresh process loads CastleD and returns to Daventry. Two clicks
give the seven coins once, bringing Connor's purse to thirteen. The next
item gets NoName24. The collected starting pile stays gone and the ring
retains its name, script and visibility. The original Options.cs byte check
passed. See MODLOG for the earlier fixture errors and reproduction commands.

650 core and 41 viewer regular tests passed. The installed Daventry data
check verified the restored model, click box and global name counter. The
viewer and tests compile without warnings. Original runtime and mid-flight
item continuation are **not tested**. M4–M6 and the campaign through the
ending remain open.

## 2026-11-06 Ordinary combat death studied

Q192 now has original static and installed-data evidence covering pending
Die requests, the accepted death animation, menu eligibility and the
three-second hold. An implementation worktree is using the prose note to
replace the temporary ordinary-death path and check old Rust saves.
Original runtime/native save comparison is **not tested**.

## 2026-11-06 Persistent traps return with their region

The Daventry–CastleD round trip now carries the departed region's trap
records through a save made in the other region. The native check passed
in 150.67 s across three processes. It observed one departure entry, the
silent removal of Connor before capture, mask 5 in both the Castle and
returned Daventry slots, and the original door, chest and mushroom state.
The first run exposed a second entry in the same handover. Moving removal
to region capture and gating subsequent simulation ticks fixed it using
the original route. MODLOG retains both runs and exact commands.

649 core and 40 viewer regular tests passed. The four original Dead City
spirit boxes passed regional save/restore, eligibility, old-format and
validation checks. The authored plate Lookup check passed. Script coverage
is unchanged. Original runtime, a dynamically created visitor on a full
return route and the Dead City altar campaign are **not tested**.
M4–M6 and the uninterrupted campaign remain open.

## 2026-11-06 Live indexed palette component verified

Live Graphics brightness now rebuilds indexed world images, menu art/backdrops, pointers and HUD/map/caption palettes from retained source inputs. Terrain, buildings, faces, late weapon images and ghost/dither variants share the active values; dimensions and true-colour/light-map paths are preserved. Graphics setup and film return reapply preferences. Q186's promoted-f32 gain, hardware channel-store differences, Glide exceptions, software clipping and source/adjusted haze/background rules are implemented. The separately authorized study supplied brightness.md rules 5a/7a; B used prose/readable data only.

All 851 regular tests pass (649/155/7/40 core/data/audio/viewer), plus both original-data checks. The final integrated Graphics run passes eight tests across 15 Windows processes in 426.76 s. D3D and Glide each change 0/100/0 live, save and resume from the real disk slot, and reopen Graphics with matching static artwork and unchanged original Options.cs. Both original films decode before returning through preference application. Viewer/test compilation is clean and regenerated script coverage is unchanged. Commands and local evidence are in MODLOG; no manual testing.

The earlier enhanced batch's two menu comparisons were a diagnostic error: its fixed crop included the reopened selection cursor. After stopping for a source audit, sampling excludes authored value rectangles and cursor columns. The same inputs then passed both reload cases and the complete batch. No engine constants, rendering or input times were changed to obtain the pass; MODLOG retains the failures and paths.

This completes the live indexed-palette component, not Graphics or M4–M6. Original runtime/native-original-save comparison, incoming x87 control state, final driver/texture output and complete film/true-colour/widget equivalence are **not tested**. Window-DIB system-colour substitution, graphics mode selection/live resolution, first-person/camera details, inventory/dialogue/credits scoring, remaining combat and ordinary Henchman/hero-ring routes, world-return state and uninterrupted campaign gates remain open. Next: publish this isolated component, then continue those milestone gates. The previous published spirit-trap/reaction component is c48a84c.

## 2026-11-06 Spirit traps and queued reactions verified

Q188/Q194/Q195 are implemented as a component: original spirit class/defaults/occupancy, queued stored health delta then ordinary force-1 hit, repeated Cue 1 and Cue 2 no-op, and optional trap/animation continuation. Ordinary/Choice/Talk retain ownership; lip requests, actual reaction playback, retained state name and input lock remain distinct. Wait/Move/Talk apply their own end rules. All eight Windows component checks pass across 14 processes (Wizard 52.92 s; the other seven 320.67 s). Full regular suites pass 649/153/7/38 (847 total); 52 focused controller checks and the four-box/two-cue-list original-data check pass. Final viewer/test compilation passes without Rust warnings. Generated coverage now names all four spirit traps. Existing unforced-hit and approach/speech/control-return regressions pass in 52.95/142.29 s. Both death functions pass eight scenarios in 535.49 s, including legacy Fire and interrupted equipped attacks. Total targeted Windows checks: 12 tests/36 fresh processes. Source/test/docs are ready for publication; M4–M6 remain incomplete.

Earlier failures are retained in MODLOG: the simultaneous-event fixture read the wrong log (22.33 s), the first roof save preceded original Choice entry (76.98 s), and the real Wizard lip code exposed an unconditional cut of uninterruptible react (27.99 s). The first two were corrected from existing event/script evidence; the third was corrected from the separately authorized Q195 study, with its attack/save times unchanged. The final component batch passes each case. Both death regression functions first failed an obsolete negative-health assertion (44.94 s); Q194 requires zero on dying entry. The corrected source-backed assertion and full death rerun pass, while the distinct simultaneous-event case still proves a later queued direct delta can leave health -1. No damage, protection, timing or movement parameters were tuned for a pass.

The source and automated procedures are in docs/provenance/README.md and MODLOG. No manual testing or executable inspection by B. Original-runtime/native-original-save comparisons and the complete Dead City altar route remain NOT TESTED. World-return spirit state, broader death eligibility/game-over timing, other controllers, ordinary Henchman/hero-ring and the uninterrupted campaign remain open. Raw study output, installed assets and artifacts are not committed.

## 2026-11-06 Third-person camera shake component

The original beer/gong waveform, shared follow/cut/flight calculations and optional disk continuation are implemented. The new three-process Windows check passes in 88.55 s; windmill flight/later-cut reload passes in 53.80 s; the New Game Wizard/earned-map route passes in 228.08 s. Final core/data/audio/viewer suites pass 639/153/7/38 tests (837 total); the five-call original-data check passes and viewer/test compilation has no warnings. Generated command coverage now recognizes KQCamera::shake. Final review preserved the existing conversation-around update causes while rebinding its retained stationary actor record; the repeated Wizard route/viewer/check pass.

The two new native fixture failures and the stopped/corrected actor-history fixtures are recorded in MODLOG, including source logs and failed roots. The latest combined shake test passes with numeric f32 comparison and follow's applied text read from viewer.log; production parameters were not changed to force a pass. Old destination/checkpoint and all sixteen supplied flight steps survive. Original GOG Options.cs byte equality passes in the shake and flight checks. Raw study material, extracted assets and build/test artifacts remain untracked. B used the original readable data and A's prose, never Mask.exe/disassembly. No manual testing.

Q193 is partly answered: A also settled first-person eye/support slope, F2/list/movement re-request/skin mapping, actor-space arm placement and shadow suppression; its initial body-hide claim was corrected. First-person implementation, exact near-plane/depth/near-wall clipping, physical drag/recentring, collision-probe/normal-length memory and universal original moved-versus-independent-timer deadlines remain incomplete/unverified. Two bounded traces stopped clipping, and two earlier traces stopped the timer-phase question; do not retry those blindly or claim full camera parity. Original-runtime and native-original-save comparison are NOT TESTED. M4–M6 remain incomplete. Continue the settled spirit-trap/live-brightness rules, ordinary Henchman/hero-ring/campaign route and the complete milestone gates.
## 2026-11-06 Original executable study handoff

The user-authorized separate study session A has completed its scoped handoff from the owned GOG executable/data. Q190 is answered in henchman.md (the Wait hit-deadline correction is already implemented/tested). Q188 is answered in traps.md: default state 2, double initial drain, integer floor zero at low levels, possibly lethal following Normal/forced-reaction hit, repeated Cue 1 and exact occupancy rules. Q187 is answered in camera-shake.md, linked from camera.md: angular 15-Hz waveform, accumulated envelope, fixed-cut/follow/flight behavior and saved continuation. These two controller implementations are still missing. Q186 is partly answered in brightness.md and corrected object-lighting rules 17/32: immediate slider palette rebuild, renderer-specific conversion/matching/haze/background, and no brightness-driven display-gamma call. Final driver/boundary quantization and full true-colour/menu/movie output remain open. Do not implement the superseded extra-gamma claim. Static original study did not run original runtime/native-save comparisons or manual testing. Raw study artifacts/tools remain ignored, with no game/extracted code published. M4–M6 are still incomplete; continue controller implementations and the ordinary-controls Henchman/campaign route, followed by all remaining milestone gates.

## 2026-11-06 Fixed-tick scripted holds recover the Henchman fixture

Synthetic --hold now samples before each fixed game tick, ahead of AI's backward-key test; the shared frame sampler keeps click/aim handling consistent. Physical keyboard handling and original game timing are unchanged. The identical stopped hold schedule now passes the three-process Henchman check in 95.56 seconds: damage 300 to 299 without flinch retains the unfinished attack/never deadline, its resumed Do misses at distance 2691 with backward released and reach 2500, its end schedules the next attack after 0.5 seconds, and the guard's feet/health remain unchanged. The complete check reaches and passes original Options.cs byte equality. Both roof-choice branches pass in 116.23 seconds, both nested Small Axe stages in 130.62 and moving-crossbow continuation in 58.12. Viewer passes 35 tests (21 ignored) and viewer/test compilation passes without warnings. The moving-shot test first failed at a hard-coded save remainder (0.3/0.8 rather than 0.366667/0.866667, 25.83 s); it now checks original intervals, their gap, both sides of the saved cooldown and run return from the actual second shot. No game timer changed. Artifacts: kq8-artifacts/hold-fixed-{henchman,choice,swaps,moving-shot,moving-shot-clocks,viewer,check,check-final}.log, passing roots henchman-combat/1793947345739307500, choice-checkpoint/1793947468357155400, choice-actions/1793947585597809100 and moving-shot-checkpoint/1793947876523785800. The two preceding failed input schedules remain below as history. M4–M6, full original-runtime parity and the winning Henchman/hero-ring campaign leg remain incomplete; this is protected/explicit-placement setup, not campaign acceptance. No manual testing was performed.

## 2026-11-06 Wait hit-deadline correction; retreat fixture stopped

Q190's separate executable study found that Wait repairs an attack's never deadline only when a surviving hit actually selects a reaction. The implementation now applies that gate and leaves the older non-Wait path unchanged. A five-case core check covers an uninterruptible movement, a reaction lock, insufficient roll, actual reaction and the unchanged Move path. Its baseline reproduced the wrong 10.5 deadline instead of never; the fix passes. Core/data/audio/viewer pass 632/153/7/35 tests (827 total).

Stop/handoff: two native attempts did not prove the retreat miss. The first held backward through Do and was correctly hit at distance 2837 inside extended reach 3125 (98.01 s; root henchman-combat/1793946598378617000). The second shortened the hold but still reached Do with backward held, distance 2544 (94.71 s; root 1793946752311744100). No more hold/tick variations: establish the replay input sampling/release path before trying this fixture again. Both runs reached the intended nonreacting hit/save boundary and resumed the attack; the combined test fails its miss assertion and must not be reported as passed. An additional log assertion was corrected to use the actual attack-end line without an invented fight prefix; the second run failed before reaching it. Logs are kq8-artifacts/wait-hit-deadline-{before,after,suites,viewer,native,native-released}.log. No engine range, movement speed, damage or health was changed to force a pass. M4–M6, the winning Henchman/hero-ring campaign leg and the retreat check remain incomplete. No manual testing was performed.

An explicit audit of the second run's generated slots/logs separately confirms one Do, one attack end with delay 0.5 s, never-to-finite deadline repair on completion, health 299 on both sides and the guard stationary at [137200,250000,15045]. This is partial evidence, not a passing combined fixture. New source evidence identifies the next action: --hold ranges are sampled in Update, so multiple FixedUpdate ticks can outpace a short press/release after a load. Move synthetic hold sampling into the fixed chain before the AI reads Connor's backward state, then check this same schedule; leave physical input and original combat rules unchanged.

## 2026-11-06 Choice animation-end callback

An ended one-shot movement now sends StartChoice when Choice owns Connor, without resetting the measured directions or decision. Ownership is checked before and after movement so a completed nested weapon swap cannot produce an extra entry call. The original-roof/gesture fixture reproduced zero callbacks in 60.56 seconds; the fix passed across three fresh Windows processes in 105.17 seconds, retaining identical Choice state through a second save and completing one exit choice after the next load. Both Small Axe swap stages passed across four more processes in 130.20 seconds, with one fresh entry each. Core/data/audio/viewer pass 631/153/7/35 tests; viewer/test compilation passes without warnings. Artifacts: kq8-artifacts/choice-movement-end-{before,after,core,viewer,check,swaps}.log, baseline root choice-movement-end/1793945675044424400, passing root 1793945780919659200 and swaps root choice-actions/1793945917509149300. This supplies placement and a KQAnimPlayEvent with god/no-AI; it is not an ordinary campaign route. M4–M6, full Choice quests, pre-choice waiting requests and rock/hammer continuation remain incomplete. No manual testing was performed.

## 2026-11-06 Directional-choice continuation

Choice list/cache/made state, queued calls and Free pose are now included in optional snapshots, with nested weapon swaps using their existing records. Core/data/audio pass 631/153/7 checks (19 ignored), viewer passes 35 (21 ignored), and final viewer/test compilation passes without warnings. All six original roof/basilisk/orc lists pass the data check. Five Windows checks cover seven scenarios across 14 fresh processes: both roof branches (117.42 s), a scripted pivot (56.11 s), both Small Axe swap stages (115.70 s), the chosen state with an original deferred NPC cue (59.38 s), and an explicitly supplied private pending-call record (56.04 s). Entry/cache are retained, pivots advance, the swap returns through one fresh StartChoice, and chosen outcomes do not replay. The Wizard approach/speech/control-return regression passes in 140.09 seconds. Original Options.cs bytes are unchanged. These are isolated original-trigger fixtures with god/no-AI, not campaign acceptance. Rock/hammer continuation, pre-choice waiting-request semantics, movement-end Choice callbacks and full quests remain open.

The two failed UI timing probes for a private pending DoChoice buffer remain a stop/handoff: at update 35 the original walk has already enabled handsOff and no slot is written; at update 34 a slot contains no decision. Artifacts: `kq8-artifacts/choice-native-actions.log` and `choice-native-pending.log`, roots `choice-actions/1793942742209455100/pending` and `1793943025076355300/pending`. Current FixedUpdate order emits and delivers that call before rendered-frame menu input. No further timing variations, menu-eligibility changes or artificial script delays were made. Ordinary UI capture of a nonempty private call buffer is NOT verified; the supplied-record case verifies restoration only. The reachable chosen/deferred-NPC-cue case uses the real Save menu and preserves one queued original event. MODLOG records this distinction and the duplicate entry, missed one-tick input, cursor-item and unflushed-log fixture failures. M4–M6 remain incomplete; no manual testing or executable inspection.

## 2026-11-06 Connor's combat-death continuation

An optional snapshot flag now retains the world's dying hit guard alongside the existing death Special list. Older slots derive it from the explicit final death movement/Kill marker; zero health does not imply death. Validation rejects inconsistent explicit records. Entering hit death also discards obsolete melee/ranged actions, preventing a waiting swing from replacing the death after its turn is cleared. Two unit checks cover current/legacy records, unchanged health after a later hit, zero health and invalid flag/list combinations. Core/data/audio passed 630/153/7 tests (18 ignored); viewer passed 32 (21 ignored); viewer/test compilation passed without warnings. Six original-asset death cases passed across 12 fresh processes in 362.43 seconds, covering Normal/Projectile, both Fire/Ice stages and a legacy Fire slot. Waiting Small Axe/Small Crossbow cases passed across four processes in 122.28 seconds. The native checks retain phase, ignore a later hit, avoid replaying the earlier drop sound and finish once into one death menu. An eight-case numeric audit matches the first resumed phase against the installed movement duration and speed at 15 Hz. Original Options.cs stays unchanged. MODLOG records exact commands, artifacts and the reproduced 326-point extra hit/restarted death, fixture type/module mistakes and unready-weapon case. These tests supply attacks/position with enemy AI off; they are not campaign or original-engine runtime comparisons. Q192 requests the untraced ordinary game-over timing, controls and save eligibility. Fall deaths, Die Now holds, other controllers, Q190/Q191 and M4–M6/campaign completion remain open. No manual testing or executable inspection was performed.

The living-hit regression passed in 52.22 seconds and still applies the expected later damage; the two Small Axe swap boundaries passed across four processes in 104.21 seconds. Artifacts are `kq8-artifacts/connor-death-{hit,weapon}-regression.log`. Both are regressions for living saves, not additional campaign acceptance.

## 2026-11-06 Live character collision flags and continuation

KQObject::collisionType and collision now resolve the live character before duplicate click boxes, update its actual type/mask, refresh its live click type and physical cylinders, and derive building, terrain-pass and Fall switches consistently. Placed, spawned and Special character checkpoints use the same setter; no saved format changed. Three core checks cover aiming with and without proxies, masks, zero refusal, JSON continuation, retired proxies and existing collider eligibility. Core/data/audio passed 630/153/7 tests (18 ignored); viewer passed 30 (21 ignored); final viewer/test compilation passed without warnings. The original Gnome fuse check passed across three fresh processes in 68.09 seconds: Dragon saves 0x4042 on, a deliberate temporary override saves 0x4002, and the next quest Init restores 0x4042; mask stays 0x281f. Its authored lighting, item consumption and single reward checks still pass, and original Options.cs bytes are unchanged. MODLOG records exact commands, artifacts and compile-fixture failures. This supplied-fuse/explicit-placement, god/no-AI setup is an isolated command/save check, not the full dragon fight or campaign. Q190, Q191, remaining controllers and M4–M6 remain incomplete. No manual testing or executable inspection was performed.

The original-skeleton and script-created-rat death-continuation regressions also passed across four fresh processes in 134.13 seconds (`kq8-artifacts/character-collision-deaths.log`).

## 2026-11-06 Authored interior lighting and restored Init notifications

useAlternateLightmap now switches each interior copy's authored .dil image and point-light baseline before dynamic lighting, clearing prior patches/haze factors and ignoring unchanged choices. All original regional .kq metadata contains exactly the Gnome13/Gnome14/Temple alternates; their 998/1295/2367 surfaces have identical layouts and 83,411/103,671/221,900 changed sequential texels. They remain permanent scenery; original defaults reload, and quest Init selects the saved choice. The Gnome three-process fuse-item test passed in 70.68 seconds with dynamic lights off, including independent temporary override and quest-driven reinitialization without duplicate reward. Temple 4's isolated on/repeat/off commands passed in 14.96 seconds with dynamic lights on. Two original-data checks passed in 7.84 seconds. Core/data/audio passed 627/153/7 tests (18 ignored); viewer passed 30 (21 ignored). Original Options.cs bytes were unchanged. The ordinary-board, goodbye/pause/return and timed scales reload regressions passed in 79.42/149.57/61.48 seconds. All 12 regions loaded and rendered 30 frames each in 183.52 seconds (`kq8-artifacts/alternate-interior-regions.log`); this is not campaign completion.

The reload test exposed queue replacement discarding fresh Init's zero-delay cue. Capture only immediate notices emitted during Active::start and reinsert after restoring saved events, keeping an equivalent retained notification's existing deadline; preserve new duplicate multiplicity, replace future Init timers as before, and consume capture on restore/first update. Core checks cover boundaries, saved deadlines and reconciliation. Q191 asks for native future Init/duplicate/listener evidence; broader queue parity remains unproven. MODLOG records the compile fixes, incorrect fixture/list assumptions, initial height rejection and lost-Init failure. Exact commands/artifacts are there, including the passing Gnome root kq8-artifacts/alternate-interior/1793936551388624600/. This is isolated equipment/position/god/no-AI setup, not the full fuse/dragon quest or altar narrative; dragon collision/controller behavior and visual parity remain open. No manual testing or executable inspection was performed. The Henchman two-attempt handoff below is unchanged and must not be retried without new evidence/strategy work. M4–M6 remain incomplete; continue their remaining interface, combat, controller and regional/campaign work.

## 2026-11-06 Daventry main-route continuation stops at the Henchman

Goal remains complete M4–M6; none is complete. The earned Normal New Game → wizard → windmill Small Axe route, plus its fresh-process reload, passed in 402.85 seconds (`kq8-artifacts/daventry-ring-foundation.log`, `windmill-route/1793933457485922800/`). Its slot-3 has health 30, Small Axe, Magic Map, AI on and god mode off, with the five gathered mushrooms consumed. A new ignored `daventry_hero_ring` campaign scenario defaults to earning that foundation, or accepts KQ8_AXE_SLOT to repeat only its new leg. It walks off the bale and runs the original Henchtp/ax/Henchman cutscene without forced flags or travel.

Two genuine continuation attempts failed at the same encounter. The charged-swing replay died at update 761 (75.39 s process, Henchman left at 238 health). After reading the original axe animation data (attack2 2.4 s, attack/attackb 0.8 s), a normal-swing replay died at update 762 (75.46 s, Henchman left at 205). Connor stood in reach without healing items; this is not proof of an engine bug. The standing-only combat replay may need a real strategy, and fighting.md rule 5 explicitly leaves this scripted character outside its coverage. Q190 requests the missing specific state/attack evidence. Per AGENTS.md, stop further variations of this encounter after these two attempts. STATUS-handoff.md named by that rule is absent; this record contains the handoff instead. Keep engine health/damage/timing unchanged until source evidence warrants a change. The ring, its guard, coffin push, later path landmarks and ring reload have NOT been reached or tested. Do not present the new scenario as passing campaign acceptance.

Artifacts: `kq8-artifacts/daventry-ring-route-first.log`, `hero-ring-route/1793933920724401900/`, `daventry-ring-route-normal-final.log`, `hero-ring-route/1793934160572852200/`. A compile-time borrow conflict while adding the replay's swing selection was fixed by copying the option before mutating replay state; it is recorded separately in `daventry-ring-route-normal.log`. The replay now also supports ordinary weapon dispatch against a named breakable with live stats. Its isolated original-door diagnostic passed in 29.92 seconds with explicit equipment/position, protected Connor and AI off. A normal axe swing at update 41 reduced original tombdor2 health 1 to -29, called Die Normal once and opened the door and removed its click bit. Artifact: `kq8-artifacts/daventry-ring-door-diagnostic.log`, `kq8-artifacts/tomb-door-replay/1793934385243112000/`. This cannot substitute for the failed campaign route. The regular viewer suite passed 29 tests (19 ignored), logged in `kq8-artifacts/daventry-ring-viewer-suite.log`. No manual testing or executable inspection was performed. Next: resolve the Henchman evidence/strategy and continue the incomplete interface, combat, controllers, region quests and uninterrupted campaign. Do not mark the overall goal blocked solely on this encounter while other implementation work remains available.

## 2026-11-06 Named ordinary copies and one-shot continuation

Runtime ordinary copies now retain source file, name and current placement, including multiple aliases and legally replaced startup names. Kept-world capture removes live replacements from prior removals. Ordinary persistent animations now retain clock, pause, playing/waiting/transition state and delete-when-done before Init; both one-shot callback paths use retained health-losing hit kind or Normal. Core/data/audio passed 624/153/7 tests (18 ignored); viewer passed 29 (19 ignored), including legacy/invalid slots and repeated deletion/recreation capture. The GOG loader reconstruction passed in 6.00 seconds. The final three-process original boards check passed in 79.66 seconds: a running saved phase 0.46666667 completed at restored update 7; the paused twin at 0.06666667 resumed at update 5 and completed at 18; each ran its original Die Fire/Ice branch once and made one original wreck. A third load retained both wreck identities/places, both removed effect names and the NoName counter. The bell-copy regression passed in 82.40 seconds; original-skeleton and script-created-rat death regressions passed across four processes in 153.41 seconds. Original Options.cs bytes stayed unchanged. Exact commands/artifacts and the corrected missing-environment coverage invocation are in MODLOG. This is isolated injected fixture state with protected Connor/no-AI, not the boards quest or an ordinary-input campaign. A named-copy portal round trip, specialized-controller cloning, other controller saves, Q186–Q189 and remaining interface/combat/region quests remain open. M4–M6 are incomplete; no manual testing or executable inspection was performed.

## 2026-11-06 Fresh stats for runtime-loaded objects and reused names

Original .kq stat prototypes are now separate from live/saved stats. Dormant activation and fresh template copies install the file's stats and clear old hit history before Init, after the existing name-use guards. Supported dormant ordinary objects retain recipes, and an already-loaded ordinary file can get a hidden recipe without changing its live/dormant identity. A live replacement also prevents its retired animation from marking that name gone in the next save. Three core checks pass for defaults, Init events, refused loads, legal reuse and both save/departure gone lists. Original-data checks confirm bell health 1, default door health 10,000 and ordinary-object zero defaults. Three Windows processes passed hanging the bell via the installed stand script, saving at zero after one hit, recreating it with fresh health/history and reloading that new bell for one Die Ice callback. Core/data/audio passed 621/153/7 tests (18 ignored total), viewer passed 27 (18 ignored); the original-data and Windows checks passed in 7.77/82.70 seconds. GOG Options.cs was unchanged. The original-skeleton and script-created-rat death reload regressions also passed across four processes. MODLOG records the exposed recipe gaps, retired-name bug and fixture fixes. This is an isolated creation/save/reuse check with protected Connor and AI disabled, not the Lady-of-the-Lake quest or full campaign. Other controllers' copy behavior, AnimOnce completion kinds and Q186–Q189 remain open. M4–M6 remain incomplete; no manual testing was performed.

## 2026-11-06 Persistent ordinary-object combat state

Objects loaded with the original persist manager enabled now retain their live stats and last health-losing hit kind in kept interactions. The loader restores these after original defaults and before Init; permanent scenery, absent/deleted targets and characters are filtered out. Old records retain original defaults. Stats-event Die callbacks now use the saved kind rather than always Normal. Three core checks passed for JSON/legacy records, persistence/liveness filtering, repeat capture, all four kinds and zero health. The original tomb-door two-process check passed in 60.03 seconds: a one-point Fire hit leaves zero health without Die, the slot keeps zero/Fire, and a negative stats event after loading sends one Die Fire; the original script opens the door and removes its click bit. Core/data/audio passed 618/153/7 tests (18 ignored total); viewer passed 27 (17 ignored). The cottage/castle save regression also passed after raising its frame cap; route inputs and assertions are unchanged. MODLOG records commands and the fixture corrections. History for fully blocked/zero-strength hits needs Q189; AnimOnce completion kind, new copies' initial stats, other controllers and the complete campaign remain open. M4–M6 remain incomplete. No manual testing was performed.

## 2026-11-06 Connor's stats-event death and hit-kind memory

Fatal stats events now request Connor's existing death sequence once, with the last accepted hit's kind or Normal before any hit. The below-zero check precedes caps and level-up healing; zero stays alive. The optional journey field retains the last kind through transfer/JSON saves, and old records default to no prior hit. Two core checks cover all kinds, ignored god/rope/dying hits, the old-record fallback, zero/below-zero, healing order and duplicate death requests. The three-process Windows check passed in 115.53 seconds: normal die finishes and opens one death menu; a nonfatal Fire hit saves health 79 and its kind, and a later stats event after loading plays dropweapon then firedie and opens one post-restore death menu. GOG Options.cs bytes stayed unchanged. Core/data/audio passed 615/153/7 tests (18 ignored total), viewer passed 27 (17 ignored). The existing two-process hit-reaction timing regression also passed. MODLOG records commands and two corrected log assertions. Ice/Projectile Windows sequences, saving midway through Connor's death, plain-object last-hit history and non-combat character deaths remain separate work. M4–M6 are still incomplete; no manual testing was performed.

## 2026-11-06 Live monster stats and Clarity continuation

Stats-change events now update combat characters' live fight stats rather than their static-object records. Below-zero health enters the existing death controller with the last hit kind; exactly zero remains alive. Core checks cover prior injury, stat caps, all four death kinds/default Normal, delayed Die callback and one experience award. The original Snowmane Clarity route passed across two fresh Windows processes: hotkey 7 consumes the original item, attack/protection change 350/30 to 200/0, the slot retains those values and the potion, and expiry at restored update 885 returns them to 350/30 and removes the potion. A separate original skeleton stats-event death passed disk continuation and awarded 200 experience once. Core/data/audio passed 613/153/7 tests (18 ignored total); viewer passed 27 (17 ignored). MODLOG records commands, artifacts and the failed direct-script console fixture. These isolated routes disable AI and protect Connor; they do not verify the complete Snowmane fight or uninterrupted campaign. Connor's fatal stat-event path, plain-object last-hit kind and non-combat character death handling remain separate gaps. Spirit traps need Q188 research before implementation. M4–M6 remain in progress; no manual testing was performed.

## 2026-11-06 Trap Lookup and Sylph character loading

Flagged generic traps now queue their Lookup callback after Init and after a disk restore, with live/script guards and pending-event deduplication. Runtime Init's own queued cues remain ahead of Lookup. The original Dead City check confirms all four plate flags and twelve makeActive requests. It also exposed a loader bug: Sylph's static shapeName prevented her valid 17-movement animFile from becoming a live character. Characters now follow their loaded animation list even when shapeName is supplied. Four fresh Windows processes passed both saved-flag cases: each Lookup runs once, all-up places Sylph at the well, and all-down moves her away; Options.cs bytes are unchanged. Core/data/audio passed 611/153/7 tests (18 ignored total), viewer passed 27 (17 ignored). Exact automated commands, artifacts and failed checks are in MODLOG. This is isolated plate-state reconciliation with AI disabled, not the full puzzle or campaign. Original queue-service timing, trigger subclasses, other controllers, world-return persistence and the remaining M4–M6 work are still open. No manual testing was performed.

## 2026-11-06 Scripted footsteps and occupied-trap checkpoint

KQObject::setFootStepSound now changes the live building footstep type, ahead of its loaded default, and optional disk fields retain those overrides. The Temple 1 route exposed repeated On after loading; generic trap saves now retain ordered occupants, shrunk state, live mask and the one-shot gone flag by name. The strengthened two-process route passed: the real sloshtrp sets temple_e to water, the slot keeps type 3 and Connor inside, reload produces water without repeating On, and exit sends one Off, changes to dirt and saves type 0 with an empty inside list. Core passed 609 tests (15 ignored), viewer passed 27 (16 ignored), the original On/Off script check passed, and the existing Wizard approach/speech four-process regression passed. Coverage now recognizes both original footstep commands. The initial harness read doors.log instead of traps.log; corrected logs then revealed the occupancy bug, which the new checkpoint fixes. Exact commands and artifacts are in MODLOG. GOG Options.cs stayed unchanged and no manual testing was performed. M4–M6 remain incomplete: trap Lookup callbacks, subclass counters, world-return/airborne/monster footstep behavior, other controllers, Graphics, inventory/dialogue, combat and the continuous campaign remain open. Camera shake details are unresolved in Q187; hardware audio and visual parity are not tested.

## 2026-11-06 Fresh-load palette brightness component

Fresh world textures, HUD/caption palettes, loading artwork and newly opened menu artwork now apply the documented palette stage of setBrightness. Raw palettes remain cached for matching; true-colour texture bytes and dimensions are unchanged. The neutral value 50 is byte-identical. Core/data suites passed 760 tests (18 ignored), the viewer suite passed 26 (15 ignored), the installed-data check passed for 393,216 decoded Connor texture pixels across Daventry/Dead City and values 0/50/100, and three fresh Windows Dead City runs passed. Those launches changed 254, zero and 246 entries in NEWDEAD.PPL respectively; GOG Options.cs bytes stayed unchanged. The first installed-data check assumed DeadCity.ppl; it was corrected to follow the original world.cs newdead.ppl setting. Exact commands and artifacts are in MODLOG. This implements only the palette component: display gamma and live brightness remain missing, and original byte rounding, matching order and API behavior need Q186 research. Screen-specific visual parity and hardware gamma are not tested. No manual testing was performed. M4–M6 remain incomplete: continue Graphics runtime effects, inventory/dialogue, combat actions, cutscene controllers, region quests and the uninterrupted campaign.

## 2026-11-06 Interrupted conversation and camera-state checks

Two new unattended regressions passed across six fresh Windows processes without requiring a runtime change. The first saves/reloads during the original Wizard goodbye, the paused queue and welcome back; it preserves voice offsets and both waiting lines, sends one delayed TalkExit, stays silent when the pause loads, restarts the interrupted normal line from its beginning on return, and completes each normal line once. The second preserves the original midpoint and suppressed camera cuts after the conversation-button action; Connor can move inside the stay area without carrying the camera, the next line's camera 3 remains ignored, and completion restores following, HUD and movement control. The existing `--right` harness does not inject physical mouse motion, so actual drag/swing continuation is not tested. These isolated two-line conversations do not verify other partners or the Wizard's reward scene. GOG Options.cs stayed unchanged. No manual testing was performed. Exact commands, artifacts and limits are in MODLOG. Continue M4–M6: remaining Graphics runtime effects, inventory/dialogue branches, weapon/enemy actions, other cutscene controllers, region quests and the uninterrupted campaign remain incomplete.

## 2026-11-06 Camera destination-list checkpoint

The scripted camera checkpoint now retains its ordered `addCamLoc` destination list as an optional field. Older records keep the previous loaded-world fallback, while an explicitly saved empty list clears startup destinations; non-finite coordinates are rejected before mutation. An unattended two-process check using the installed windmill camera coordinates and duration reproduced the missing-destination failure before the fix, then passed: a saved flight at 9/31 resumed at 10/31 from the next expected position, completed once and supplied the retained destination to a later cut. This is an isolated camera check, not the full windmill scene. The viewer suite passed 26 tests (14 ignored), the GOG Options.cs bytes were unchanged, and no manual testing was performed. Exact commands and artifacts are in MODLOG. The preceding conversation weapon-away/out fix was published as `da56d76`, with matching local and remote trees. Continue M4–M6: live orbit, goodbye/return, other cutscene controllers, remaining Graphics, combat, region quests and the uninterrupted campaign remain open. Hardware audio and visual fidelity are not tested.

## 2026-11-06 Conversation weapon-away/out checkpoint

The GOG Small Axe and Small Crossbow conversation checkpoints passed in eight cases across 16 unattended Windows processes: before and after the put-away sound cue, at the core/viewer list-change boundary, and midway through `out`. A slot at the boundary previously failed validation because the core had cleared its weapon while the viewer still held the completed drawn `away` pose. A narrowly checked exception now preserves that legitimate state for the next normal weapon synchronization; five invalid near-matches are still rejected. All eight reloads advanced by the installed loop's expected phase increment, delivered each remaining put-away cue once, completed one TalkExit, restored the HUD and accepted movement. The viewer bin suite passed 25 tests (14 ignored); compilation and diff checks passed. Original Options.cs bytes were unchanged, and no manual testing was performed. See MODLOG for commands and the initial Fists fixture mistake and boundary failure. M4–M6 remain incomplete. Next: the camera checkpoint currently omits GameCam's `spots` destination list even though original fly/cut commands retain it; preserve that list and check an ongoing flight plus a later cut across a fresh-process load. Live orbit, goodbye/return, other cutscene controllers, Graphics, combat and the uninterrupted campaign remain open. Hardware audio and visual fidelity are not tested.

## 2026-11-06 Conversation continuation checkpoint

Conversation, Talk pose, camera and HUD records now supplement speech saves. Original info objects and animation names are resolved after world/weapon loading; entry and old camera cues are not replayed. The GOG Wizard approach and mid-speech routes both passed across fresh Windows processes: the approach advances, camera 4 is retained without a repeated cut, one TalkExit occurs, the prior bar is restored and movement control returns. Each route checks an early resumed slot and a final slot. Core tests passed (607 passed, 15 ignored), viewer tests passed (24 passed, 14 ignored), and the earlier speech-origin/offset regression passed. Camera history and remaining flight/roll steps also passed synthetic core round trips. The initial live assertions needed corrections for a valid stage advance and f32 decimal formatting; details and exact commands are in MODLOG. No manual playtesting was performed. M4–M6 remain open: verify weapon-away/out, live orbit/flight, goodbye/return and other partner/controller saves; finish the remaining Graphics, combat and uninterrupted campaign work. Visual parity is not tested.

## 2026-11-06 Speech checkpoint

Speech queues now have an optional disk record with relative clocks, IDs, future mouth cues, delayed replies and goodbye pauses. Restore uses installed message/audio files and a Resume presentation event, avoiding old gestures and line-start camera cues. The mixer and sound clock seek to the saved offset; the original spatial source is preserved when a speaker moves. Core/data/audio checks passed (602/152/7, 18 ignored), all 12 speech tests passed and the viewer suite passed (24 passed, 14 ignored). The unattended Daventry route resumes tuple 1000/4/0/8/1 at 2.200 seconds, retains the old sound origin after moving the Wizard 10,000 units, completes once at update 83 and writes a second slot with speech finished. See MODLOG for the initial range, JSON-path and frame-budget test failures. No manual playtesting was performed. M4–M6 remain in progress: conversation approach, camera and control state still need a checkpoint, and Graphics, combat and campaign gaps remain. Hardware audio and visual parity are not tested.

## 2026-11-06 Scripted shadows and disk-save checkpoint

The original `allowShadows` command now suppresses every shadow category independently of Graphics preferences. The loader receives each world's Load default; live scripts update the active switch; disk saves optionally restore it after startup, while older saves retain the loaded world's default. All 12 original Load defaults passed; full Dead City/Gnome loading and the original upper/lower Dead City rope scripts passed. Two unattended Windows processes saved suppression with mask 15, restored it, then re-enabled Connor's and a nearby original skeleton's shadows and saved the enabled state. The Graphics mask and GOG Options.cs were unchanged. Core/data passed 751 tests (18 ignored), the viewer suite passed 24 (14 ignored), and the existing Graphics category-toggle regression passed. The regenerated script coverage marks allowShadows built. No manual playtesting was performed. Continue M4–M6: positive visible object projection, other world Load effects, live resolution, brightness/API modes, interface/dialogue, remaining combat actions and the uninterrupted campaign remain open. See MODLOG for commands and the initial Gnome loading-order failure that was corrected.

## 2026-11-06 Live shadow controls checkpoint

M4–M6 remain in progress. The Graphics panel now updates the active world shadow mask; Connor uses bit 1, and placed/copied characters keep their own mask and original opacity so categories can be enabled after loading. Turning a category off hides its existing shadow and invalidates plain-object projections for re-enabling. Compilation, the viewer bin suite (23 passed, 13 ignored), and all four unattended Windows Graphics checks passed. The live route gained, lost and regained Connor's and an original Dead City skeleton's shadow; object cache rebuild totals increased from 487 to 974, but this location has no visible object shadows, so positive object projection there is not tested. The GOG installation was read only. No manual playtesting was performed. Continue with the missing scripted `allowShadows` switch and its save state, then the remaining Graphics effects, combat actions and campaign work. The changes and test commands are recorded in MODLOG.

## 2026-11-06 Windows fork published through live Dynamic Lighting

The GOG graphics preference reader, original Graphics menu path and controls, live Dynamic Lighting application, and Small Axe hand-weapon checkpoint were published to `rpmasse/KQ8-REA` through remote commit `05f1c3c`. Installed-data checks, unattended Windows graphics preference and menu routes, an active Dead City lighting switch with changed ground-light samples and eight point-light patches, the existing Options regression, the viewer bin suite, and both Small Axe swap reloads passed. The GOG installation was used read only. The remote and local trees matched at `24b01e9`. The 1.16 MB `MODLOG.md` blob was uploaded as UTF-8 after base64 transport failures; noninteractive Git push also lacked a credential. Continue M4–M6; other graphics effects, other weapon types, live encounter saves and the campaign remain open. No manual playtesting was performed.

## 2026-11-06 previous Windows fork checkpoint

The GOG Small Crossbow weapon-swap and pending melee/ranged combat-cue checkpoints were published to `rpmasse/KQ8-REA` as remote commit `7951da0`; the local and remote trees matched. A previous GitHub connector transport failure was resolved. Automated Windows checks passed for the three fresh-process swap states, the standing-shot turn/release/post-impact states, the queued Small Axe hit, the moving shot, the Small Axe pre-cue regression, and the viewer bin suite (22 passed, 13 ignored). No manual playtesting was performed. Current M4 graphics preference work is in progress and is described in the README and MODLOG.

**Windows fork, November 5.** M4–M6 are in progress. The GOG reference and its executable fingerprint are recorded in [provenance](docs/provenance/README.md). Automated checks cover the three original movies, scored credits, scripted Help and F1, Lucreto's combat forms, and the Temple 4 scripted defeat menu. A New Game route reaches Daventry's wizard, earns the Magic Map, then reaches the windmill, defeats its archer and saves with the Small Axe. A fresh process restores the moved bale and axe. Other checks cover the castle round trip, the grave raven resuming mid-flight, the Dead City scales, the Tower Skeleton and timed puzzle saves. Graphics controls, live encounter saves, region quests and the uninterrupted campaign remain open. The [README](README.md) gives the checks and their limits. The notes below retain upstream history.

Hand-over in case the chat is lost. Brought up to date 2026-10-20 after
B built the fight (M5 5c, `fighting.md`). Read with `AGENTS.md`, `docs/DESIGN.md`, `docs/SESSIONS.md`,
`MODLOG.md` (newest entries at the top). The short public summary is
`README.md`; the detailed "what works" list is `docs/FEATURES.md`.

## Where we are (2026-10-31)

- **2026-10-31 (B): Q176–Q181 applied** (I-1 to I-7, logs only, not
  looked at by eye): the north tile jump lands (steps 325); the teleport
  camera flies at 5,000 a second and follows again when the flight ends,
  with the hold switch; scripts' weapon requests on the stones say the
  line, the Jump key jumps; Death's mouth codes; the camera commands read
  numbers as C's `atof`. **Not done:** I-2 (the stones' bob drift of
  +0.011 per cycle: left out by the user's choice, the stones stay
  level) and Q175 (the
  tower skeleton, a new feature). Also H-1 (armour skins), H-2 (deep
  water run-out) done; **open for A:** Q184 (armour skins), Q185
  (`gobcon1` put back home over and over).

- **2026-10-30 (A): Q175 to Q183 answered** (traced; nothing built yet).
  No question is open any more. What B should change:
  - **North tile jump (Q177):** keep step up / down at **325** during a
    tile jump (only gravity and keep-on-ground go off, back on when the
    jump movement ends); the step-up climbs the stone's edge.
    `tile-puzzle.md` rule 11. The 29 box-less stones are right.
  - **Stones' bob (Q176):** count the wrap step (`objects.md` rule 6a);
    then the cues cancel the leftover and B's stand-in can go.
    `tile-puzzle.md` rule 16.
  - **Teleport camera (Q178):** a `flyToCamLoc` with no time (distance
    ÷ 5,000 per second), starting when `teleportdown` ends; the hold
    switch keeps the camera's height and tilt. `tile-puzzle.md` rules 7a,
    13.
  - **Weapon line (Q181):** said on entering only with a weapon out (as
    built); also for scripts' `setDoMode` / `setRequiredWeaponMode`
    (B's are silent). The Jump key jumps too. `tile-puzzle.md` rules 7,
    8, 18.
  - **Camera roll (Q182, Q180):** G-5's sign is right (negative =
    picture clockwise); no scaling; numbers read with `atof`.
    `camera.md` rules 4a, 4b.
  - **Death's mouth (Q179):** code 16 starts `rest` (not `stop`); the
    poses hold; end of line does nothing. `talking.md` rule 18a.
  - **Death's key (Q183):** the spin twice is right. `anim-scripts.md`
    rule 3.
  - **Tower skeleton (Q175):** its standing, moving and falling states
    are in `fighting.md` section 7a (the stagger's ground probe is
    behind it: rule 23 corrected). The fall's camera and move offsets
    are as read, not checked in play.

- **2026-10-30 (B): G-1 to G-4, fixes after the user's check of F-4 to
  D-6** (logs and unit tests, **not looked at by eye**): on the stones
  the weapon is put away for good and every swap is refused with "A
  weapon will not help me here." (also said on entering: the user's
  check, Q181); the camera's roll is drawn (sign from the user's check,
  Q182); copies loaded while playing move their collider, so Connor
  rides the bobbing stones; an object a script loads starts its
  movement afresh, so Death's key flies to Connor and is given.
  **Open for A:** Q177 to Q182. **Next for B:** D-8 (batch 2 list below).

- **2026-10-30 (B): F-4 to F-6 and D-6** (logs and unit tests, **not
  looked at by eye**): Death is a character (`KQDeath`): his whole scene
  runs, his lines with mouth movements, the key, Connor sent outside;
  `flyToCamLoc … -.6` read (Q180); the torches and flames of his room
  are made; `changeBmp`, so the Clarity potion shows the five letters
  (and `tileshow`, loaded while playing, now gets the potion's calls).
  **Open for A:** Q177, Q178, Q179 (Death's mouth details), Q180.
  **Left in batch 2 for B:** D-8 `matchHeights` / `terAnimSwitch`, D-9
  `Lookup` and spirit traps, D-10 `ConnorCollision` and `Scales`, D-11
  `ThrowRock`, `KQWeepBolt`, `RiverControl`, `KQAttackEvent` on objects,
  `KQMonster::add`; `KQTowerSkeleton` waits for Q175. `changeBmp` on still
  objects, doors and characters is logged, not drawn.

- **2026-10-30 (B): fixes after the user's check of the death hall**
  (DESIGN "Fixes after the user's check", F-1 to F-3; logs only, **not
  looked at by eye**): the halls' doors now stand where `newWorld.cs`
  moves them (they were all in the hall's middle, blocking Connor);
  Death's trap is armed at the landing on H, so his scene starts at
  once; gravity is off while a tile jump plays, so Connor rises. Still
  wrong: north jumps are about 25 short of the next row (Q177); the
  camera flight after a teleport is too fast (Q178). **Next for B:** F-4
  Death as a character (he is not loaded, so his talk never starts),
  F-5 `flyToCamLoc` with a roll, F-6 the torches `azrieltp.cs` loads,
  then D-6 (the Reveal potion on the letters).

- **2026-10-30 (B): script coverage batch 2 (Dead City), first part
  built** (DESIGN "script coverage batch 2", D-1 to D-5 and D-7; logs and
  unit tests only, **not played by hand**): the death-hall stone puzzle
  runs from start to finish in a scripted test (jumps, lit stone, right
  and wrong stones, teleports, lines, the way out by the door);
  `KQMoveEvent` on objects; copies a script loads are solid; the small
  commands (react percents, Connor's flinch 0.5, required weapon mode,
  `invClick`, `lightOnFire`, `setCamRelConner`, `walkSlope`). Dead City
  now misses 10 commands (40 uses), was 19 (70).
  **Open for A:** Q176 (the stones' bob correction has the same sign as
  their leftover; a stand-in keeps them level), Q177 (north jumps can't
  climb the 500 between rows: Connor hits the stone's side and drops to
  the hall floor; the puzzle still resolves because the landing is judged
  by x and y). **Left in batch 2 for B:** D-6 `changeBmp` (Reveal
  letters), D-8 `matchHeights` / `terAnimSwitch`, D-9 `Lookup` and
  spirit traps, D-10 `ConnorCollision` and `Scales`, D-11 `ThrowRock`,
  `KQWeepBolt`, `RiverControl`, `KQDeath`, `KQAttackEvent` on objects,
  `KQMonster::add`; `KQTowerSkeleton` waits for Q175.

- **2026-10-28 (A): script coverage batch 2 (Dead City) studied, Q174
  answered.** New note `docs/behaviour/tile-puzzle.md`: the death-hall
  stones (jump one stone per key press toward Connor's facing, the
  target stone lit; D-E-A-T-H fixed in the program; a right letter
  teleports him next to the next one, a wrong stone back to the start,
  no damage; `tileExit`, `deadHallTeleport`) and the scales. The other
  batch items went into their notes (see MODLOG 2026-10-28): rock
  throwing, the weeper's bolt, spirit traps, river boxes, Death's lips,
  the tower skeleton, `KQMoveEvent` flags on objects, `changeBmp`,
  `matchHeights`, `terAnimSwitch`, `setCamRelConner`, `Lookup`, and more.
  Corrections: Connor's flinch value is 0.5, not 0.9 (`fighting.md`
  rule 29); the "unlit" switch is used (`object-lighting.md` rule 10).
  For the user to decide: spirit traps may drain on every entry once a
  spirit has passed (`traps.md`, possible original bug); Dead City's
  rats, snakes and spirits probably don't patrol in the original
  (`characters.md`, a data quirk). Next: B builds batch 2.

- **2026-10-27 (B): script coverage checklist** (the user's
  request): `kq8 script-coverage` writes `docs/SCRIPT-COVERAGE.md`,
  every command, Connor state, event, script call and class the game's
  files use, per world, and whether we have it. Study batches for A in
  `docs/DESIGN.md` "script coverage checklist" (batch 1: everywhere;
  batch 2: Dead City, with Q174).

- **2026-10-27 (B): Dead City's Paddle puzzle** (the user's report):
  the Paddle shows on its pedestal and can be clicked back; pushing it
  (Q173 built, P-2) plays Connor's push from his side, the tiki sinks,
  the Paddle comes back; the fourth starts the laser (user: the first
  pedestal works). Fix: the 2nd–4th Paddle showed nothing (a reused
  name found the deleted first one). The user's check (2026-10-27):
  working. Seen on
  the way, not done: the tiki lights' cue to `Terrain`,
  `KQCamera::setCamRelConner` (laser scene).

- **2026-10-27 (B): fix: the Shadow fight on the first arrival in
  Dead City** (the user's report: Connor only played `portalx`). The
  gate's script cues the object `ShadBat`, which our loader had dropped
  (no collision, so no box); scripted objects without a box are now kept
  for their script (`clicking.md` rule 21). The whole scene runs in the
  logs and plays only once; the user's look: it works. Then
  `makeTranslucent Connor` (the Shadow is part of his model there): see-
  through in movements 3, 5, 7 (logs only). The last shot (too close,
  user): Q172 built (P-1): a cut no longer ends a running flight, so it
  is pushed out like the scene's other cuts. The user's check
  (2026-10-27): the fight works perfectly.

- **2026-10-27 (B): fix: the caption stone looked checkered** (the
  user's report). `stontran.pbm` is a one-pixel checkerboard of
  see-through pixels; stretched by uneven amounts (the 800 × 600 layout
  × 1.25, then the window) it broke into stripes and blocks. The caption
  picture is now made at window pixels with each stone pixel a whole
  number of window pixels. The user's look (2026-10-27): looks great, and
  it adapts as the window is resized.

- **2026-10-26 (B): fix: Daventry's small waterfall was missing after a
  return** (the user's report): a kept world now also keeps the files
  scripts loaded while playing and loads them again on return
  (`world-change.md` rules 12, 14.5). **Then (K-1 to K-3):** animated and scripted objects that
  changed keep their movement, phase, place and collision type (the
  bricks stay down, the stream stays blocked; values as in the user's
  `save10.vol`). The user checked it in play (2026-10-27): working.

- **2026-10-25 (B): smooth joins (with `--smooth`, ours)** (DESIGN
  "smooth joins", J-1 to J-4): a change of movement is drawn mixed over
  0.15 s (`smooth join <s>`, 0 = off) where both files share the part.
  The user's look: good; the length stays tunable (`smooth join`), the
  user will fine-tune it later. Still jumps: Connor's
  walk ↔ run (run's body is numbered differently: a tolerant
  renumbering would be a further step), and zombies, spriggans, the
  wizard's other files, skeletons, orcs.

- **2026-10-25 (B): smooth animation (`--smooth`, ours, off by default)**
  (DESIGN "smooth animation", S-1 to S-6): model parts drawn part-way
  between frames, creatures, doors, chests, thrown items and bolts glided
  between updates, Connor's rope climb too. The user's look: all good
  (one fix: Connor's put-away movement). The rope climb's camera now
  glides between updates (always on; user-checked).
  Not done: shadows keep whole frames.

- **2026-10-25 (B): session A's Q167 and Q169 answers built** (plan in
  `docs/DESIGN.md` "building session A's Q167 and Q169 answers", steps
  C-1 to C-3, one commit each; **checked in the logs only, not played by
  hand or looked at by eye**):
  - C-1: model parts with their full placement; items laid on a part
    (`body` on the part, place and turn); `kq8 shape-parts <file>`.
  - C-2 (Q169): a dying character's weapon lies where its death movement
    leaves it (Daventry `sprgnbow`'s crossbow, Dead City `skeleton4`'s
    sword); its line test's blocking types are a stand-in (Q170).
  - C-3 (Q167): `Inv <item>` in Connor's Special list lays a real item;
    the roof kill's crossbow stays to be picked up.
  - Q168 needed nothing (the caption stone was already tiled).
- **2026-10-24 (B): session A's 2026-10-24 answers built** (plan in
  `docs/DESIGN.md` "building session A's 2026-10-24 answers", steps B-1
  to B-8, one commit each; **checked by the user 2026-10-24: all
  good**):
  - B-1 `getConInventory` (Q166): the bell rings with the small axe and
    the third hit brings in the Lady of the Lake.
  - B-2 `exist` (Q162): the roof choice's forward key plays the
    spriggan kill.
  - B-3 the loop speed (Q164) for Connor and characters: walk 1,124,
    run 2,558, back 1,070 units/s (measured 1,119–1,122 / 2,562 /
    1,066); character speeds as `character-movement.md`'s table.
  - B-4 `setState … Wait` (Q160): Connor stands up after `portalx` in
    the Shadow scene.
  - B-5 `setHaze` (Q161): the thick fog in the Shadow's home.
  - B-6 `dithered=` on every class (Q165): Daventry's arrow doors,
    Gnome's lock and characters.
  - B-7 panel pictures (Q108 b): stretched to their box, the bars' empty
    part `4black.pbm` (the caption stone tiled again: Q168 says tiled).
  - B-8 Q163 checked: one gap fixed (a character first seen in a real
    state now reports `0 -> new`).
- **2026-10-24 (B): session A's 2026-10-22 answers built** (steps A-1 to
  A-12; **checked by the user 2026-10-24**: the Shadow scene with fists
  out, the roof Choice, the ravens, the experience sound, the dither, the
  popup on Yes and the spinning mask work; the conversation camera looks
  the same as the original).
- **2026-10-23 (B):** the frame for a phase is cut down (Q153; the
  King's portrait stays pushed, user-checked); objects a script loads
  while playing get their click box (the key behind the portrait, user:
  works); the Shadow scene at the Dead City portal plays (user: works).
- **2026-10-22 (B, M6 6e): moving between worlds built** (the loading
  screen checked by the user, the rest in the logs; the popup's look
  "good enough"; Castle voices and the mirror scene user-checked).
  Console words `reload`, `goworld <World> [x y turn]`, `goworld portal
  <file>`. A world takes about 3.4 GB, so left worlds are not kept alive.
- **Earlier (2026-10-18 to 2026-10-21):** M2 and M3 done; M4's speech,
  interface, inventory, characters and conversations; M5's fight, ranged
  weapons, potions; M6's rope, hammer and magic map. Details:
  `docs/FEATURES.md` and `MODLOG.md`.
- **Later for A:** Dead City's flames (11,000 vs 12,100, open
  question 9); Connor against monsters.

## Goal

A Rust rewrite of *King's Quest: Mask of Eternity* that reads the player's
own install at runtime. Roadmap M0–M7 in `docs/DESIGN.md`. Current
milestone: **M4** (remarks and speech, the interface and the inventory,
characters and conversations done; the menus postponed) and **M5**
(characters moving on their own done; the fight next). M0–M3 are done.
M6 has started with the Rope and Hook (6a).

## Setup

- Game: GOG.com release, "Version 1.3" (`MASK/Version.txt`; `MASK/readme.txt`
  says 1.0.0.3), in `./MASK/` (read only, never committed). KQ8FixWin11
  installed there (Windows 11 fix, no-CD).
- Rust stable (MSVC), Bevy 0.20 for the viewer (`crates/kq8-viewer`).
- Two-session workflow (`docs/SESSIONS.md`): **A** studies `Mask.exe` in
  Ghidra and writes `docs/behaviour/*.md` (no code); **B** writes code from
  those notes and the data, never sees the exe.
- Ghidra 12.1.4 at `C:\Tools\Ghidra`, project `re/ghidra/KQ8`, program
  `re/Mask.exe`; GhidraMCP 2.0 via `.mcp.json` (session A only).
  `re/` (Ghidra project, scratch notes, throwaway scripts) is never
  committed.
- Measuring the running original: a read-only memory reader
  (`re/dbg/mem_fall.py`; start the game normally, run
  `python -I re\dbg\mem_fall.py <log>`, play, stop it **by its own
  process only**). It gave the fall speed, slopes, movement, turning,
  jumps, walls and floor heights. Running the game under the x32dbg
  debugger with stops did not work (the game crashed or froze when
  resumed from a stop); that route is not in use.
- Builds: close the viewer before building, so no side build folder
  (`target/side`) is needed. `cargo clean --profile dev` now and then
  keeps `target/` small.

## Code layout

- `crates/kq8-data` (114 unit tests): file formats, also fonts and
  `.pba` arrays (`font.rs`), screen layouts and the tag file (`gui.rs`). Sound files and
  their lookup (`aud.rs`). VOL archives, bitmaps,
  palettes, materials, `.kqs` shapes, terrain (surface and floor grids),
  `.dig` buildings, `.kq` text, world scripts (start-up, incl. item
  lines), `.sae` key maps, object placement rules, the `BOUNDS.KQ` box
  table, `.anm` transition lines, `envInfo.kq` ground flags, the ground's
  light and shadow maps (`lightmap.rs`), object lights (`lights.rs`),
  building light maps (`dil.rs`), emitter /
  particle catcher / ground animator settings, the item type list
  (`Invinfo.itl`), the haze rules (`haze.rs`: objects, ground, palette
  colour, `newSky`), object near / far / off rules (`objects.rs`), the
  lights a `.kqs` carries per frame (`shape.rs` `sequence_lights`), point
  lights on building surfaces (`wall_light.rs`).
- `crates/kq8-core` (406 unit tests; named `kq8-game` until 2026-10-13):
  game rules without drawing. Connor: `connor_mover.rs` (steps, gravity,
  landing, Fall, fall death, building and object hits, Jump, pushing),
  `connor_auto.rs` (scripted turns and walks: `walkTo`, `pointAndCue`),
  `connor.rs` (keys → movement, turning, banking, steps from the
  animation, start/stop transitions, crash, wall blocks, jumps, wading),
  `connor_update.rs` (one update of Connor), `collide.rs` (ball stack,
  building BSP sweep, object box sweep, type/mask rule, line tests),
  `water.rs` (the wading test). World: `camera.rs` (the following camera
  with the obstacle check), `camera_flight.rs` (cutscene camera flights
  and cuts), `script.rs` (the `.cs` script runner),
  `events.rs` (`sendEvent` queue), `door.rs`, `chest.rs`, `item.rs`
  (item objects and inventories), `trap.rs`, `click.rs` (picking and
  reach), `named_anim.rs` (an object's named animations, e.g. `open`),
  `active.rs` (doors, chests, items, scripted objects, buildings as click
  targets, accept lists, `EndLoop`/`getEndLoop`, `deleteObject`, the
  collider switch, events and scripts together), `emitter.rs` (particles and catchers), `ground_anim.rs`
  (flowing ground textures), `anim.rs` (looping animations of objects),
  `sound.rs` (sound rules: groups, distance, balance, mix limit, sound
  objects, ducking; no sound card), `talk.rs` (speech queues, line
  timing, mouth schedule; M4 4a; the conversation queues, 4e),
  `character.rs` (characters' states, M4 4d; walking, M5 5a), `character_ai.rs` (sight, the active list, wandering, fidgets, alarm and chase, M5 5a), `conversation.rs` (the
  conversation command and Connor's talk state, M4 4e).
  `kq8-data/src/msg.rs`: message,
  talker and lip-sync files. Viewer `talk_view.rs`: voices, captions,
  Connor's mouth. M4 4c: `caption.rs` (wrap, the box's place),
  `panels.rs` (shown/hidden, sliding, pop-ups), `meters.rs` (bar
  percents and widths), `gui_draw.rs` (a panel drawn from its layout),
  `inventory.rs` (slot pictures), `connor_inventory.rs` (adding,
  stacking, equipment, applying, slot clicks, the hand). M5 5g:
  `potions.rs` (timers, icon places, the four effects, pickup
  experience); M6 6a: `rope.rs` (rope places, the hook icons, the rope
  state's sequence, camera spots and ranges) and viewer `rope_view.rs`
  (runs it on Connor, the camera, the rope model); viewer `potion_view.rs` (the orbit, Connor's skin, faces
  and Invisible look, `dither`). Viewer
  `gui_view.rs`: the panels, the pointer, clicks and keys on the bars.
- `crates/kq8-audio` (5 unit tests): our mixer and the sound card (cpal).
  Runs at a fixed **15 updates per second**; the ground animators run on
  continuous game time.
- `crates/kq8-cli`: `kq8` checks (`vol-verify`, `bitmap-verify`,
  `bitmap-png`, `shape-verify`, `terrain-verify`, `building-verify`,
  `item-verify`, `lightmap-verify`, `lighting-verify`, `aud-verify
  [--wav <file>]`, `msg-verify`, `font-verify`, `gui-verify`,
  `character-verify`, `conv-verify`) and `kq8 text <file>` to print a game text file
  (`vol:<World>/<volume>/<NAME>` for a file inside an archive).
- `crates/kq8-viewer`: Bevy viewer. `[--world <W>]` shows a world (the
  default); `--model NAME` shows one model; `--renderer auto|vulkan|dx12` the
  graphics API (`renderer.rs`); `--light x1|x2|off` the
  light at start; `--haze on|off` the haze at start; `--dynamic on|off`
  overrides `Options.cs`'s `useDynamicLighting`; `--sound on|off` the
  sound card (`sound_view.rs`). The full option list with descriptions is in
  `docs/FEATURES.md` ("Launch options"). Test options: `--frames N`, `--lift N`, `--at X,Y,H`,
  `--hold F,T,R[,N]`, `--jump N` (repeatable), `--turn N[,1|-1]`, `--click NAME,N`
  (repeatable; skips the line-of-sight test), `--aim NAME,N` (a click
  with the line-of-sight test), `--item TYPE` (a real held `TestItem`),
  `--key NAME,N` (`space`, `1`–`8`, `left:`/`right:` + a layout control
  name); `--corners on|off` (the corner panels, F6). Haze and drawing: the
  ground's material `ground_haze.rs`, walls `building_light.rs`, models
  `object_light.rs` (each with its `.wesl` shader), near / far / off and
  the collider switch `draw_distance.rs`, point lights on models
  `scene_lights.rs`, on building surfaces `wall_lights.rs`.
- Logs go to `kq8-artifacts/logs/`: `viewer.log`, `connor.log` and
  `camera.log` (one line per update), `doors.log` (clicks, scripts,
  events), `talk.log` (speech), `conversation.log` (conversations),
  `characters.log`, `gui.log` (panels, stats sent, the bars'
  contents, the hand), `traps.log`, `items.log`, `effects.log`, `ground_anim.log`,
  `anim.log`, `sound.log`, `lightmap-verify.log`, `lighting-verify.log`,
  `aud-verify.log`. `viewer.log`
  also logs the ground light under Connor and the camera, and every
  second how many objects and wall surfaces the haze leaves out and how
  many objects are near / far / off (plus every change of state), every
  collider switch, and the scene's lights (how many, what the nearest
  gives Connor), and per point light what it does to building surfaces
  (tested, skipped, not in front, out of reach, blocked, lit).

## What works (tested)

- M1 (checked by eye in Daventry): ground with textures; 30 buildings; the
  objects the world scripts load; see-through objects. All 12 worlds load.
  Lighting of the ground, models and buildings, and the haze/fog (see
  `docs/FEATURES.md`). F7 (light) and F8 (haze) switch them; start options
  tested, the key presses not tested by a test option.
- Viewer helpers: H shows invisible, unused and hidden objects; U shows
  the floor grid under the water (key presses not tested by a test
  option); camera position shown bottom left; F switches to a free flying
  camera.
- M2 (all checked by eye unless marked): Connor at his start point; walk,
  run, back, turn (arrows, End = run on/off); slopes and falls with the
  measured gravity; buildings and objects are solid (stop, slide, steps,
  floors, crash when running head-on, the wall blocks); start and stop
  animations; standing, running and backward jumps; a held turn key keeps
  turning him at a wall (key repeat; checked in the logs only); water:
  Connor and objects stand on the floor grid under the water, he wades
  (`waterwalk`/`waterrun`) where the water is deep enough, and can do a
  standing jump while wading (that jump: checked in the log only).
  Banking: he leans into turns while running (up to 0.18 rad, as traced;
  checked by eye at 0.15, the 0.18 end value in the logs only), also while
  wading, and straightens up in a jump (Q59, the user's check).
- Camera (checked by eye): follows Connor on a leash (1,500–5,000),
  keeps at least 1,400 above the ground, right mouse swings and zooms
  (Shift: tilt), Page Up/Down tilt, Home resets, F11 fixed distance.
  It keeps out of walls: buildings, closed doors and hills block its
  view, trees and plain objects don't; when blocked it swings round to
  look along the way Connor came and comes closer if it has to; dragging
  it into a wall only creeps it closer. The view lets Connor drift about
  14° off the middle before it catches up; the right button held keeps
  him at his spot on screen; it points at about his chest (M3 3o,
  checked by the user against the original 2026-10-19).
- M3 (checked by eye unless marked):
  - Doors: left click with the mouse opens them within reach (4,700);
    from too far Connor's "too far" remark is only logged; the open door
    is out of the doorway but still solid; the castle keep's doors open
    only with the key (test option `--item`).
  - Clicks: walls, floors and ceilings in front take the click (and
    swallow it), the ground doesn't (A's Q63 answer, 2026-10-16; checked
    in the logs only, the older stand-in was checked by eye).
  - Emitters: Daventry's falling leaves and stream drips; leaves vanish
    inside the cottage (particle catcher); IceWorld's snow follows Connor
    and stays out of buildings.
  - Flowing ground textures (river, stream, Swamp, DeadCity blood) with
    each square keeping its own orientation, timed 0.3 s from each change.
  - Animated objects play their starting movement (fountain, windmill,
    mill wheel, signs, torches, fish). Gnome's three rolling rocks roll
    out and come back each cycle, and their collision boxes move with
    them. Gnome's pushable `boulder` stands still, as in the original.
  - Traps: Daventry's 52 trap boxes switch on and off and run their
    scripts; walk and run zones change Connor's pace and the camera's
    leash (1,000–2,500 inside). Teleporters and cutscenes are only
    logged (ropes: M6 6a).
  - Items: the 22 items Daventry puts out at the start are drawn and can
    be picked up (counted in `items.log`); item scripts run (farm coins).
  - Chests: the pub's big chest and the keep's chest of coins (open,
    take, "empty"); the wizard's hidden chest stays hidden.
  - Scripted objects: the small chests, the jar and the mushroom baskets;
    clicking a swimming fish makes it disappear (sound and health only
    logged); other scripted things (signs, stone villagers) run their
    scripts, their remarks logged.
- Checked by eye by the user (2026-10-16): point lights on building
  surfaces, `KQPointLight` always shining, reach to a building in its
  own axes. F9 (dynamic lighting) checked by the user 2026-10-17.
- Sound effects (M3 3h, 2026-10-17): see `docs/FEATURES.md`. Checked by
  ear by the user. World music (3h-5) too.
- Remarks and speech (M4 4a) and the click turn and turn keys (4a-7
  to 4a-9): checked by the user against the original, 2026-10-18.
- The interface and inventory (M4 4c): checked by the user against the
  original, 2026-10-18 (the corner panels option: looked at by the user,
  no complaint). The back flip at a wall: checked by the user.
- Conversations (M4 4e): built from the logs, then checked by the user
  (walking away and back, the cuts, the Uglybeast; `docs/FEATURES.md`).
- Health items and potions (M5 5g, 2026-10-21): checked in the logs only
  (`MODLOG.md`); not looked at by eye yet.
- The Rope and Hook (M6 6a, 2026-10-21): **checked by the user by eye
  at two rope places: "working perfectly"**.
- Tests: 618 unit tests pass (131 + 482 + 5), 2026-10-21.

## What doesn't work yet / next

- **Kept worlds after K-1 to K-3 (2026-10-26):** still fresh on a
  return: doors and chests opened without a variable (and what was taken
  from chests), characters' place and health, hidden switches, items on
  the ground, copies a `loadKQ` made with a name or place.

- **After C-1 to C-3 (2026-10-25), not checked by the user yet:** the
  roof kill's crossbow lying where the movement drops it (and picking it
  up); a dead bow spriggan's crossbow (e.g. console `kill sprgnbow` with
  Connor at the roof) and a Dead City skeleton's sword lying where the
  death leaves them, while coins fly. Not tested in the viewer: a burnt
  bow spriggan throws its crossbow (its fire death has no `SmCrossbow`
  part); the line test blocked by a wall (unit test only).
  Rule 6's speed and wrap now also for doors, chests and every animated
  object (2026-10-25, logs only).

- **Left over from B-1 to B-8 (the user's look: all good, 2026-10-24),
  not built:** our camera's projection far plane does not follow
  `setHaze` (the ground and objects stop at `visibleDistance` anyway);
  `setState Connor Wait` from his jump, push, rope, talk or throw states
  (not described, nothing done); the status icons and popup buttons keep
  their picture's own see-through flag; `KQObject::changeBmp` is a stub.

- **Allocator: `mimalloc`, purge delay 0 (chosen by the user
  2026-10-22).** Tour of all 10 worlds, then Daventry ↔ Castle twice
  (`--world Daventry --frames 30000 --sound off` with one
  `--console "goworld <World>",30` per world; ~4.5 minutes; summary in
  `kq8-artifacts/logs/bench-allocators.txt`). Daventry's read, fresh →
  3rd return: Windows 3.5 → 14.6 s; `mimalloc` 3.1 → 3.5 s; with purge
  delay 0, 3.2 → 3.7 s. Memory at the end (working set / private):
  3.3 / 5.4 GB, 3.5 / 5.4 GB, 3.0 / 5.1 GB. Purge delay 0 against
  1000 ms, 3 tours each (`bench-purge.txt`): same read times, ~350 MB
  less working set on average, ~550 MB less at the highest. To turn it
  off for one run: `$env:MIMALLOC_PURGE_DELAY = "1000"`. `memory.rs`
  is Windows-only (Linux needs `/proc/self/status`). The bigger saving
  is ours. Measured (`world.log` "memory by kind"): identical copies are
  already shared; Daventry's animation frames are 56,468 meshes, 955 MB
  of 1,063 MB of meshes (textures 233 MB), 95,441 entities. Options:
  animate by moving parts: **measured, not worth it** (`viewer.log`
  "parts count": 85-91 % of the triangles stay, over half the parts
  change form every frame). **Plan chosen (DESIGN "Animation memory"):
  step 1 (no normal-memory copy of animation meshes; **done 2026-10-22**,
  Daventry in play 2.64 → 1.51 GB, checked by the user). **2026-10-23:
  step 3 skipped, step 4 (frames on the graphics card) now, in sub-steps
  4a-4g (DESIGN). 4a done (the compact data checked in all worlds:
  Daventry 71 MB instead of 955 MB). 4b built (still animated objects
  drawn the new way; F5 compares) and 4c (doors, chests, scripted
  objects) and 4d (characters) checked by the user. 4e built (copy
  templates and script copies; items and effects are still models, left
  as they are) and 4f (Connor) checked by the user; **4g done: the old
  drawing removed. Daventry in play 787 MB (was 2.64 GB), 3,565 entities
  (was 133,200).** Drawing work is open again.**
- **Loading time (2026-10-23, DESIGN "loading time"):** Daventry reads in
  1.3 s (was 3.5 s), everything drawn about 2.8 s after the start;
  a local `play.cmd` (not in the repository) skips cargo's 0.7 s. The timeline is in `viewer.log`. Smooth
  animation after M7. Other drawing work waits until step 4 is done.**
- **Moving between worlds, what is missing (6e):** worlds kept in full
  (positions, chests without a variable, items dropped, bodies, terrain
  changes, the frozen world clock): with saved games. Reading slows down
  with each change: fixed with `mimalloc` (see "Allocator" above). Building after the read
  still stops the window 0.5–0.9 s. The full-armour arrival list (rule
  5.2); Escape on the popup doesn't open the main menu (not built); a
  Clarity potion running on arrival doesn't reveal the new world's
  objects. Not yet looked at by eye: the popup, the arrivals. Help
  popups (`doPopup`, the "Go" help 151) are logged only.
- **Suggested next:** the user plays a few world changes by eye
  (Daventry ↔ Castle through the cave, the keep's teleporter with
  `--kept-maps`); then saved games (the same kept-world record).
- **Stand-ins of 6d:** the follow margin (20 px inside every edge);
  layout pixels at 800 × 600 for the view and the mouse; Connor's place
  given to the map once per update; a world never left shown from its
  shipped map file; the mini-map's view taken from Connor's when the
  map is set up.

- **Stand-ins of 6b (Q148):** where the hammer turns back without a touch;
  the model drawn pointing along its flight; requests during the throw wait for the catch; the
  throw leaves the panels as they are. Not run: a throw from a real walk,
  Dead City's lever.

- **Stand-ins of 3m** (not traced; none reached in Daventry): a
  state request refused during an unfinished jump is tried again every
  update; objects later in the collision list after a push are not
  tested; `follow Connor` during a flight ends it.
- **Stand-ins of 3n and 3o:** one camera update on the first tick,
  looking straight at Connor (Q27 d); the view heading's state around
  cutscene cameras (Q113 a–c; the user's check matched ours after the
  watermill scene); the mouse's recentring near the window's edges is
  not built (not settled; the note says it may be left out).
- **Stand-ins of 4d (characters):** a character's facing taken as
  Connor's (−Y). Q116–Q124 are all built (Q123 on buildings with Q135,
  4d-7b-5). Q127 (doors and chests keep the old load names: fine as they are) and
  Q130 (Connor's shadow test) answered by A, not built yet; Q128 and Q129
  built in M5 5a. Our
  readings: the shadow's terrain search uses the model's points, not
  its box; multiply by 0.5 for "strength 0.5"; a transition's target
  first moves in the next update. Not built: `changeAnmFile`, the
  `endLoop` cue (the fight). Not tested: the
  characters scripts load while playing (the Lady, three ravens, the
  Unicorn), a real turn in the viewer. `sprdump`'s scene (the outhouse
  door) runs and the spriggan is drawn (fixed 2026-10-25; logs only).
- **temple4's `LucEnd` / `LucEndFar`** (class `KQLucreto`, the final
  Lucreto) are not loaded as characters: no model, never drawn (found
  2026-10-25).
- **Stand-ins of 4a:** the caption panel's look. Two details of `eval` (`anim-scripts.md` rule 18) are not
  built, as no data uses them: `eval` alone gives 1 (the note: 0), and
  its words are not read again as a new line.
- **Stand-ins of 4c** (Q108–Q111): the 800 × 600 screen and how the
  layout's rectangles scale with it (× 1.25; pictures stretched to them
  since B-7); the panels' animations at 15 frames per second; counts of 0
  not written; the rocks picture; the blink's order; a `give`'s
  pushed-out piece at Connor's feet; the
  pointer's click point at its top-left. Not built: the map (M6), the
  help popup and F1, the level-up flame (not traced). Escape still quits: the original's main menu pauses
  the game (a menu step must stop the updates and the panels' timers).
  When standing, an automatic turn plays `Stop` for its first update
  even if he was already turning on the spot (as rules 24–25 say).
  Q111 (Space's sounds, the mask's place and size, black behind the
  bars) built from the user's checks; the exact rules are not traced.
- **Stand-ins and gaps of 5g (potions):** the spinning mask takes the
  first free status place like a potion, and the potion icon's used
  part is its `.pba`'s frame 0 (Q143); `KQObject::dither` draws half
  see-through, `dithered=1` ignored (Q144); the orbit's angle 0 along +x
  and the shape turning with it (ours). Not built: the hurt line while
  invisible (rule 27), the same lowering of Connor's reported place
  while he talks (Q146 a) (cutscenes done in 5g-9: every handsOff, Q146
  b; the rope in M6 6a-6), first-person arms,
  armour skins (the temple armour's `con65`), the help pop-ups (logged).
  The helmet's face set `chf` exists in no world, so his face stays.
  Potions are not kept across saves or worlds (we have neither yet).
- **Stand-in of the back flip at a wall (Q112):** the game may test the
  back key or the movement asked for rather than the back wall block;
  it only differs in cases not seen yet.
- **Stand-ins of 4e (conversations):** the keys are ignored during the
  walk to the spot, no Jump or push while talking (Q125); the camera
  aims 1,400 above the partner and swings around it like the following
  camera (Q126); the talk state waits while a jump is unfinished
  (`conversation.md` open question 3); Connor's state changes one step
  after core decides (same update). Not built: weapons away (`away` /
  `out`, no weapons yet), first person, the right button's lock release
  on entering. Not run: the horn on the Uglybeast, `clearSpeak` on a
  partner, a real mouse drag during a talk.
- **Stand-ins of 5c (the fight):** his swing and flinch play as one-item
  Special lists (so a weapon request during a swing waits for its end:
  `ranged-weapons.md` open question 1); a swing click on nothing turns
  him toward where the line meets the level of his feet. Game over
  (Connor stays dead). The corpse has no draw-distance test and no skin
  swap (bossprig). The flinch pause is fixed at 2 s (Q136,
  `reactPause`). Not built: fleeing / keeping distance (rule 37; none
  in Daventry), the tips' texts, surprise lines (none in Daventry). Not
  run in the viewer: the real mouse swing, fire / ice / projectile
  deaths, picking up an item in the air, the other two bow spriggans.
  Seen in the logs: rule 26's alarm with "run" also reaches far
  characters that are active and see Connor (as written; not checked
  in the original).
- **Stand-ins and open points of 5f (ranged weapons):** the bolt's own
  shape is its box's ball stack (one ball, radius 235: Q140 a); a
  character aims at Connor + 975 (0.75 × his box top 1,300; the note
  says 1,200: Q140 b); the `arrow` part is taken from the frame at the
  `do` cue's own phase (Q140 c); a script's `walkTo` right after
  `setDoMode` cuts the swap (the axe cutscene, Q141); `setDoMode` doesn't
  end a jump; the right button held (open question 2) and first person
  not done; the run comes back the simpler way (1 s after the last
  moving shot); how objects take damage is still the barrel stand-in
  (Q139 e); fire / ice bolts' sparks (`emitter`) not drawn.
- **Stand-ins of 5a / 5b (characters moving):** the idle list kept in the
  same player as `idle:<name>` (the same result as the original's swap,
  rule 18); the stuck line 1 above the feet (the note's recommendation).
  Not run in the game yet: losing sight, leaving / re-entering the
  graveyard trap, `wanderAndStop`, random wander points, landing on a
  goblin's top (unit test only), ranged characters (`doMode=1`).
- **Left in 6a (the rope):** the top trap's `On` comes at his first
  move (in `taway`), not during the climb as in the original (cause not
  found: the note's open question 7); the grab tie's 0.5 tolerance is
  ours. Not built: first person (only logged), saved games (none
  yet), rock throws (none yet: "ignored on the rope" by construction).
  Not run: a ranged weapon held at the start, the cave rope
  (`ropetrp3/4`), other worlds' ropes, a chaser losing him on the rope
  (only the report line and far bats seen), `setRopeCam` spots and the
  camera limits in the viewer (unit tests only).
- **Next step, suggested:** for the user: the rope by eye in Daventry
  (`ropeandhook.md` "How to check"). Then: check ranged weapons by eye
  (`ranged-weapons.md` "How to check" 1–9) and the fight
  (`fighting.md` "How to check" 1–8) in ours and the original. For A:
  Q140, Q136, Q143, Q144, Q146, game over. For the user: potions by eye
  in Daventry (`potions.md` "How to check" 2–7). **The main
  menu is postponed (the user, 2026-10-20):** starting straight in
  Daventry keeps testing quick; when it comes, keep a launch option
  that skips it.
- Sound, not done: pause, and `setActiveCamera` / `makeActive` for
  sound objects.
- Speech, not done: the Daventry monster-death remark, helmets' and
  armour's faces (M5).
- Clicking: only doors, chests, items, scripted objects, buildings and
  characters with a script react. `checkInventory` by id number (Q62 b)
  not built.
- Camera, still missing: first person (F2), shake; the roll of `move
  KQCamera` and of flights is not drawn (logged).
- Cutscenes: a request from a cue reaches Connor one update after the
  cue (our order).
- Animated objects: scenery animations' cues (sounds) don't fire.
  `loadKQ` with a name or position while playing is not done; a copy
  that comes in is not solid or clickable.
- Collision, not done: Connor against monsters (none drawn);
  objects with no box in the game's table stay
  walk-through. Hidden, far and off objects are not solid (rule 41; not
  checked in the original). A deleted or far building's walls stay
  solid.
- Loops (`walk`, `run`) still spread their step evenly over the loop
  (Q24); one-shot animations use their frame steps.
- Lighting still lacks: the brightness setting (rule 17). Point lights
  on building surfaces light every surface of a drawn building, not only
  those in view (same picture, more work).
- Not drawn yet: the
  teleport pad's look (Q14b), arrow sparks and the dragon fire (they come
  with fighting).
- Nothing yet of: menus, fighting, saving, travel between worlds.
- **Not M3 (M3 is Daventry only, the user 2026-10-19):** things of later
  worlds wait for M6 (listed there in `docs/DESIGN.md`): Gnome's rolling
  rocks hurting Connor, Gnome's pushable boulder, damaging water.

## Open questions (`docs/behaviour/QUESTIONS.md`)

- **Built 2026-10-24 (B-1 to B-8):** Q160, Q161, Q162, Q163 (one gap
  fixed), Q164, Q165, Q166, Q108 b. Still open for A: Q108 a, c, d;
  whether a saved game keeps `setHaze`'s values (we have no saving yet).
- **Built 2026-10-25 (C-1 to C-3):** Q169, Q167; Q168 needed nothing.
  The user's look at B-1 to B-8 and the two fixes: all good (2026-10-24).
- **New for A (2026-10-25): Q170**: which collision types block the
  dropped weapon's line test (`fighting.md` rule 31a.2: "any solid
  object"); B uses every type as a stand-in.
- **New for A (2026-10-25): Q171**: the level-up flame and the slot
  flashes are see-through in the original although rule 20a says
  attribute 0x8 is solid; B uses their files' own transparent flag.
- **Built 2026-10-27 (P-1): Q172** (a cut during a running flight).
- **Built 2026-10-27 (P-2): Q173** (the Paddle's push).

- Inside `magic-map.md` (not in QUESTIONS.md): 2 and 3 answered by the
  user's check (2026-10-21); 4 and 5 answered in `world-change.md`
  (2026-10-21); 6 (800 × 600) built with a stand-in.
- Inside `world-change.md`: three small points (not blocking):
  left-world variables in memory, the rope / movement list after
  arrival, `worldState.kq`'s events.
- **Built 2026-10-24 (A-1 to A-12):** Q112, Q125, Q126, Q138 (e and the
  swap during a swing), Q140 c, Q143 c, Q144, Q145, Q146, Q148, Q149,
  Q150, Q151, Q152, Q153 (Connor's frames; the speed and wrap: Q164),
  Q154, Q155, Q156, Q157, Q158 a-b, Q159, Q42; Q14 b and Q136 needed
  nothing. Small parts left: the level flame's speed and length, whether
  `LEVEL.AUD` / `STATS.AUD` play at a world start (not traced); Q81 c's
  forward-wrap transition detail (cues skipped when a waiting
  transition's phase lies in the wrap) not built.

- Open points inside `object-lighting.md` (not in QUESTIONS.md): only
  the flames' 12,100 (traced and built) vs the user's ~11,000 (open
  question 9, kept for a later session) and the Direct3D renderer (6,
  not studied; Glide only). The rest was answered 2026-10-17.

- `talking.md` open questions 3 and 5 (folders, a line with no voice)
  are still open; 1 and 2 (conversations, shapes above 7) answered in
  `conversation.md`, 4 (the caption panel) in `interface.md`.
- `conversation.md` open question 3 (states that delay the talk
  state): small, not blocking (1 and 2 answered); B's stand-in: an
  unfinished jump.
- **Q147** answered by A and built by B (2026-10-21). Left open, small:
  `ropeandhook.md` open question 7 (what sets off the top trap
  mid-climb).
- `characters.md` open questions 1, 2 and 4 (`flags` bit 0x20, how the
  renderer blends shadows, `changeBmp` / `changeAnmFile`): not blocking;
  question 3 (the AI) answered 2026-10-19 in `character-movement.md`,
  whose own open questions are now: 1 water for walking characters
  (small), 3 the stuck line's exact ground test at foot height (not
  worth copying); 2 (the fight) answered 2026-10-20 in `fighting.md`.
- `fighting.md` open questions (not blocking the Daventry fight):
  Connor's death (the input side and the
  bolt's flight answered 2026-10-20 in `ranged-weapons.md`, built in M5
  5f).
- Q131–Q134: answered by A and built 2026-10-20 (M5 5b).
- Q106 (partly) and Q107 (mostly) answered 2026-10-18 in
  `interface.md` and built (4c-1); still open: index 0 in fonts, font
  flag bit 6, the picture attribute bits.
- For A (asked 2026-10-18 by B, M4 4c): **Q108** (the 800 × 600 screen:
  how rectangles and fonts scale; the panels' animation speed; (b) how
  pictures fill their box answered and built 2026-10-24), **Q109** (counts of 0 for
  gold and rocks, the rocks picture, the blink's order, a `give`'s
  pushed-out piece, the top bar in a window; (d) the potions' clock and
  (a) the slots' count 0 answered in `potions.md` and built in M5 5g), **Q110** (the scroll's and rock's remark
  numbers in `inventory.md` rule 9; the pointer's click point; the gold
  button while the coins are held; the rope's numbers and "held or not"
  answered 2026-10-21 in `ropeandhook.md`), **Q111** (answered by the user's checks
  and built; the exact rules are worth tracing).
- `interface.md` open questions 1–6 and `inventory.md` open questions
  1–4 (level-up flame, rocks picture, held item on world
  change, applied quest items).
- For A (asked 2026-10-19 by B, M3 3o; small, not blocking): **Q113**
  a–c (the view heading's state around cutscene cameras: rule 1 from
  idle only, the exact aim before unlocking, the mill wheel's turn past
  Connor); d and e were settled by the user's checks.
- For B (answered 2026-10-17, not built): Q81 (c) (stand-in already
  right; only the forward-wrap transition detail is new).
- `sound.md` open questions 5–6 (music after a video; whether a world
  change cuts the old tune): not traced, checks by ear suggested.
- Q41: jumps: (a) jump during the wait before a stop, (c) the 250 limit,
  (d) a running jump's landing with only a turn key held. Stand-ins.
- Q27 a, a detail: the step from the mouse's window fraction to the
  camera (signs, centring) was not found; the user's checked directions
  stand.
- Q24: partly answered (steps spread within each frame; not compared
  frame by frame).
- Q29 (e): why Connor climbs so little into a steep hillside (the rest
  answered).
- Q30 (b): what keeps Connor on a slope going downhill; "likely answered"
  by the stronger gravity, but the re-check A asked for was not recorded.
- All others are answered or closed (Q27, Q53, Q100, Q102 built
  2026-10-19 (3o), Q128 and Q129 built 2026-10-20 (M5 5a-3, 5a-9), Q101 and Q48 closed; Q105 answered and built
  2026-10-18 (4c-5); Q103–Q104 answered, built and
  checked by the user 2026-10-18; Q94–Q96 answered and built
  2026-10-18; Q84–Q93 answered 2026-10-17 and built 2026-10-18; Q80 answered 2026-10-17; Q79 answered by A 2026-10-17 and checked
  by B in 7k; Q75–Q78 answered by A and built
  2026-10-16; Q54, Q60–Q64, Q70–Q74 built 2026-10-16; Q73 checked;
  Q68–Q69 answered and built 2026-10-16; Q65–Q67 answered and built, the
  lighting session 2026-10-14/15; Q55 answered in
  `connor-collision.md`, not built yet; Q56 answered by A's trace and
  built 2026-10-13; Q59 closed by the user's check).

## Files that matter

- `docs/behaviour/*.md`: the rules (session A).
- `docs/behaviour/QUESTIONS.md`: B's questions and A's answers.
- `docs/provenance/README.md`: which note each piece of code follows, and
  how it was checked.
- `docs/DESIGN.md`: architecture, roadmap, step plans.
- `docs/FEATURES.md`: what works, in detail, and how each was checked.
- `MODLOG.md`: every change with its test.

## Prompt for a fresh session

See  [docs/SESSIONS.md](docs/SESSIONS.md)
