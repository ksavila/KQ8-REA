# M6 campaign evidence

This report tracks the [campaign and save checks](DESIGN.md#m6--complete-saves-and-the-campaign) by destination. The tests use the player's GOG installation. Checkpoint paths are relative to the repository root. Saves and logs stay on the test machine.

The report includes focused scenarios and an end-to-end campaign
replay. Some older focused scenarios use invulnerability or
disabled enemy AI to isolate a quest or a save. The linked campaign
uses the New Game save lineage, Normal difficulty and active AI.

The linked Normal input audits check for direct command-line state changes.
Some melee stages use the route harness's named target selection. They test
combat reach and damage. Visible melee checks also test camera occlusion.

## Latest linked Normal run

The linked replay completed the Temple 2 book scene, took the
Light Key and restored control. It solved the Temple 3 board in
17 moves, returned through the entrance with the Order Key, and
carried the Grail and all five Mask pieces to Temple 4. It placed
the pieces in order 1, 2, 5, 4, 3 and defeated all three altar
opponents. The final approach saved at 343 health with an Elixir.
The final process loaded that exact save, pushed Lucreto into the
vortex, decoded all **774 film pictures**, displayed all **25 credits
cards** and returned to the main menu. The final score was **3,772,238**.
The automated audit matched **880 saved checkpoints and 880
handoffs**, including the final reload. Earlier legs were resumed
from their earned checkpoints when movement or combat inputs needed
adjustment. This verifies the linked Normal route and its saves.
Some optional paths and comparison with the original Windows game
still need coverage.

The automated route from New Game reached the Dead City jail, opened
the cells and returned west after lowering the bridge. The audit verified
**293 linked saves, 208 matching transfers and 293 successful launches** plus one separate
equipment reload. It found no missing input records, named test clicks,
unrestricted aim points, god mode or disabled enemy AI. The individual
sections were restarted from their own earned checkpoints when their
inputs needed correction. The [unattended launcher](../scripts/m6-dead-city/README.md)
now connects these sections. A fresh single-invocation run passed New
Game, all 40 early Dead City stages and the first central stage. Its
audit through `SkullCentral` verified 42 stages, 41 exact handoffs
and 147 viewer launches. The log and input check found no direct or
assisted input records. Local evidence is in `target/m6-unattended-01/`.
The run stopped at the first plate check because the menu saved
before Connor reached it. The successful input resumed from the last
verified save and gave the walk 45 more updates. It passed Connor
standing on the plate, the rock taking his place and the reload.
A combined audit of the two reports through `RockPlateReload` verified
66 stages, 65 exact handoffs and 171 successful viewer launches,
with no direct or assisted input records. This continuation is in
`target/m6-unattended-02/`.

A second resume corrected the approach to the eastern bend. The
previous replay reached the expected point while running and its
stopping animation carried Connor beyond the allowed save position.
The walking approach passed. Connor reached the well and recovered
from 19 to 120 health. The audit across all three reports verified
**78 stages, 77 exact handoffs and 183 viewer launches**, with all
inputs recorded and no direct or assisted inputs through
`HealedForEast`.

The same continuation placed the second rock, kept the feather
through a reload and brought it to the scales. The puzzle raised
Connor to level 13 with 130 health. The exit save records the
completed scales. The following portal return restored the camera
follow and enabled portal three. The audit through `ScalesExit`
verified **113 stages, 112 exact handoffs and 218 viewer launches**.
It found no missing input records, direct selections or assisted
inputs. The continuation reached the Mold ridge from
`target/m6-unattended-03/`.

Three more resumes verified the Mold handoff on this same campaign.
The replay jumped over a crate, allowed more time at the west lane
and passed north of a torch. Connor handed over the Mold, kept the
first Mask piece and regained control with 130 health. The spell
stayed pending until the shield quest. The audit through
`RustShieldWestRidge` verified **143 stages, 142 exact handoffs
and 248 viewer launches** with complete input records and no
assisted inputs.

The later continuation retrieved the shield, rusted it in the river
and returned it to the Sylph. The save shows protection increased
from 12 to 17, the spell active and the shield consumed. The reload
retained the spell and 130 health. The audit through `CentralSouth`
verified **167 stages, 166 exact handoffs and 272 viewer launches**
with no direct or assisted input records. The route continued through both keys, the jail and the east switch.

**Fresh repeat complete through the bridge.** The nine reports from
`target/m6-unattended-01/` through `target/m6-unattended-09/` verify all
**188 stages, 187 exact handoffs and 293
successful viewer launches**. Each restart used its own immediately
preceding save. The audit found no missing input records, direct
selections or assisted inputs. At `DC52`, Connor was west of the
lowered bridge with 98 health, 17 protection and 19,250 experience.

The [launcher](../scripts/m6-dead-city/README.md) then resumed from
that same save. It verified the Skeleton King introduction and the
return of player control and camera follow at 70 health. Connor
defeated the nearer guard at 64 health and the farther guard with
on-screen crossbow shots. The final save, `DC56`, has both guard
rewards, 39 health and 24,750 experience. The linked reports cover
**191 stages, 190 exact handoffs and 296 viewer launches** including
`target/m6-unattended-10/`.

The main launcher ends at `DC56`. The separate
[King approach replay](../scripts/m6-dead-city/README.md#supply-detour-and-skeleton-king)
checks the arena from an earned Round Key save.

A separate branch from the same campaign before the jail tested
an extra supply stop. The two tower climbs passed, including a
save and reload on the first rope. Visible clicks added three
Crystals and one Potion of Reveal. The rooftop save holds four
Crystals including the one kept from the jail. The audit matched
all ten transfers from `DC39` to that save. The same branch
returned to the bridge and passed the introduction with 95
health and three Crystals. It defeated both guards and all four
archers and saved with 40 health and 32,550 experience. Visible
crossbow hits reduced the King's health from 800 to 483, then
through 221 and 158 across reloads. The final volley defeated
him and awarded 20,000 experience. The level 14 save has 140
health. From New Game through the King's defeat, this branch
covers 210 stages, 209 matching save transfers and 315 viewer
launches. All 24 stages passed again through the supply replay
at `target/m6-king-approach-verified/`. Its two-stage continuation
at `target/m6-king-loot-verified/` picked up the sword, two
Crystals, shield potion and coins by visible clicks. The complete
linked route through those pickups covers 212 stages, 211 exact
transfers and 317 viewer launches. The main `DC56` branch has
its own combat history.

A further replay returned to the jail with the King's drops,
used the Potion of Reveal on the illusion door, and passed the
altar introduction. The resulting Normal save records responsive
controls, restored camera follow and the 1,000 experience scene
reward. Connor survived the spirit crossing and picked up
Azriel's Hammer with a visible click. Both stages passed again
from the loot save at `target/m6-king-altar-verified/`. The linked
run from New Game now covers **214 stages, 213 matching save
transfers and 319 viewer launches** through the Hammer. The
altar guard remains alive. Leaving the altar and reaching Swamp
are still open on this branch.

### Dead City exit and entry into Swamp

The [altar exit replay](../scripts/m6-dead-city/README.md#from-the-kings-loot-to-swamp)
continues from the verified `DC77` loot save. Connor defeated
the altar guard with the earned shield potion, cleared six
jail archers and recovered at the well. The replay used a running
jump over the spirit triggers with the sword drawn, collected
the Hammer, then crossed the gap east to the exit.

The original side approach to the bridge hit its abutment. The
recorded route goes around it to the road. It verifies the
Hammer throw at the lever, the lowered bridge and the visible
confirmation to enter Swamp. The arrival reload retains
82 health, 39,290 experience, the King Sword, the Hammer and
the first Mask piece. All 26 stages passed from the King-loot
save in `target/m6-altar-exit-verified/`. The input validator
and positive-health check reject assisted inputs and dead saves.
The full audit from New Game matched **238 stages, 237 save
transfers and 343 successful viewer launches**, with zero
direct or assisted input records. Recheck the locally retained
evidence with `& ./target/m6-audit-through-swamp.ps1`.
The [Prophet Tree replay](../scripts/m6-dead-city/README.md#prophet-tree-departure)
continued from that reload. Connor finished the dialogue and all
11 coin payments, then reloaded and walked away with the camera
following again. The final save records 52 health, 39 coins and
54,790 experience. Across New Game through this departure, the
audit matched **243 stages, 242 save transfers and 348 successful
viewer launches**, with zero direct or assisted input records.
The remaining route from Swamp to Temple 2 is still open.

### Hearing Horn placement and older Swamp saves

The Swamp loader previously rejected the signed fractional rotation
on the Hearing Horn's inventory entry and skipped the item. The
inventory reader now accepts that number. A fresh portal arrival
created one Horn at the authored position. Reloading an older Swamp
save restored it at the same table and retained the cleared boards,
armor, position and health.

The three passes at `target/m6-horn-legacy-reload/` verified the
restored item, the visible pickup and a fresh load of the carried
Horn. Connor retained one Horn, 62 health and 69,290 experience.
Updated saves use version 3. The loader still reads versions 1 and 2.
All 856 core checks and 24 save-slot tests passed.

The same character carried the Horn to the Whispering Weeds and
used it through the inventory HUD. The dialogue finished, the
secret flag persisted, and Connor saved at level 15 with 150
health. The following reload confirmed that the spent Horn
stayed gone and movement resumed. The earned saves are in
`target/m6-normal-swamp-weed-rumor-earned/` and
`target/m6-normal-swamp-ridge-stump-bypass/`. The older-save
repair also checks the secret flag before restoring a Horn.

The updated campaign resumed from `DC115`, entered Swamp with the
Horn present, and passed the Prophet Tree departure again. The
ending save is alive at 41 health. The audit joined this replay to
the earlier New Game checkpoints and verified 243 stages, 242
save transfers and 348 viewer launches with no direct or assisted
input records. Recheck the local evidence with
`& ./target/m6-audit-through-swamp.ps1 -Prophet -AfterHornFix`.

The [Horn replay](../scripts/m6-dead-city/README.md#hearing-horn-and-whispering-weeds)
also passed from the freshly earned `SwampReload` save. Its 23 stages
collect the shack items, keep the Horn through a reload, use it on the
Weeds, and confirm that the spent Horn and learned secret survive
another reload. Connor reaches the east ring with 150 health. The
combined audit through that point passed 261 stages, 260 matching
save transfers and 366 viewer launches.
The report is in `target/m6-swamp-horn-unattended-01/audit.txt`.
The following combat attempt drew two Fiends and ended in death.
That attempt is outside the verified route.

### Wisp dialogue and poison protection

A separate branch from the same earned Swamp arrival passed the
older-save Horn repair and crossed the northern channel with enemies
active. Connor got through the plants, saved during the Wisp
introduction and finished the conversation after reloading. Three
visible Wisp interactions and the flower pickup granted Swamp
immunity. The next reload retained the immunity and Connor walked
away with 15 health and the camera following. These saves are in
`target/m6-normal-swamp-wisps-immunity-reload/` and its predecessor
folders. The audit matched 273 checkpoints, 272 save transfers and
378 launches. The [Wisp launcher](../scripts/m6-dead-city/README.md#hearing-horn-and-whispering-weeds)
also repeated all nine stages from the earned far bank in one run
at `target/m6-wisps-automatic/verified.csv`. The return to the
tower reached its outer yard on Normal, with Swamp immunity and
100 health.

The protected return launcher repeated eight stages from the Wisp
reload with visible sword clicks. Seven plant rewards raised Connor
to level 16 and restored his 160 health. The crossing-plant save
also reloaded during the death animation and awarded its experience
afterward. The final shore save in
`target/m6-protected-visible-return-wrapper/verified.csv` has 113
health. A later tower approach passed through a tile with the
original Swamp poison flag and kept its 100 health.

### Witch defeated on Normal

An earned save followed the exterior wall and used the corner as
cover. Visible Hammer throws damaged the Witch, and her bolts
struck the tower. The fight awarded 50,000 experience, removed
the Witch and saved alive with 61 health. The audit from New Game
through this save verified 294 checkpoints, 293 save transfers and
399 launches. The local report is in
`target/m6-normal-swamp-witch-defeated-covered/audit.txt`.
The launcher also repeated all six fight stages in
`target/m6-witch-automatic/verified.csv`.

### Short Bow and tower gate on Normal

The same campaign earned the original Short Bow, replacing the
Hammer and gaining 10,000 experience. After the return past the
Witch's yard, a visible Bow shot opened the tower gate and awarded
another 25,000. The reloaded gate stayed open and ordinary movement
crossed it. Connor reached the second floor and saved before the
pressure plate with 29 health and 88,370 experience.
The first audit from New Game matched 311 checkpoints, 310 exact save
transfers and 416 launches. The repeat used a running jump over the
middle arrow line and reached the plate with 43 health. Its matching
audit is at `target/m6-normal-swamp-tower-plate-position-jump/audit.txt`.

Saving the moment the Bow scene released Connor exposed a stale
control lock in the slot. The repeat after the fix saved on the same
update and correctly recorded the unlocked controls. Its local
report starts at `target/m6-swamp-bow-gate-automatic-control-fixed/`.

### Second Mask piece on Normal

The Bow hit the plate's visible release and the script removed both
the switch and the trap. The next load walked over the disabled plate,
climbed the ramp and reached the chest without damage. Opening the
chest granted one Mask2, one Piece2 and 50,000 experience. The scene
introduced the Henchman and returned control. The save has 43 health
and 138,370 experience. All three stages passed in the dedicated
repeat under `target/m6-swamp-second-mask-automatic/`. The linked
audit matched 314 checkpoints, 313 handoffs and 419 launches through
the chest.

The Henchman resisted the Bow. The first-person sword replay used
movement keys to bait his attack and return after his swing missed.
It uses the named melee target diagnostic and the regular combat
rules. A save restored the wounded guard at 60 health. The second
run defeated him without a hit on Connor. The death scene restored
control and dropped the Hand. A visible click picked it up and the
ordinary descent returned outside the tower with 170 health. The
replay repeated all three fight and pickup stages.

### Golden Ladle and Fiend tiles on Normal

The route carried the Hand through both Fiend rope climbs. Casting
immediately after the HUD selection preserved all 66 health. The
Hand opened the door and was consumed. A reload completed ten
tile jumps, then the exit script restored ordinary controls. All six
stages repeated from the first rope in
`target/m6-swamp-fiend-ropes-and-tiles-automatic/`.

Visible melee defeated both guards across a reload and awarded both
combat rewards. Both chains fired within their 2,000-unit reach.
Opening the chest and clicking it again earned the Golden Ladle and
raised Connor to level 18 with 180 health. The linked audit verified
334 checkpoints, 333 save transfers and 439 launches through the
Ladle pickup at `target/m6-normal-swamp-fiend-ladle-earned/`.
The return lever and ten reverse jumps also passed. Connor saved
on the east side of the tiles with the Ladle and full health.

### Swamp to Gnome on Normal

After both rope descents, a shorter route around the Prophet Tree
left only one Slime pursuing Connor. Visible Bow hits defeated it.
Connor carried the Ladle back through the open gate and used it at
the kettle. The Snail's entrance played, the dialogue and exit
finished, and the save records the Ladle spent and the poison cleared.
The original portal question opened and the Gnome arrival animation
returned control. The New Game audit through that save matched 347
checkpoints, 346 transfers and 452 launches. The Gnome save records
Normal difficulty, 42 health and 148,375 experience. The kettle
and portal repeated under `target/m6-swamp-kettle-gnome-final-repeat/`.

### Gnome first door on Normal

Connor picked up the Rock through the ordinary camera view and
threw it at the first pressure plate. The saved Rock held both
door leaves open after reloading. Walking straight through let
the flying guard kill Connor. The corrected replay defeated the
guard from the safe side of the door with visible Bow shots.
After reloading, Connor crossed both leaves while the death reward
raised him to level 19 and filled his 190 health. The audit through
the first hallway matched 351 checkpoints and 350 save transfers.

A separate reload resumed the first Rock while it was in flight.
The Rock landed eight gameplay updates after loading, occupied the
plate and opened both leaves. The resulting save recorded one
world Rock on the plate and zero projectiles. The local replay is
in `target/m6-gnome-first-rock-flight-reload/`.

### Gnome lower route on Normal

The first Gnome conversation and second Rock pickup passed. The
rock thrower dropped an Invulnerable potion after the Bow fight.
Connor used that potion to defeat the flying guard at the west ramp.
Further down, Bow shots defeated the second guard before it reached
him, and the saved death paid its reward after loading. Four visible
Mushroom pickups and four inventory uses restored 20 health. The
linked audit through that supply stop matched 363 checkpoints and
362 save transfers.

Connor recovered another 25 health at the eastern shelf. Visible
Bow shots defeated both eastern flying guards and the Sprig. The
Sprig's 5,007 experience carried through a reload. Switching to
third person before sheathing put the third Rock on-screen, and
the normal click increased the carried Rock count from one to two.
The linked audit through the pickup matched **372 checkpoints,
371 save transfers and 477 viewer launches**. Connor had 13
health and 53,382 experience at level 19.

A supply detour defeated the last flying guard with Bow shots
while retreating, then collected eight Mushrooms and one
Crystal. All four supply stages passed again. The Crystal
allowed the replay to survive the westbound rock thrower and
return with both Rocks. The linked audit through the lower
ramp matched **377 checkpoints, 376 save transfers and 482
viewer launches**. The save records 19 health and 66,382
experience.

### Gnome rotating bridge on Normal

Connor defeated both bridge guards with visible Bow shots. He
placed one Rock on the rotation plate and another on side one,
then recovered the first Rock and put it on side two. Moving
closer corrected the first throw that fell short of plate 3.
After reloading with both sides held, Connor clicked the bridge
from the deck and crossed to the far bank at (83803,76001,17509).
Both Rocks stayed on their plates and the save recorded
`Solved=true`. The linked audit matched **385 checkpoints,
384 save transfers and 490 viewer launches**.

The bridge reload kept both plates and the solved state. The
replay recovered 15 health from three Mushrooms, broke the Iron
Lock through a camera-directed sword swing, collected the lock
and opened both door leaves. It defeated the doorway guard and
crossed into the Sage hall. The linked audit through that hall
matched **390 checkpoints and 389 save transfers**.

A separate replay loaded the distant Iron Lock checkpoint and
walked back across the bridge. The distant save retained both
Rocks and the solved flags while the plate contact lists were
empty. Returning restored both contacts and Connor crossed at
the original deck height with 34 health. The Gnome checks
assert Rock positions in distant saves and plate contact at
the bridge.

### First meeting with Sage on Normal

The hall guards raised Connor to level 20 and refilled his
health. He passed the three rolling rocks and defeated the rock
thrower at the west end. The ordinary door and dialogue clicks
led to Sage's first conversation. The save retained the quest
flag, restored controls and the follow camera. Connor left the
room and passed all three eastbound rocks without damage. Four
Mushrooms restored health from 1 to 21. The linked audit matched
**403 checkpoints, 402 transfers and 508 viewer launches**.

### Gnome boulder wall on Normal

The replay cleared the corridor guards, climbed rope 3 and
pushed the boulder through both triggers. All 16 approach and
drop stages passed again. The seven lower stages also repeated
and preserved the boulder's positions between loads. The wall
scene removed the boulder, hid the wall and returned control.
The linked audit through the Dragon approach matched **426
checkpoints, 425 transfers and 531 viewer launches**.

### Gnome Dragon on Normal

The automated sword fight baited the Dragon's attacks and backed
away after each strike. A real menu save kept the Dragon at 402
of its starting 1,100 health. The reload finished the fight with
Connor still at 15 health. The visible Black Diamond pickup
raised him to level 21 and recovered 210 health. The linked
audit through pickup matched **429 checkpoints, 428 transfers
and 534 viewer launches**.

### Gnome Sage handoff on Normal

The visible altar clicks granted the Crystal Pyramid and Lodestone.
Connor returned through the opened wall and across the three rolling
rock lanes at full health. The visible Lodestone handoff played
Sage's complete scene. His stage advanced to 2, the Lodestone was
spent, and the Magic Map earned Barren. Five stages repeated the
handoff and eastbound return in the Gnome runner.

### Gnome to Barren on Normal

The return crossed the solved bridge and lower tunnels, then
defeated both Spriggans and both Mantas using the Bow. The earned
Crystals helped Connor survive the remaining rock throws. The
Gnome pad reward raised him to level 22 and restored 220 health.
Reloading the occupied pad let the Magic Map light Go for Barren.
The portal carried the Black Diamond and Crystal Pyramid into
Barren, where an in-game save reloaded with both items and the
earlier quest flags. This linked audit matched **465 checkpoints,
464 exact transfers and 570 viewer launches**.

### Barren tradepost approach on Normal

The [Barren runner](../scripts/m6-barren/Invoke-Barren.ps1)
records the four visible Crystal pickups and the dry ridge route.
The older shortcut died from lethal terrain Fire. The new route
stepped around the lava and the steep face, reached the tradepost
and kept enough Crystals to heal before the Weirdling's greeting.
Center Camera let the replay click the Weirdling with the Diamond
selected. It verified the spent Diamond and the `diamondonly`
trade state after leaving the shop.

### Barren prime tiles on Normal

Connor saved halfway through the first jump. After reloading,
the same jump landed and the controller accepted all seven prime
tiles in order. The completed board survived a fresh load and the
north exit restored ordinary movement at 200 health. The linked
audit matched **479 checkpoints, 478 exact transfers and 584
viewer launches**.

### Barren gongs and Stone of Order on Normal

The linked run defeated the ridge guards, kept a healing Crystal for
the firedog crossing and reached the top of the rope alive. Connor shot
gongs 4, 2, 7, 5, 1, 3 and 6 through the gameplay viewport. He spoke
to Razetta, received the Stone of Order and saved after her scene
returned control. The return save at the foot of the rope kept the
Stone with 230 health at level 23. The linked audit matched **501
checkpoints, 500 exact transfers and 606 viewer launches**.

On the return, two timed running jumps cleared the firedogs and
the west lava crossing. The replay skirted Fire Swamp above its
southern cliff and passed the active vents without taking damage.
The solved floor accepted the center tiles in reverse, ran the
authored exit and released Connor on the south bank. The Stone
survived each checkpoint.

Normal movement continued to the altar by the lower sanctuary
walkway. Connor offered the carried Stone through a visible click.
The horn scene restored movement and camera control, and the save
retained the Stone's return flag with the Stone spent.
The blacksmith scene at the forge then granted the Metal Shaft.
An independent replay passed the altar, forge approach and
blacksmith handoff from the same earned altar approach.
The linked run offered the Shaft to the Weirdling, reloaded the
offer and paid ten Silver Coins. The forge awarded the Pike. The
audit at that save matched **516 checkpoints, 515 exact transfers
and 621 viewer launches**.

The lower Basilisk choice survived a reload and accepted Forward.
The replay crossed the lava blocks, climbed the rope and selected
the upper encounter with the Pike drawn. The original scene
defeated the Basilisk and consumed the Pike. A visible hand
attack cut the tongue. The resulting pickup saved with 11 health,
76,403 experience and `Barren::Basilisk::Dead=1`.
The audit matched **530 checkpoints, 529 exact transfers and 635
viewer launches** at that save.

Two timed jumps and a continuous final sprint passed the firedogs
on the way to the crypt. The linked run climbed to the roof,
lowered Connor through the hole, earned the Rock Key and pressed
all four symbols. The completed board opened the tomb door and
saved with the door open. The final two button stages passed an
independent replay. Two visible Sacred Water pickups and normal
inventory use restored Connor to 211 health for the return.

The return cleared the western guards. The first Rock Gate
archer was defeated from outside its attack range and dropped
a Flame Bow. Connor used that bow on the second archer, recovered
another Sacred Water and used the Rock Key on the gate lock.
The linked audit through `BarrenRockGateOpenNormal` verified
569 checkpoints, 568 exact transfers and 674 viewer launches.
The gate save retains the open door and the Flame Bow, with
27 health, level 24 and 55,403 experience.

The two bridge archers fell to ranged shots from beyond
their attack range. Survivor saves retained 127 health.
A visible Flame Bow shot hit the pressure plate and extended
the first bridge. The replay crossed, used the prison lever,
and saved after the Nymph Queen's dialogue returned control.
It kept all four jail gates open and took the first Pipe Cap
through a visible third-person click.

Connor stepped out of the safe guard's attack range and
countered with unarmed strikes. The replay took no damage
in that fight. It earned the War Hammer and both pipe caps.
All four safe symbols saved as open with the cap door open.
The audit through `BarrenTwoCapsNormal` matched 583 checkpoints,
582 exact transfers and 688 launches.

The linked run opened and crossed the third bridge and used
both earned caps. It defeated the vent guard between the two
pipe interactions and took its Sacred Water. The replay
raised and lowered the elevator lid, then used a visible
click while Connor was still on the platform. Accepting the
portal reached Ice World and restored control. The arrival
at `IceWorldArrivalPlatformNormal` retained both pipe flags,
level 26 and 260 health. Its audit matched 595 checkpoints,
594 exact transfers and 700 launches from New Game.

The linked Ice World run met the Queen, returned to Barren
for the scepter, and restored the second cap before returning.
A visible click at the top of a jump opened all six crystal
doors and passed an independent replay. Dragon's scene reached
the north shore and restored control. The replay defeated both
East Watchtower archers, took the Ice Crossbow and healed to
229 health. The climb and both switches opened the route
through the watchtower. Connor defeated a Frosty from the
southern bank and ran past the rest of the group. An independent
replay verified both saves with 84 health. The audit through
`IceWorldFrostySouthLoopNormal` matched 630 checkpoints, 629 exact
transfers and 735 launches. The castle route continued from that save.
The weapon-stowing fix allowed the armed Ice Lord scene to finish.
Connor put the crossbow away before the guard choice, collected the
Jail Key and Sacred Water, and used the Water on the return climb.
He opened both jail doors, freed Gryphking and finished the grate
scene at level 28 with 280 health. The audit through
`IceWorldCastleGrateFixedNormal` matched 639 checkpoints, 638 exact
transfers and 744 launches. Connor took the Ice Shard, opened the
Ice Lord's lower doors and escaped the castle with 67 health. A
visible click started the Dragon's return crossing. He bypassed
the Griffin and returned through the elevator to Barren, with the
shard and both pipe caps recorded. The audit through
`IceWorldReturnBarrenFixedNormal` matched 649 checkpoints, 648 exact
transfers and 754 launches. See the [Ice World runner](../scripts/m6-iceworld/Invoke-IceWorld.ps1).

In Barren, Connor took a Sacred Water drop and opened Bridge 2
with an Ice Crossbow shot. The chest branch earned the third
Mask piece, but the Henchman defeated Connor after he used the
Water. The linked replay resumed from the earned bridge save to
collect the Fire Gem and healing supplies before the chest encounter.
Connor defeated Ant 14 with visible Ice Crossbow shots and picked up
its Crystal. Shots from the raised bridge met the bridge wall. The
successful southern attack remains a separate check. The linked run
used its Sacred Water and crossed the raised bridge on foot, with
117 health and the Crystal carried. `BarrenFireLavaSprintNormal`
verified 661 checkpoints, 660 exact handoffs and 766 launches.
The replay jumped the solved tiles, picked up a second Crystal and
collected the Fire Gem under the Archon. The cutscene released movement
and camera control. `BarrenFireGemArchonNormal` verified 668 checkpoints,
667 exact handoffs and 773 launches. An independent run of that stage
repeated the result with 117 health.
The replay returned from the Archon, defeated Pyrod 21 and took the
third Mask piece at level 29. Connor used both Crystals while fighting
Barren's Henchman with short War Hammer swings. He collected Sacred
Water, Strength and Invulnerability. The audit through
`BarrenHenchmanDropsNormal` verified 686 checkpoints, 685 matching
transfers and 791 launches. The fight and three visible pickups passed
in a separate run as well.
Connor collected Clarity from the Barren lift, replaced the second
pipe cap and returned to Ice World. The lookout barrels supplied
healing for the castle approach. Those swings and pickups used
camera-to-object test rays. The guard defeat and basin interactions
used visible viewport clicks. The replay froze the basin, took the
Ice Lever and picked up the Rock with 169 health. The audit through
`IceWorldGuardlessRockNormal` matched 715 checkpoints, 714 exact
handoffs and 820 launches.

### Fourth Mask piece and Ice World Henchman on Normal

The linked run recovered the same Rock twice, cracked the ice and
used the Fire Gem. The Flame Sword replaced the War Hammer. The Ice
Lever opened the keep door, and the following reload completed the
fourth Mask chest scene with control restored at 310 health.
The Flame Sword counter defeated the Henchman. Saving after the
lethal blow and reloading his death animation awarded 10,000
experience and removed the actor. The first continuation reached
Yeti 1 and defeated it with logged upper-body crossbow hits.
The audit through that fight matched **755 stages, 754 exact
handoffs and 860 successful launches**. The southwest valley and
rope climb also passed on a branch. Connor reached the cave ledge
with too little health to survive the Dragon's first paired hits.
A later counter reserved the Elixir until the last part of the
Henchman fight and finished at 238 health. From that save, Connor
defeated the Yeti and reached the rope with 128 health. A regular
running jump reached the cave. He healed with his last Crystal
and used a shield, then permanently defeated both heads with three
Flame Sword hits each. The barrier disappeared and he passed it
after a reload. The Snowexit portal, visible Crystal Pyramid
placement and Temple 1 entry passed. The movie decoded 237 pictures
over its 255 intervals. Connor reached Temple 1 alive with all four
pieces at 41 health and 113,408 experience. The audit matched
**759 stages, 758 exact handoffs and 864 launches**. The remaining
link is from this Temple 1 entrance to the existing Temple 2 checks.

### Temple 1 entry and first guard on the linked run

The alternative route used the East Watchtower's Sacred Water and
Strength before the Dragon and reached Temple 1 with 132 health.
Connor jumped over the first spear, broke the entrance pot and used
three Crystals. He took 251 health into the first guard fight and
landed six Flame Sword hits. Waiting for his final swing and the
guard's death animation let him save at 57. The three dropped
Crystals brought him to 207 health. The audit matched **767 stages,
766 save handoffs and 872 viewer launches** from New Game.
The [Temple approach replay](../scripts/m6-temples/README.md#starting-at-the-temple-1-entrance)
independently repeated all three checkpoints from the same earned
entrance. The subsequent checkpoints pass the pillar guard, the second spear
guard and both hall demons. The first demon's death and reward
finished after reloading. The second restored 320 health at level
32. Connor took Marble Tablet 0 with a viewport click along the
west lane. The audit through that save matched **782 stages,
781 exact handoffs and 887 launches**. Connor next earned the Truth Key, opened both sword-room doors
and exchanged Tablet 0 for Tablet 1 when he took the Temple Sword.
He later used the long hallway to defeat the third spear guard
without taking damage. The next load carried through his death,
and three pickups added two Crystals and one shield. The audit
matched **797 stages, 796 handoffs and 902 launches**. The
remaining Temple 1 portion is the west exit and portal.

## Automated regression checks

The Barren controller check reloaded twice. The first load
finished a jump saved in flight. The second kept Connor settled
and preserved the held platform's placement, animation and
activation count. The backward jump and exit returned control.

The viewer suite passed all 251 tests with the GOG data, including
the normally skipped cases. The updated fixtures verify the actual
death request, serialized event deadline, animation bank, tile cue
precision and Lucreto's return to close combat. The original graphics
profile test supplies its legacy menu to the headless fixture.

The bridge hazard test now follows the death entry state, which records
zero health and a death request after lethal damage. The latest core run
with the GOG data passed all 856 checks. This includes the palette
comparison, which now accounts for the pixels painted by the brightness
percentage, as well as the save reminder, Dragon state across reloads
and the Hall of Order lock. The archived Temple
checks also passed across 42 linked saves through Temple Armor and
from the book scene through the last altar placement on the separate
Temple 2 route.

## Daventry and Castle Daventry

| Route | What the recorded checks established | How to locate the evidence |
| --- | --- | --- |
| New Game → Daventry → CastleD | The fresh Normal route reached the hero's coffin and reloaded with one ring. Connor delivered the ring and Candle, solved the waterfall, descended the rope and accepted the cave portal. The CastleD arrival had 60 health and 182 experience. | [Daventry checkpoints](daventry-progression.md#verified-through-the-dead-heros-ring), [waterfall and castle entry](daventry-progression.md#enter-castle-daventry-and-collect-the-ashes). Save labels include `HeroRingReload`, `WaterfallReload`, `EnteredCastle`. |
| CastleD → Daventry | The wall light opened the fireplace passage. The reload retained the open door and one Ashes item. Connor returned with the Ashes and his earlier deliveries recorded. | [Fireplace and return tests](../crates/kq8-viewer/tests/support/castle_interior.rs), `AshesReload` and `ReturnedWithAshes`. |
| Daventry → Dead City | The Wizard consumed the Ashes and granted the Ring of Light. Connor accepted the tomb portal. Dead City consumed the ring. The reload retained the travel flag, defeated Shadow, rope and crossbow at level 6, 60 health and 257 experience. | [Ring and arrival tests](../crates/kq8-viewer/tests/support/wizard_ring.rs), `RingReload` and `DeadCityReload`. |

The December 13 replay began at New Game and resumed from its own saves after test corrections. Across 50 successful viewer launches it wrote 51 live Normal saves with AI on and god mode off. All 20 transfers between stages matched by SHA-256. Local evidence is in `target/m6-normal-early-20261213/` under `verified.csv` and `DeadCityReload.json`. The [earlier first hall test](dead-city-progression.md#repeat-the-automated-route) used a different arrival save.

The replay automates movement, combat, targeting and menu choices.

- The original recordings selected the Wizard directly, then selected two mushrooms, Winddoor and the axe twice by name. The windmill leg saved its log without a separate input list. These six clicks limit what the linked saves prove about ordinary on-screen interaction. The camera-only checks below are separate replays.
- A new approach to the Wizard hit him first at pixel (268,166), ran the conversation and saved with the Magic Map. The windmill approach then selected both mushroom patches and opened the door through visible clicks.
- Waiting until Connor stopped before pressing Page Up made the elevated pickup visible. The click from below at pixel (196,4) was outside reach. From the bale the click at (83,69) succeeded. The windmill integration test also passed the reload and duplicate check. The latter uses a separate direct selection after reload. The [replay procedure](../MODLOG.md#2026-12-13--windmill-and-sylphs-well) starts from the new Wizard save.
- From the same garden supplies, the new Wizard, windmill and west yard approach continued through the tomb. Connor died before using the Crystal when he stopped twice under fire. Removing the second stop let him reach the steps, heal and finish the fight. The ring reloaded at level 5 with 50 health and 62 experience. The local `target/m6-visible-HeroRingReload.csv` audit found ten linked saves and five exact transfers with no direct selections.
- The [new church test](../MODLOG.md#2026-12-13--western-portal-plate-and-church-rope) continued from the same HeroDoor save. It used the center of the viewport for the rope, saved mid-climb, reloaded on the wall, reached the roof and descended inside the church. The candle reloaded with 60 health and 12 experience at level 6. The local audit in `target/m6-verify-visible8.ps1` found 19 linked saves through `CandleReload` and nine exact transfers.
- The urn opened the tomb door. Both rope clicks when leaving the church also used the visible viewport center. The route met the Shadow and reached the Wizard with the ingredients. At `WizardIngredients` the audit verified 28 linked saves and 12 transfers with 53 health and 107 experience.
- On the older route, six rope clicks at the church and waterfall use `--aim-point` without checking screen visibility. Each ray hit nothing clickable. The equipped rope started the climb through the normal click handler.

**Updated Daventry replay.** The corrected route continued from the fountain. On the first attempt Connor stood exposed after reaching the waterfall and died. Saving at the rope and starting the climb promptly worked. The new route pushed the bricks, returned down the rope and reloaded the Ashes. It delivered them and reached Dead City at level 6 with 52 health and 257 experience. All six rope interactions used the visible viewport center. The audit verified 51 linked saves, 21 matching transfers and 50 successful launches without direct object selections or off-screen point inputs. See `target/m6-visible-DeadCityReload.csv`. This replay and the older one arrived with different health. The newer run has since cleared the first hall fight and reloaded with the paddle, level 7, 63 health and 137 experience. That extends its audit to 53 linked saves and 22 transfers.

### Updated route into Dead City

The second run took its own 52-health arrival through the maze. The first route wasted a Crystal before a level-up. Waiting until after the refill restored 90 health at the gate. Four mushrooms brought health to 53 at the corridor. The patrol left 16. The river fight restored health on gaining level 10. The audit through the Sylph's well counted 106 linked saves and 44 exact transfers from New Game plus the separate equipment reload. No named test clicks or point commands appeared in the input records.

The central guard initially moved out of reach and Connor died under fire. Closing the distance and using quick attacks defeated all three guards with 69 health left. Using the four pickups after walking brought him to 89. His reload after the western passage had 73 health, level 11 and 7,512 experience. The graveyard well restored 110. The audit through `HealedGraveyardReload` verified 119 linked checkpoints, 50 exact copies and one separate equipment reload. Both holding and releasing the western plate passed. A thrown rock held it while Connor crossed the portal, reaching level 12 and 1,674 experience. He defeated both archers, crossed the river and returned with the Good Skull and Shield potion. The second route's `SkullReturnedReload` held 63 health and 2,474 experience.

**Updated audit through the return portal.** This newer run contains 146 linked saves and 61 exact transfers from New Game, plus one independent equipment reload. All 146 launches had input records and successful exits. The audit found no direct named clicks, unrestricted aiming points, god mode or disabled enemy AI. Its save differs from the earlier 55-health return, including the combat random state and the placement of the western rock. Each continuation uses its own saves.

The western guard reached the newer route's archers earlier. The `-EarlyShield` option used the earned potion before his first hit. The two archer rewards and guard reward all passed. Connor entered the western lane with 11 health, level 12 and 3,274 experience. The newer audit through `SkeletonClearEarly` reached 152 saves and 67 transfers.

**Scales on the newer route.** Connor brought back the feather and repaired the scales with 7 health left. Solving the puzzle raised him to level 13 with 130 health and 1,250 experience. The audit through `ScalesExit` checked 218 linked saves, 133 matching transfers, one separate equipment reload and 218 successful launches. Every launch had an input record. The return through the portal and the next reload also passed individually.

**Mold and shield on the newer route.** Starting the fight earlier kept
the guard in view. After a hit, the return past the obelisk ended on
update 229. Waiting until 245 before saving let the route continue.
Connor collected the Mold and gave it to the Sylph. The east corridor
detour later left only 3 health. Turning sooner let him return the
rusted shield with 12 health, earn five protection and reload at 130.
The shorter pauses at the exposed bends prevented two late hits.

**Key puzzles.** The newer campaign entered the northeast corridor with
99 health. A visible chest click and a separate pickup earned the
Square Key. He used it to open all four panels and arrived with 12 health.
His first hit defeated the guard. The game generated `NoName126` for the
Round Key. The replay selected it through a visible pixel and left the
room. It verified 24 well clicks and 24 healing events. The DC26 save
has 130 health, 17 protection, 17,250 experience and one Round Key.
The earlier 21-health arrival triggered the whole room on a weaker
first hit. The quick-attack pilot defeated the guard but the other
defenders killed Connor before pickup. That failure remains a concern
for repeatability. Do not combine the branches.

**Door and jail.** The two healing Crystals came from pots. Visible
shots broke the pots, then visible clicks collected the generated
drops. Connor opened all four door panels with the Round Key and gained
2,000 experience. The six jail controls opened cells 01–04 and 24.
One Crystal remained and health was 92.

**Bridge switch.** The older return was fatal. This time Connor used
his second Crystal after the archers hit him and jumped twice on the
way back. The bridge was down, both mechanism states were open and
the active switch flag was clear. Waiting until update 740 left 12
health. The verified save at 650 held 74 health, 17 protection and
19,250 experience. The [combined launcher](../scripts/m6-dead-city/README.md#round-key-door-and-jail)
also repeated DC31–39 and DC48–52 in two consecutive runs from the
same DC26, retaining 74 health. Independent replays can differ in
thumbnail pixels and enemy update timing. Every save copy within a
run must still match its immediate predecessor exactly.

## Dead City from the earlier Daventry replay

The earlier save continued through the first Dead City hall. Local evidence is in `target/m6-normal-early-20261213/dead-city-verified.csv`.

- Both archers fell and Connor collected the paddle. All four pedestals opened the doors.
- The first jump exposed a real failure. Connor's animation reached its end but the tile controller blocked the transition to standing. The resulting state could not be saved. After correcting that transition, the same entry passed the D landing, a save and reload, the remaining E–A–T–H jumps and Death's Key award. A separate reload in mid-jump also reached the start strip after a wrong landing. The original save validation still runs.
- The spike gate consumed the key. The broadsword defeated the two melee guards and the crossbow defeated the retreating archer. `MazeGuardsReload` retained 53 health and level 9.
- Connor collected both mushrooms and reached `NorthCornerReload` with 53 health and 717 experience. He defeated the mace guard with his sword and shot the two retreating archers from the corridor with his crossbow. `NorthJunctionReload` retained all three defeats, 11 health and 1,367 experience.
- `NorthSuppliesReload` restored the equipped mace, 26 health and the crossbow in inventory. The road north bypassed the closed cell gate. `OuterGuardReload` retained the guard's defeat, 26 health and 1,817 experience. Four first-hall mushrooms raised health to 46 in `CorridorSuppliesReload`. The route through this point contains 76 saves from New Game plus one independent equipment reload.
- The [western patrol](dead-city-progression.md#december-13-replay-from-the-fresh-new-game) continued this save using the optional replay clock. The guard stayed wounded across `WesternContact`. The guard died once, and `WesternPatrolReload` retained 15 health, 2,317 experience and both weapons. This extends the route to 79 saves.
- The separate real-time replay in `target/m6-real-patrol-river` started at the same corridor save. It finished the patrol with 12 health. Both the ordinary and faster replays defeated the river Weeper, reached level 10 and reloaded at 100 health with 332 experience.
- Starting with the faster patrol save, `target/m6-fast-river` records the boathouse victory and four Ferryman conversations. The last reload retained level 11, 110 health and 512 experience.
- `target/m6-fast-after-ferry` records the western rock. The first block moved correctly but the test looked for an older log format. The [updated checks](../crates/kq8-viewer/tests/support/dead_city.rs) require an accepted physical push and displacement for each block.
- In `target/m6-fast-sylph1` all four plates came up. The summon awarded 2,000 experience. Three conversations and the last reload retained all four placements and the extra 3,000 experience from the second topic. Connor had 47 health and 6,112 experience at level 11.
- In `target/m6-fast-after-sylph` Connor crossed the southern passage, defeated the Weeper and collected the second rock. The reload retained 35 health and 6,612 experience.
- In `target/m6-fast-well1` the return to the well took 15 visible clicks to restore 110 health. The reload kept health, inventory, placements and quest flags without another heal. Across the route from New Game to this point, the audit verified 106 linked saves and 43 exact transfers, with a separate equipment reload. The six direct selections in the older Daventry recordings still apply to this chain.
- In `target/m6-fast-central` the three central guards fell. The first reload had 8 health and 7,112 experience. Four mushrooms restored 20 health. The guard in the western passage then fell after Connor used the earned Strength item.
- In `target/m6-fast-passage` the graveyard entrance reloaded with 28 health. After 17 drinks the return to the graveyard retained 110. The pressure plate activated the western portal, stepping off disabled it, and both states survived reload. The audit to `WesternPlateReleasedReload` counted 123 linked saves and 51 matching transfers. The older Daventry caveats still apply.
- In `target/m6-fast-rock` one rock landed on the western plate through a visible click. The reload retained the rock and both active portal triggers. The first check had stopped on an obsolete log phrase, despite the successful throw.
- In `target/m6-fast-portal` Connor crossed the western portal, received 4,000 experience once, and reloaded at level 12 with 120 health and 1,674 experience. A distant reload records the plate rock under `pending_inside` while its collider is inactive. The initial assertion checked only `inside`. The updated check requires exactly one occupant across the two lists, the same name, quantity and world placement. A [separate test](../crates/kq8-core/src/item_registration_tests.rs) verifies reactivation after two distant reloads without a duplicate trigger event.
- The western skull chamber archer left Connor at 3 health. On the return to the well one route turned away and a second walked into the well surround. Stopping at the last clear waypoint gave 24 visible hits and a reload at 120 health. The eastern archer then fell and the reload retained 55 health and 2,474 experience.
- In `target/m6-fast-river-cross` Connor jumped onto both blocks and ran and jumped to the north bank. The Good Skull, its shelf replacement and a potion survived the pickup and reload checks. In `target/m6-fast-bank1` he ran and jumped back south, passed the pillar and used the portal. `SkullReturnedReload` retained both items, both archer defeats, the rock on the western plate and the same stats. No first-use reward repeated.

**Audit through the return portal.** The older route from New Game contains 146 linked saves and 60 verified transfers plus one separate equipment reload. The earlier direct selections still limit the evidence for that route. The [40 Dead City stages](../scripts/m6-dead-city/README.md#normal-campaign) ran in sections, each starting with the preceding save. The return portal leads to the central area.

**Eastern plate.** The [central replay](../scripts/m6-dead-city/README.md#central-chamber-and-eastern-plate) continued from that exact save. The well restored 55 to 120 health. Both archers fell. The crossbow hit the raised floor on the way to the next guard, so the route went around the rise and used the collected Shield potion. Connor cleared the guard and three zombies. The stop animation twice carried him off the plate. Slowing down earlier kept him on it through a reload. He stepped off and threw his rock. The next reload retained both portal triggers, the western and eastern rocks, level 12, 46 health and 4,330 experience. The first 25 stages add 25 new saves and 25 matching transfers for 171 saves and 85 transfers. This route still includes the limitations of the older Daventry run.

**Feather and the scales.** Connor healed at the well and made two trips through portal four. Only the first awarded 4,000 experience. Two attempts with slow attacks left the bridge archer alive. Three quick hits defeated him and Connor returned with 28 health and 8,730 experience. He healed, crossed again and exchanged the Good Skull for the fallen feather. The exchange and pickup awarded 4,000 and 1,000 experience separately. Two jumps and a trip through portal nine returned the feather to the central chamber. Moving the rock from plate four to plate three opened the route to the scales. The rock survived a reload and Connor reached the scales with 74 health and 17,730 experience.

**Scales solved and reloaded.** The click on the right dish hit it first through gameplay pixel (371, 194). The feather went on the right and Connor stood on the left. The scene released control at update 735, the heart started beating, all five terrain changes finished and one Mold appeared. The save during the exit restored the scripted walk. It finished at (76,890, 92,402) with the camera following Connor, one Mold still in the world and no duplicate experience. The three scales objects retained collision type 1 and the heart retained 33 through both reloads. `ScalesReturn` is level 13 with 130 health and 1,250 experience. The [73 central stages](../scripts/m6-dead-city/README.md#feather-and-scales) bring the older run to 219 linked saves and 133 exact transfers. The separate equipment check remains excluded. All 73 input sequences were checked against the runner, including the rock resolved from the live save.

**Mold recovery.** After the return, Connor picked up the rock on plate three and threw it back onto plate four. The original recording of the next uphill walk was missing. A new ten-point walk reached (139,523, 94,083) using the preceding earned save. The ridge guard awarded 500 experience. The Mold pickup awarded 6,000 more. All three visible mushroom pickups and uses worked. Connor left the ridge approach with 52 health. The first timed save was too early for the last westward waypoint, so the corrected replay waits for the walk to finish.

**Mold delivered.** A long pause on the ridge and a blocked path north both proved fatal. Saving on arrival and passing west of the pillar worked. The well restored 24 to 130 health with 22 visible drinks. Connor offered the first Mask piece, kept both items, then offered the Mold. The Sylph consumed it, changed her quest flags and returned control. No spell was awarded early. The [Mold replay](../scripts/m6-dead-city/README.md#bring-the-mold-to-the-sylph) ended at level 13 and 7,750 experience. An audit from the older skull return through `PostMoldSylph2` passed 101 stages, bringing that route to 247 linked saves and 161 exact transfers from New Game. This does not establish an uninterrupted run to the ending.

**River exchange.** After the Mold delivery Connor clicked the fallen warrior, entered first person and picked up the Broken Shield. His first route pushed a crate instead of going past it. A detour and shorter stops under fire worked. The river click hit the intended target first through pixel (27, 206) on update 105. The inventory recorded one Rusted Broken Shield in place of the original on update 175. The reward was 2,000 experience. The initial return reached the west bank with 16 health. The first route back through the southern ridge was fatal.

**Shield returned.** Two running jumps past the earlier archers let Connor reach the bank with 77 health. The direct return still failed when a guard blocked the turn. Jumping west before the turn and moving on as soon as Connor arrived at the ridge let him return with 13 health. The Sylph consumed the rusted shield, raised protection from 12 to 17 and awarded 5,000 experience. The [return replay](../scripts/m6-dead-city/README.md#return-the-shield-and-check-the-spell) verified 24 visible drinks at the well and a reload with 130 health, 14,750 experience and the spell still active.

**Key corridor.** The earlier campaign reached `SquareKeyNorthEast` with 87 health, the four panels closed and no keys. A new audit compared all 130 central stages with the recorded inputs, logs and preceding saves. Including the earlier Daventry checks, that route covers 276 linked saves and 190 matching transfers. The original Daventry input gaps still apply to this count. The newer campaign has its own audit above.

The [secondary tile tests](../crates/kq8-viewer/tests/secondary_tile_controllers.rs) use prepared saves. Both passed after the fix for death during a Swamp puzzle. They cover a Barren jump and exit and a Swamp jump, rock and lethal hit after reload. They do not extend the New Game route.

To reproduce the route, set `KQ8_GAME_DIR` to the GOG directory and leave all optional checkpoint inputs unset.

```powershell
cargo test --locked --release -p kq8-viewer --test daventry_cottage_shield wizard_ring::ring_opens_dead_city_and_arrival_survives_reload -- --ignored --exact --test-threads=1
```

The separate [cottage and CastleD round trip](../crates/kq8-viewer/tests/cottage_journey.rs) checks five mushrooms collected, one consumed, four restored, an open door and a working chest after reload. It uses diagnostic travel. [Optional Daventry branches](daventry-progression.md#other-daventry-branches), including the Lake Sword and Keep Key, need their own evidence.

## Dead City through the first Ice World return

Each folder below is under `target/`. Read `slots/slot-2.json` unless another slot is specified. The [status history](../STATUS.md) records the attempts and failure cases.

| Route | Quest and destination checks | Local evidence and limits |
| --- | --- | --- |
| Dead City → Swamp | The [maze and portal route](dead-city-progression.md), skull, Feather, Scales and Sylph's shield spell preceded the Skeleton King and drawbridge. The Swamp reload retained the completed Scales, Ferryman stage 4, lowered bridge, Hammer, King Sword and Piece 1. | Sylph's spell save at `kq8-artifacts/earned-deadcity-sylph-rusted/slots/slot-1.json` records 49 health, AI on, god mode off. Later fights used invulnerability and some interactions used named clicks. `m6-swamp-arrival-reload` has god mode on. |
| Swamp → Gnome | The Witch's gate opened, the chest awarded Piece 2, both pull chains fired and Connor returned across the tiles with the Golden Ladle. The kettle cleared the poison. The Gnome arrival retained both chain flags, `gateOpen=1` and `poisonOff=1`. | `m6-swamp-return-east-save` and `m6-swamp-to-gnome-accept` retain god mode. The [Prophet Tree departure](behaviour/QUESTIONS.md#rust-follow-up-to-q222-q228-and-q230-2026-12-13) was checked separately. |
| Gnome → Barren | The linked Normal run earned the Black Diamond and Crystal Pyramid, gave the Lodestone to Sage and used the Magic Map to travel to Barren. | `m6-normal-barren-arrival-reload/BarrenArrivalReloadNormal` has Sage stage 2, the earlier quest flags and 220 health. |
| Barren → Ice World | The prime tiles and Stone of Order led to the shaft and Pike purchase. The drawn Pike defeated the Basilisk. The Rock Key route and both capped pipes enabled the elevator. The arrival retains `boughtpike`, `Basilisk::Dead=1` and both cap flags. | `m6-barren-gong/22-north-exit-fixed` has god mode on. `m6-barren-gong/223-iceworld-arrival-save/slots/slot-72.json` has AI off. Entering the Basilisk encounter empty-handed led to death even with the Pike in inventory. |
| Ice World → Barren | After Gryphking's rescue and the Ice Shard scene, the remaining guard encounter yielded the Ice Crossbow. Connor took it back through the elevator. | `m6-iceworld/344-barren-fire-trip-reload/slots/slot-160.json` and `m6-iceworld/354-barren-bridge3-east-bank` have AI off. |

**Earlier Dead City replay.** This branch starts from `m6-squarekey-north-east`, before the failed chest approach. Each numbered folder below has the prefix `m6-light-`. It uses Normal combat with AI enabled and no invulnerability. The [eight-stage runner](../scripts/m6-dead-city/README.md) also passed as one fresh invocation in `target/dc-replay1`.

- DC05/16 reached the chest and sprinted away from the guards with one Square Key and 40 health. The chest and key were the first hits at screen pixels (152,286) and (127,354).
- DC18/19 reached the fight room with 32 health. The normal quest strip selected the key. The click at (353,90) hit `doornw3a`, consumed the key, opened all four panels and awarded 2,000 experience.
- DC20/24 defeated Skfight1, collected the dropped Round Key at (485,392) and entered the southern maze. DC25 continued west with all 32 health. The direct route west in DC21 attracted three archers and cost 15 health before reaching the corner.

- DC26 reached the east side of the Sylph's well at (75422,101293) and recovered to 130/130 with 20 clicks. The Round Key was still in inventory.
- The local continuation DC31–36 collected two healing Crystals and crossed the western pillar corridor. Two ranged shots in DC31 used automated camera rays without checking the gameplay viewport. The pickups were visible.
- DC39 used the Round Key on the near panel (`doornw2d`). All four panels opened. DC46 walked through and used all four A switches, then `MSwitch2` and `CSwitch4`. Each was the first hit through a gameplay pixel. Cells 01–04 and 24 opened. Connor reached the east corridor with 18 health while under a Weeper drain. This is evidence for the switches only.

The local PowerShell 7 check `& ./target/m6-validate-dead-city.ps1` verifies 16 linked saves through DC46, saved health, quest evidence and allowed input switches against `m6-square-verified.txt`. A separate branch from DC39 via DC48 and DC52 reached the east switch, opening the bridge gate. The gate finished opening at update 6 of DC53 after a reload. An archer killed Connor at update 29. The newer route above now survives the return.

**Replay gap.** Continue past the linked crypt sequence and verify
the remaining Barren and Ice World quests through Temple 1 on Normal.

## Barren return through Temple 2 entry

The following checkpoints are under `target/m6-barren-chest/`. The number at the start of each folder identifies a run. The numbers skip failed attempts, alternative branches and diagnostic checks.

| Route | Verified state | Checkpoint folders |
| --- | --- | --- |
| Barren → Ice World | Connor opened bridge 2, retrieved the War Hammer and defeated the chest Henchman. Piece 3 and the Fire Gem survived the Archon scene. After returning to Ice World, he went back for Clarity, replaced the pipe cap and used the elevator again. | `782-bridge2-open-save`, `813-piece3-henchman-victory`, `913-earned-fire-gem-save`, `952-iceworld-return-save`, `1092-clarity-iceworld-return` |
| Ice World → Snowexit | Three Rock impacts and the Fire Gem opened the pond for the Flame Sword. The Ice Lever and chest yielded Piece 4. Connor defeated the Henchman and both Dragon heads. He crossed the cave portal carrying all four pieces and the Crystal Pyramid at 136 health. | `1195-supplied-flame-sword-earned`, `1220-earned-ice-henchman-two-water`, `1254-earned-snowexit-accept` |
| Snowexit → Temple 1 | Placing the Crystal Pyramid and accepting the Archon's portal led through the movie and Temple 1 entrance scene. The save retains all four pieces, 290 health and no carried Pyramid. | `1257-earned-temple-entry` |
| Temple 1 → Temple 2 | The Temple Sword script exchanged Marble Tablet 0 for Tablet 1. Both exit leaves opened. The Temple 2 save has 300 health, two Elixirs, the sword, Tablet 1 and all four pieces. | `1476-temple-tablet0-earned`, `1490-temple-sword-earned-attempt`, `1586-temple2-two-elixirs-entry-earned` |

**Save continuity.** Starting at run 1586, match the SHA-256 of each run's `slots/slot-1.json` against earlier `slots/slot-2.json` files and follow the matching predecessor back to 782. All 256 linked output saves recorded positive health, Normal combat, AI on and god mode off. The input to 782 matches the AI-disabled output of run 354 above. These checks describe saved state. They cannot establish every input used between saves.

**Temple 1 access gap.** Run 1490 used a direct test click on the sword at update 727. Both door pairs were still closed in runs 1490 and 1586. A camera click from outside hits `door01a` first. The sword exchange and Temple 2 entry are useful test checkpoints, but they do not establish a legitimate route to the sword.

**Verified path to the sword.** A separate replay from 1476 used three Crystals and an Elixir, showed Tablet 0 to the Archon and kept it. In `target/m6-archon-first/Truth5` both `door02` panels opened and control returned. `Cross6` reloaded and passed through with 290 health. In `Key10` Connor crossed the bridge and took the Truth Key for 50,000 experience. `Unlock13` used it on `door01a` and both panels opened. `Sword14` reloaded, passed between the panels and hit the sword first with a visible click. The exchange completed at update 315 with 300 health, Tablet 1 and one Elixir. `Exit15` reloaded and returned through the open doors.

**Corrected Temple 2 arrival.** From `Approach4` a second route saved the Elixir for later and gained full health when the Truth Key reward raised Connor to level 30. It repeated the sword pickup, defeated Hench4, used Tablet 1 on the exit door and reached `target/m6-archon-first/Reserve/Entry27`. This save matches the earlier entry position, heading, health, equipment and two Elixirs. It has 55,000 more experience and four additional object IDs. The later Temple replay below originally used run 1586.

## Linked Temple 2 entry and book reload

Tablet 1 opened both Temple 1 exit doors, and a normal potion
pickup added the second Elixir. Connor entered Temple 2 with the
Temple Sword, Tablet 1, four Mask pieces and 330 health. The portal
handoff also passed on a repeat. The exact entrance save provided
the starting item number for subsequent scripted pickups.

On this same lineage the replay defeated the hall guards, opened
the Hall of Light, pushed the book into the light and collected the
Light Key. Connor regained control at 340 health. A fresh load kept
the key and the completed book. The audit through `Return40` matched
**824 stages, 823 exact handoffs and 929 launches**. The earlier
independent Temple 2 to ending checks remain below.

The same replay used the Light Key on both armor-room doors and
took the Temple Armor. Defeating the west spear guard raised
Connor to level 35. Tablet 2 opened the exit, and the next save
reloaded into Temple 3 at 294 health. The Hall of Order replay
made all 17 accepted pushes across three reloads. Connor collected
the Order Key, reloaded and left through the south entrance. The
audit through `Back66` matched **842 stages, 841 handoffs and
947 launches** on the same Normal run.

## Temples 2 and 3

**Corrected entry replay.** The [Hall of Truth runner](../scripts/m6-temples/README.md#starting-in-temple-1) covers 22 linked saves from Tablet 0 to Entry27. The next 20 stages in the Temple 2 runner use `-TruthRoute`. The local PowerShell 7 check `& ./target/m6-check-truth-bridge.ps1 -EndCheckpoint Armor50` verified all 42 links, inputs, logs and outcomes. The replay includes retries from its own checkpoints.

- One save interrupted a defeated guard's death movement. The next load finished it and granted the experience once.
- Connor finished the book scene and collected one Light Key with 320 health. After the next fight, he picked up and used three Crystals, bringing his health from 22 to 172.
- He opened the armor room and earned Temple Armor and Tablet 2 at 84 health. A guard killed him on the way west. The later stages below use the separate Temple 2 archive.

**Original Temple 2 archive.** Each leg loads the prior output in a fresh viewer process through the
game menu. The route starts with the Temple 2 entry from run 1586.
The first legs are in `target/m6-temple2-order-20261213/`. The
remaining directory names and hashes are in the local file
`target/m6-return-verified.txt`. To check the retained evidence run
`./target/m6-check-campaign.ps1` in PowerShell 7.

| Route | What the recorded checks established | Checkpoints |
| --- | --- | --- |
| Temple 2 → Hall of Light | Connor survived the guards, spoke to the Archon and pushed the book into the light. The scene finished and he collected one Light Key at 250 health. The key and completed book survived a reload. | `37Archon`, `39TurnPush`, `Return40` |
| Hall of Light → Temple 3 | He used the key, received the Temple Armor and exchanged Tablet 1 for Tablet 2. The tablet opened both exit panels. He crossed the portal with four Mask pieces. | `Armor50`, `Tablet54`, `Portal55` |
| Hall of Order | The Archon opened the south entrance. Seventeen successful pushes solved the board across reloads after pushes 6, 11 and 15. Connor collected the Order Key, reloaded and walked out through the entrance. | `Order58`, `Tiles59`, `Tiles61`, `Center64`, `OrderKey65`, `Back66` |
| Temple 3 east wing → Temple 2 | He defeated the hammer guard, used the Order Key and got the Grail and Tablet 3. That tablet opened both portal doors. The west portal took him back to Temple 2 with 340 health, six Elixirs, three Shields and the solved board intact. | `Duel77`, `Grail80`, `Unlock88`, `Revisit92` |
| Temple 2 revisit → gold chest | Connor used the torch near the exit to open the two distant doors, crossed the Mask room trigger and received the fifth piece at update 383. The full armored scene handed back control at 634. After reloading he defeated both new guards and collected their drops. | `Torch97`, `Dash100`, `Vault102`, `Duel103`, `Loot104` |

The book regression repeated `39TurnPush` and `Return40` from the
same earned Archon save. Both passed without manual input. The reload
used a byte-for-byte copy of the book checkpoint and retained one
Light Key at 250 health. Local evidence is in
`target/book-regression-dbbd698d0133426a9c00f71ef34648f2/`.

The Temple 3 exit is independent of the fifth piece. The Archon in
Temple 4 explicitly checks for it along with the Grail, Temple Armor
and Temple Sword. The fifth piece comes from the gold chest sequence
in Temple 2. A player who missed it can return using the west portal.

## Temple 4 and the ending

In the New Game continuation, the final placement and approach
are in `target/m6-linked-temples-to-ending-13/Altar116`. The final
battle, film and credits logs are in
`target/m6-linked-temples-to-ending-15/Ending/kq8-artifacts/logs/`.
The final input SHA-256 is
`275A402F7B1CAAB690F98EA88E6D08BCF6AB5084CD6B0874B8ADC5342841BB24`.
The two backward staggers happened at updates 87 and 219, and the
vortex caught Lucreto at 221. Connor had 126 health after the last
hit. Both the score and return to Main were asserted by the runner.

The [Temple replay](../scripts/m6-temples/README.md) covers 69 saves
in the older Temple 2 archive and 71 saves in the New Game continuation.
Its optional ending check starts with the final save. All 69 archived stages
passed the checks for matching inputs, live Normal saves, puzzle moves
and quest outcomes. This was a sequence of automated legs with retries.
The full 69-stage replay in one invocation is **not tested**.

| Checkpoint | What happened |
| --- | --- |
| `Again106` → `Portal108` | The west portal returned Connor to Temple 3 with all five pieces. The open exit led to Temple 4 with 278 health, four Elixirs and three Shields. |
| `Archon109` | The Archon found Piece 5, the Grail, Temple Armor and Temple Sword. He admitted Connor to the altar. The introduction ended with 108 health. |
| `Altar110` → `Altar112` | The first three placements consumed pieces 1, 2 and 5 in order. All three copies of Lucreto fell. Connor reached level 36 with 360 health, one Elixir and one Shield. |
| `Altar113` → `Altar116` | The final two placements consumed pieces 4 and 3. The fifth scene released control at update 471. Connor used a Shield, ran around the east side of the altar and saved within sword reach at 183 health. |
| `End118` | The input SHA-256 matches the output of Altar116. Connor used his last Elixir at update 80. Two backward staggers moved Lucreto into the vortex at 160. The final film decoded all 774 pictures. All 25 credits cards appeared and the program returned to Main. Level 36 and 32,601 experience gave the expected score of 3,346,431. |

The first unprotected approach ended in death. A repeat using the same altar save also passed the final fight, all
774 movie frames, 25 credit cards and return to Main. A failed attempt
with that same save died at update 140 after taking a heavier hit than
in the passing run. The ending runner now stops on a logged death.
The passing replay is in `target/ending-with-stop-f438ebfecd7f420bbc42d151cc3fdcbc/`.
An earlier attempt from
Altar116 used the Elixir immediately and also ended in death. Neither
failed attempt was linked into the route. The successful fight used
the camera targeting path and normal damage. The separate controlled
test in [live_lucreto_finale.rs](../crates/kq8-viewer/tests/live_lucreto_finale.rs)
starts from a scripted setup and has a different expected score.
Playback on an audible device is **not tested**.
