# Local haze volumes (Q229)

Study A examined the original `KQHazer` class and installed GOG data on
2026-11-28. `KQHazer` is a collision-driven controller of the **world
haze edge**. It is not a visible fog mesh or a change to object textures.

## Activation and distance rule

- Startup creates a volume centered on the authored `loc` with bounds
  extending by `radius` in all three axes. It registers for actor
  collision/position events. If the authored height is unspecified,
  startup obtains a ground height. The loaded Dead City `LITEHAZE.KQ`
  instead specifies a height and `keepOnGround=0`.
- The first proximity test compares the player's **three-dimensional**
  distance from the volume center with `radius`. Once active, haze
  strength is calculated from the player's **horizontal** distance.
  `innerRadius` is clamped to at most `radius`.
- Inside `innerRadius`, the world haze edge becomes the edge that was
  active upon entry multiplied by `hazeCenterFactor`. Between
  `innerRadius` and `radius`, it changes linearly back to that original
  edge. Beyond `radius`, the original edge is used. The renderer also
  receives a companion value at **1.5 times** that edge, as it does
  for the class's other edge updates.
- The controller remembers the previous world edge when the player
  enters and restores it when the player leaves or the active volume
  stops. It adjusts a global world setting; it does not recolor
  individual haze objects. The order of competing writes from two
  overlapping active haze volumes has not been established, so do not
  invent a blending rule.

## Scripts and persistence

- The class handles proximity, position-update, and movement events
  directly. It does not require a world script to call a special
  `KQHazer` command. Ordinary world `setHaze` and haze-color script
  commands still control the baseline world state; a local volume
  temporarily adjusts its edge relative to the value captured at
  entry.
- The class's serialized properties include `innerRadius`, `radius`,
  `colliderMask`, `collided`, `hazeCenterFactor`, `origHazeEdge`, and
  `hazeEdge`, along with inherited location. On restoration, the
  volume must rebuild its collision membership and rebind to the
  player. Exact ordering between a restored active volume and a
  world script that also changes haze has not been established.
- The archives contain seven `KQHazer` class files across Dead City,
  Swamp, and Gnome. Presence in an archive does **not** mean a volume
  is active. Scanning all the installed `.cs` files in those three
  world archives found only one live `loadKQ` of a haze object: Dead
  City's first-visit `newWorld.cs` loads `LITEHAZE.KQ` with
  `radius=15000`, `innerRadius=3000`, and `hazeCenterFactor=2.00`.
  Its `BRIGHAZE.KQ` load is commented out; Gnome's `brighaze` load is
  also commented out. None of the three Swamp haze files has a script
  load in its archive. This is an installed-script conclusion; it
  does not exclude a runtime-created volume from an as-yet-untraced
  engine path.
