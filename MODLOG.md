# MODLOG

## 2026-12-28 — The Swamp tower's gate lets Connor in once it is open

- Playtest bug: an arrow on the pulley raised the iron gate, but something
  invisible still stopped Connor until he left the Swamp and came back.
- Cause: the script did make the gate passable, but Connor's movement never
  looked at that. It only asked which objects are solid when the world loads.
- Fix (`connor_mover.rs`, `connor_view.rs`): it now asks at every update.
- This applies to every door, chest and scripted moving object. Looking through
  all scripts, it should also open up the Barren queen's jail doors and lever, and the
  wizard's book and quill in Daventry. **Not tested** there.
- Seen, not changed: plain objects still keep their old solidity until a reload.
  One case found: Daventry's bell stand, after the bell is hung.
- Checked: in the real game the old build stops him at the open gate. In the
  new one an arrow opens it and he walks in to the pulley; the closed gate still
  stops him (new test `swamp_keep_gate.rs`, and a new unit test).
  Also played by hand: the gate works. **Not tested:** after a real fight with the witch (the runs remove
  her by command), and with the Modern camera.
- To try it (one line): `cargo play --world Swamp --god --no-ai --at 159632,19500,3.14
  --command "deleteObject Swmpwich,10" --command "KQMonster::inventory Connor
  INVITEM_ShortBow 1,20" --command "KQConner::setDoMode 1,35"`
  Shoot the pulley through the gate, wait for it to rise, then walk in.

## 2026-12-28 — Connor's execution of the Swamp Henchman plays

- Playtest bug: the Henchman's death scene on the tower's bridge made no sense.
  He vanished, and three cameras filmed Connor standing still for 12 seconds.
- Cause: the scene is one long movement (`kill2`) in which Connor and the
  Henchman are a single model: the kill, then the body thrown over the edge.
  Only five hand weapons' movement lists have it. We looked for it in Connor's
  own list, did not find it and skipped it.
- Fix 1 (`load.rs`): a movement a script asks for that is not in his own list is
  now loaded from each hand weapon that has it. Barren's `attack3` is the only
  other such movement in any world.
- Fix 2 (`connor_view.rs`, `connor_requests.rs`), ours: a weapon without the
  scene (e.g. the Flame Sword) borrows the axe's; in the scene Connor then holds
  the axe. What the original shows in that case was not checked.
- Fix 3 (`connor_view.rs`), ours: if the killing blow landed while Connor was
  still turning to him, that turn went on and swung the whole scene round by up
  to half a turn. It now stops when the script places Connor for the scene.
- Checked: a new test (`swamp_henchman_death.rs`) kills him with real swings of
  the five weapons, the Flame Sword, and in first person: the movement plays its
  full 9.9 seconds, nothing turns it, the hand appears after it and the keys work
  again. By the numbers in the model, the body goes over the edge about 7.6 s in
  and falls past the third camera, which looks up from below. Unit tests pass.
  The user played the command below: works great. **Not tested:** the fight
  reached through the chest, and a real save.
- To try it (one line; he has 5 health left, so one hit kills him):
  `cargo play --world Swamp --god --item SkelKingSword --command "set Swamp::Henchman::metConnor 1,1" --command "KQConner::setDoMode 0,40" --command "sendEvent 0 Henchman KQStatsChangeRequestEvent -845 0 0 0 0,30" --console "move Connor 0 146300 31300 14530 0 0 1.57,15" --console "move Henchman 0 148200 31300 14800 0 0 -1.57,15"`

## 2026-12-28 — The cracked pillar in Dead City falls at the first touch

- Playtest bug: Connor could push the cracked pillar in the Hall of Respite, so
  it fell in the wrong place and was no use for crossing the black liquid.
- Cause: the pillar's own script makes it fall 0.3 seconds after Connor touches
  it. We never told the script about a touch that turned into a push, so it only
  fell once he stopped pushing. In the old build he pushed it over 9,000 units.
- Fix (`connor_view.rs`): an object that can be pushed and whose script also
  answers a touch is now a wall for Connor. He stops at it, and it falls where it
  stands. In all the worlds' object files this pillar is the only such object.
- That Connor never starts to push comes from the user's recording of the
  original, not from our study of the program (`pushing.md`).
- Checked: a new test (`cracked_pillar.rs`) in the real game, with damage on:
  he touches it, it falls in place, he jumps up, walks to its end and leaps to
  the far bank. It also falls in place with an axe in hand and when he comes at
  an angle. Pushing the metal box (`girl_rescue.rs`) still works. The user
  tried it by hand and it worked.
- A save in which the pillar was already pushed keeps it in the wrong place.
- To try it: `cargo play --world DeadCity --god --no-ai --console "move Connor 0 36800 204900 -1 0 0 0,30"`,
  then walk forward into the pillar.

## 2026-12-28 — The crosshair no longer gives away the swamp's safe stumps

