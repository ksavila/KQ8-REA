# Temple 3 Hall of Order tiles (Q228)

Study A read the installed Temple 3 objects and scripts and examined the
original engine's `KQPushTile` behavior on 2026-11-28. These are behavior
rules for implementation, not a claim that the Rust route is playable yet.

## Initial arrangement and movement

- `order01` through `order09` are nine distinct tiles. Their authored
  `tilepos` values, in identity order, are **21, 32, 31, 12, 11, 23,
  33, 13, 22**. The script places them in a full 3×3 square. The
  numbered position is separate from the object's world coordinates.
- A position encodes a cell in a **5×5** logical grid: tens are one grid
  axis and units are the other, with each axis running from 0 through 4.
  The four accepted push directions change the position by **+1, −1,
  +10, or −10**. There is no diagonal move or exchange of two tiles.
- Direction comes from the **axis vector supplied with the push
  contact**, rather than Connor's facing angle being divided into
  quadrants. A contact vector with horizontal components (−1, 0)
  chooses **+1 / right**; (+1, 0) chooses **−1 / left**; (0, +1)
  chooses **+10 / down**; and (0, −1) chooses **−10 / up**. The
  original checks for exact ±1 on the X component first; only when X
  is zero does it check Y for exact ±1. The ordinary Connor
  push gate separately requires that he face the touched surface
  within 60 degrees, as described in `pushing.md`.
- The installed initial placements establish the world-space cell
  mapping: increasing the units digit moves **+780 X**, and
  increasing the tens digit moves **−780 Y**, with the tile height at
  **4000**. For a cell `row,col` in the 0–4 grid, its center is
  **X = 98,440 + 780 × col; Y = 132,310 − 780 × row**. This mapping
  is inferred from all nine authored placements and their matching
  `tilepos` values; the class advances the logical cell and selects
  an authored directional animation, rather than explicitly writing
  this coordinate formula at the start of a push.
- A push scans from the selected tile toward the edge of this grid.
  Consecutive occupied cells form a chain. If the chain has an empty
  cell ahead, the selected tile and every tile in the chain move one
  cell in the same direction. If the chain reaches the edge with no
  empty cell, none of the tiles advances. This is different from the
  shared generic Push movement, which translates a contacted object
  without this numbered-grid and chain rule.
- The selected tile's logical position changes when a permitted push
  starts, and the affected tiles select their authored directional
  `down`, `up`, `right`, or `left` movement. Connor plays a successful
  `tempush.anm` / `tempush` or `tempushf` animation, or a blocked
  `tempush.anm` / `trypush` or `trypushf` animation. The `f` variant
  depends on a Connor state flag whose gameplay meaning was not
  confirmed here. The tile objects use their authored one-pass
  directional animations, then return to their `stop` state.
- **Physical movement is incremental.** Starting a permitted push
  changes the logical `tilepos` immediately but does not teleport the
  tile's world placement to the target cell. Each game update advances
  the directional animation and adds the authored displacement for the
  newly traversed frames to the tile's *current* placement. The shared
  animated-object mover applies that new placement to the collision
  body as well. Thus, during the slide, drawing and collision follow
  the same intermediate world position; the logical cell is already
  the destination. There is no separate end-of-animation placement
  assignment in the tile completion path. This is the shared movement
  rule documented in `objects.md` Q51, applied to the tile class's
  one-pass `cboxf/b/l/r.kqs` movements.

## Puzzle completion and progression

- After an attempted push, the tile class checks all nine identities.
  The solved arrangement requires `order01` through `order09` at
  **11, 12, 13, 21, 22, 23, 31, 32, 33**, respectively.
- On the solved arrangement, the tile class sends **Cue 1 to
  `door03a`**. `door03a.kq` attaches `door03.cs`; that script handles
  Cue 1, takes control for a camera sequence, sends door events to
  both `door03a` and `door03b`, marks the key door open, then returns
  control. The tile class also marks all nine tiles as solved. This
  direct cue explains why no Temple 3 `.cs` script explicitly calls
  Cue 1 on `door03`.
- The Order Key already exists beyond this door in `WorldInv.cs`; the
  tile puzzle does not create it. Later, `door01.cs` consumes the key.

## Saved state and remaining uncertainty

The tile's property serialization includes its current `tilepos` and
`initiator`; the inherited animated-object path saves the current
movement name and normalized animation phase. Thus a hypothetical
snapshot during a slide has the **destination logical cell** and the
**in-progress phase**, while its physical placement and collision body
are at the current intermediate position, rather than the original or
destination center. A faithful save record needs that current placement
as well as the phase; reconstructing a position solely from `tilepos`
would teleport a tile on reload. The door's own state must be kept in
step with the puzzle cue. The ordinary game's ability to open Save
during Connor's scripted push, and the native save writer's exact
handling of an interrupted tile slide, were not runtime-verified. No
original-game mid-animation save/reload test was performed.
