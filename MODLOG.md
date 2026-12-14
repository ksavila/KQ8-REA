# MODLOG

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
