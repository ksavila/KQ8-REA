//! Stateful doors, chests and scripted character movements retained when leaving or saving a world.
//! A chest remembers the actual item made on its first click. An empty
//! chest and a door that finished opening must stay in those states.
//! See world-change.md rules 12 and 15, and chests.md rules 7–9.

use crate::active::{ActiveChest, ActiveDoor, WorldState};
use crate::chest::ChestState;
use crate::character::checkpoint::SpecialActor;
use crate::collide::Placement;
use crate::door::DoorState;
use crate::item::{ItemObject, Items};
use crate::named_anim::NamedAnimPlayer;
use kq8_data::objects::TransitionLine;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KeptInteractions {
    doors: BTreeMap<String, KeptDoor>,
    chests: BTreeMap<String, KeptChest>,
    /// Script changes to a placed object's visible and collidable state.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    visibility: BTreeMap<String, bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    special_actors: BTreeMap<String, SpecialActor>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    object_stats: BTreeMap<String, ObjectCombat>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    animations: BTreeMap<String, OrdinaryAnimation>,
    /// The original object's always-active on-fire group bit (Q206).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on_fire: Option<BTreeSet<String>>,
    #[serde(default)]
    swamp_tiles: BTreeMap<String,crate::tile_objects::SwampTile>,
    #[serde(default)]
    lava_tiles: BTreeMap<String,KeptLava>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    push_tiles: Option<crate::push_tile::PushTiles>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    building_types: BTreeMap<String, u32>,
    /// Script changes to ordinary object click/collision bits, such as
    /// Barren's tradepost clock while Connor stands in its trigger.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    object_types: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    clickable_types: BTreeMap<String, u32>,
}

#[cfg(test)]
mod object_type_tests {
    use super::*;
    use crate::active::{Active, Clickable};

    fn world() -> Active {
        let clock = Clickable::plain("tradclck", "KQObject", [-4200.0, -100.0, -210.0],
            [4200.0, 150.0, 1500.0], Placement::at([143409.0, 131081.0, 2169.0]), 0x21);
        Active::new(Default::default(), vec![], vec![clock], ["tradclck".into()],
            Vec::<(String, Vec<u8>)>::new())
    }

    #[test]
    fn tradepost_clock_click_bit_survives_save_and_legacy_slot_keeps_default() {
        let mut a = world();
        a.console_command("KQObject::collisionType tradclck -32", "tw_trap3.cs On");
        assert_eq!(a.world.collision_type_of("tradclck"), Some(0x01));
        let saved: KeptInteractions = serde_json::from_slice(
            &serde_json::to_vec(&KeptInteractions::take(&a.world)).unwrap()).unwrap();
        assert!(saved.valid_object_types());
        let mut restored = world();
        saved.restore_object_types(&mut restored.world);
        assert_eq!(restored.world.collision_type_of("tradclck"), Some(0x01));
        let legacy: KeptInteractions = serde_json::from_str("{\"doors\":{},\"chests\":{}}").unwrap();
        let mut old = world();
        legacy.restore_object_types(&mut old.world);
        assert_eq!(old.world.collision_type_of("tradclck"), Some(0x21));
        let mut invalid = saved;
        invalid.clickable_types.insert("bad\nname".into(), 1);
        assert!(!invalid.valid_object_types());
    }
}

#[derive(Debug,Clone,Serialize,Deserialize)]
struct KeptLava {tile:crate::tile_objects::LavaTile,animation:Playback,hidden:bool}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OrdinaryAnimation {
    animation: Playback,
    delete_when_done: bool,
}