- Playtest report: with the Modern camera, the ring appeared only on the safe
  stumps of the swamp's hopping puzzle.
- Cause: the ring shows on things that have a script. Only the safe stumps have
  one (an empty one, which is how the original marks them).
- Fix (`active.rs`): no stump or gas trap in that puzzle gets a ring or a
  controller button hint. Clicking them and throwing rocks work as before.
- Checked: a new unit test, and one turn of the view over the stumps in the real
  game: the old build ringed nine stumps, all safe; the new one ringed none. Then tried by hand.
  **Not tested:** with a rock in hand.
- To try it: `cargo play --world Swamp --god --no-ai --command "sendEvent 0 fiendoor KQCueEvent 13 0,1"`
  Connor starts beside the stumps. Point the crosshair at any of them: it stays a dot.

## 2026-12-27 — Pushing the metal box out frees the girl in Dead City

- Playtest bug: the box could be pushed past the right spot and no scene came.
- Cause: the spot is an invisible trigger box. Its script waits for "the box
  left, but something else is still inside". In the original that something is
  two fixed bumpers at the trigger's edges. We counted only things that move into
  a trigger, never things that already stand in one, so for us it was empty.
- Fix 1 (`active.rs`, `draw_distance.rs`): an object that already stands in a
  trigger when it comes into play now counts as inside (traced: `traps.md` rule
  5c, `object-lighting.md` rule 41).
- Fix 2 (`door_view.rs`): the triggers never got the shapes of plain objects in
  the real game; the list was already empty when it was copied. So a script
  moving such an object out of a trigger was not noticed either.
- Fix 3 (`active.rs`): the scene puts the box at height -1, which left it under
  the floor. Such objects are now lifted onto the floor (`buildings.md` rule 3).
- Looked through all worlds: at the start, fix 1 changes only this trigger and
  the Sylph's four block plates, which play as before (one of them tried).
- Checked: in the real game the old build does nothing; in the new one a new
  test (`girl_rescue.rs`) pushes the box, the scene plays to its end, she
  leaves, 4,000 experience comes and the keys work again. Also from a save made
  half-way through the push, and from one changed to look like an older save. Unit
  tests (three new), and the book, pedestal, portal and tower tests pass.
  **Not tested:** by hand, how it looks, sound, and with the Modern camera.
- A save in which the box is already out stays stuck: the box cannot be passed in
  the passage. Stand at the west end (where the box was), and in the game's
  terminal window type `move girlbx.02 0 66339 66605 889 0 0 1.57`, press Enter,
  then push it again.
- To try it: `cargo play --world DeadCity --god`. In the terminal type
  `move Connor 0 64800 66605 -1 0 0 1.57`, press Enter, put any weapon away and
  walk forward into the box until the scene starts (about ten seconds).

## 2026-12-25 — Connor no longer freezes in the falling animation

- Playtest bug, seen once in Dead City: Connor stood on the ground in the
  falling animation, and lifting him 3,000 did not free him.
- Cause: a request to start falling that comes while he is busy (for example
  changing weapons) waits its turn. It could get its turn after he had landed.
  He then "fell" while standing, and nothing ended that. A lift only repeated it.
- Fix 1 (`connor_requests.rs`): a waiting fall request is dropped once that
  fall is over.
- Fix 2, the safety net (`connor_update.rs`, `connor_mover.rs`): if the falling
  animation is on with no fall under way, a fall is started, so the normal
  landing check ends it. This should also free a game saved while stuck.
- Fix 1 is ours, not traced: what the original does with such a request is not
  known.
