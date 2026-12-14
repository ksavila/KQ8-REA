//! CPU actor construction shared by presentation and ordered world loading.
//!
//! These constructors consume already resolved placement/section values. They
//! neither register actors nor run scripts, restore saved state, or create GPU
//! resources. Animation indices retain the caller's original order and random
//! animation starts consume the caller's stream exactly once per actor.

use std::collections::BTreeMap;
use std::ops::Range;

use kq8_core::active::{ActiveChest, ActiveDoor, ActiveObject, KeptState};
use kq8_core::character::Character;
use kq8_core::collide::Placement;
use kq8_core::door::{Cue, Door, DoorMovement};
use kq8_core::emitter::Rng;
use kq8_core::named_anim::NamedAnimPlayer;
use kq8_core::trap::TrapSettings;
use kq8_data::kq_text::Section;
use kq8_data::objects::{CurrentLoop, Placement as ObjectPlacement};
use kq8_data::shape::{FrameParts, Transform};

use crate::load::{AnimatedAssets, CharacterAssets, DoorAssets};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AnimatedActorKind {
    Door,
    Chest,
    ScriptedObject,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ScriptedAnimatedRole {
    Ordinary,
    Interactive,
    Playing,
}

/// Decide whether a KQAnimObject uses the door-like scripted actor path.
/// The caller has already checked the class; a restored collision state
/// retains the interactive role even if its saved movement is playing.
pub fn scripted_animated_role(
    section: &Section,
    current: Option<&CurrentLoop>,
    kept_collider: bool,
) -> ScriptedAnimatedRole {
    let scripted = section.get("script").is_some_and(|v| !v.trim().is_empty())
        && (crate::load::collider_value(section, "colliderType", kq8_core::collide::DEFAULT_TYPE).0
            & kq8_core::click::CLICKABLE != 0 || kept_collider);
    if !scripted { return ScriptedAnimatedRole::Ordinary; }
    if current.is_some_and(|loop_| loop_.speed == 0.0) || kept_collider {
        ScriptedAnimatedRole::Interactive
    } else {
        ScriptedAnimatedRole::Playing
    }
}

/// Substitute a returning world's saved animated fields before the
/// object's role, movement and Init are selected. The saved placement is
/// already a final world position, so ground adjustment must not repeat.
pub fn apply_kept_animated(
    section: &mut Section,
    placement: &mut ObjectPlacement,
    kept: &KeptState,
) {
    let mut set = |key: &str, value: String| {
        section.entries.retain(|(entry, _)| !entry.eq_ignore_ascii_case(key));
        section.entries.push((key.to_string(), value));
    };
    set("currAnimName", kept.movement.clone());
    set("nextAnimName", kept.waiting.clone().unwrap_or_default());
    set("animPos", kept.phase.to_string());
    if let Some(collision_type) = kept.collision_type {
        set("colliderType", collision_type.to_string());
    }
    placement.position = kept.placement.position;
    placement.angles = kq8_data::objects::angles_of(kept.placement.rotation);
    placement.keep_on_ground = kq8_data::objects::KeepOnGround::Off;
    placement.z_on_ground = None;
    placement.missing_loc = [false; 3];
}

/// A persistent still prop's saved pose is already its final world pose.
/// Do not reapply the authored ground rule when rebuilding the world.
pub fn apply_kept_prop(placement: &mut ObjectPlacement, saved: Placement) {
    placement.position = saved.position;
    placement.angles = kq8_data::objects::angles_of(saved.rotation);
    placement.keep_on_ground = kq8_data::objects::KeepOnGround::Off;
    placement.z_on_ground = None;
    placement.missing_loc = [false; 3];
}

/// The CPU trap fields read from a resolved `.kq` section. The caller
/// resolves `locZ=-1` against the floor before constructing this recipe.
pub fn trap_settings(s: &Section, p: &ObjectPlacement, mask: u32) -> TrapSettings {
    let num = |key: &str| s.get(key).and_then(|v| v.trim().parse::<f32>().ok());
    let spirit = p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(kq8_core::spirit_trap::CLASS)).then(|| {
        let mut value = kq8_core::spirit_trap::SpiritTrap::default();
        if let Some(damage) = num("damage").filter(|d| d.is_finite()) { value.damage = damage; }
        if let Some(state) = s.get("spiritState").and_then(|v| v.trim().parse().ok()) { value.spirit_state = state; }
        if let Some(status) = s.get("trapStatus").and_then(|v| v.trim().parse().ok()) { value.trap_status = status; }
        value
    });
    TrapSettings {
        name: p.name.clone(),
        position: p.position,
        min: [num("BBMinX").unwrap_or(0.0), num("BBMinY").unwrap_or(0.0), num("BBMinZ").unwrap_or(0.0)],
        max: [num("BBMaxX").unwrap_or(0.0), num("BBMaxY").unwrap_or(0.0), num("BBMaxZ").unwrap_or(0.0)],
        script: s.get("script").map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
        lookup_call: num("lookupCall").is_some_and(|n| n != 0.0),
        mask,
        trap_type: s.get("trapType").and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0),
        inner_percent: num("innerPercent"),
        spirit,
    }
}

