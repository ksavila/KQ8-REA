# What works, in detail

## Dialogue, inventory and graphics completion checks (2026-11-08)

Shared state admission, original inventory selection/placement, popup
drawing/hit geometry, client top-bar thresholds and graphics-device controls
now pass grouped checks. Actual weapon-assignment selection clearing and
checkpoint continuation also pass. Shared weapon requests, required-mode
completion and TempleArmor's persistent animation mappings now have grouped
checks. Forced Choice exits, Talk camera/callback order and equipment-based
view/list changes also pass their grouped checks. The final native route on
the console VG27A display passes in 3.68 seconds using the Windows DX12/Visual
defaults without environment overrides. All three 640×480 → 800×600 → 640×480
steps confirm exclusive host mode, matching window/monitor/camera dimensions
and a submitted frame before accepting the change. The route also checks
repeated selection, menu return, ordinary Quit and unchanged original Options.
M4 is complete (100% of its defined milestone checks); M5/M6 remain paused at
approximately 65%/28%. Manual testing remains deferred until the entire Rust
recreation is feature-complete.
[Controller exits and lists](controller-exit-completion.md),
[Weapon requests and TempleArmor](weapon-admission-completion.md),
[Weapon selection](weapon-selection-completion.md), [Dialogue](conversation-admission.md),
[inventory/popups](inventory-popup-completion.md), [graphics](graphics-runtime-completion.md).

Windows game launches default to DX12 with DirectComposition (Visual).
Explicit API choices and existing backend/presentation environment values
are preserved; model inspection retains its previous defaults. Explicit
Vulkan and DX12 Hwnd fullscreen failures on this host remain unresolved.
The passing route establishes presentation submission, not GPU completion,
scanout or original-driver raster equivalence.

## Help timing, cursor/map and Graphics lifetime (2026-11-08)

Original tutorial timing, cursor animation/scaling, map display coordinates
and retained Graphics focus/pointer behavior pass grouped automated checks;
the separate native fullscreen transition now also passes.
[Evidence and limits](help-cursor-lifecycle.md),
[fullscreen result](graphics-runtime-completion.md).

## Inventory display and selection (2026-11-08)

The inventory bar follows original equipment order, count/picture thresholds
and shared blink phases; ordinary item categories and empty cells return a
previously held item. Grouped core and original-data rendering/dispatch checks
pass. [Evidence and remaining limits](inventory-hud-completion.md).

## Earned broadsword and gate combat