- Checked: in the real game in Dead City, drawing the axe just before a 1,500
  drop froze him in the old build, and a 3,000 lift did not help; in the new one
  he lands and stands both times. Two new unit tests (a drop or jump mixed with a
  weapon change, a script's list and other requests) fail without the fix.
  **Not tested:** by hand, and a real save made while stuck. The playtest had
  no log here, so that a weapon change set it off that time is a guess.
- To try it (one line; it draws the axe and drops him by itself):
  `cargo play --world DeadCity --god --no-ai --item SmallAx --command "KQConner::setDoMode 0,62" --console "move Connor 1 0 0 1500 0 0 0,63"`
  About four seconds in, he draws the axe, drops, lands and stands, and the keys work.

## 2026-12-25 — Connor loses the tower's stagger when he leaves the tower

- On Dead City's tower a script lets hits stagger Connor backwards. When he
  left, he kept that stagger until he went to another world or a save was loaded.
- Cause: the script switches it off with `KQMonster::setSpecialReact Connor
  none`, without a number. Our command wanted a number and refused the line.
  The original needs none there, and now ours doesn't either.
- Checked: a unit test, and a run that climbs the tower and leaves it: the
  stagger is set at the top and cleared on leaving. **Not tested:** by hand.
- Seen, not changed: saves do not hold the stagger, so one made on the tower
  may load without it. The same script also asks to put a living skeleton back
  to sleep when Connor leaves (`KQMonster::setState Skeltowr Unborn`), which is
  not built yet.
- To try it: climb the tower as in the entry below and leave it. The game's
  `characters.log` says `Connor's special react now None`.

## 2026-12-25 — The skeleton on Dead City's tower greets, fights and falls

- Playtest bug: its opening scene never played, it didn't fight, and it walked
  off the tower by itself.
- Cause 1: the scene waited for Connor to **start** climbing the rope, but the
  skeleton only listens at the top of the tower. The original plays it when he
  gets **off** the rope. Without the scene it never noticed him, and once hit
  it ran at him blindly, off the edge.
- Cause 2: a knock-back played on the spot. Its animation moves the skeleton
  about 410 units back, but we used such steps for Lucreto only.
- Now: at the top the controls go off, the camera cuts to the skeleton, it
  speaks, the camera flies back, the music starts and the fight is on. It takes
  no damage; knock it back to an edge and it falls and drops the chain mail.
- Its line about a "feeble potion" comes only while Connor is invisible.
- Ours, not traced: loading a save made after the scene gives the skeleton back
  the distance at which it notices Connor.
- Checked: the old build with a real climb (no scene). In the new one a new
  test (`tower_climb.rs`) climbs the real rope, sees the scene and its attack,
  and knocks it off the tower. With the Modern camera the scene and the
  knock-backs worked too. Unit tests and the older tower tests pass. The user
  tested the fix by hand and it works. **Not tested:** a real save and load on
  the tower, starting the climb in first person, the fall with the Modern
  camera.
- Found, not changed: after Connor leaves the tower he should lose the special
  stagger its script gives him, but our command refuses the script's short form
  (`KQMonster::setSpecialReact Connor none`), so he keeps it.
- To try it: `cargo play --world DeadCity --god --item INVITEM_RopeAndHook`. In
  the terminal type `move Connor 0 182000 123862 4600 0 0 1.5`, press Enter,
  use the rope on the tower and climb up.

## 2026-12-24 — Connor no longer circles for ever at Dead City's pedestals

- Playtest bug: placing the paddle (the key-like item) on a pedestal for the
  first time starts a short scene in which Connor walks to a spot close by.
  Standing beside that spot he walked round it for ever, with the keys off.
- Cause: a script's walk starts while he is still turning, so he walks a curve
  about 670 units wide. A spot inside that curve never comes in front of him.
- Fix (`connor_auto.rs`): if the spot is inside the curve he turns on the spot
  first, then walks. It covers every scripted walk; ones to spots farther off
  play as before.
- This part is ours, not traced: how the original avoids the circling is not
  known.
- Checked: the circling happened in the old build with the same steps (over 17
  seconds, until the run ended). In the new one the scene ended at all four
  pedestals, from eight standing places in all. A new unit test walks from many
  distances and headings, and a new test (`paddle_pedestal.rs`) plays the
  scene. The user tested the fix by hand and it works. **Not tested:** a game
  saved while circling.
- To try it: `cargo play --world DeadCity --god --item INVITEM_Paddle`. In the
  terminal type `move Connor 0 175300 65100 1100 0 0 3.14`, press Enter, then
  click the pedestal in front of him: he turns, takes a few steps, the paddle
  goes in and the keys work again.

## 2026-12-24 — Leaving Castle Daventry no longer drops Connor under the cave

- Playtest bug: back in Daventry, Connor stood under the cave floor and could
  not get out. For one moment after loading he stood at Daventry's usual start.
  The cave was too far from there, so its floor was switched off, and he fell
  through before it was back. How the frames fell decided if it happened, which
  is why the automated campaign got past it.
- He now stands at the portal's place as soon as the world is built, as in the
  original (`world-change.md` rule 20.1). This also cures the same fall from
  the Ice World to Barren and from Temple 2 back to Temple 1.
- Checked: a new test (`portal_arrival.rs`: the castle's exit and Ice World to
  Barren; it fails without the fix), the unit tests, and 17 of the 18 portals
  once each. The user tested the fix by hand and it works. **Not tested:**
  Swamp's `skport3`, which the test command could not open.
- Not changed: a script that moves Connor far away inside one world could still
  meet a switched-off floor on a slow frame. Not seen, only possible.
- `cottage_door_mushrooms_and_castle_round_trip` fails at a pickup tutorial,
  before any portal; it does so without this change too.
- A game saved under the floor stays there. In the game's terminal window type
  `move Connor 0 158281 305600 9925 0 0 0` and press Enter.
- To try it: `cargo play`, load a save in the castle and leave by its exit:
  Connor stands in the cave, on its floor.

## 2026-12-24 — Aspect Ratio is a drop-down list too

- Options > Graphics: Aspect Ratio opens the same list as Resolution (next
  entry), with all seven ratios. Choosing one changes the display once, to the
  nearest size of that shape. View Mode stays a switch, as it has two values.
- As before, a ratio without a fullscreen size on this monitor can be chosen,
  but only shows Resolution as Unavailable; the display stays as it is.
- Checked: unit tests at both menu sizes, and real windowed runs: 16:9 chosen
  with keys and with a click, closed without a choice, and the Resolution list
  again. **Not tested:** by hand, how it looks, with a gamepad, and a choice in
  fullscreen.
- To try it: `cargo play`, Options > Graphics, click Aspect Ratio, click one.

## 2026-12-24 — Resolution is a drop-down list

- Options > Graphics: clicking Resolution (or Enter, A on the gamepad) opens a
  list of all sizes. The display changes once, after a size is chosen. Escape,
  B or a click elsewhere closes the list and changes nothing.
- On the closed row Left and Right still go one size back or on. The longest
  list fits the page, so it does not scroll.
- The letters' gold color is now worked out in one place, shared with the
  Controls page's bar.
- Checked: unit tests at both menu sizes, and real windowed runs: 1024x768
  chosen with keys, 1600x1200 with a click, and closed without a choice. **Not
  tested:** by hand, how it looks, with a gamepad, and a choice in fullscreen.
- `original_movies_display_every_interval_at_the_stream_clock` still fails, as
  noted before (FFmpeg on this computer).
- To try it: `cargo play`, Options > Graphics, click Resolution, click a size.

## 2026-12-24 — A fullscreen mode Windows refuses no longer ends the game

- Playtest crash: stepping through the fullscreen sizes, 1600x1200 at 100 Hz
  was listed by the monitor but refused by the graphics driver, and winit
  (the library that owns our window) stops the program when that happens.
- We now ask Windows first (`fullscreen_switch.rs`). If it refuses, the size's
  other refresh rates are tried; if all are refused, the display stays as it
  is, the log says why, and the menu leaves that size out until a restart.
- Checked: unit tests with made-up refusals, and a real run on this PC from
  640x480 to 2048x1536 in fullscreen, plus a start at 3840x2160. **Not
  tested:** a real refusal; this PC accepts 1600x1200, at 60 Hz.
- Seen, not caused by this: going from fullscreen to a window can fail. The
  window comes out too large (1926x1457 instead of 1280x960) and the game goes
  back to fullscreen after 5 seconds. The build from before this does it too.
- To try it: `cargo play`, Options > Graphics, View Mode to Fullscreen, then
  click Resolution through all the sizes.

## 2026-12-24 — Keyboard and mouse: help texts for the Modern camera

- With the Modern style ten popups have our own text, naming your keys: the
  camera, tilt, moving, combat, health items, inventory, both rope pages and
  the two on using things. The rest, and all of Classic, stay the original's.
- Checked: unit tests (every text fits, also with long key names; a key you
  changed is named, a lost one left out), and real-game runs of the combat
  page in both camera styles. **Not tested:** by hand, how the texts look,
  and the inventory and rope steps from start to end with a real mouse.
- To try it: `cargo play --world DeadCity --camera modern --god`, press F1:
  the first page says to move the mouse. >> turns the pages.

## 2026-12-24 — Gamepad: the tutorial popups name its buttons

- After a button or stick was used, the tutorials, the F1 pages and the map's
  Go tip name controller buttons; after a key press they are the original
  texts with your keys. An open popup changes along.
- The gamepad's wording is ours (`kq8_core::pad_help`), with a version for
  each camera style. Pages that name no key or click stay the original's.
- Not changed here: the keyboard and mouse texts (see the entry above).
- Checked: unit tests (every text fits, every button name is real), and
  real-game runs with the made-up controller (a tutorial in both camera
  styles, the change while one is open, the back flip done as its text says).
  My first back flip check failed only because it looked for the wrong word
  in the log. **Not tested:** by hand, and how the texts look.
- To try it: `cargo play --world DeadCity --camera modern --god`, press F1,
  then a D-pad button: the camera page changes to the right stick. >> turns
  the pages.

## 2026-12-23 — Gamepad: D-pad right shows or hides the bottom bar

- The same code as the Z key, with both camera styles. In the inventory it
  still moves the outline. D-pad left stays free.
- Options > Controls, Gamepad tab: a new row, Open/Close Interface.
- Checked: unit tests and all real-game gamepad runs with the made-up
  controller; the user confirmed it by hand (2026-12-24).
- To try it: `cargo play --world Daventry --camera modern --god`, then press
  D-pad right twice: the bar slides away and comes back.

## 2026-12-23 — Keyboard and mouse: no wheel, healing keys or gold frame

- The wheel alone does nothing in play; Shift + wheel still zooms. The
  optional Previous Item and Next Item keys, which stood for the wheel, are
  gone too. Items are taken by clicking the top bar; X puts one back.
- Choosing and using the selected healing item have no keys any more (comma,
  period, V) and can't get any. Keys 1-8 and clicking work as before. Old
  saved keys for them are ignored.
- The gold frame and the dimming of the other slots show only while the
  gamepad was used last. The gamepad itself is unchanged.
- Options > Controls, Keyboard tab: 15 rows instead of 20.
- Checked: unit tests, and real-game runs with made-up keys, wheel and
  controller. One gamepad run failed once, because the real mouse moved the
  camera meanwhile; it passed when repeated. A made-up key press now comes
  before the controller is read, as a real one does. **Not tested:** by hand,
  and how it looks.
- To try it: `cargo play --world DeadCity --camera modern --god`, turn the
  wheel, press 1-8, then use a controller and press a key again.

## 2026-12-23 — Graphics: a Smooth Animation row

- Options > Graphics has Smooth Animation, On or Off, under Anisotropic. It
  works at once and is remembered (`kq8-artifacts/smooth-animation.json`).
  Off is still the default.
- `--smooth` and the console word `smooth` count for that run only and don't
  change what is saved.
- The page was full: at 640x480 the rows are 29 pixels tall instead of 30, and
  the small gap above Draw FPS is gone. My first try, only closing the gap,
  still ran into Back.
- Checked: unit tests at both menu sizes, and real-game runs (switched on in
  the menu, on after a restart, switched off in a paused world, `--smooth`
  not saved). **Not tested:** by hand, and how the page looks.
- To try it: `cargo play`, then Options > Graphics > Smooth Animation.

## 2026-12-23 — Gamepad: the right stick looks around in first person

- Sideways it turns Connor, whose facing is the view, where the turn keys
  could; not in a jump, a swing or a turn after a click. Up and down it tilts
  the view within the original's limits. Speed: as with the Modern camera,
  with Camera Sensitivity.
- Ours: a tilt made with the stick stays while Connor walks (the original
  levels the view then). R3, the mouse and the tilt keys end that.
- Works with both camera styles.
- Checked: unit tests and real-game runs with the made-up controller (turn,
  tilt, walk with the view still up, R3 levels it). **Not tested:** by hand,
  and how the speed feels.
- Seen: back in third person the Modern camera keeps its old side, so after
  turning round in first person it shows Connor from the front. F2 has done
  the same before; one R3 puts the view behind him. Not changed.
- To try it: `cargo play --world Daventry --camera modern --god`, R3 twice,
  then the right stick.

## 2026-12-23 — Gamepad: R3 twice for first person

- Two presses of R3 within 0.35 s go to first person or back, by the same
  code and locks as F2. The first press still centres the camera at once, so
  a single R3 is as quick as before. The time is `TWICE_WITHIN` in
  `gamepad.rs`.
- Options > Controls, Gamepad tab: a new row, First Person, "R3 Twice".
- Unchanged: in first person the right stick does nothing; the left stick
  walks and turns.
- Checked: unit tests, and a real-game run with the made-up controller (slow
  presses only centre; a quick pair goes in, another comes back). **Not
  tested:** by hand, and whether 0.35 s feels right.
- To try it: `cargo play --world Daventry --camera modern --god`, then press
  R3 twice quickly, and again to come back.

## 2026-12-23 — Controls: a plain scroll bar

- The bar is one dim gold strip, 6 pixels wide, with a brighter handle of the
  same width and color. It was the volume slider's art, which is uneven when
  stretched tall.
- Checked: unit test at both menu sizes, pixel by pixel (one width, one color
  each for strip and handle). **Not tested:** by hand.
- To try it: `cargo play`, then Options > Controls.

## 2026-12-23 — Controls: a Keyboard tab and a Gamepad tab

- The two columns of the entry below were too much on one screen (the user).
  Now one tab shows at a time, under Camera Sensitivity; the other tab's name
  is drawn darker. Left and Right, a click or Enter on the tabs change it.
- The Gamepad tab has its own rows instead of the keyboard's: moving is one
  row, and Look, Attack and Menu are new. 16 rows with Modern, 11 with
  Classic. It still only shows the buttons.
- Checked: unit tests at both menu sizes, and real-game runs that change the
  tab and then keys. **Not tested:** by hand, and how the tabs look.
- To try it: `cargo play`, then Options > Controls, Down once, Right.

## 2026-12-23 — One Controls page, and Camera Style moves to Options

- Options now has Graphics, Controls and Camera Style (switched right there).
  The Mouse and Keyboard pages and the Modern Keys tab are gone.
- Controls is one table: action, key, gamepad button. All 20 actions with the
  Modern camera, the original's 13 with Classic. 13 rows show at once; the
  rest scroll with the arrows, the D-pad, the wheel or the bar at the edge.
- Camera Sensitivity is on the same page, since it also sets the right stick.
- The gamepad column only shows the buttons; they can't be changed yet. "-"
  is an action without a button. An action without a key also shows "-"
  (before: None).
- Saved files are the same as before, so earlier settings stay.
- Checked: unit tests at both menu sizes (every text fits its column,
  scrolling, dragging, keys refused and assigned), and real-game runs that
  change keys on the page and use them after a restart. **Not tested:** by
  hand, and how the page and its scroll bar look.
- Seen in the full run: `original_movies_display_every_interval_at_the_stream_clock`
  fails ("FFmpeg ended after 0 of 1609 intervals"), alone too. It is in the
  film code, which this does not touch; not run without the change.
- To try it: `cargo play`, then Options > Controls.

## 2026-12-23 — The healing slots stay on the screen, the selected one bright

- Modern camera style: the eight slots stay up while the rest of the bar is
  away, if one of them holds something; not in cutscenes and conversations.
- The seven slots not selected are drawn at 45 % brightness. LB or RB (comma
  or period), the open inventory and a free mouse pointer make all bright
  until 1.5 s later. The number is `DIM_PERCENT` in `gui_view.rs`.
- The D-pad glyph stands above the selected slot, without words. Gone: the
  item names and counts, the amber potions, the hint in the bottom left
  corner.
- Captions outside conversations now stand above the slots.
- Checked: unit tests; the slots drawn from the original art, pixel by
  pixel; real-game runs with the made-up controller and keyboard. **Not
  tested:** by hand, how dark the dimmed slots look.
- To try it: `cargo play --world Daventry --camera modern --god --command "KQMonster::inventory Connor INVITEM_Mushroom 2,2" --command "KQMonster::inventory Connor INVITEM_Strength 2,2"`,
  then Z on the keyboard to put the bar away, RB, and D-pad down.

## 2026-12-23 — Gamepad: B cancels first, then opens the inventory

- With an item in hand, B puts it back and nothing else; the next press
  opens the inventory. With empty hands B opens it at once. Holding B does
  nothing extra any more, and the hint reads "B Cancel".
- Checked: unit tests and real-game runs with the made-up controller
  (cancel, open, close, with B held on the cancel; the rope and a key).
  **Not tested:** by hand.
- To try it: `cargo play --world Daventry --at "217400,279300,3.14159" --god --command "KQMonster::inventory Connor INVITEM_KeepKey 1,8"`,
  take the key from the inventory, then B twice.

## 2026-12-23 — Gamepad hints: plainer words

- With an item in hand the hint says just "Use": no "Climb" for the rope, so
  it does not give away what happens, and no item names, since the picture is
  there and X in the inventory describes it. "Put back" is now "Cancel".
- Checked: unit tests and real-game runs with the made-up controller.
  **Not tested:** by hand.
- To try it: `cargo play --world Daventry --at "147646,207586,-1.57" --god --command "KQMonster::inventory Connor INVITEM_RopeAndHook 1,1"`,
  then take the rope from the inventory.

## 2026-12-22 — Gamepad hints: no more telling what to try

- Removed the hint at a rope place that said to open the inventory for the
  rope (in the entry below). With the rope in hand, X Climb still shows.
- Checked: unit tests and a real-game run with the made-up controller: no
  hint at the rope place before the rope is taken. **Not tested:** by hand.
- To try it: the command of the entry below.

## 2026-12-22 — Gamepad: hints for the buttons

- Beside the crosshair: X with what it would do (Pick up, Open, Take, Talk,
  Interact); with an item in use "X Use ..." (rope: Climb, rock: RT Throw)
  and "Hold B Put back"; at a rope place, B for the inventory.
- D-pad down's hint names the healing item it would use and how many are
  left, on its slot or in the bottom left corner. Potions are amber.
- They show only in play and only while the controller was used last. No
  button does anything new.
- Checked: unit tests and real-game runs with the made-up controller: the
  rope up to the climb, the keep door with and without its key, coins picked
  up, and the healing hint with the bar shown and away (`hints.log`).
  **Not tested:** a real controller, how the hints look, and Talk, Take and
  Throw in the real game.
- To try it: `cargo play --world Daventry --at "147646,207586,-1.57" --god --command "KQMonster::inventory Connor INVITEM_RopeAndHook 1,1" --command "KQMonster::inventory Connor INVITEM_Mushroom 2,2" --command "KQMonster::inventory Connor INVITEM_Strength 2,2"`

## 2026-12-22 — Gamepad: the inventory chooses key items

- B opens the inventory (both bars). There A uses the outlined item, as a
  left click does, and X describes it, as a right click does. A was
  "describe" in the entries below.
- Taking a key item, coins, rope or a rock closes the inventory, so X can
  use it in the world. Healing items and weapons leave it open.
- D-pad left and right no longer change the key item in play; they do
  nothing there now. LB, RB and D-pad down still handle healing items. The
  keyboard and mouse are unchanged.
- Checked: unit tests and real-game runs with the made-up controller: using
  two mushrooms, taking and putting back a key item, opening the keep door
  with the key, drawing and putting away the crossbow, the mask's menu, and
  describing every slot. **Not tested:** a real controller, and taking the
  rope or a rock with A.
- To try it: `cargo play --world Daventry`, B, D-pad, then A or X.

## 2026-12-22 — Gamepad: B opens the bars at once

- Pressing B now brings up both bars straight away. Holding it for 0.35 s
  puts the item in use back and closes the bars. This swaps the press and
  the hold of the entry below.
- Checked: unit tests and the real-game runs with the made-up controller.
  **Not tested:** a real controller.
- To try it: `cargo play --world Daventry` and press B.

## 2026-12-22 — Gamepad: hear what an item is

- Hold B: both bars come in with a white outline on a slot. The D-pad moves
  it over everything carried, A makes Connor describe it, B ends it. It
  uses the same code as the mouse's right click.
- Covers the key items (more than seven scroll), coins, mask, armour, hand
  weapon, crossbow, rope, rocks and all eight healing items. Empty slots
  are passed over.
- A short press of B still puts the item back, now when it is let go.
- Checked: unit tests and a real-game run with the made-up controller that
  described each kind of item above, with its voice file found. **Not
  tested:** a real controller, and hearing the voices.
- To try it: `cargo play --world Daventry`, hold B, then D-pad and A.

## 2026-12-22 — Gamepad support

- An Xbox controller plays the game with the Modern camera: left stick
  walks at any angle, right stick looks, and every button has a job (table
  in `docs/FEATURES.md`). With a weapon out, pulling the stick back backs
  Connor away facing the enemy; without one he turns round.
- Menus, questions and the map work without a mouse: D-pad and A, or the
  left stick as a pointer; B goes back. The map slides with the right stick
  and zooms with the triggers. A new save gets a name by itself ("Daventry 1").
- No new library: the engine already contains a gamepad reader. Presses and
  what they caused are in `kq8-artifacts/logs/gamepad.log`.
- Test runs use a made-up controller (`--key pad:...`) and ignore a real one.
- Checked: unit tests, and real-game runs with the made-up controller:
  walking, looking, sword, a lock, first person, map, saving, the portal
  question, the key page and closing a failed film's message. The older
  control, menu and help tests still pass. **Not tested:** a real
  controller, how the sticks feel, skipping a film while it plays, talking
  to characters, ropes and puzzles, the map's Go button.
- Seen, not caused by this: films don't play on this computer. The FFmpeg
  on the PATH is from January 2023 and refuses an option the viewer uses.
- Not included: changing the buttons, vibration, button names in help texts,
  looking around in first person, hearing an item's description.
- To try it: plug in the controller, then `cargo play --world Daventry`.

## 2026-12-22 — A menu page for the modern keys

- Options > Keyboard has a tab, Modern Keys, for Interact, draw or
  sheathe, healing, items and putting the item back. The thirteen original
  rows are unchanged; the tab beside the title is the only addition there.
- A key in use is refused on both pages (with Classic, the original page
  ignores the modern keys). Next and Previous Item can have a key besides
  the wheel. Saved in `kq8-artifacts/controls.json`.
- Fixed `remapped_physical_keys_reach_connor_and_the_interface_after_restart`:
  only the test was wrong. It still expected the original key layout.
- Checked: unit tests, the page at both menu sizes on the original art, and
  a real-game run that assigns three keys, restarts and uses them. **Not
  tested:** by hand; how the page looks.
- To try it: `cargo play`, Options, Keyboard, click Modern Keys.

## 2026-12-22 — Choosing the item in use with the mouse wheel

- With the Modern style the wheel goes through no item, quest items, coins,
  rocks and the rope (only at a rope place). The top bar comes down with
  the choice outlined and goes up 1.5 s after the last step. The choice is
  taken after 0.4 s, or at once with E or a click. X puts the item back.
- Camera zoom moved from the wheel to Shift + wheel.
- While choosing, the strip also shows the item in use and nothing blinks,
  so the pictures don't jump; otherwise the bar is as in the original.
- Checked: unit tests, the outline's pixels on the original art, and
  real-game runs: the keep door opens from the wheel and E alone, with and
  without the sword out; rock, rope, X and Shift + wheel; Classic is
  unchanged. By hand: the user confirmed the wheel works. **Not tested:**
  more than seven quest items; first person.
- To try it: `cargo play --world Daventry --at 217400,279300,3.14159 --command "KQMonster::inventory Connor INVITEM_KeepKey 1,30" --god`,
  C to face the door, wheel down twice, then E.

## 2026-12-22 — Choosing healing items with two keys

- , and . select the previous or next healing item or potion carried and
  use nothing; V uses the selected one (Modern style only). The slot has a
  thin gold outline; the original art is unchanged. 1-8 and clicks work as
  before and also move the selection. A used-up item hands over to the
  next one carried.
- With the bar hidden the eight slots come up alone for 1.5 s. This adds
  an optional field to saves; older saves still load.
- Checked: unit tests, the outline's pixels on the original art, and a
  real-game run of selecting, using, running out, 1, a click and the
  hidden bar; nothing happens in Classic. By hand: the user confirmed the
  healing keys work.
- To try it: `cargo play --world DeadCity`, press . a few times, then V.

## 2026-12-22 — Interact and Attack are separate

- With the Modern crosshair up, E acts on the target at once, weapon out or
  not, and uses the item in use on it (a key on its lock). The left button
  attacks with a weapon out even with an item in use; with nothing out it
  does what E does. The crosshair now also marks usable things while a
  weapon is out.
- Classic, first person, script cameras and a freed pointer keep the
  original rules (hold E and click).
- Checked: unit tests, and real-game runs at Daventry's keep door: the key
  opens it through E with and without the sword out, a swing does not, a
  rock is refused by E and thrown by the left button, Classic is unchanged.
  By hand: the user confirmed E works. **Not tested:** talking through E.
- To try it: `cargo play --world Daventry --at 217400,279300,3.14159 --item INVITEM_KeepKey --god`,
  C to face the door, then E. (`--god` because arrow traps fire there.)

## 2026-12-22 — One key to draw or sheathe

- F draws the weapon put away last, or puts away the one that is out, with
  the Modern camera style only. It makes the original's own Delete and Alt
  requests, so animations and scripted locks are unchanged.
- New `kq8_core::controls` names player actions apart from their keys, so a
  gamepad can cause the same actions later.
- Checked: unit tests, and a real-game run with a sword, a crossbow and
  first person; F does nothing in Classic. By hand: the user confirmed F works.
- To try it: `cargo play --world DeadCity`, then press F twice.
- Seen, not caused by this: `remapped_physical_keys_reach_connor_and_the_interface_after_restart`
  also fails without the change. It still assumes the original key layout
  (Up in use, Q free), not the W/S/D/A defaults.

## 2026-12-22 — Developer keys need an option

- F (flying camera), G and B (lift Connor), H (hidden objects) and U
  (ground view) now work only with `--dev-keys`. The H and U hints on
  screen are hidden without it.
- Checked: unit tests and real-game runs with and without the option.

## 2026-12-22 — Plan for modern controls

- Wrote the plan in `docs/DESIGN.md`: draw or sheathe on one key, separate
  Interact and Attack, and choosing healing and quest items without a
  pointer, laid out so a gamepad can be added later.
- The plan itself changed no code.

## 2026-12-22 — Modern third-person camera with a crosshair

- Added a second camera style, Modern (the new default), beside the
  original one (Classic): over the shoulder, turned by the mouse, wheel
  zoom, kept out of walls, movement relative to the view. Options >
  Mouse > Camera Style switches; `--camera modern|classic` overrides.
- Clicks act at a crosshair, which shows whether the target is in reach,
  too far or an enemy. The middle mouse button or Z frees the pointer.
- Found and fixed while testing: each script that borrowed the camera
  left the view tilted about 0.2 radians further down.
- Checked: unit tests, the Mouse menu at both sizes, and automated runs
  (movement, a wall, a scripted click, a sword hit, first person and
  script handovers).
- **Not tested:** real mouse feel, the crosshair's look, picking up an
  item through the crosshair, conversations and Connor's body when a wall
  pushes the camera very close.
- Seen, not caused by this: three installed-data tests also fail without
  the change. `change_view_while_drawing_the_crossbow_then_reload_mid_swap`
  failed every time; `original_barren_hammer_dwarf_camera_fight` fails now
  and then; in the crystal tomb route Connor sometimes dies on update 391
  (3 of 8 runs without the change, 2 of 8 with it).

## 2026-12-14 — Verify the Normal campaign through its ending

- Fixed the Temple 2 book cutscene and verified that the Light Key
  opens both armor doors after a reload. The Temple 3 board stays
  solved and Connor can return through the entrance with the Order Key.
- Adapted upstream KQ8R findings for the save reminder, script resource
  hints and solved board. Extended the automated checks for regional
  saves, controller handoffs and campaign transitions.
- Linked New Game through Lucreto, the 774-picture film, all 25 credit
  cards and the main menu. Verified 880 saved checkpoints and matching
  handoffs. All 856 core and 251 viewer tests passed against the GOG data.
- Published the previously verified live FPS counter and Save/Load
  palette fix with the campaign build.

See the [campaign report](docs/m6-region-evidence.md) and
[automated Temple replay](scripts/m6-temples/README.md).

## 2026-11-26 — Clarified M6 progress for GitHub

The README and STATUS now label M6's ~97% as a local estimate and state that its newer implementation has not reached GitHub main. The latest automated campaign save is at Barren bridge 3 with the earned Fire Gem and Ice Crossbow. The remaining Ice World quests and ending are open. This was a documentation update; no gameplay rule changed.