/// Borrowed animation data, independent of meshes, images and draw bindings.
/// Doors supply `first_in_file: true` and no parts, as their existing player
/// does not use the character wrap-step/attachment rules.
pub struct AnimationMotion<'a> {
    pub duration: f32,
    pub steps: &'a [Transform],
    pub first_in_file: bool,
    pub parts: &'a [FrameParts],
}

pub fn movements<'a>(
    entries: &[(String, CurrentLoop, usize)],
    mut motion: impl FnMut(usize) -> AnimationMotion<'a>,
) -> Vec<DoorMovement> {
    entries.iter().map(|(name, line, index)| {
        let animation = motion(*index);
        DoorMovement {
            name: name.clone(),
            start: line.start,
            speed: line.speed,
            repeat: line.repeat,
            cut_short: line.unknown != 0,
            play_time: animation.duration,
            frame_steps: animation.steps.to_vec(),
            first_in_file: animation.first_in_file,
            frame_parts: animation.parts.to_vec(),
            cues: line.cues.iter().map(|(phase, action)| Cue {
                phase: *phase, action: action.clone(),
            }).collect(),
            transitions: line.transitions.clone(),
        }
    }).collect()
}

fn placement(p: &ObjectPlacement) -> Placement {
    Placement { rotation: kq8_data::objects::rotation(p.angles), position: p.position }
}

/// Interpret the gameplay fields of a resolved animated object after its
/// movement names have been matched to immutable animation data. Rendering
/// and resource loading remain with the caller. The returned diagnostics
/// retain the old loader's defaults for invalid collision values.
pub fn animated_actor_fields(
    section: &Section,
    placement: ObjectPlacement,
    movements: Vec<(String, CurrentLoop, usize)>,
    current: usize,
    kind: AnimatedActorKind,
) -> (DoorAssets, Vec<String>) {
    let text = |key: &str| section.get(key)
        .map(|v| v.split(|c: char| c.is_whitespace() || c == '#').next().unwrap_or("").to_string());
    let number = |key: &str| section.number(key).and_then(Result::ok);
    let chest = kind == AnimatedActorKind::Chest;
    let default_type = if chest { kq8_core::chest::CHEST_TYPE } else { kq8_core::collide::DEFAULT_TYPE };
    let (collider_type, problem_t) = crate::load::collider_value(section, "colliderType", default_type);
    let (collider_mask, problem_m) = crate::load::collider_value(section, "colliderMask", kq8_core::collide::DEFAULT_MASK);
    let mut problems: Vec<String> = [problem_t, problem_m].into_iter().flatten().collect();
    let shape = movements.get(current).map_or(String::new(), |(_, line, _)| line.shape.clone());
    let chest = chest.then(|| {
        let f = |key: &str| number(key).map(|v| v as f32);
        let item_position = match (f("invLocX"), f("invLocY"), f("invLocZ")) {
            (Some(x), Some(y), Some(z)) => [x, y, z],
            _ => {
                problems.push("no invLocX/Y/Z; the item would appear at the chest's own place".into());
                placement.position
            }
        };
        let remark = |prefix: &str| {
            let keys = ["Msg", "Noun", "Verb", "Case", "Seq", "End"]
                .map(|key| number(&format!("{prefix}{key}")));
            keys.iter().any(Option::is_some).then(|| kq8_core::chest::Remark(keys.map(|value| value.unwrap_or(0.0) as i64)))
        };
        kq8_core::chest::ChestSettings {
            item: text("invItemTypeName").filter(|value| !value.is_empty()),
            quantity: number("invQuantity").map_or(1, |value| value as i64),
            item_position,
            item_angles: [f("invDirX").unwrap_or(0.0), f("invDirY").unwrap_or(0.0), f("invDirZ").unwrap_or(0.0)],
            take: remark("Take"),
            empty: remark("Empty"),
        }
    });
    let name_key = |key: &str| section.get(key).map(|value| value.trim().to_string());
    (DoorAssets {
        calls_on_connor_contact: number("conCollisionAction").is_some_and(|value| value != 0.0),
        movements,
        current,
        anim_names: (name_key("currAnimName"), name_key("nextAnimName")),
        anim_pos: section.number("animPos").and_then(Result::ok).map(|value| value as f32),
        shape,
        script: text("script").filter(|value| !value.is_empty()),
        collider_type,
        collider_mask,
        accepts_inventory: text("acceptsInventory").filter(|value| !value.is_empty()),
        accept_all_items: number("acceptAllItems").is_some_and(|value| value != 0.0),
        too_far_away_action: number("tooFarAwayAction").map_or(0, |value| value as i64),
        do_not_point_at: number("doNotPointAt").is_some_and(|value| value != 0.0),
        bounds: None,
        placement,
        chest,
        object: kind == AnimatedActorKind::ScriptedObject,
    }, problems)
}