The campaign recovers the first hall’s actual crystal and broadsword
drops, exchanges the carried axe, and restores the equipment in a
fresh process. With that equipment Connor defeats both swordsmen and
the archer beyond Death's gate, consumes the crystal once and retains
the three completed encounters on reload. The unattended player can
retain its drawn weapon and select a health slot between fights.
[Automated checks](dead-city-progression.md#the-three-maze-guards)

## Saving Death’s hall

The tile controller now survives a disk save. It keeps the next
letter, the current jump or teleport, Connor's pose, the spoken-line
flags and the highlighted tile. Loading rebuilds the stone positions
from the world and resumes the original input rules. The existing
camera checkpoint retains an active flight. The entrance can also
be recognized in older saves at the exact original starting position
with the hall active and all 64 stones present. Older files omitted
later letter progress and movement phases, which limits what can be
recovered from them. [Automated route](dead-city-progression.md), [original study](behaviour/tile-puzzle.md)

The full list behind the short summary in [README.md](../README.md): what
each feature does, how close it is to the original, and how it was
checked ("by eye" = the user looked at it in the viewer; "in the logs" =
checked from the numbers in `kq8-artifacts/logs/`). Newest details are in
[MODLOG.md](../MODLOG.md); open questions in
[behaviour/QUESTIONS.md](behaviour/QUESTIONS.md).

## Daventry's hero tomb (2026-11-07)

The original Crystal, archer combat, Knight encounter, tomb door
and coffin push have an ordinary campaign route using the Small Axe.
Connor can save inside the opened tomb, load the game, push the lid
and take the ring through a visible click. Another fresh launch
retains the ring, the two story flags and the archer's removal.
The [campaign notes](daventry-progression.md#verified-through-the-dead-heros-ring)
give the route and its remaining Daventry prerequisites.

## Menu selection masks

The title and pause menu draws the spinning mask from `Mskcur.pba` at
the selected row. Main, Options, Graphics and Keyboard select a frame
from the time since that screen opened, at 100 ms per frame. Returning
to an already-open parent resumes its clock. The original-art check
compares successive rendered mask images and the loop back to frame
zero. The automated Windows menu test opens each screen normally.

## Connor's view-specific animation files (2026-11-07)


The viewer reads the third-person base, hand and ranged animation
tables named in the installed Connor.kq. The same reader resolves
the original first-person tables. An automated GOG-data check reads
all listed movement files, the unarmed idle and broadsword attack
models and the 76-entry arm skin list. The sword model includes both
body and sword parts, with separate materials. The physical F2 binding
switches the camera and selects the installed arm and weapon models.
An uninterruptible movement can keep its previous model until it ends.
A menu save tracks the camera and the current actor model independently.
Daventry’s earned axe struck the coffin lid with the first-person axe
animation. A separate Dead City test supplied a Small Crossbow, fired one
bolt, saved and switched back to third person on load. Another checkpoint
kept the outgoing draw animation while switching views. Close-up clipping
and the remaining weapons still need comparison with the original.

## Connor's ordinary combat death (2026-11-07)

A hit that takes health below zero requests the Die state. An unfinished
equipped attack or weapon swap can delay entry. While the request is
waiting, another hit can reduce health further or change the last hit
kind. At entry Connor's health becomes zero. His equipped animation set
and the last hit determine the death movement, including weapon drop and
the fire or ice finish. Movement end determines when the game checks
reincarnation. Otherwise the game waits three simulation seconds, then
opens the death menu. Escape and Save use the ordinary scripted input
gate before the final hold begins.

Rust saves preserve the pending request and the accepted animation as
separate states. Older slots with a death stored as a Special movement
are supported. The Temple 4 vortex shares the final hold through its
scripted Die Now command. Ordinary combat death switches to third
person. Further specialised controller coverage and comparison with a
native Sierra save remain open.

An unattended Dead City fixture presses F2 and supplies a fatal hit.
On update 11 Connor switches to third person before selecting `die`.
A save made during the animation retains the third-person actor and
camera. A fresh launch resumes the pose, ignores a later hit and
finishes the three-second hold once. The two-launch check passed in
72.88 seconds.

## Inventory pickup tutorials (2026-11-07)

Taking the first health or quest item schedules its original message three
seconds later. The Rope and Hook has its own 4.5-second delay. Picking up
more of the same kind leaves the first-receipt flag consumed. Connor's
activity, earlier help and the player's tutorial setting determine when
a panel can open. Reading the installed starting inventory uses the saved
ownership of those items. The original `stopHelp` script command consumes
all seven flags and preserves notices that were already waiting.

The recreation saves the consumed flags, elapsed time since the last
delivery and order of held messages. Older Rust saves recover the flags
they recorded. Restoring original pending event deadlines remains open.
The automated Daventry test uses the shipped candle and rope scripts
and checks the item, experience and help message. It starts on Normal
and positions Connor at each object for this component check.

## Items left in a region (2026-11-06)

A loose item keeps its name, type, quantity, position, angles, visibility
and pickup script when Connor leaves its region. Other owners' inventories
belong to that region. Connor's own inventory accompanies him. A previously
collected item can be laid back in its old region, superseding the earlier
removal. Permanent startup objects come from the installed files on return.
The Daventry data check verifies the original ring script, the missing
collected coin pile, and the model and click box of a newly created stack.
The next game-wide NoName number is preserved when loading existing items.
Older Rust slots without regional item records use the earlier startup
path. Mid-flight thrown item continuation is **not tested**.

The two-process Normal New Game check saved six coins in Connor's purse
in CastleD, then restored a seven-coin pile in Daventry. Two clicks raised
the purse to thirteen. The next allocation used NoName24.

## Trap state when returning to a region (2026-11-06)

When Connor accepts a portal, the recreation releases his place in the
departure trap before storing the old region. Returning restores eligible
traps before their Init scripts, including masks, occupants, sticky boxes,
spent one-shot traps and spirit fields. The returned portal trap's saved
occupant list is empty. Earlier Rust slots use a region's installed defaults
when they have no trap record.

An unattended route changes Daventry's portal trigger mask from 4 to 5,
travels to CastleD and saves. A fresh process loads CastleD, takes its
return portal and writes another save in Daventry. The returned trigger
retains mask 5. The Dead City data check also restores an occupied
spirit box with its saved active state and checks Connor's health after
initialization. Original runtime comparison and the full Dead City
spirits and altar route are **not tested**.

## Live indexed brightness (2026-11-06)

Graphics applies brightness to indexed world images and already-open menu
artwork immediately. Shared original palette/index inputs rebuild each image
in place; repeated changes are reversible. Terrain, buildings, models,
animated faces, runtime weapon pictures and derived ghost/dither pictures
use the same live values. HUD/map/caption drawing and pointers refresh from
their retained source palettes. Texture dimensions, true-colour images,
RGB materials and light maps keep their separate paths. Graphics setup and
film return reapply the current preference.

The conversion uses the original promoted-f32 gain and the documented
Direct3D/Glide channel-store differences, including Glide's 18 special
converted-black entries. Both hardware backgrounds retain source RGB;
their fog colours use the appropriate source/adjusted stage. Source palette
matching remains unchanged. No brightness-driven display-gamma stage is
inferred from the slider.

The 851 regular checks, two original-data checks and eight automated Windows
Graphics checks pass; the latter launch 15 game processes. They cover 0/100/0
changes, fixed artwork pixels, retained world-image checksums, preference
restart, actual disk loading and reopening Graphics. Original introductory
and portal films decode and return through the preference-application path.
The first enhanced reload comparison included a selection cursor; the
source-backed comparison now excludes authored dynamic-control/cursor areas.
Failures, exact commands and final results are in MODLOG. Original runtime,
incoming x87 control state, final driver/texture quantization, window-DIB
system colours and complete film/true-colour output equivalence remain
unverified or incomplete. M4–M6 remain open; no manual testing was performed.

## Spirit traps and ordinary hit reactions (2026-11-06)

All four Dead City spirit boxes load with their original fields and defaults.
Ordered occupants determine the active flag; repeated Cue 1 drains again and
authored Cue 2 does nothing. Each drain queues its already-calculated health
difference followed by a separate Normal strength-1 forced hit. The original
whole-point floor and same-time stale-delta/death edge are preserved. Disk
loading restores the fields and occupants without generating a fresh entry.

Forced hits retain ordinary, Choice or Talk ownership and request their
reaction through normal animation interruption/transition rules. Protection
and rope/dying guards remain separate. Pending requests, actual playback,
retained state name and the animation input lock survive saves. Connor's lip
gestures use the ordinary request with lock off, including when waiting behind
an uninterruptible reaction. Wait, Move and standing Talk retain their distinct
natural-end behavior; repeating a cuttable lip gesture starts it afresh.

Eight unattended Windows checks pass across 14 processes, covering original
entry/cycle cues, simultaneous low-health events, protected/unprotected and
pending/playing reactions, roof Choice, Wizard Talk and an equipped Small Axe
attack. The data check covers all four original boxes and both spirit cue
lists. These are isolated setups with enemy AI off, not a complete Dead City
altar quest, uninterrupted campaign or original-runtime/native-save comparison.
For the subsequent checks of spirit hits during a pending reaction and
after death entry, see [Connor's ordinary combat death](#connors-ordinary-combat-death-2026-11-07).

## Standing combat reactions (2026-11-06)

Wait repairs its attack deadline only when a hit actually selects a reaction;
uninterruptible, locked or low-roll hits retain the pending attack. Five core
cases pass. Native artifacts retain Henchman's damaged health and attack
through loading, with one Do and ordinary completion. Two failed retreat
attempts exposed frame-sampled synthetic holds; a fixed-tick sampler then
passed the same three-process fixture, including a miss after retreat and
release. This does not prove a complete encounter or campaign pass.

## Directional-choice saves (2026-11-06)

Choice scenes retain their original point list, measured circle, decision,
turning pose and pending calls. The roof's two directions, a scripted pivot,
both Small Axe swap stages and a chosen state with a deferred NPC cue pass
fresh-process checks. A supplied internal pending-call record also loads
and dispatches once; normal UI capture of that private buffer is not verified.
All six roof/basilisk/orc lists pass an original-data check. Full quests,
rock/hammer overlaps and pre-choice waiting-request behavior remain open.

One-shot movements also send the original StartChoice callback on completion
while keeping the measured directions and decision. A three-process check
saves during an original gesture, resumes it once, saves its completed state
and loads again to choose the roof exit. The animation event is fixture setup.

## Combat death saves (2026-11-06)

The initial checkpoint implementation retained the death animation,
phase and hit guard across a save. Eight original-asset setups exercised
that implementation with AI off. Q192 subsequently established when
an equipped attack or swap must finish before Die enters and when the
menu opens. The [current implementation](#connors-ordinary-combat-death-2026-11-07)
preserves those pending actions and also reads older death-list slots.

## Scripted character collision flags (2026-11-06)

Scripts change the live character's collision type/mask, updating targeting,
physical cylinders and building/terrain/Fall switches. Existing character
checkpoints restore those switches too. Three core checks and the original
Gnome fuse script's three-process save/reload check passed; the latter
supplies equipment/position and disables AI, so the full dragon quest is
not tested. Exact commands and limitations are in MODLOG.

## Reading the game's files

Archives, images, palettes, 3D models, buildings, the ground of every
world, the scripts that set up each world, and the list of all 135 item
types (coins, crystals, weapons...; checked with `item-verify` against
every item name in the game's data). All sound files: every `.aud` and
speech file decodes, with the lengths and rates the study measured
(`aud-verify`; `--wav <file>` writes one as a `.wav` to listen to).

## Seeing a world

The ground, the buildings and the objects the game places at the start,
each where the original puts them, with animated objects at their
starting pose and see-through things (waterfalls, fountains) see-through.
Checked by eye in Daventry; the other 11 worlds load but have only been
looked at in a few places. The ground is lit by the game's light maps
(hill shadows), compared with the original by eye in Daventry
(2026-10-14): as stored (x1) matches. Since 2026-10-16 the map is blended
bilinearly between its points, as the original's card does it (checked
by eye by the user). Objects (and Connor) are lit by the
world's ambient light and sun (2026-10-15): in Daventry 30-42% of their
texture's brightness, the sunny side a little lighter. Checked in the
logs (Connor and the three objects nearest his start stay within
0.30-0.42, as the behaviour note says) and by eye against the original
(user, 2026-10-15: much closer to the original).
Buildings are lit by their own pre-made light maps (`.dil`, 2026-10-15):
every building in 10 worlds, Connor's hut's numbers match the behaviour
note; checked by eye by the user (2026-10-15). Where the light maps sit
on the walls was checked against the original's placement (2026-10-17,
Q79, `kq8 lighting-verify`): no wall corner falls outside its map, and
point lights paint at the same texel positions the maps are drawn at.
Haze (2026-10-15): objects (and Connor, items, leaves) fade into the
world's haze colour with distance from the camera and are left out past
the haze end (Daventry 18,000 to 22,950 units, as the behaviour note
says), unless their file sets `b_hazeSolid`. Checked in the logs and by
eye by the user (2026-10-15).
Haze as the original does it (2026-10-16, behaviour note answers to Q68
and Q69): the haze colour is the world palette's colour nearest to the
script's, the background is the palette colour `newSky` names (Daventry:
the same dark blue); the ground fades per corner up to 99% at
`visibleDistance` and ends there; building walls fade per surface and
drop out at 99% (except buildings marked `b_hazeSolid`, like Daventry's
tomb); falling leaves fade together per emitter; objects switch off when
they are `visibleDistance` from **Connor** (Dead City's flames at about
12,100, checked in the log). Checked by eye by the user (2026-10-16):
matches the original.
Draw distance details (2026-10-16, answers to Q70, Q71, Q74; checked in
the logs only): how far an object reaches is measured from its box in
the game's box table (not its model); items far from Connor are not
drawn; objects that are far or switched off (and hidden ones) are not
solid and can't be clicked, and come back when Connor gets near.
Point lights on models (2026-10-16, answer to Q72; checked in the logs
and by eye by the user: the portal lights Connor): Dead City's seven point lights and the lights
some models carry (the arrival portal's circling green light, torches,
coals; in Daventry lamps, candles, chandeliers, fireplaces) light
nearby objects and Connor, as in the original. Since 2026-10-16 they also
paint soft patches of light on the ground (Dead City's arrival portal
and torches; checked by eye by the user: like the original).
Point lights on building surfaces (2026-10-16, answer to Q78; checked in
the logs and by eye by the user: "looks great"): walls, floors and
ceilings near a light get brighter, rebuilt every frame (a moving light
leaves no trail), only on the side facing the light, not through the
building's own walls; a lit surface stays visible further into the fog.
Daventry, Connor's hut: the fireplace lights 24 surfaces. Only with
dynamic lighting on (`Options.cs`, `--dynamic on`, or **F9** while the
viewer runs, which also swaps the ground's shadow and light maps as the
original's option does; checked by eye by the user 2026-10-17). Dead City's point
lights now shine whatever Connor's distance (Q77). Clicking a building
measures reach to its box in the building's own axes (Q75).

## Connor

- **Walking:** he stands at the world's start point, walks, runs, steps
  back and turns with the original's keys and speeds, with his
  animations.
- **Start and stop:** starting to walk or run plays the original's short
  start animation first (with its small step to his left), then the walk
  or run. Letting go, he finishes his step and plays the matching stop
  animation. Both checked by eye.
- **Leaning into turns:** running and turning at the same time, he leans
  into the turn, up to about 10° (0.18 rad, as traced), from the running
  start on, and straightens up when he stops turning or running or jumps,
  also when running through water. Checked by eye against the original at
  0.15 rad and for jumps; the 0.18 end value only in the logs so far.
- **Hills and falls:** he follows hills, runs down steep walkable slopes
  without falling, can't climb slopes steeper than about 37° (he slides
  back), and falls off high places with the falling, landing and death
  animations. Falls and slides are as fast as in the original (gravity
  measured in the running game).
- **Buildings are solid:** he stops when he walks straight into a wall,
  slides along it at an angle, climbs low steps, and stands on building
  floors. Checked by eye: he goes inside houses, crosses bridges and
  slides along walls. After walking into a wall he stands idle until
  forward is released and pressed again, or a turn key is pressed, as in
  the original (the turn key part checked in the logs, not yet by eye).
  Holding a turn key there keeps him turning until he slides off the
  wall, as in the original (checked in the logs, not yet by eye).
- **Jumps:** a standing jump (Insert) from standing or walking, with the
  original's arc, and running and backward jumps (Insert while running or
  stepping back), all checked by eye. Jumping into a wall or steep slope:
  a standing jump stops him, a running jump crashes, a back flip slides
  along and plays on, as in the original. Backed against a wall with
  the back key still held, Jump is a back flip, as in the original
  (checked by the user 2026-10-18; the exact rule is a stand-in, Q112).
- **Crashing:** running straight into a wall knocks him back (the crash
  animation), as far as in the original (checked by eye). A turn key
  turns him while he stumbles, as in the original (2026-10-18, M3 3l-5;
  checked by eye by the user).
- **Objects are solid too** (trees, signposts, doors, crates, stone
  villagers…), with each object's box from the game's table (checked by
  eye).
- **Characters are solid** (M4 4d-12, 2026-10-20): Connor can't walk
  through the goblins, the Wizard, the Uglybeast and the others while
  they are near. Each is a round pillar for him (its size is our
  stand-in, Q131): he never bumps into one "head-on" as into a wall, so
  he keeps his walk and slides round it; walking straight at its middle
  he stays put. He can always walk away. Checked in the logs
  (`characters.log`: every hit, at 1,000 from a goblin, 600 from the
  Wizard, 940 from the Uglybeast) and **checked by the user against the
  original** (2026-10-20): he stops about as far from a goblin and
  slides round it, as in the original; walking away and the Wizard's
  conversation work.
- **Water:** he walks into water on the bottom, with the water up to his
  chest, and switches to the wading walk and run while it is deep.
  Buildings and objects stand on the ground under the water where the
  original puts them (e.g. the Swamp shack). Checked by eye (2026-10-12).

## The camera

Options > Camera Style chooses **Modern** (default) or **Classic**.
Timed test runs use Classic unless `--camera modern` is given.

### Modern (M8, not in the original)

- **View:** over Connor's right shoulder. The mouse turns it, Shift + wheel
  zooms, C swings it behind him. Walls, ground and closed doors bring it
  closer.
- **Movement:** forward and the side keys go where the view points; back
  steps backward while facing forward.
- **Crosshair:** E and the left button act at the middle of the view. A
  gold ring marks something E can use in reach, grey something too far,
  red an enemy while a weapon is out. The item in use is shown beside it.
- **E (Interact):** opens, talks, picks up, or uses the item in use on the
  target, weapon out or not. It has the same key as the original's Toggle
  Cursor, which is what Options > Controls calls it with Classic.
- **Left button (Attack):** swings or shoots with a weapon out, even with
  an item in use; throws a rock in use; with nothing out it does what E
  does. As in the original, clicking a friend talks instead of attacking.
- **Healing items:** , and . select the previous or next one carried
  (potions too) and use nothing; V uses the selected one, outlined in
  gold. 1-8 still use a slot at once and select it. A used-up item hands
  over to the next one carried. The eight slots stay up while the bar is
  hidden, as long as one of them holds something; not in cutscenes and
  conversations. The slots not selected are dimmed; all are bright while
  choosing, in the open inventory and while the mouse pointer is free.
- **Item in use:** the mouse wheel goes through no item, the quest items,
  coins, rocks and, at a rope place, the rope. The top bar comes down with
  the choice outlined in gold and goes up 1.5 s after the last step. The
  choice becomes the item in use after 0.4 s, or at once with E; passing
  over an item does nothing. The scroll can't be held and is skipped. X
  puts the item back.
- While the pointer is free, or another view draws (first person, script
  cameras), clicks keep the original rules: hold E and click to interact
  with a weapon out.
- **F:** draws the weapon put away last, or puts away the one that is out
  (Q still swaps, Alt still puts away).
- **Changing the keys:** Options > Controls, Keyboard tab. Choose a row and
  press the new key; one already in use is refused. The list scrolls
  (arrows, wheel or the bar at the right). Left and Right change the tab. Previous and Next Item can have a key as well as the wheel. The
  actions the original lacks are saved in `kq8-artifacts/controls.json`;
  deleting that file brings back their defaults. A key that one of the
  original thirteen actions already has stays theirs, and the page then
  shows "-". With Classic only the original's thirteen are listed.
- **Gamepad (Xbox layout):**

  | Button | In play | On the map | In menus and questions |
  | --- | --- | --- | --- |
  | Left stick | walk, at any angle | pointer | pointer |
  | Right stick | look | slide the map | |
  | A | jump | click | press |
  | B | put the item in use back; with none, open the inventory | close | back, or No |
  | X | interact | | |
  | Y | draw or sheathe | | |
  | RT / LT | attack / power swing (hold) | zoom in / out | |
  | LB / RB | previous / next healing item | page | |
  | D-pad down | use the healing item | | choose |
  | D-pad right | show or hide the bottom bar, as Z | | choose |
  | D-pad left | nothing | | choose |
  | D-pad up | swap hand and ranged weapon | | choose |
  | L3 / R3 | walk or run / centre the camera | | |
  | R3 twice | first person and back, as F2 | | |
  | View / Start | map / menu | close / menu | Start: back |

  **Inventory:** B opens both bars, and the D-pad moves a white outline
  over everything carried. A uses the item: a key item becomes the item in
  use (or goes back) and the inventory closes; a healing item is used, a
  weapon drawn; the mask opens the main menu. X has Connor describe it. B
  closes the inventory. The game goes on meanwhile.

  **Hints:** while the controller is in use, the buttons that matter show
  beside the crosshair (X with what it does to the target or with the item
  in use, B to cancel it), and a D-pad stands on the healing slot that
  D-pad down would use. Logged in `hints.log`; how they look is **not tested**.

  Pulling the left stick back turns Connor round; with a weapon out he
  backs away instead. In menus A presses the row chosen with the D-pad, or
  what the pointer is on after the stick moved it. Camera Sensitivity
  also sets the right stick's speed. A new save without a name gets one.
  In first person and script cameras X and RT click the middle of the view.
  In first person the right stick turns Connor and looks up and down (R3
  levels the view); in script cameras it does nothing. The buttons are listed in Options > Controls,
  Gamepad tab, and can't be changed yet.
  Checked with a made-up controller (`gamepad.log`); a real one is **not
  tested**.
- **Pointer:** comes back for menus, questions and the map, when Z shows
  the bars, or with the middle mouse button. The right button then still
  drags the view.
- **Stepping aside:** scripted camera scenes, conversations with their
  own cameras and first person use the original views.
- Checked by automated runs (`modern-camera.log`). The feel, the
  crosshair's look and Connor's body when a wall pushes the camera very
  close are **not tested** by eye.

### Classic

Follows Connor like the original's: it trails behind him, keeps above the
ground, and can be swung, zoomed and tilted. It doesn't go through walls,
closed doors or hills: when a building gets between it and Connor it
swings round to look along the way he came, and comes closer if it has
to; dragging it into a wall only creeps it closer. Trees and plain
objects don't stop it, as in the original. It recalculates only when
Connor moves, after `follow`, in flights and while the player uses it,
so a script's camera spot holds while he stands (M3 3n). Its position
never swings behind him by itself; only the view turns: Connor may drift
about 14° off the middle before the view catches up and locks on him.
Holding the right mouse button keeps him at the same spot on screen and
the camera at the same place relative to him; letting go lets him drift
again. The view looks a little below the point 1,400 above his feet, so
it points at about his chest (M3 3o). Checked in the logs (`camera.log`)
and by eye: the user (2026-10-19) found it matches the original.

Scripted third-person shake now uses the original 15-Hz angular ramp and
phase rates. It accumulates in a non-aiming cut, feeds the ordinary aiming
controller while following, and survives replacement/cut/follow/flight
changes and disk reloads without restarting its saved sample. Flight motion
uses that same controller, including the original asymmetric turn-back
snap. Automated numerical checks cover both original beer/gong parameter
sets, rising-ramp disk continuation and the separate shake/flight updates.
Original runtime and physical mouse drag/recentring are **not tested**;
the collision probe, its remembered normal length and the original
movement/timer deadline phase still need comparison.

Automated component check, from the repository root in PowerShell:

```powershell
$env:KQ8_GAME_DIR = (Resolve-Path "..\King's Quest 8 GOG").Path
cargo test --locked -p kq8-viewer --test camera_shake -- --ignored --test-threads=1
```

Expected: one passing test across three Windows processes; the saved shake
resumes its next sample, reaches 60 once and stops, and all 16 supplied
flight steps continue through a cut and a follow change. This is isolated
diagnostic setup, not full quest/campaign acceptance or manual testing.

## Daventry comes alive (milestone M3)

- **Doors:** a left click on a door uses it, as with the game's play
  cursor. In reach (the original's 4,700 units from the door) the door's
  own script runs, which opens it: it swings open on its hinge in the
  original's time, and its box swings with it, so the doorway is free and
  the open door still blocks Connor where it stands. Plain house doors
  stay open on a second click; from too far nothing happens (Connor's
  remark is only written to the log); the castle keep's doors open only
  with the key (test option `--item`; there is no inventory screen yet).
  Checked in the logs (`doors.log`) and by eye with real mouse clicks.
- **Clicks and walls:** a wall, floor or ceiling between the camera and
  an object takes the click and nothing happens, as the original does it
  (behaviour note answer to Q63, 2026-10-16). The ground no longer stops
  a click, and the church, cave and wizard's house don't either (their
  files say so). Checked in the logs (the pub's ceiling takes the click
  aimed at the chest upstairs); the earlier version (walls and ground
  block) was checked by eye.
- **Items an object accepts:** lists of several items and "accepts
  anything" work, and scripts can add to them (2026-10-16; the keep's
  doors with the key checked in the logs).
- **Script details (2026-10-16, logs and unit tests):** an object's
  script hears when its play-once movement ends one update later (as the
  original's event queue does), doors too; `getEndLoop`; scripts can
  delete any object; new items are named `NoName0`, `NoName1`, ... as in
  the original.
- **Falling leaves and stream drips:** the small particles the game keeps
  flying around Daventry's trees and over the stream, with the original's
  speeds, lifetimes, swaying and gravity. Leaves that drift into the
  cottage vanish at its box, as in the original. In IceWorld it snows
  around Connor wherever he goes, but not inside buildings. Checked in
  the logs (`effects.log`) and by eye.
- **Flowing water:** the rivers and the stream flow: their ground
  textures change every 0.3 s (timed from each change, as the original
  does). Also Swamp's water and DeadCity's blood. Checked in the logs
  (`ground_anim.log`) and by eye.
- **Scripts switch animations** (2026-10-17, M3 step 3i): a movement
  asked for waits until the running one can be cut short or has ended;
  `pauseAnim` pauses. Checked in the logs (`doors.log`): the star globe
  given the spell page (`--item INVITEM_SpellPage --click starball.01,N`)
  plays `open` for 1.93 s, then `lid`. Not checked by eye.
- **Pushing** (2026-10-17, M3 step 3j; as traced 2026-10-18, 3l-4):
  walking into the windmill's hay bale with empty hands, facing it,
  pushes it along the floor at about half walking speed; pushed at an
  angle it slides along a wall, pushed straight in it stops; letting go
  plays his step back. Barrels move too: nothing stops them (they go
  through walls, as in the original), but a barrel pushed uphill stays.
  Checked in the logs (`connor.log`); the hay bale checked by eye by the
  user (2026-10-18: like the original). A barrel pushed into the pub
  goes into the wall while the wall stops Connor; once his step no
  longer reaches it he stops pushing and stands at the wall (Q95, M3
  3m-2; checked by eye by the user, 2026-10-18: like the original). Walking into Daventry's bricks (by the waterfall) runs
  their puzzle to the end (M3 step 3k): Connor's push animation, the
  table and bricks hidden then shown, the bricks go down, the waterfall
  and its sound are replaced (so the way behind it is open), the water
  changes, the camera stops following and takes the script's three
  places and views, the controls are off until the end. Connor lands
  on the cave floor in the same update as the push, so nothing pops up
  (3l-1). Checked by eye by the user (2026-10-18): matches the original.
- **Cutscenes** (2026-10-18, M3 3l-2, 3l-3): `handsOff` takes the
  controls (keys, Jump, run, mouse look, clicks) and gives them back with
  any held key acting at once; `move KQCamera` places and aims the camera
  (tilt and heading); `follow Connor` starts from where the camera is;
  `walkTo` / `runTo` / `pointAndCue` walk or turn Connor and cue the
  script. The watermill room's cutscene now ends and gives control back
  4.2 s after Connor's turn, as A traced. Checked by eye by the user
  (2026-10-18), before the camera flight was built. During a scripted
  turn Connor plays `Stop`, then `Left`/`Right`, then walks while the
  turn finishes (Q94, 3m-3). The user's check (2026-10-18): at the end of
  the watermill walk he goes on a bit further, turning left, than in the
  original (Q98); checked again after 3n: walking into the room matches
  the original; the extra step only shows when the test starts him
  inside the trap (`--at`), where the walk ends at another phase.
- **Camera flights and cuts** (2026-10-18, M3 3m-4): `addCamLoc`,
  `flyToCamLoc` and `cutToCamLoc`: the camera flies in a straight line
  at an even speed to the spot nearest it, turning to look just above
  the aim point, and on the last update jumps onto the range around it
  (the watermill room: 31 updates, then about 1,227 closer; the mill
  wheel: 46). Checked in the logs (`camera.log`) against A's numbers;
  the watermill room's flight checked by eye by the user (2026-10-18):
  looks like the original. The mill wheel cutscene (`wheeltp1.cs`)
  checked by eye after 3n (2026-10-18): no difference from the original.
  Entering the wheel from the other side (`wheeltp2.cs`) also set off
  `wheeltp1` (fixed 2026-10-18: a script's `move Connor` no longer sweeps
  the traps along the jump; Q102); checked by eye by the user after
  the fix (2026-10-18): works as expected.
- **The windmill tumble** (2026-10-18, M3 3m-1): jumping into the
  windmill's sails plays the tumble without a weapon; the script's
  `KQConner::endJump` finishes the jump, so he stands on the floor
  afterwards and can jump again; `KQConner::JumpDir` picks the back-flip
  tumble after a back flip. Checked in the logs (`connor.log`); the
  both tumbles (forward and after a back flip) checked by eye by the user
  (2026-10-18): like the original.
- **Connor's scripted animations** (2026-10-17, M3 step 3i-7): a
  script's `KQMonster::setState Connor special` list plays its movements
  one after another (also from the extra lists such as `bricks.anm`),
  then he stands. Checked in the logs with the test option `--special`;
  no Daventry script can start one yet without talking, fighting or
  pushing. Not checked by eye.
- **Animated objects:** the windmill sails, mill wheel and gears,
  swinging signs, shutters, torches, lamps, waterfalls, fish and the
  fountain's water move as the game's files say, rows of things with
  their own random start out of step as in the original; Daventry's
  torches, dead birds and fish start in step, as A traced (3l-6). Checked in the logs
  (`anim.log`) and by eye. Gnome's three rolling rocks roll out and come
  back each cycle, and their collision boxes move with them (checked by
  eye and by walking to a rock's start spot while it is away). Gnome's
  pushable `boulder` stands still, as in the original (checked by eye);
  it can't be pushed yet.
- **Traps:** Daventry's 52 invisible trap boxes are loaded and switch on
  and off as Connor walks in and out of them (including the music zones'
  smaller "get in" box), running their scripts. Walk and run zones work:
  inside Connor's house (and the other houses with such zones) he drops
  to a walk and the camera follows closer (1,000–2,500); outside he runs
  again (1,500–5,000). Checked in the logs (`traps.log`) and by eye, the
  same as in the original. Music zones play their tune (see "World
  music"); rope places work (see "The Rope and Hook"); teleporters and
  cutscenes started by traps are later milestones (their commands are
  only logged).
- **Items lying around:** the coins, mushrooms, crystals, weapons and
  other things the original puts in Daventry at the start (22, from its
  start-up scripts), each with its own model. Clicking one near Connor
  picks it up: it disappears into his inventory (which can't be seen yet;
  `items.log` counts it), and items with their own script run it (the
  farmhouse coins). Checked in the logs and by eye (the crystal).
- **Chests:** the big chest upstairs in the pub opens on the first click
  and three crystals appear in it; the second click takes them, the third
  only logs Connor's "it's empty" remark. The same for the chest of coins
  in the keep. The wizard's hidden chest stays hidden (it needs a Reveal
  potion). Checked in the logs and by eye (the pub chest, also that it
  can't be clicked through the ceiling or walls).
- **Small chests, the jar and the mushroom baskets:** the small chest by
  the pub's keg and the one at the farm drop their coins beside them and
  open, then only "it's empty"; the baskets give Connor their mushrooms
  and turn into empty baskets. Checked in the logs and by eye.
- **Fish and other scripted things:** clicking a swimming fish near
  Connor makes it disappear, as in the original (checked by eye; its
  eating sound plays since 2026-10-17; the health it gives is only
  logged). Other clickable things with a script (signs, the stone
  villagers...) run it too; most only make Connor speak, which is logged.

- **Sound effects** (2026-10-17, `docs/behaviour/sound.md`): doors,
  chests and scripted objects play the sounds in their movements, placed
  where they are; picking up an item and `KQSound::play` in scripts play
  plain sounds; Daventry's water wheel, mill, waterfall, windmill and
  fountain loop. Placed sounds get quieter with Connor's distance (the
  original's curve: a sudden step down at the near distance, silent
  before the far one) and come from the side of the screen they are on.
  Loudness follows the sliders in `MASK/Options.cs` (effects 0.14). At
  most 8 (+1) one-shots at once. Looping sounds pause when Connor is too
  far and switch off with the draw distance (27,100 in Daventry).
  Every start and stop is in `kq8-artifacts/logs/sound.log`. Checked in
  the logs and by ear by the user (doors, chests, pickups).
- **Footsteps and Connor's own sounds** (2026-10-17): his animations'
  cues fire (two steps per walk cycle, others in starts, stops, jumps
  and landings; his crash and falling sounds too). The step sound
  follows the ground: dirt, grass, rock or water from the ground's
  material, rock on the big bridge, silence in the cave. House floors
  without their own setting use dirt, and on a crate or table the steps
  sound like the ground under it (`sound.md` rules 39, 39a).
  Checked in the logs (`connor.log`, `sound.log`) and by ear by the user
  against the original (2026-10-17).
- **World music** (2026-10-17, `sound.md` rules 57–57l): Daventry's
  `forest.aud` plays from the start at the music volume (0.14). The
  music zones (wizard, unicorn, church) cross-fade to their tune over
  about 1.4 s when Connor walks in, and back to `forest.aud`, from its
  beginning, when he walks out; `mbattle.aud` too when scripts ask for
  it. Checked in the logs (`sound.log`, `traps.log`; the wizard's zone)
  and by ear by the user (2026-10-17). Not built: pausing music (there is no pause),
  videos, changing worlds.

## Remarks and speech (milestone M4, steps 4a-1 to 4a-9)

From `docs/behaviour/talking.md` (2026-10-18). Checked in the logs
(`talk.log`, `sound.log`, `connor.log`) and by the user against the
original (2026-10-18): the sign's turn, line, caption, background drop
and mouth; a movement key stopping a tombstone's reading; "too far".
The two differences the user found then (a held turn key cancelled the
automatic turn; some tombstones didn't turn him) were fixed in steps
4a-7 and 4a-8 (Q104, below). Also checked by the user (2026-10-18): an empty
chest says "'Tis empty."; with an item in hand (`--item`) an object that
doesn't take it gives "This will not work."

- **Lines:** the message files (`.MSG`), voices and lip-sync files are
  read (`kq8 msg-verify` matches the note's counts: 2,080 lines, 476
  that can't be cut short).
- **Scripts:** `KQMonster::speak` queues a character's lines, once (a
  remark already waiting is not added again); Connor first turns to
  what he talks about (in Wait or Move), then speaks 0.5 s later.
  `clearSpeak`, `testMessage`, `stateChangeNotify` and `TalkComplete`
  (scripts hear when a line ends) work.
- **Hearing it:** Connor's voice plays plain, others' placed at the
  speaker; the speech slider (0.34); effects and world music drop to
  0.2 of their loudness while a line plays.
- **Captions:** the line's text at the bottom of the screen while he
  talks (`Options::Captions` is true in `Options.cs`), in the game's own
  gold font on its stone strip, centred, the strip growing upwards one
  line at a time (M4 4b-3). Checked by the user: colours right. Since
  2026-10-27: the stone's fine see-through pattern stays even at any
  window size (it was stretched unevenly into stripes); checked by the
  user, also while resizing the window. 4c-1 the stone covers the whole caption box (400 pixels of an
  800 × 600 screen), rows break as the original's rule says, and the
  box sits a little left of the middle (the map is closed).
- **Mouth:** Connor's face texture follows the lip-sync file (`CF0`–`CF7`).
- **Connor's own remarks:** "'Tis beyond my reach." (too far), "This will
  not work." (an item not taken), the chests' "'Tis empty." with a turn
  to the chest, in any state of his (also mid-jump; 4a-9).
- **Turning to what he clicks (4a-8):** after any click that runs an
  object's script (doors, signs, tombstones, buildings and items with a
  script), Connor turns to face the object, standing or moving, unless
  the object says `doNotPointAt` (items never turn him). Only one turn
  at a time: a remark's turn and the click's are one turn. Stock
  remarks ("too far", "will not work") don't turn him. Checked by the
  user (2026-10-18): `tmbstn1` reads at once and turns while reading,
  `tmbstn2` turns first and reads half a second later; the wizard's book
  turns him, the church urn doesn't.
- **Turn keys during an automatic turn (4a-7):** only pressing a turn
  key cancels the turn; a key already held does nothing, and when the
  turn ends he stops turning until the key is pressed again. Held
  forward keeps him walking through the turn. Checked by the user
  (2026-10-18).
- **Cutting short:** a movement key, turn key, Jump or a click stops
  Connor's line unless it is marked as not stoppable (most remarks are).
- Checked runs: the alchemist's sign (turn, 0.5 s, 3.542 s line, clicks
  during it ignored), `smlchst3` ("'Tis empty."), a tombstone cut short
  by a turn key, a tombstone clicked from too far.

## Conversations (milestone M4, step 4e)

From `docs/behaviour/conversation.md` (2026-10-19). Checked in the logs
(`conversation.log`, `talk.log`, `camera.log`, `connor.log`), **not yet
by eye**.

- **Starting one:** clicking the wizard or the beast at the pond. Where
  Connor stands decides, not how far he is: in the area in front of the
  partner the talk starts; behind the wizard's back he says "Come around,
  lad..."; farther away "Hello, there, sir wizard!" (`kq8 conv-verify`
  checks the areas and cameras of all 17 partners in the data).
- **Called over:** when Connor is in the wizard's area but more than
  5,000 away, the wizard says "Come closer, lad!" (then every 8 s until
  clicked); scripts' distance checks (`checkDistance`) work, so the
  windmill's axe can't be taken from the floor.
- **Getting to his spot:** close by, Connor is put on his talking spot;
  from farther inside the room he turns, starts walking and is brought
  to the spot by his walk-stop movement, then turns to the partner.
- **During the talk:** the lines play one after the other with voices,
  captions and lip sync; the bottom bar slides away and comes back at
  the end; the camera cuts between the partner's fixed cameras (for the
  wizard's first meeting 2, 3, 3, 5, 2, 1, 1, 1, 1, 3, 5, 2, 3, 6, as the
  study found); Connor and the wizard gesture with their hands; clicks
  in the world and the movement keys don't cut lines short. Holding the
  right mouse button stops the cuts and lets the camera turn around the
  partner.
- **Walking away:** leaving the area ends the talk; with lines left the
  partner says goodbye ("Well, then, off with you!..."); clicking him
  again plays the welcome back and the talk carries on from the line
  that was cut.
- **An item on the partner during the talk** ends it and offers the
  item (`InvConv`).
- Checked by the user (2026-10-19): offering an item, the camera cuts
  and the right button (turning between the two, as in the original),
  walking away and coming back; the Uglybeast's turn and lines without
  snapping or flickering.
- Stand-ins until the study session answers: Q125 (keys during the walk
  to the spot, Jump and pushing while talking), Q126 (where the
  conversation camera aims).

## Characters moving on their own (milestone M5, steps 5a, 5b; done)

From `docs/behaviour/character-movement.md` (A, 2026-10-19, completed
2026-10-20). **Checked by the user against the original (2026-10-20):**
creatures move as in the original, the chickens and bats keep to the
same routes, goblins, spriggans and zombies follow Connor; a goblin
follows a walking Connor at reach, stops when he stands, and runs home
when he gets far enough away; zombies rise, follow, sink when he is far
and rise again from their graves when he comes back (the graveyard's
too). Details and numbers in `kq8-artifacts/logs/characters.log`.

- **Walking:** a character moves only by its `walk` / `run` model's steps
  (goblin22 917 / 3,068 units a second, chickens 119 / 947, bats 1,159),
  turns at 3.5 rad/s while walking, slides along walls, and gets "unstuck"
  by snapping to a free diagonal and running (the chickens do it all the
  time, as the note predicts). Its own moves meet objects, other
  characters and Connor.
- **Noticing Connor:** every second each character tests its line of
  sight from the top of its box (the ground, objects and buildings block
  it, characters don't); at most 6 in Daventry become "active".
- **Wandering and fidgeting:** active characters follow their points
  (`loop`, `patrol`), and goblins and spriggans stop now and then for a
  fidget from their idle list.
- **Alarm and chase:** seen within its alarm radius, a character reacts
  after up to a second, tells its team and walks or runs after Connor; it
  follows him at reach while he walks and stops when he stands (where the
  fight will start); it gives up when it loses sight of him for 3 s or
  goes beyond its leash, and goes home. Scripts can set its home
  (`getLoc`, `setHome`), its radii and `goHome`.
- **Authored alarm speech:** a character with `Alarm…` keys queues its
  line run once when first alarmed; the Swamp Witch's two-line exchange
  passes an unattended GOG-data route (2026-11-15).
- **Zombies:** they rise when Connor comes within their alarm radius
  (after their `birthDelay`), sink back when they give up, and rise again
  from their home when he comes back.
- **Bats:** they fly their loop and sit on the water surface over the
  lake.
- Built from A's answers Q131–Q134 (M5 5b): the exact character
  cylinder, landing on a character's top pushes Connor off, the stuck
  escape's compass diagonals, following a walking Connor at reach (the
  user's check in the original), zombies sinking home and rising again
  from there.
- Where its attack is due it attacks (M5 5c, below).

## The fight (milestone M5, step 5c, 2026-10-20)

- A controlled original-data Barren ant fight now covers its hidden
  Birth, approach, melee hit, Fire death, Crystal drop and one reward.
  Its camera-picked targeting at the anthill remains open.

From `docs/behaviour/fighting.md` (A, 2026-10-20). Every attack, hit,
miss, roll, flinch, death, drop and shot is in
`kq8-artifacts/logs/fight.log`. **Checked in the logs only, not by eye.**

- **Numbers:** every Daventry fighter's health, damage, protection,
  experience, attack delay, drops and corpse from the monster lists and
  the item list (`kq8 character-verify` prints them; all match the
  note's table).
- **Creatures attack:** at once when they reach Connor, then every swing
  plus attack delay (goblin22: every 2 s); they stand still while swinging
  and keep turning to him. A chasing creature always swings in full on
  arriving (the original's "swallowed swing" is not reproduced: the
  user's decision).
- **Hits on Connor:** at the swing's hit moment, within reach (a step
  back gives 1.25 × reach) and in front of it; damage rolled 25–100 %,
  then his protection; he flinches now and then (`react`) or says ouch;
  below zero health the current controller receives a Die request.
  Accepted death leads to the original animation and game-over sequence.
- **Readying weapons (M5 5f-3, 5f-4):** a weapon slot readies that
  weapon (again: puts it away); Delete swaps between the hand and the
  ranged weapon (with nothing ready: the one put away last), Alt puts it
  away; only while Connor stands or walks. The fists come up with
  `draw` and go down with `undraw`; every other change puts the old
  weapon away and takes the new one out, and his whole set of
  movements becomes the weapon's. The pointer: sword, crossbow arrow or
  the golden one (Ctrl held with a weapon ready: the golden one). The
  Small Crossbow (`sprgnbow`'s drop) can be readied.
  `KQConner::setDoMode` / `getDoMode` work.
- **Walking with a weapon:** all 22 installed hand and ranged animation
  banks now load their ordinary movement list when acquired. One
  unattended original-data route selected and drew each bank's own
  `walk`, `run` and `back` clips. Other movement names and
  original-executable comparison remain open.
- **Shooting (M5 5f-5):** with the crossbow ready a left click aims at
  what it points at (a creature, an object, a building, the ground, or
  far away into the sky; never steeper than about 33°); Connor turns to
  it (far behind him he shoots near the end of the turn), plays his
  shot and the bolt leaves from the crossbow's tip, flies straight to
  the spot and on. No ammunition. A click on the Wizard or the Knight
  talks instead. Walking or running he shoots at once without stopping,
  at most twice a second, and a run slows to a walk until a second after
  the last shot (M5 5f-6). Checked by the user against the original
  (2026-10-21). Test options `--aim NAME,N`,
  `--aim-point X,Y,Z,N`.
- **Connor hits back (M5 5f-7):** with his fists ready a left click
  swings (`attack` / `attackb`; Shift: `attack2`, × 0.75–4 damage; Ctrl:
  the normal click). A creature or object clicked within his reach
  becomes his target and stays it, so a click on the ground still swings
  at it; far behind him he turns first. The Wizard and the Knight get
  the normal click. Test option `--swing NAME,N[,big]`.
- **Hit creatures:** they flinch (`react`, never twice within 2 s of the
  last) or say ouch, run after him from then on, and alarm everyone who
  sees him; hit unseen, a lone one runs about beside him until it finds
  him.
- **Repeat flinch timing:** an enemy hit exactly at its pause deadline
  still takes damage; its next flinch is eligible on the following update.
- **Barrels (M5 5d):** a punch breaks Daventry's barrels: each bursts,
  leaves its wreck, and the crystal and mushroom barrels throw their
  items (objects loaded by scripts while playing, `copies_view.rs`).
- **Dying:** its die movement; its drops fling up and land with their
  sound, except its weapon, which lies where the death movement leaves
  it; when the death ends Connor gets its experience, a body stays
  where it fell, and it is removed.
- **Thrown items (M5 5e):** drops and barrel items fly in the traced arc;
  walls, roofs, floors and objects stop them (at a wall they drop to its
  foot), barrels and other scripted or animated objects throw them up
  again; they tumble about one axis and end lying flat; the land sound
  plays at the first touch. Characters are flown
  through.
- **Bow spriggans:** they never move, and shoot a bolt every swing plus
  delay (`sprigwnd1`: 1.7 s), aimed ahead of a running Connor; the
  bolt flies straight and tilted toward its aim, no gravity, and stops
  at the first building, object, character or Connor, the ground or
  after its range (M5 5f-1).
- **Elemental bows:** an unattended original-data route confirms Flame Bow
  and Ice Crossbow shots, Fire/Ice deaths and their different corpse results.
- **Flame Sword:** an unattended original-data route confirms its attack
  movement, Fire hit and death without a corpse.
- **First-person weapons:** an unattended original-data matrix checks
  all 13 hand weapons and eight conventional ranged weapons: each uses
  its first-person attack list and hits with the expected damage kind.
  The Azriel Hammer has a separate throw controller. A second matrix
  checks Alt put-away for all 22 items, including the Hammer.
- **Combat level:** `--combat-level 1|2|3` (0.66 / 1.0 / 1.5 × the
  creatures' health and damage; stand-in for the menu).
- **Combat help:** one unattended original-data Daventry fight confirms
  the unarmed first-hit, low-health and first-kill help cases 140, 130,
  137 and 149 open and are acknowledged in order.
- Remaining combat work includes nonattack weapon movements outside
  the tested cases and original-executable comparison for same-update
  shot/retreat priority. The Swamp slime's ranged retreat passes an
  isolated original-data Windows route.

## The on-screen interface (milestone M4, step 4c)

- **The bottom bar (4c-2):** the original's panels from `Gplayscr.gui`
  in the world's pictures and fonts: armour, hand-weapon and ranged
  slots with their numbers (0, 10, 0 at the start), the eight
  health/potion slots (empty for now), the red health and green
  experience bars with the level between them, and the rope, rocks and
  map icon on the right (empty). **Space** slides the whole bar away or
  back in a fifth of a second. A change of health or experience while
  the bar is away pops the meters up alone for 1.5 s. A changed number
  flashes its slot. A level-up plays a flame over the level number
  and a sound. The original flame and slot flashes have 17 frames.
  Each frame lasts 100 ms. Frame zero appears once more at 1.7 s
  and the effect disappears at 1.8 s. Cutscenes (`handsOff`) slide the bar away and show
  the spinning mask; afterwards it comes back only if it was shown.
  The caption sits on top of the bar. Clicks on the bar don't reach the
  world. Logged in `gui.log`. Checked by the user 2026-10-18.
- **The inventory bars (4c-3):** the top bar (mask button, the quest
  strip with its arrows, gold and its count) comes down when the pointer
  reaches the top of the window and goes up when it moves away; it also
  drops down for 1.5 s when a quest item comes in. The eight slots show
  mushrooms, crystals, waters, elixirs and the four potions with their
  counts; keys **1–8** or a click use one (health added, capped; potions:
  see "Health items and potions"). Picked-up stacks join (one gold entry);
  a new weapon or armour piece pushes out the old one, which drops
  where the new one lay, and its numbers change the bar; Connor's
  clothes show the armour he wears (H-1, logs only). New items and
  higher counts blink. A right click on an item: Connor describes it
  (voice only). Logged in `gui.log` and `items.log`. Checked by the
  user 2026-10-18.
- **The item in hand (4c-4):** a left click on a quest item, the gold,
  the rope (at a rope place only) or the rocks puts it on the mouse pointer (the game's own
  pointer pictures; the play pointer otherwise) and takes it out of the
  quest strip; clicking it again puts it back. Clicking something in the
  world with it offers it: if the object takes it (its accept list, as in
  the original) the hand empties, otherwise "This will not work." and it
  stays on the pointer. The scroll can't be taken: Connor reads it out.
  Escape still quits (the original opens its main menu, which pauses the
  game; there is no menu yet). Checked by the user 2026-10-18.
- **A 4:3 screen in a wide window (4c-6):** the panels and the caption
  stay in the original's 4:3 shape, centred in the window; the world
  fills the whole window around them.
- **Corner panels (4c-11, not in the original, off by default):** on
  a wide window, F6 (or `--corners on`) moves the bottom bar's left
  panel (armour, weapons) and right panel (rope, rocks, map icon) to
  the window's edges; the rest stays centred.
- **Corrections after the user's checks (4c-7, 4c-8):** Space plays the
  top bar's sounds the other way round as the bottom bar moves
  (cutscenes don't); the spinning mask sits whole in the screen's bottom
  right corner at its own size, standing on the bottom bar and rising
  and falling with it (4c-9); the empty part of the meters' bars is
  black; the meters fit the bar without a gap (4c-9).

## Health items and potions (milestone M5, step 5g, 2026-10-21)

Checked in the logs only (`items.log`, `gui.log`, `characters.log`);
not looked at by eye yet.

- **Using one:** keys 1–8 or a click use the slot at once, even while
  jumping, talking or fighting; refused only in cutscenes (handsOff) or
  while Connor is dying. The use sound plays only when it takes effect;
  no remark. A health item heals (capped at 10 × level) even at full
  health. The same potion again while it runs does nothing.
- **The timer:** whole seconds of game time (Clarity 60, Invisible 15,
  shield and Strength 20); nothing ends a potion early. Its icon sits in
  the status icons at the bottom right (first free place) and drains
  from the top, the used part black with a gold outline; the spinning
  mask shares the places. The last dose's slot looks empty while it runs.
- **Shield:** armour → itself + half, at least 50, at most 100, shown in
  red; three see-through shields circle Connor (checked by the user). At the end only what it added
  is taken off, so armour put on meanwhile is kept (the original loses
  it). In the last temple it gives half per hit (`setConnorFlag
  InTemple4`).
- **Strength:** hand-weapon number + half, in red; Connor turns iron
  grey with the iron face.
- **Invisible:** characters lose him (a chasing goblin gives up within
  3 s and walks home); Connor is drawn as a see-through mesh (the game's
  `I_` pictures for weapons and items).
- **Cutscenes:** characters lose Connor during cutscenes too, the same
  way (a chasing goblin gives up and goes home).
- **Clarity:** the clarity face; hidden things show for 60 s (Daventry:
  the keep wall turns see-through, the wizard's hidden chest appears and
  can be opened).
- **Starting a world directly:** its `conStart.cs` gives Connor its items
  (equipment put on), its level and its stats (Dead City: level 8).
- **Experience at pickup:** the candle +25 (never taken back) and the
  game's other built-in amounts for quest items.

## The Rope and Hook (milestone M6, step 6a, 2026-10-21)

Checked by the user by eye at two rope places (2026-10-21: "working
perfectly"); logged in `rope.log`. Built from `ropeandhook.md`.

- **Rope places:** each pair of rope traps tells Connor he is at the foot
  or the top of a rope, only if he carries the Rope and Hook; the
  `HookUp` / `HookDown` icon shows in the status icons meanwhile.
- **The rope button:** away from a rope place Connor says "I am not
  near anything to climb."; at one the rope goes on the pointer (at the
  top the camera first moves to the place's own view); clicking it
  again puts it back.
- **The climb:** with the rope on the pointer, any click in the world
  starts it: Connor puts his weapon away, takes the rope out, throws it
  up (a separate rope swings up) or hooks it over the edge, and gets on.
  Forward climbs up, back climbs down, other keys do nothing; the camera
  rises and falls with him. He gets off at whichever end he reaches and
  takes his weapon out again only if he held one.
- **While on the rope:** no damage, no other state (scripts, jumps,
  weapons are ignored), characters lose him; items can still be clicked
  and picked up.
- **Church climb.** The earned rope remains usable after loading inside
  its trigger. A mid-climb save resumes on the saved animation frame.
  When the climb forced third person, the dismount restores first
  person even across a restart. [Church roof](daventry-progression.md#church-roof)

## Azriel's Hammer (milestone M6, step 6b, 2026-10-21)

Checked in the logs only (`fight.log`), **not by eye**. Built from
`azriel-hammer.md`.

- **The throw:** with the hammer ready (its slot, or Delete), a left click
  turns Connor toward the point in third person; in first person he throws
  without turning. Only while standing or walking, never in a jump,
  landing or stumble. He can't act until he has caught it.
- **The flight:** straight at the point, hits the first thing (a creature
  takes the file's modifier + his ranged damage, up to its cap), then flies
  back along the same line and he catches it, even if it falls short.
  Walls and the ground send it back too.
- **Where:** Swamp gives it at the start; in Daventry the console's
  `give AzrielHammer`. Dead City's lever by hammer is built but not run
  (no Dead City yet).

## The magic map (milestone M6, step 6d, 2026-10-21)

Checked by the user by eye (2026-10-21: "works as expected"); logged in
`map.log`, `gui.log`. Built from `magic-map.md`.

- **Getting it:** the `MagicMap` item switches the map on (the Wizard's
  scene, or `give MagicMap`); the bottom-right slot blinks, then shows a
  live mini-map centred on Connor with his arrow.
- **The window:** Tab (or a left click on the mini-map) slides the map in
  and out from the left, also during cutscenes and conversations; a
  cutscene's start hides it. Borders, the world's name on the plate, the
  page arrows and the "Go" button.
- **Fog and arrow:** places Connor walks near are drawn in (a disc about
  10,000 units wide in Daventry), the rest stays blank; north is up; the
  arrow turns in 16 steps. Scripts' icons and `KQMap::` commands work.
- **Mouse:** left drag moves the map, right drag sideways zooms (×2 per
  64 pixels, ×¼ to ×8); the view follows Connor when he moves (20 pixels
  inside the edges: a stand-in). The mini-map keeps its own size.
- **Other worlds:** the page arrows show the maps of other visited
  worlds in this world's colours (as you left them); walking snaps back.
  `--kept-maps` can still add maps from an original saved game.
- **Teleporters:** on a pad with another earned world's map shown, the
  "Go" button lights; it asks "load a new region?" and teleports
  (`teleportdown`, the loading screen, `teleportup` on the other pad).
- **Not yet:** help popups, saving the map.

## Moving between worlds (milestone M6, step 6e, 2026-10-22)

The loading screen checked by the user by eye (2026-10-22); the rest
checked in the logs only (`viewer.log`, `world.log`, `doors.log`,
`traps.log`). Built from `world-change.md`.

- **Walking exits and teleporters:** walking into an exit (Daventry's
  cave to Castle Daventry and back, the gate to Dead City, elevators, …)
  or using a teleporter opens the question "You are about to load a new
  region. Are you sure you want to do that?" with Yes (left) and No
  (right). The game pauses meanwhile; music and sounds go on.
  Yes is highlighted when it opens; Left / Right move the highlight
  (gold outline); a button goes down while the mouse button or Enter is
  held and answers when let go; Escape is No (nothing during a
  cutscene). No puts Connor a step back, standing; walking in again
  asks again.
- **Yes:** Connor plays the exit's movement (`portal`, `teleportdown`,
  the elevator's, …), then the loading screen: the world's picture with
  the red meter growing in its frame, kept at 4:3. The window keeps
  drawing while the world is read.
- **Arriving:** Connor and the camera at the exit's places, his arrival
  movement (`out`, `portalx`, `teleportup`, …), then the exit's own
  script; then control comes back. The world's `Begin` script runs on
  every arrival. The first arrival in Dead City plays Connor's fight
  with the Shadow (2026-10-27, logs only).
- **What Connor brings:** his stats, level, items (with what is worn
  and readied), running potions with their time left, flags and the
  map's marks.
- **A world you come back to:** its map with its fog, its story's
  variables (scenes that played don't play again) and the objects taken
  or killed there stay gone; objects scripts brought in come back
  (Daventry's small waterfall); animated objects keep their movement and
  place (the bricks stay down, the stream stays blocked). Other things (positions, opened chests
  without a variable, items dropped there, bodies) start fresh for now:
  full kept worlds come with saved games. Temple 1 drops kept worlds.
- **Worlds with a parent** (Castle Daventry, Snow exit, Temples 2–4)
  use its voices and sounds (Castle checked by ear by the user).
- **Not yet:** the full-armour movement list on arrival; the main menu
  from Escape on the question.

## Session A's 2026-10-22 answers (2026-10-24, steps A-1 to A-12)

Checked in the logs and unit tests, not by eye. Details and test
commands in `MODLOG.md`.

- **Scripts:** `StateChange` messages (old and new state numbers; the
  Shadow scene starts with a weapon out), `setScript` runs the new
  script's `Init`, characters and items get `Init`, `loadObject` (still
  objects such as a body), `random`, and `sendEvent` in a movement's cue
  (the ravens caw now and then).
- **Connor's Choice state:** forward or back picks one of the script's
  directions (the roof jump; its kill waits for an answer about
  `exist`).
- **Sounds and meters:** the experience sound when the experience
  percent goes up; the level flame and its sound when the shown level
  changes (`setLevel` alone sends nothing).
- **Connor:** frames cut down like every object's, movements start at
  their `loop=` start (the fists' put-away), the jump comes from the
  held keys (the back flip with back held), turn keys work during a
  conversation's approach, hidden from characters while talking, a
  weapon swap while moving cuts a swing.
- **Fights:** a bolt starts from the frame after the update's step;
  Azriel's Hammer flies back to its start point (Daventry: 1.33 s).
- **Looks:** `dither` draws a screen-door pattern (the keep wall, the
  wizard's chest), every 8-bit texture uses the world palette, the
  shield orbits start from world north, the spinning mask fits its own
  status place.
- **Interface:** black only inside the loading meter's slot; map icons
  on another world's map keep their own colours; the mini-map shows at
  once (no blink).

## Session A's 2026-10-24 answers (2026-10-24, steps B-1 to B-8)

Checked in the logs and unit tests, not by eye. Details and test
commands in `MODLOG.md`.

- **Scripts:** `getConInventory` (what Connor carries in each place: the
  bell outside the Wizard's house rings with the small axe, the third
  hit brings the Lady of the Lake), `exist` (the roof's forward choice
  kills the bow spriggan), `setHaze` (the Shadow's home is thick with
  fog), `setState … Wait` (Connor stands up after a script's movement).
- **Movement:** Connor's and the characters' walking and running loops
  move as traced (Connor: walk 1,124, run 2,558, back 1,070 units/s).
- **Looks:** every kind of object with `dithered=` in its file is drawn
  with it (Daventry's arrow doors, Gnome's lock and characters).
- **Interface:** panel pictures are stretched to their box; the bars'
  empty part is the game's own black picture; the caption's stone is
  tiled (Q168).
- **State messages:** a character killed or started before it was ever
  updated reports leaving "no state" (Daventry's `bossprig`).

## Session A's Q167 and Q169 answers (2026-10-25, steps C-1 to C-3)

Checked in the logs and unit tests, not by eye. Details and test
commands in `MODLOG.md`.

- **Dropped weapons:** a dying character's weapon is not thrown; it
  lies where its death movement leaves it, tilted as in the movement
  (Daventry's roof spriggan's crossbow, Dead City's skeletons' swords);
  coins, mushrooms and the rest still fly.
- **Scripted movements:** `Inv <item>` in Connor's Special list lays a
  real item where the movement holds it: the crossbow stays on the
  ground after the roof kill, to be picked up.
- **Tools:** `kq8 shape-parts <file>` prints a model's named parts.
  `kq8 script-coverage` lists every command, Connor state, event,
  script call and object class the game's files use, and whether we
  have built it (2026-10-27).
- **Smooth animation (Options > Graphics, or `--smooth` for one run; ours,
  off by default):** Connor,
  creatures and objects move their parts smoothly between the stored
  frames (96 % of parts in Daventry; the rest still jump), and creatures,
  doors, chests, thrown items and bolts glide between the game's 15
  updates a second. Connor's rope climb too. The user's look
  (2026-10-25): limbs, gliding and the climb good.
- **Smooth joins (with smooth animation on, ours):** a change of movement is
  drawn mixed from the old pose to the new over 0.15 s (console `smooth
  join <seconds>`, 0 = off) where both movements' files share the part
  (Connor's own list: 83 % of changes; characters vary). Still jumps:
  Connor's walk ↔ run, and characters whose files are numbered
  differently (zombies, spriggans, the wizard, skeletons, orcs). Same
  frame time (logs). The user's look (2026-10-25): good; the length is
  left to tune with the console word.
- **Rope camera:** while Connor climbs, the camera glides along its path
  between updates (always, not only with `--smooth`; the user's look:
  good).
- **Animation timing:** doors, chests and every looping object (the
  windmill, torches, the well) play their loops at the traced speed and
  wrap, as Connor and the characters already did.

## Session A's Q172 and Q173 answers (2026-10-27, steps P-1, P-2)

Checked in the logs and unit tests; played by the user (2026-10-27):
working.

- **Camera cuts during a flight:** the flight goes on to its end, so
  later cuts keep their distance (Dead City's Shadow fight's last shot).
- **Dead City's Paddle puzzle:** the Paddle shows on its pedestal;
  walking into it plays Connor's push from his side, the pedestal turns
  and sinks, the Paddle comes back; the fourth one starts the laser.

## Script coverage batch 2, Dead City (2026-10-30, steps D-1 to D-7, fixes F-1 to F-6, G-1 to G-4)

Checked in the logs and unit tests; the hall and the jumps (F-1 to F-3)
also played by the user.

- **The death-hall stones:** Connor jumps from stone to stone, one jump
  per press toward his facing (or back), with the jump's own arc; the
  stone he would land on is lit; D-E-A-T-H in order teleports him on,
  a wrong stone back to the start; jumping back off the start strip
  leaves through the door. Connor rides the bobbing stones; his weapon
  is put away and can't be drawn there ("A weapon will not help me
  here."). The Clarity potion shows the five right letters. Not yet: climbing onto a stone 500 higher (Q177); the camera
  flight after a teleport is too fast (Q178).
- **Death's room:** after H, Death's scene starts at once: the far doors
  open, the torches light, Death talks (his mouth movements), the camera
  rolls as it flies, the key spins, flies to Connor and goes into his
  inventory, and Connor is sent back outside.
- **The halls' doors** stand where the start-up script moves them.
- **Objects moved by events** (`KQMoveEvent`), and copies a script
  loads while playing are solid when their type says so.
- **Script commands:** `tileExit`, `deadHallTeleport`, the react
  percents (Connor flinches on about two thirds of hits), the required
  weapon mode, `invClick`, `lightOnFire`, `setCamRelConner`, `walkSlope`
  (kept only), `changeBmp` (drawn on animated objects).

## Viewer helpers (not in the original)

H, U, F, G and B work only when the game is started with `--dev-keys`.

- **H:** shows things the game hides or never uses (traps, sound sources,
  unused pictures, objects that appear later in the story; people and
  monsters as orange cubes).
- **U:** shows the hidden ground under the water (the "floor"): first
  press both (the visible ground see-through where the floor differs, the
  floor tinted blue where lower, red where higher), second press the
  floor only, third press back to normal.
- **F:** a free flying camera.
- **G / B:** lift Connor high / a little and let him fall.
- **F7:** the light of the ground and the objects as in the game (x1,
  default), doubled (x2), or off (full bright); the mode is shown on
  screen. x1 is the default because it matches the original by eye
  (user, 2026-10-14, ground).
- **F8:** haze (distance fog) on or off; shown on screen.
- **F9:** dynamic lighting on or off, like the original's video option:
  point lights on the ground, walls and floors come and go, and the
  ground swaps between its shadow map and light map; shown on screen.
  Models keep their point lights either way. Checked by eye by the user
  (2026-10-17): the moving lights go, the baked ones stay, and all come
  back.
- **Command console:** type script commands in the terminal that runs
  the game (`give SmCrossbow`, `move Connor 3 0 0 2000`, `where`,
  `help`); each runs at the next update as if a script ran it, and the
  terminal shows its result. You type on the terminal's bottom line
  (Up/Down: earlier commands); the game's output scrolls above it.
  Own words: `list items|weapons|armor|potions|quest|creatures|doors|
  chests|objects [word]`, `find`, `inv`, `stats`, `heal`, `xp`, `god`,
  `ai`, `goto <name>`, `spawn <item>`, `kill <name>` / `kill near`,
  `reload` (takes the world down and builds it again, Connor where he
  stands; entity, asset and memory counts in `viewer.log`), `goworld
  portal <file>` (through a portal file: Connor and the camera at its
  places, its arrival movement, then its exit script), `goworld
  <world> [x y turn]` (to another world; Connor's stats, items, ready
  weapon, running potions, flags and map marks go along; each change in
  `kq8-artifacts/logs/world.log`). Also in `kq8-artifacts/logs/console.log`.
- **Graphics API** (`--renderer`): select Vulkan or DirectX 12 explicitly,
  or use `auto`. Windows game `auto` defaults to DX12 when `WGPU_BACKEND`
  is absent; other platforms and model inspection retain the library's
  defaults. `viewer.log` records the policy and actual API. Earlier user
  checks on one NVIDIA card (2026-10-16) remain historical evidence; the
  current automated Windows result is linked above. OpenGL is not built in.

## Launch options (viewer)

Add them after `cargo play`, for example
`cargo play --world Daventry --frames 120` (the same as
`cargo run --release -p kq8-viewer -- --world Daventry --frames 120`).
With no model name the world's ground opens; `--model` opens one model.
`cargo play --help` prints the list of options.
"Test" options drive Connor from the command line so a run can be
repeated and checked in the logs. They do not change the game's rules.

### Showing things

- `--world <name>`: which world to load (default `Daventry`). The names
  are printed by `--world` with no name.
- `--model <file>`: show one model on its own, e.g. `--model smlchest.KQS`
  (default: no model, so the ground opens). Add `--palette <file>` to
  colour it with another palette; that option works only with `--model`.
- `--light x1|x2|off`: how the ground and the objects are lit at the
  start (default `x1`). F7 changes it while the window is open.
- `--corners on|off`: the bottom bar's left and right panels at the
  window's edges on a wide window (default `off`, as the original). F6
  changes it while the window is open.
- `--haze on|off`: haze at the start (default `on`). F8 changes it while
  the window is open.
- `--smooth`: smooth animation for this run (ours; without it, as saved in
  Options > Graphics, off at first): models drawn
  part-way between their frames, creatures, doors, chests, thrown items
  and bolts between the game's updates, and a change of movement mixed
  over 0.15 s. The console words `smooth [on|off]` and `smooth join
  <seconds>` change them while playing. Drawing only: the game keeps
  its 15 updates a second.
- `--dynamic on|off`: dynamic lighting (point lights painting the
  ground and building surfaces), instead of what `Options.cs` says. The
  game's own files are not changed.
- `--sound on|off`: play sound through the sound card (default `on`).
  `off` still runs the sound rules and writes `sound.log`.
- `--renderer auto|vulkan|dx12`: which graphics API draws the picture
  (default `auto`: Windows game launches choose DX12 unless `WGPU_BACKEND`
  is set; other platforms and model inspection keep the library's choice).
  `vulkan` and `dx12` force that API. Windows games also default
  `WGPU_DX12_PRESENTATION_SYSTEM` to `Visual` only when absent; explicit
  presentation settings are preserved. OpenGL is not built in. `viewer.log`
  records the policy and actual API (`renderer: asked ... got ...`).
- `--game <folder>`: where the game's files are (default `MASK`). The
  environment variable `KQ8_GAME_DIR` sets the same folder.
- `--frames <number>`: close the window by itself after that many frames,
  and write the result line in the log. Useful for tests.

### Starting Connor somewhere (ground view only)

- `--at X,Y,H`: start him on the ground at X, Y, facing heading H in
  radians (instead of where the world's script puts him).
- `--lift <number>`: lift him that high once at the start, then let him
  fall. Same as the G and B keys (5,000 and 2,000).

### Moving Connor (ground view only)

- `--hold F,T,R[,N]`: hold forward (1 forward, -1 back), turn (1 left,
  -1 right) and run (1 on, 0 off) instead of the keys. With the fourth
  number N, forward and turn are let go after N updates. The turn key
  counts as pressed once at the start and let go at N. `F,T,R,FROM,N`
  holds them from update FROM to N; repeatable.
- `--turn N[,1|-1]`: press a turn key before update N + 1 and keep it
  pressed (1 left by default, -1 right). It is one press: after an
  automatic turn it does not turn him again (as a held key in the
  original).
- `--jump N`: press Jump once, before update N + 1 (repeatable).

- `--camera modern|classic`: the camera style, instead of the saved one.
- `--dev-keys`: turns on the helper keys F, G, B, H and U; F then no
  longer draws or sheathes.

### Clicking and items (ground view only)

- `--click NAME,N`: click the object called NAME before update N + 1. Can
  be given more than once. It skips the line-of-sight test (see below).
- `--aim NAME,N`: like `--click`, but the click only works if the camera
  can see the object, as in the game.
- `--swing NAME,N[,big]`: at update N ready Connor's hand weapon (if none
  is ready) and swing at the creature NAME (`big`: the Shift swing).
- `--combat-level 1|2|3`: the combat level before the creatures enter
  the world (0.66 / 1.0 / 1.5).
- `--item TYPE`: give Connor an item of that type (called `TestItem`)
  and put it in his hand, for example the key that opens the castle
  keep's doors.
- `--key NAME,N`: press a panel key before update N + 1 (`space`: put the
  bottom bar away or bring it back; `tab`: the map; `1`–`8`: use a slot),
  or click a control of the bars or the map (`left:IDCTL_INVBAR_GOLD`,
  `right:IDCTL_HEALTHBAR_1`, `left:IDCTL_MAPWIN_RIGHT`, names as in
  `Gplayscr.gui`); `mappan:DX:DY` / `mapzoom:DX` drag the magic map by so
  many layout pixels. Can be given more than once.
- `--kept-maps SAVE`: other worlds' maps from an original saved game
  (`MASK/save/save18.vol`, read only), marked visited, for the map's page
  arrows.
- `--command "WORDS",N`: run one script command before update N + 1,
  as if a script did (words split at spaces; no variables). For example
  `--command "KQMonster::speak Wizard Connor 1000 4 0 8 1 1",30` makes
  the Wizard say a line. Can be given more than once.
- `--begin`: run the world's `world.cs Begin` at launch too (it runs on
  every world change anyway); Daventry's plays the opening scene.
- `--console "WORDS",N`: type one console line before update N + 1 of
  the world shown then, e.g. `--console reload,40`. Each is used once;
  after a world change the updates count from 0 again, so for three
  reloads use rising numbers (`reload,40`, `reload,80`, `reload,120`).
- `--right N`: the right (camera-move) button counts as held from update
  N on, for a conversation: the camera stops cutting between the
  conversation cameras and turns around the person Connor talks to.

An "update" is one step of the game's rules, the same step each time you
run the test. Unknown options and bad values stop the viewer with a
message that shows the usage.

## Remaining fidelity and campaign work

- **Campaign and saves.** The full New Game to credits route is open. Each region still needs its quests, optional interactions, bosses and transitions checked in sequence. A save during an unverified controller, puzzle or cutscene remains an open case.
- **Graphics and camera.** Remaining work includes original first-person clipping, full graphics-mode behavior, live resolution changes, software palette presentation and comparison of physical mouse drag and recentering.
- **Combat.** Complete the remaining weapon controls, projectile paths, enemy decisions and specialised death transitions. The Normal campaign now includes the Henchman and the dead hero’s ring. Other full encounters still need campaign coverage.
- **Interface and dialogue.** The Wizard route covers approach, speech, help, rewards and return to player control. Other partners, conversations interrupted by gameplay, inventory interactions and credits timing still need coverage.
- **Regional behavior.** Keep individual gaps attached to their regions, including the Gnome rolling-rock collision, hazardous-water damage, scenery sounds and remaining effects. Opening a region establishes that it can load and draw. Its quests need separate evidence.

See [the current status](../STATUS.md) for recent automated results and [the completion plan](DESIGN.md#kq8-rea-completion-plan-2026-11-05) for the remaining milestone gates.
