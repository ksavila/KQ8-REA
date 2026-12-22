# MODLOG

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