pub fn scripted_object(d: &DoorAssets, movements: Vec<DoorMovement>) -> ActiveObject {
    ActiveObject {
        player: NamedAnimPlayer::new(&d.placement.name, movements, d.current, placement(&d.placement))
            .with_stop_names(d.anim_names.0.as_deref(), d.anim_names.1.as_deref())
            .with_anim_pos(d.anim_pos),
        script: d.script.clone(),
        bounds: d.bounds,
        collision_type: d.collider_type,
        collision_mask: d.collider_mask,
        accepts_inventory: d.accepts_inventory.clone(),
        accept_all_items: d.accept_all_items,
        too_far_away_action: d.too_far_away_action,
        do_not_point_at: d.do_not_point_at,
        hidden: !d.placement.drawn(),
        gone: false,
        delete_when_done: false,
    }
}

pub fn chest(
    d: &DoorAssets,
    settings: kq8_core::chest::ChestSettings,
    movements: Vec<DoorMovement>,
) -> ActiveChest {
    let mut chest = kq8_core::chest::Chest::new(
        &d.placement.name, settings, movements, d.current, placement(&d.placement),
    );
    chest.player = chest.player.with_names_at_load(d.anim_names.0.as_deref(), d.anim_names.1.as_deref());
    ActiveChest {
        bounds: d.bounds,
        collision_type: d.collider_type,
        collision_mask: d.collider_mask,
        hidden: !d.placement.drawn(),
        do_not_point_at: d.do_not_point_at,
        script: d.script.clone(),
        chest,
        gone: false,
    }
}

pub fn door(d: &DoorAssets, movements: Vec<DoorMovement>) -> ActiveDoor {
    let mut door = Door::new(&d.placement.name, movements, d.current, placement(&d.placement));
    door.player = door.player.with_names_at_load(d.anim_names.0.as_deref(), d.anim_names.1.as_deref());
    ActiveDoor {
        door,
        script: d.script.clone(),
        bounds: d.bounds,
        collision_type: d.collider_type,
        collision_mask: d.collider_mask,
        accepts_inventory: d.accepts_inventory.clone(),
        accept_all_items: d.accept_all_items,
        too_far_away_action: d.too_far_away_action,
        do_not_point_at: d.do_not_point_at,
        gone: false,
    }
}

pub struct AnimatedPlayer {
    pub player: NamedAnimPlayer,
    /// Selection after authored names/phase, before random start. Presentation
    /// uses this only for its existing load diagnostic.
    pub selected_at_load: usize,
}

pub fn animated_player(
    name: &str,
    at: Placement,
    a: &AnimatedAssets,
    movements: Vec<DoorMovement>,
    ranges: BTreeMap<String, Range<usize>>,
    rng: &mut Rng,
) -> AnimatedPlayer {
    let mut player = NamedAnimPlayer::new(name, movements, a.current, at);
    if let Some(file) = a.character.as_ref().and_then(|c| c.keys.anim_file.as_deref()) {
        player.set_lists(file, ranges);
    }
    player = player.with_stop_names(a.anim_names.0.as_deref(), a.anim_names.1.as_deref())
        .with_anim_pos(a.anim_pos);
    player.once = a.once;
    let selected_at_load = player.current;
    if a.random {
        player = player.with_random_start(rng);
    }
    if let Some(c) = &a.character {
        player.character_steps(c.keys.class);
    }
    AnimatedPlayer { player, selected_at_load }
}