#[cfg(test)]
mod object_stats_tests {
    use super::*;
    use crate::{active::Active, fight::HitKind, stats::Stats};
    fn world() -> Active {
        let mut a = Active::new(Default::default(), vec![], vec![], ["door".into(), "scenery".into(), "removed".into()], Vec::<(String, Vec<u8>)>::new());
        a.world.persistent_stat_objects.extend(["door".into(), "removed".into()]);
        a.set_stats("door", Stats([17, 2, 3, 4, 5]));
        a.set_stats("scenery", Stats([999, 0, 0, 0, 0]));
        a.set_stats("removed", Stats([-1, 0, 0, 0, 0]));
        a.console_command("deleteObject removed", "test");
        a
    }
    #[test]
    fn object_stats_json_restores_only_live_persistent_targets_and_keeps_history() {
        let mut a = world();
        a.world.object_hit_kinds.insert("door".into(), HitKind::Fire);
        let saved = KeptInteractions::take(&a.world);
        assert_eq!(saved.object_stats.len(), 1);
        assert!(saved.valid_object_stats());
        let saved: KeptInteractions = serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        let mut b = world();
        b.set_stats("door", Stats([10000, 0, 0, 0, 0]));
        b.set_stats("scenery", Stats([123, 0, 0, 0, 0]));
        saved.restore_object_stats(&mut b.world);
        assert_eq!(b.world.stats["door"], Stats([17, 2, 3, 4, 5]));
        assert_eq!(b.world.stats["scenery"].0[0], 123);
        assert_eq!(b.world.object_hit_kinds["door"], HitKind::Fire);
        let again = KeptInteractions::take(&b.world);
        assert_eq!(again.object_stats["door"].last_hit, Some(HitKind::Fire));
        b.world.persistent_stat_objects.remove("door");
        b.set_stats("door", Stats([888, 0, 0, 0, 0]));
        saved.restore_object_stats(&mut b.world);
        assert_eq!(b.world.stats["door"].0[0], 888, "permanent scenery must keep its fresh default");
    }
    #[test]
    fn old_object_stats_records_leave_defaults_and_invalid_names_fail_validation() {
        let old: KeptInteractions = serde_json::from_str("{\"doors\":{},\"chests\":{}}").unwrap();
        let mut a = world(); old.restore_object_stats(&mut a.world);
        assert_eq!(a.world.stats["door"].0[0], 17);
        let mut invalid = KeptInteractions::default();
        invalid.object_stats.insert("Door\n".into(), ObjectCombat { stats: Stats::default(), last_hit: None });
        assert!(!invalid.valid_object_stats());
    }

    #[test]
    fn script_visibility_survives_a_save_and_older_turned_bridge_slots_recover() {
        let mut a = world();
        a.world.plain_hidden.insert("door".into(), true);
        let saved: KeptInteractions = serde_json::from_slice(
            &serde_json::to_vec(&KeptInteractions::take(&a.world)).unwrap()
        ).unwrap();
        let mut b = world();
        assert!(!saved.restore_visibility(&mut b.world, false));
        assert!(b.world.hidden_now("door", false));
        assert!(KeptInteractions::take(&b.world).valid_visibility());

        let old: KeptInteractions = serde_json::from_str("{\"doors\":{},\"chests\":{}}").unwrap();
        let names = ["rotbrdg", "rbridge1", "rbridge2", "rbridge3", "rbridge7", "rbridge8",
            "obridge1", "obridge2", "obridge3", "obridge7", "obridge8"];
        let mut bridge = Active::new(Default::default(), vec![], vec![], names.map(str::to_owned), Vec::<(String, Vec<u8>)>::new());
        assert!(old.restore_visibility(&mut bridge.world, true));
        assert!(bridge.world.hidden_now("rotbrdg", false));
        assert!(bridge.world.hidden_now("rbridge1", false));
        assert!(!bridge.world.hidden_now("obridge1", true));
        assert!(!bridge.world.hidden_now("obridge2", true));
        assert!(!old.restore_visibility(&mut bridge.world, false));
    }

