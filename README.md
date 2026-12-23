# KQ8-REA

KQ8-REA continues the [KQ8R project](https://github.com/Eric-lz/KQ8R), which recreates Sierra's *King's Quest: Mask of Eternity* in Rust. The first goal is to match the original Windows game. That faithful version will be the foundation for a modernized game later.

We aim to use [REA](https://github.com/morluto/rea) to help understand the original game and guide its conversion to Rust. REA is planned but not yet integrated.

## Progress

| Phase | Status |
| --- | --- |
| M0 · Read the original game data | Complete · 100% |
| M1 · Recreate the worlds and graphics | Complete · 100% |
| M2 · Recreate movement and camera | Complete · 100% |
| M3 · Recreate Daventry gameplay | Complete · 100% |
| M4 · Recreate menus, inventory and dialogue | Complete · 100% |
| M5 · Recreate combat | Complete · 100% |
| M6 · Recreate the full campaign and saves | Main campaign complete · verified on Normal |
| M7 · Verify and release the Windows recreation | Planned · 0% |
| M8 · Modern Improvements | In progress · ~90% |

- Percentages estimate progress within each phase.
- **Campaign (M6)** — An automated Normal playthrough went from New Game through Lucreto, the ending and all 25 credits cards. The [campaign report](docs/m6-region-evidence.md) records the save and reload checks.
- **Combat (M5):** Automated checks cover enemy attacks, elemental shots, deaths, drops and hazards. See the [combat audit](docs/m5-combat-completion-audit.md).
- **Display (M8):** Windowed and fullscreen modes, seven aspect ratios, standard resolutions, a 15–120 Draw FPS cap and a live gameplay FPS counter are available.
- **Graphics and menus (M8):** Anti-aliasing, anisotropic filtering, mouse sensitivity and clickable percentage sliders are available. Save and Load use their original menu colours.
- **Camera (M8):** A modern over-the-shoulder camera with an interaction crosshair is the default; the original camera remains under Options > Camera Style. Its look and feel are not tested by hand.
- **Keyboard:** W/S/D/A move, R toggles walk/run, Space jumps, Q switches weapons, F draws or sheathes (modern camera), C centers the camera, E interacts (modern camera), comma/period select and V uses a healing item (modern camera), the mouse wheel chooses and X puts back the item in use (modern camera), Shift + wheel zooms and Z opens the interface; with the modern camera, the middle mouse button frees the pointer; saved bindings take precedence, and Options > Controls changes them.
- **Gamepad (M8):** An Xbox controller works in play, menus and the map with the modern camera, with button hints in play and its buttons listed under Options > Controls; checked by simulated controller, their look is not tested.
- **Current limits:** The game still updates at 15 Hz even when drawing faster. Fullscreen modes depend on the monitor; native ultrawide output and the higher drawing caps' visual feel are not tested.
- **Campaign fixes** — Automated checks pass for the Swamp Hearing Horn, leaving the Prophet Tree, finishing the Temple 2 book scene and returning through the Temple 3 entrance with the Order Key. See the [Temple replay commands](scripts/m6-temples/README.md).
- **More detail:** See the [current status](STATUS.md) and [completion plan](docs/DESIGN.md#kq8-rea-completion-plan-2026-11-05).

## Bring your own game

**This project contains no original game files.** You need your own GOG copy of *Mask of Eternity* to build a playable Rust version. Development uses the GOG 1.03 release.

The game's movies also need `ffmpeg.exe` beside the viewer or `ffmpeg` on your PATH.

## Future enhancements

After the faithful recreation, we plan to improve animation, movement and camera frame rates and support more platforms, including macOS.

See [credits and sources](CREDITS.md).