pub fn character(
    p: &ObjectPlacement,
    c: &CharacterAssets,
    player: &NamedAnimPlayer,
    bounds: Option<([f32; 3], [f32; 3])>,
) -> Box<Character> {
    use kq8_data::characters::Class;
    let k = &c.keys;
    let has_birth = player.available().iter().any(|m| m.name.eq_ignore_ascii_case("Birth"));
    let mut ch = Box::new(Character::new(
        k.class == Class::GeometryTalker, k.flags, c.birth_delay, has_birth,
        k.no_turn, k.gravity, Character::seed_for(&p.name),
    ));
    ch.skin = c.skin.clone();
    if k.class == Class::Lucreto {
        ch.lucreto_react_pause = k.react_pause;
    }
    ch.mandragor_tree = k.class == Class::MandragorTree;
    ch.lucreto_change_dist = k.lucreto_change_dist;
    ch.flying = k.flying;
    ch.mouth_moves = k.class == Class::Death;
    ch.hits_buildings = k.collider_mask & 0x8 != 0;
    (ch.collision_type, ch.collision_mask) = (k.collider_type, k.collider_mask);
    ch.box_collision = k.box_collision;
    ch.bounds = bounds;
    let eye = bounds.map_or(1000.0, |(_, max)| max[2]);
    let has_hide = player.available().iter().any(|m| m.name.eq_ignore_ascii_case("hide"));
    ch.unborn = c.unborn;
    let mut ai = kq8_core::character_ai::Ai::new(c.ai.clone(), p.position, eye, has_hide);
    if let Some(keys) = k.tower {
        ch.tower = Some(kq8_core::tower_skeleton::Tower::new(keys));
    }
    if k.class == Class::MandragorRoot {
        if let Some(offset) = k.mandragor_offset {
            let mut tree = p.name.clone();
            tree.pop();
            tree.push('t');
            ch.mandragor_root = Some(kq8_core::character::MandragorRoot {
                tree,
                linked: true,
                offset,
                rebirth_delay: f64::from(k.mandragor_rebirth_delay.unwrap_or(0.0)),
                too_close: k.mandragor_too_close.unwrap_or(0.0),
                repel_dist: k.mandragor_repel_dist.unwrap_or(0.0),
                baseline_health: 0,
                phase: kq8_core::character::MandragorRootPhase::Alive,
                last_tree_pose: None,
            });
        }
    }
    ai.has_birth = has_birth;
    ch.ai = Some(ai);
    ch.fight = c.fight.clone().map(|s| {
        let mut f = kq8_core::fight::Fight::new(s);
        f.combat_scaled = c.combat_scaled;
        f
    });
    ch.dragon_body = k.class == Class::DragonBody;
    if k.class == Class::DragonHead {
        if let Some(f) = ch.fight.as_ref() {
            ch.dragon_head = Some(kq8_core::character::DragonHead {
                dead_pause: f64::from(k.dragon_dead_pause.unwrap_or(3.0)),
                bite_rad: k.dragon_bite_rad.unwrap_or(250.0),
                fire_file: k.dragon_fire_file.clone(),
                full_health: f.stats.0[0],
                original_collision: (ch.collision_type, ch.collision_mask),
                phase: kq8_core::character::DragonHeadPhase::Alive,
            });
        }
    }
    if let Some((min, max)) = bounds {
        let keep = match p.keep_on_ground {
            kq8_data::objects::KeepOnGround::Floor => -1,
            kq8_data::objects::KeepOnGround::Surface => 1,
            kq8_data::objects::KeepOnGround::Off => 0,
        };
        let step = kq8_core::connor_mover::STEP;
        ch.mover = Some(Box::new(kq8_core::connor_mover::Mover::character(
            p.position, k.gravity, min, max, (k.collider_type, k.collider_mask),
            (k.step_up.unwrap_or(step), k.step_down.unwrap_or(step)), keep,
        )));
    }
    ch
}