    #[test]
    fn ordinary_playback_filters_permanent_and_deleted_actors_and_validates_clock() {
        let mut a = world();
        for name in ["door", "scenery", "removed"] {
            a.add_anims([crate::active::AnimObject { player: crate::named_anim::tests::still_then_open(name),
                script: None, gone: name == "removed", character: None, translucency: None }]);
        }
        let mut saved = KeptInteractions::take(&a.world);
        assert_eq!(saved.animations.keys().map(String::as_str).collect::<Vec<_>>(), ["door"]);
        assert!(saved.valid_animations());
        saved.animations.get_mut("door").unwrap().animation.phase = 2.0;
        assert!(!saved.valid_animations());
        let old: KeptInteractions = serde_json::from_str("{\"doors\":{},\"chests\":{}}").unwrap();
        assert!(old.animations.is_empty() && old.valid_animations());
        a.world.anims[0].player.phase = 0.25;
        old.restore_animations(&mut a.world);
        assert_eq!(a.world.anims[0].player.phase, 0.25, "absent legacy state must keep the loaded defaults");
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ObjectCombat {
    stats: crate::stats::Stats,
    last_hit: Option<crate::fight::HitKind>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KeptDoor {
    state: DoorState,
    animation: Playback,
    collision_type: u32,
    collision_mask: u32,
    do_not_point_at: bool,
    script: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KeptChest {
    state: ChestState,
    animation: Playback,
    remembered: Option<String>,
    /// The loose item a chest already put out but Connor has yet to take.
    loot: Option<ItemObject>,
    collision_type: u32,
    collision_mask: u32,
    hidden: bool,
    do_not_point_at: bool,
    script: Option<String>,
}

/// Retain the clock and movement choice, without copying a model or
/// its animation data into the saved game.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Playback {
    movement: String,
    #[serde(default)]
    active_list: Option<String>,
    requested: String,
    phase: f32,
    waiting: Option<String>,
    playing: bool,
    paused: bool,
    cut_short: bool,
    started: bool,
    placement: Placement,
    random_speed: Option<f32>,
    chosen: Option<TransitionLine>,
    in_transition: Option<TransitionLine>,
}

impl Playback {
    pub(crate) fn valid(&self) -> bool {
        (0.0..=1.0).contains(&self.phase)
            && self.placement.position.iter().chain(self.placement.rotation.iter().flatten()).all(|v| v.is_finite())
            && self.random_speed.is_none_or(f32::is_finite)
    }
    pub(crate) fn take(p: &NamedAnimPlayer) -> Self {
        Self {
            movement: p.movement().map(|m| m.name.clone()).unwrap_or_default(),
            active_list: p.active_list_name().map(str::to_owned),
            requested: p.current_name.clone(),
            phase: p.phase,
            waiting: p.waiting.clone(),
            playing: p.playing,
            paused: p.paused,
            cut_short: p.cut_short,
            started: p.started_this_update,
            placement: p.base,
            random_speed: p.random_speed,
            chosen: p.chosen.clone(),
            in_transition: p.in_transition.clone(),
        }
    }
    pub(crate) fn restore(&self, p: &mut NamedAnimPlayer) {
        if let Some(list) = &self.active_list { p.restore_active_list(list); }
        p.current = p
            .movements
            .iter()
            .position(|m| m.name.eq_ignore_ascii_case(&self.movement))
            .unwrap_or(0);
        p.current_name.clone_from(&self.requested);
        p.phase = self.phase;
        p.waiting.clone_from(&self.waiting);
        p.playing = self.playing;
        p.paused = self.paused;
        p.cut_short = self.cut_short;
        p.started_this_update = self.started;
        p.base = self.placement;
        p.random_speed = self.random_speed;
        p.chosen.clone_from(&self.chosen);
        p.in_transition.clone_from(&self.in_transition);
    }
}

#[cfg(test)]
mod playback_list_tests {
    use super::*;
    use crate::named_anim::tests::movement;

    fn player() -> NamedAnimPlayer {
        let mut p = NamedAnimPlayer::new("Weirdling", vec![
            movement("stop", 0., 1., true, true, vec![]),
            movement("pike0", 0., 1., false, false, vec![]),
            movement("pike4", 0., 1., false, false, vec![]),
        ], 0, Placement::at([0.; 3]));
        p.set_lists("weird.anm", [("pikeanim.anm".into(), 1..3)].into());
        p
    }

    #[test]
    fn saved_special_motion_restores_its_animation_bank() {
        let mut played = player();
        assert!(played.request_list("pikeanim.anm"));
        played.start("pike0");
        played.phase = 0.4;
        let saved: Playback = serde_json::from_slice(&serde_json::to_vec(&Playback::take(&played)).unwrap()).unwrap();
        let mut loaded = player();
        saved.restore(&mut loaded);
        assert_eq!((loaded.active_list_name(), loaded.current, loaded.phase), (Some("pikeanim.anm"), 1, 0.4));
        assert_eq!(loaded.start("pike4").index, 2);
    }
}

#[cfg(test)]
mod push_tile_tests {
    use super::*;
    use crate::active::Active;
    use crate::push_tile::{Direction, PushTiles, TILE_NAMES};

    #[test]
    fn hall_of_order_cells_survive_checkpoint_roundtrip() {
        let initial = [21, 32, 31, 12, 11, 23, 33, 13, 22];
        let tiles = PushTiles::from_entries(TILE_NAMES.into_iter().zip(initial)
            .map(|(name, cell)| (name.into(), cell))).unwrap();
        let mut world = Active::new(Default::default(), vec![], vec![], [],
            Vec::<(String, Vec<u8>)>::new());
        world.world.push_tiles = Some(tiles.clone());
        world.world.push_tiles.as_mut().unwrap().push("order01", Direction::Right);
        let saved: KeptInteractions = serde_json::from_slice(
            &serde_json::to_vec(&KeptInteractions::take(&world.world)).unwrap()).unwrap();
        assert!(saved.valid_animations());
        let mut restored = Active::new(Default::default(), vec![], vec![], [],
            Vec::<(String, Vec<u8>)>::new());
        restored.world.push_tiles = Some(tiles);
        saved.restore_animations(&mut restored.world);
        assert_eq!(restored.world.push_tiles.unwrap().cells["order01"], 22);
    }

    #[test]
    fn hall_of_order_locks_on_the_winning_push_and_survives_two_saves() {
        fn fresh() -> Active {
            let almost = [11, 12, 13, 20, 21, 22, 31, 32, 33];
            let mut a = Active::new(Default::default(), vec![], vec![], [],
                Vec::<(String, Vec<u8>)>::new());
            a.world.push_tiles = Some(PushTiles::from_entries(TILE_NAMES.into_iter()
                .zip(almost).map(|(name, cell)| (name.into(), cell))).unwrap());
            a.add_anims(TILE_NAMES.into_iter().zip(almost).map(|(name, cell)| {
                use crate::named_anim::tests::movement;
                let stop = movement("stop", 0., 0., true, true, vec![]);
                let mut right = movement("right", 0., 1., false, true, vec![]);
                for step in right.frame_steps.iter_mut().skip(1) { step.p[0] = 52.; }
                let base = Placement::at(PushTiles::cell_center(cell).unwrap());
                crate::active::AnimObject {
                    player: NamedAnimPlayer::new(name, vec![stop, right], 0, base),
                    script: None, gone: false, character: None, translucency: None,
                }
            }));
            a
        }
        let mut active = fresh();
        assert!(active.push_call_at("order04", [-1.0, 0.0]));
        let cue = active.world.queue.take_due(0.0).unwrap();
        assert_eq!(cue.target, "door03a");
        assert_eq!(cue.kind, "KQCueEvent");
        assert_eq!(cue.data, ["1", "0"]);
        // An interrupted slide must keep its physical position, even
        // though the puzzle already knows the destination cells.
        for _ in 0..7 { active.update(); }
        let midway = active.world.anims[3].player.placement().position;
        assert!(midway[0] > 98_440. && midway[0] < 99_220.);
        active.world.requests.clear();
        for attempt in 0..=2 {
            if attempt > 0 {
                let bytes = serde_json::to_vec(&KeptInteractions::take(&active.world)).unwrap();
                let saved: KeptInteractions = serde_json::from_slice(&bytes).unwrap();
                assert!(saved.valid_animations());
                active = fresh();
                saved.restore_animations(&mut active.world);
            }
            // Reproduce the recorded post-key push on the bottom row.
            assert!(!active.push_call_at("order09", [1.0, 0.0]));
            let tiles = active.world.push_tiles.as_ref().unwrap();
            assert!(tiles.solved && tiles.is_solved());
            assert_eq!(active.world.anims[3].player.placement().position, midway);
            assert!(active.world.queue.is_empty(), "the door must not toggle twice");
            assert!(active.world.requests.is_empty(), "no further Connor push animation");
        }
        for _ in 0..20 { active.update(); }
        for (anim, cell) in active.world.anims.iter().zip(crate::push_tile::SOLVED_CELLS) {
            assert_eq!(anim.player.movement_name(), "stop");
            assert_eq!(anim.player.placement().position, PushTiles::cell_center(cell).unwrap());
        }
    }
}

impl KeptInteractions {
    pub fn valid_visibility(&self) -> bool {
        self.visibility.len() <= 16384 && self.visibility.keys().all(|name| {
            !name.is_empty() && name.len() <= 1024 && name == &name.to_ascii_lowercase()
                && !name.chars().any(char::is_control)
        })
    }

    /// Restore script visibility before the first distance and collision pass.
    /// Older Gnome slots lack this field; their turned bridge still needs the
    /// exact parts shown by rotbrdg.cs's Open branch.
    pub fn restore_visibility(&self, w: &mut WorldState, legacy_gnome_open: bool) -> bool {
        let mut apply = |name: &str, hidden: bool| {
            let key = name.to_ascii_lowercase();
            if !w.known.contains(&key) || w.is_deleted(&key) { return; }
            if let Some(index) = w.object_index(&key) { w.objects[index].hidden = hidden; }
            w.plain_hidden.insert(key, hidden);
        };
        for (name, &hidden) in &self.visibility { apply(name, hidden); }
        let legacy = legacy_gnome_open && !self.visibility.contains_key("obridge1");
        if legacy {
            for name in ["rotbrdg", "rbridge1", "rbridge2", "rbridge3", "rbridge7", "rbridge8"] {
                apply(name, true);
            }
            for name in ["obridge1", "obridge2", "obridge3", "obridge7", "obridge8"] {
                apply(name, false);
            }
        }
        legacy
    }

    pub fn valid_building_types(&self) -> bool {
        self.building_types.len() <= 16384 && self.building_types.keys().all(|name| {
            !name.is_empty() && name.len() <= 1024 && name == &name.to_ascii_lowercase()
                && !name.chars().any(char::is_control)
        })
    }

    pub fn valid_object_types(&self) -> bool {
        let valid = |types: &BTreeMap<String, u32>| types.len() <= 16384 && types.keys().all(|name| {
            !name.is_empty() && name.len() <= 1024 && name == &name.to_ascii_lowercase()
                && !name.chars().any(char::is_control)
        });
        valid(&self.object_types) && valid(&self.clickable_types)
    }

    /// Apply before the first trap update. A saved inside-trap set does not
    /// fire On again, so its collisionType change must come from the slot.
    pub fn restore_object_types(&self, w: &mut WorldState) {
        for o in &mut w.objects {
            if let Some(&saved) = self.object_types.get(&o.name().to_ascii_lowercase()) {
                o.collision_type = saved;
            }
        }
        for c in &mut w.clickables {
            if let Some(&saved) = self.clickable_types.get(&c.name.to_ascii_lowercase()) {
                c.collision_type = saved;
            }
        }
    }

    /// Restore the saved type before registering a building, including one
    /// brought in later by a script's loadKQ command.
    pub fn restore_building_types(&self, w: &mut WorldState) {
        w.retained_building_types.clone_from(&self.building_types);
        for b in &mut w.buildings {
            if let Some(&saved) = self.building_types.get(&b.name.to_ascii_lowercase()) {
                b.collision_type = saved;
            }
        }
    }

    pub fn valid_animations(&self) -> bool {
        self.push_tiles.as_ref().is_none_or(crate::push_tile::PushTiles::valid)
        &&
        self.swamp_tiles.len()<=16384 && self.swamp_tiles.iter().all(|(name,t)|!name.is_empty() && name.len()<1024 && t.damage_factor.is_finite())
        && self.lava_tiles.len()<=16384 && self.lava_tiles.iter().all(|(name,t)|!name.is_empty() && name.len()<1024 && t.tile.valid() && t.animation.valid())
        && self.animations.len() <= 16384 && self.animations.iter().all(|(name, saved)| {
            !name.is_empty() && name.len() <= 1024 && name == &name.to_ascii_lowercase()
                && !name.chars().any(char::is_control) && saved.animation.valid()
        })
    }

    /// Fresh models have been loaded; retained ordinary playback precedes Init.
    pub fn restore_animations(&self, w: &mut WorldState) {
        if w.push_tiles.is_some() {
            if let Some(tiles) = &self.push_tiles { w.push_tiles = Some(tiles.clone()); }
        }
        for (name,tile) in &self.swamp_tiles {
            if let Some(live)=w.swamp_tiles.get_mut(name) {
                let scripted=live.has_script;*live=tile.clone();live.has_script=scripted;live.last_contact=0.;
            }
        }
        for object in &mut w.objects {
            let key = object.name().to_ascii_lowercase();
            if object.gone || !w.persistent_stat_objects.contains(&key) { continue; }
            if let Some(saved) = self.animations.get(&key) {
                saved.animation.restore(&mut object.player);
                object.delete_when_done = saved.delete_when_done;
            }
        }
        for object in &mut w.anims {
            let key = object.player.name.to_ascii_lowercase();
            let tile = w.push_tiles.as_ref().is_some_and(|tiles| tiles.cells.contains_key(&key));
            if object.gone || object.character.is_some() || !(tile || w.persistent_stat_objects.contains(&key)) { continue; }
            if let Some(saved) = self.animations.get(&key) {
                saved.animation.restore(&mut object.player);
                object.player.delete_when_done = saved.delete_when_done;
            }
        }
        for (name,saved) in &self.lava_tiles {
            let Some(i)=w.anim_index(name) else {continue;};
            let Some(live)=w.lava_tiles.get_mut(name) else {continue;};*live=saved.tile.clone();
            saved.animation.restore(&mut w.anims[i].player);
            // Original rule49: the reversal marker survives, its live signed
            // rate does not. Preserve that limitation, not a stronger save.
            w.anims[i].player.random_speed=None;
            w.plain_hidden.insert(name.clone(),saved.hidden);
        }
    }

    pub fn valid_object_stats(&self) -> bool {
        self.object_stats.len() <= 16384 && self.object_stats.keys().all(|name| {
            !name.is_empty() && name.len() <= 1024 && name == &name.to_ascii_lowercase() && !name.chars().any(char::is_control)
        })
    }

    pub fn valid_on_fire(&self) -> bool {
        self.on_fire.as_ref().is_none_or(|on_fire| on_fire.len() <= 16384 && on_fire.iter().all(|name| {
            !name.is_empty() && name.len() <= 1024 && name != "connor"
                && name == &name.to_ascii_lowercase() && !name.chars().any(char::is_control)
        }))
    }

    /// A kept world receives its own saved object flags after its objects exist.
    pub fn restore_on_fire(&self, w: &mut WorldState) {
        let Some(on_fire) = &self.on_fire else { return };
        w.on_fire.retain(|name| name == "connor");
        for name in on_fire {
            if w.known.contains(name) && !w.is_gone(name) { w.on_fire.insert(name.clone()); }
        }
    }

    /// Original defaults are installed first; Init sees the retained stats.
    pub fn restore_object_stats(&self, w: &mut WorldState) {
        for (name, saved) in &self.object_stats {
            if !w.persistent_stat_objects.contains(name) || !w.known.contains(name) || w.is_gone(name) { continue; }
            w.stats.insert(name.clone(), saved.stats);
            match saved.last_hit {
                Some(kind) => { w.object_hit_kinds.insert(name.clone(), kind); }
                None => { w.object_hit_kinds.remove(name); }
            }
        }
    }
    pub fn valid_special_actors(&self) -> bool {
        self.special_actors.iter().all(|(name, actor)| !name.is_empty() && actor.valid())
    }
    /// A remembered loose item belongs to exactly this open chest. Older
    /// slots load the empty default, which has no relationships to check.
    pub fn valid_loot(&self) -> bool {
        let mut remembered = BTreeSet::new();
        self.chests.values().all(|chest| {
            chest.loot.as_ref().is_none_or(|item| {
                chest.state == ChestState::Open
                    && item.in_world()
                    && chest.remembered.as_deref() == Some(&item.name)
                    && remembered.insert(item.name.to_ascii_lowercase())
                    && item.added < u64::MAX / 2
            })
        })
    }

    pub fn take(w: &WorldState) -> Self {
        let visibility = w.plain_hidden.iter().filter(|(name, _)|
            w.known.contains(*name) && !w.is_deleted(name)
        ).map(|(name, hidden)| (name.clone(), *hidden)).collect();
        let doors = w
            .doors
            .iter()
            .filter(|d| !d.gone)
            .map(|d| {
                (
                    d.door.name.to_ascii_lowercase(),
                    KeptDoor {
                        state: d.door.state,
                        animation: Playback::take(&d.door.player),
                        collision_type: d.collision_type,
                        collision_mask: d.collision_mask,
                        do_not_point_at: d.do_not_point_at,
                        script: d.script.clone(),
                    },
                )
            })
            .collect();
        let chests = w
            .chests
            .iter()
            .filter(|c| !c.gone)
            .map(|c| {
                let loot = c
                    .chest
                    .remembered
                    .as_deref()
                    .and_then(|n| w.items.get(n))
                    .filter(|item| item.in_world())
                    .cloned();
                (
                    c.chest.name.to_ascii_lowercase(),
                    KeptChest {
                        state: c.chest.state,
                        animation: Playback::take(&c.chest.player),
                        remembered: c.chest.remembered.clone(),
                        loot,
                        collision_type: c.collision_type,
                        collision_mask: c.collision_mask,
                        hidden: c.hidden,
                        do_not_point_at: c.do_not_point_at,
                        script: c.script.clone(),
                    },
                )
            })
            .collect();
        let object_stats = w.stats.iter().filter(|(name, _)| {
            w.persistent_stat_objects.contains(*name) && w.known.contains(*name) && !w.is_gone(name)
                && w.character_index(name).is_none() && !w.monsters.iter().any(|m| m.name.eq_ignore_ascii_case(name))
        }).map(|(name, stats)| (name.clone(), ObjectCombat { stats: *stats, last_hit: w.object_hit_kinds.get(name).copied() })).collect();
        let eligible = |name: &str| {
            let key = name.to_ascii_lowercase();
            // The ordered loader registers the Hall of Order board separately
            // from stat-bearing objects. Save the slide as well as its cell.
            let tile = w.push_tiles.as_ref().is_some_and(|tiles| tiles.cells.contains_key(&key));
            (tile || w.persistent_stat_objects.contains(&key)) && w.known.contains(&key) && !w.is_gone(name)
        };
        let animations = w.objects.iter().filter(|o| !o.gone && eligible(o.name()))
            .map(|o| (o.name().to_ascii_lowercase(), OrdinaryAnimation { animation: Playback::take(&o.player), delete_when_done: o.delete_when_done }))
            .chain(w.anims.iter().filter(|o| !o.gone && o.character.is_none() && eligible(&o.player.name))
                .map(|o| (o.player.name.to_ascii_lowercase(), OrdinaryAnimation { animation: Playback::take(&o.player), delete_when_done: o.player.delete_when_done })))
            .collect();
        let swamp_tiles=w.swamp_tiles.iter().filter(|(name,_)|!w.is_gone(name)).map(|(name,t)|(name.clone(),t.clone())).collect();
        let lava_tiles=w.lava_tiles.iter().filter_map(|(name,t)|{
            let i=w.anim_index(name)?;if w.is_gone(name) {return None;}
            let mut animation=Playback::take(&w.anims[i].player);animation.random_speed=None;
            Some((name.clone(),KeptLava {tile:t.clone(),animation,hidden:w.plain_hidden.get(name).copied().unwrap_or(true)}))
        }).collect();
        let on_fire = Some(w.on_fire.iter().filter(|name| name.as_str() != "connor" && w.known.contains(*name) && !w.is_gone(name)).cloned().collect());
        let building_types = w.buildings.iter().map(|b| (b.name.to_ascii_lowercase(), b.collision_type)).collect();
        let object_types = w.objects.iter().filter(|o| !o.gone)
            .map(|o| (o.name().to_ascii_lowercase(), o.collision_type)).collect();
        let clickable_types = w.clickables.iter().filter(|c| !c.gone)
            .map(|c| (c.name.to_ascii_lowercase(), c.collision_type)).collect();
        Self { doors, chests, visibility, special_actors: SpecialActor::capture_world(w), object_stats, animations,on_fire,swamp_tiles,lava_tiles,push_tiles:w.push_tiles.clone(),building_types,object_types,clickable_types }
    }

    pub fn restore_special_actors(&self, w: &mut WorldState) {
        for (name, actor) in &self.special_actors {
            actor.apply(w, name);
        }
        w.update_character_colliders();
    }

    /// Apply before making the renderer and collision objects, so they
    /// start at the correct phase and placement on the first frame.
    pub fn restore_door(&self, d: &mut ActiveDoor) {
        let Some(kept) = self.doors.get(&d.door.name.to_ascii_lowercase()) else {
            return;
        };
        d.door.state = kept.state;
        kept.animation.restore(&mut d.door.player);
        d.collision_type = kept.collision_type;
        d.collision_mask = kept.collision_mask;
        d.do_not_point_at = kept.do_not_point_at;
        d.script.clone_from(&kept.script);
    }

    pub fn restore_chest(&self, c: &mut ActiveChest, items: &mut Items) {
        let Some(kept) = self.chests.get(&c.chest.name.to_ascii_lowercase()) else {
            return;
        };
        c.chest.state = kept.state;
        c.chest.remembered.clone_from(&kept.remembered);
        kept.animation.restore(&mut c.chest.player);
        c.collision_type = kept.collision_type;
        c.collision_mask = kept.collision_mask;
        c.hidden = kept.hidden;
        c.do_not_point_at = kept.do_not_point_at;
        c.script.clone_from(&kept.script);
        if let Some(item) = &kept.loot {
            match items.index(&item.name) {
                Some(i) => items.objects[i] = item.clone(),
                None => items.objects.push(item.clone()),
            }
        }
    }
}
