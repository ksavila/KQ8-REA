//! The live script host for the ordered world loader (Q201).
//!
//! Asset registration is supplied by the caller. This module owns neither
//! meshes nor game files, and it is not yet the production startup path.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{atomic::{AtomicU32, Ordering}, Arc};

use bevy::prelude::Resource;
use kq8_core::active::{Active, KeptState, WorldState};
use kq8_core::script::{ScriptHost, Scripts};
use kq8_core::trap::{RegistrationContact, SavedTraps, Trap};
use kq8_data::bounds::BoundingBoxes;
use kq8_data::kq_text::{self, Section};
use kq8_data::objects::{CurrentLoop, Placement};
use kq8_data::world_script::{self, LoadKq, Vars};
use kq8_data::GameDir;

use crate::load::{AnimatedAssets, Objects, World};

/// An installed `.kq` file at the point its `loadKQ` line executes. No
/// actor has been registered and no gameplay effect has run yet.
pub struct ResolvedFile {
    pub load: LoadKq,
    pub label: String,
    pub sections: Vec<Section>,
    pub first: Placement,
    /// Unknown `$` fields remain as written; the registrar can decide
    /// whether its actor class requires one of them.
    pub unresolved: Vec<(String, String, String)>,
}

impl ResolvedFile {
    fn source_file(&self) -> &str {
        self.load.file.rsplit(['/', '\\']).next().unwrap_or(&self.load.file)
    }
}

/// The bulk loader shows a single stopped movement as a still shape.
/// It does not prepare playback frames for that object.
fn still_movement_shape(file: &ResolvedFile) -> Result<Option<String>, String> {
    let section = &file.sections[0];
    let loops = kq8_data::objects::movement_loops(&file.sections, section)?;
    Ok(loops.and_then(|loops| (loops.len() == 1 && loops[0].1.speed == 0.0)
        .then(|| loops[0].1.shape.clone())))
}

fn resolve_fields(bytes: &[u8], vars: &Vars) -> (Vec<Section>, Vec<(String, String, String)>) {
    let mut sections = kq_text::parse(bytes);
    let mut unresolved = Vec::new();
    let monster_list = sections.first().and_then(|section| section.get("classType"))
        .is_some_and(|class| class.eq_ignore_ascii_case("KQMonsterManager"));
    for section in &mut sections {
        for (key, value) in &mut section.entries {
            // Each monster row is expanded after the previous row's Init.
            if monster_list && key.strip_prefix("monster").is_some_and(|n| n.parse::<usize>().is_ok()) {
                continue;
            }
            if !value.trim_start().starts_with('$') { continue; }
            match vars.expand_value(value) {
                Ok(expanded) => *value = expanded,
                Err(_) => unresolved.push((section.name.clone(), key.clone(), value.clone())),
            }
        }
    }
    (sections, unresolved)
}

/// Read the same patch-first archive or loose-file source as the existing
/// loader, but resolve values against the *current* script variables.
pub fn resolve_installed_load(
    game: &GameDir,
    world: &World,
    words: &[String],
    vars: &Vars,
    at: &str,
) -> Result<ResolvedFile, String> {
    let (from, line) = at.rsplit_once(" line ")
        .and_then(|(source, n)| n.parse::<usize>().ok().map(|n| (source, n)))
        .unwrap_or((at, 0));
    let load = world_script::parse_load_command(words, from, line)?;
    let base = load.file.rsplit(['/', '\\']).next().unwrap_or(&load.file);
    let source = world.load(base).or_else(|| {
        let rel = format!("data/{}/KQ/{}", world.name, load.file.replace('\\', "/"));
        game.find(&rel).filter(|path| path.is_file()).map(|path| {
            std::fs::read(path).map(|bytes| (rel, bytes)).map_err(|e| e.to_string())
        })
    }).or_else(|| {
        ["GAME/patch", "GAME/Kq"].into_iter().find_map(|folder| {
            let rel = format!("{folder}/{base}");
            game.find(&rel).filter(|path| path.is_file()).map(|path| {
                std::fs::read(path).map(|bytes| (rel, bytes)).map_err(|e| e.to_string())
            })
        })
    });
    let (label, bytes) = source.ok_or_else(|| format!("{}: {} not found", at, load.file))??;
    let (sections, unresolved) = resolve_fields(&bytes, vars);
    let first = sections.first().ok_or_else(|| format!("{label}: no .kq sections"))?;
    let first = Placement::from_load(first, &load);
    Ok(ResolvedFile { load, label, sections, first, unresolved })
}

pub type InitCall = (String, Vec<String>);

/// One `loadKQ` step. The registrar has already registered the object named
/// by `init`, if present, before the interpreter invokes that object's Init.
/// `continuation` identifies further objects in the same file; each is
/// registered only after the preceding Init returns.
pub struct LoadStep {
    pub result: String,
    pub init: Option<InitCall>,
    pub continuation: Option<u64>,
}

/// Presentation requests made by `world.cs Load`, in the order the script
/// issued them. The renderer applies them after the ordered CPU handoff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartupPresentationEvent {
    BlackOut,
    SelectScreen(i32),
    LoadPalette { name: String, background: u8 },
    NewSky(u8),
    ResetHazeColor([u8; 3]),
}

/// CPU world produced in script order. The bulk reader remains an immutable
/// model/frame cache until this handoff replaces the playable startup path.
#[derive(Resource)]
#[allow(dead_code)]
pub struct OrderedPrepared {
    pub active: Active,
    pub connor: Option<Placement>,
    pub buildings: Vec<kq8_core::collide::BuildingCollider>,
    pub animations: Vec<OrderedAnimation>,
    /// Door, chest and scripted-object frames in their original load order.
    pub door_frames: Vec<OrderedDoorFrames>,
    pub catchers: Vec<(kq8_core::emitter::Catcher, usize)>,
    pub emitters: Vec<(crate::load::EmitterAssets, Option<kq8_core::emitter::Emitter>)>,
    pub ground_animators: Vec<(kq8_data::effects::AnimatorSettings, kq8_core::ground_anim::GroundAnimator)>,
    pub audibles: Vec<kq8_core::sound::Audible>,
    pub music: Option<kq8_core::music::Music>,
    pub point_lights: Vec<(String, kq8_data::lights::PointLight)>,
    pub push_tiles: Vec<(String, i32)>,
    pub presentation: Vec<StartupPresentationEvent>,
    pub meter_percent: u32,
}

impl OrderedPrepared {
    pub fn counts(&self) -> String {
        format!("{} registered names, {} buildings, {} animations, {} door/chest/object animations, {} haze controllers, {} emitters, {} ground animators, {} audibles, {} point lights, meter {}%",
            self.active.world.known.len(), self.buildings.len(), self.animations.len(), self.door_frames.len(),
            self.active.world.hazers.len(),
            self.emitters.len(), self.ground_animators.len(), self.audibles.len(),
            self.point_lights.len(), self.meter_percent)
    }

    /// Fail before a renderer handoff if any live actor lacks its prepared
    /// frame set or its registered CPU counterpart.
    pub fn validate_frame_cache(&self, cache: &Objects) -> Result<(), String> {
        for binding in &self.animations {
            let live = self.active.world.anims.iter()
                .find(|actor| actor.player.name.eq_ignore_ascii_case(&binding.name))
                .ok_or_else(|| format!("ordered animated actor {} has no live CPU actor", binding.name))?;
            let recipe = cache.animated.get(binding.recipe_index)
                .ok_or_else(|| format!("{}: missing animation recipe {}", binding.name, binding.recipe_index))?;
            if !recipe.source_file.eq_ignore_ascii_case(&binding.source_file)
                || recipe.character.is_some() != live.character.is_some()
                || !recipe_frames(recipe).map(|(_, _, i)| *i).eq(binding.indices.iter().copied())
                || live.player.movements.len() != binding.indices.len()
                || !recipe_frames(recipe).zip(&live.player.movements)
                    .all(|((name, _, _), movement)| name.eq_ignore_ascii_case(&movement.name))
            {
                return Err(format!("{} from {} disagrees with animation recipe {} ({}) or its live movements",
                    binding.name, binding.source_file, binding.recipe_index, recipe.source_file));
            }
            binding.check_bounds(cache.object_animations.len())?;
        }
        for actor in &self.door_frames {
            let live = match actor.kind {
                crate::actor_recipes::AnimatedActorKind::Door => self.active.world.doors.iter()
                    .any(|door| door.door.name.eq_ignore_ascii_case(&actor.name)),
                crate::actor_recipes::AnimatedActorKind::Chest => self.active.world.chests.iter()
                    .any(|chest| chest.chest.name.eq_ignore_ascii_case(&actor.name)),
                crate::actor_recipes::AnimatedActorKind::ScriptedObject => self.active.world.objects.iter()
                    .any(|object| object.name().eq_ignore_ascii_case(&actor.name)),
            };
            if !live {
                return Err(format!("ordered door/chest/object {} has no live CPU actor", actor.name));
            }
            if actor.indices.is_empty() || actor.indices.iter().any(|&index| index >= cache.door_animations.len()) {
                return Err(format!("ordered door/chest/object {} has missing prepared frames", actor.name));
            }
        }
        Ok(())
    }
}

pub struct OrderedDoorFrames {
    pub name: String,
    pub kind: crate::actor_recipes::AnimatedActorKind,
    pub indices: Vec<usize>,
}

/// A script may rename an instance. Keep its runtime name separate from
/// the immutable drawing template and retain no references to the cache.
#[derive(Debug)]
pub struct OrderedAnimation {
    pub name: String,
    pub source_file: String,
    pub recipe_index: usize,
    pub indices: Vec<usize>,
}

impl OrderedAnimation {
    fn from_actor(file: &ResolvedFile, recipe_index: usize, actor: &AnimatedAssets,
        frame_count: usize) -> Result<Self, String>
    {
        let binding = Self {
            name: file.first.name.clone(),
            source_file: file.source_file().to_ascii_lowercase(),
            recipe_index,
            indices: actor.movements.iter().map(|(_, _, i)| *i).collect(),
        };
        binding.check_bounds(frame_count)?;
        Ok(binding)
    }

    /// Check before the CPU player indexes the cache, including alternate lists.
    fn check_bounds(&self, count: usize) -> Result<(), String> {
        if self.indices.is_empty() || self.indices.iter().any(|&index| index >= count) {
            return Err(format!("{} from {} has missing frames in recipe {} ({} available)",
                self.name, self.source_file, self.recipe_index, count));
        }
        Ok(())
    }
}

/// Mirror AnimatedAssets::append_alternate_lists without mutating the bulk cache.
fn recipe_frames(recipe: &AnimatedAssets) -> impl Iterator<Item = &(String, CurrentLoop, usize)> {
    recipe.movements.iter().chain(recipe.alternate_lists.values().flatten())
}

/// Resolve a whole drawing recipe before assigning indices. Two sources
/// can use the same shape and sequence with different authored textures.
fn animation_recipe(cache: &Objects, file: &ResolvedFile, listed: &[(String, CurrentLoop)],
    skin: Option<&(String, String)>) -> Result<usize, String>
{
    let source = file.source_file();
    let name = &file.first.name;
    let class = file.first.class.as_deref().unwrap_or_default();
    let mut candidates = cache.animated.iter().enumerate().filter_map(|(i, recipe)| {
        if !recipe.source_file.eq_ignore_ascii_case(source) { return None; }
        let placed = &cache.placed.get(recipe.placed)?.0;
        if !placed.class.as_deref()?.eq_ignore_ascii_case(class)
            || recipe.character.is_some() != kq8_data::characters::Class::of(class).is_some()
            || recipe.character.as_ref().and_then(|c| c.skin.as_ref()) != skin
            || recipe.movements.len() < listed.len()
            || !recipe.movements[listed.len()..].iter()
                .all(|(key, _, _)| key.starts_with(kq8_core::character_ai::IDLE_PREFIX))
            || !listed.iter().zip(&recipe.movements).all(|((key, line), (old_key, old, _))| {
                key.eq_ignore_ascii_case(old_key) && line.shape.eq_ignore_ascii_case(&old.shape)
                    && line.sequence.eq_ignore_ascii_case(&old.sequence)
            })
        {
            return None;
        }
        Some((i, placed.name.eq_ignore_ascii_case(name)))
    });
    if let Some((i, _)) = candidates.clone().find(|(_, exact)| *exact) {
        return Ok(i);
    }
    let (first, _) = candidates.next().ok_or_else(|| format!(
        "{}[{name}]: no prepared {class} recipe for {source}, skin {skin:?}, {} movements",
        file.label, listed.len()))?;
    // A renamed instance can share a template only when all compatible
    // entries would draw the same frames, including the same named lists.
    let chosen = &cache.animated[first];
    for (i, _) in candidates {
        let other = &cache.animated[i];
        if chosen.alternate_lists.keys().ne(other.alternate_lists.keys())
            || recipe_frames(chosen).map(|(n, _, f)| (n, f))
                .ne(recipe_frames(other).map(|(n, _, f)| (n, f)))
        {
            return Err(format!("{}[{name}]: ambiguous {class} recipes {first} and {i} for {source}", file.label));
        }
    }
    Ok(first)
}

/// First-visit production read bridge. It uses the prepared bulk data only
/// for immutable models and animation frames, then runs the installed Init
/// and Load scripts in their authored order to build owned CPU state.
pub fn prepare_installed_first_visit(
    game: &GameDir,
    source: &World,
    ground: &crate::load::Ground,
    cache: &Objects,
) -> Result<OrderedPrepared, String> {
    let meter = Arc::new(AtomicU32::new(0));
    let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()],
        cache.scripts.iter().cloned());
    let mut assets = InstalledStartupAssets::new(game, source, None)
        .with_terrain(&ground.terrain)
        .with_materials(&ground.materials)
        .with_animated_cache(cache)?
        .with_progress(meter.clone());
    let mut scripts = Scripts::default();
    let mut host = StartupWorld::new(&mut active.world, &mut assets);
    let init = host.world_phase(&mut scripts, "Init");
    let load = init && host.world_phase(&mut scripts, "Load");
    let failure = host.failure().map(str::to_string);
    drop(host);
    if !init || !load || failure.is_some() {
        return Err(format!("{}: {}", source.name,
            failure.unwrap_or_else(|| format!("Init={init}, Load={load}"))));
    }
    let prepared = assets.into_prepared(active, scripts, meter.load(Ordering::Relaxed))?;
    prepared.validate_frame_cache(cache).map_err(|error| format!("{}: {error}", source.name))?;
    Ok(prepared)
}

fn presentation_command(words: &[String], vars: &Vars) -> Option<Result<StartupPresentationEvent, String>> {
    let command = words.first()?.as_str();
    let expected = match command {
        "blackOut" => 1,
        "KQGame::selectScreen" | "newSky" => 2,
        "loadPalette" => 3,
        "resetHazeColor" => 4,
        _ => return None,
    };
    if words.len() != expected {
        return Some(Err(format!("{command} expects {} arguments, got {}", expected - 1, words.len() - 1)));
    }
    let value = |index: usize| vars.expand_value(&words[index]);
    Some((|| {
        Ok(match command {
            "blackOut" => StartupPresentationEvent::BlackOut,
            "KQGame::selectScreen" => StartupPresentationEvent::SelectScreen(value(1)?
                .parse::<i32>().map_err(|_| "selectScreen needs a whole number".to_string())?),
            "loadPalette" => StartupPresentationEvent::LoadPalette {
                name: value(1)?,
                background: value(2)?.parse::<u8>()
                    .map_err(|_| "loadPalette needs a palette index from 0 to 255".to_string())?,
            },
            "newSky" => StartupPresentationEvent::NewSky(value(1)?.parse::<u8>()
                .map_err(|_| "newSky needs a palette index from 0 to 255".to_string())?),
            "resetHazeColor" => StartupPresentationEvent::ResetHazeColor([
                value(1)?.parse::<u8>().map_err(|_| "resetHazeColor needs RGB bytes".to_string())?,
                value(2)?.parse::<u8>().map_err(|_| "resetHazeColor needs RGB bytes".to_string())?,
                value(3)?.parse::<u8>().map_err(|_| "resetHazeColor needs RGB bytes".to_string())?,
            ]),
            _ => unreachable!(),
        })
    })())
}

/// Game-file and CPU-actor work owned by the ordered loader. The eventual
/// production implementation will resolve `.kq` fields with `vars`, restore
/// saved fields, register the resulting actor, then return its Init call.
pub trait StartupAssets {
    fn read_script(&self, name: &str) -> Option<Vec<u8>>;
    fn prepare_world(&mut self, _world: &mut WorldState) -> Result<(), String> { Ok(()) }
    fn presentation(&mut self, _event: StartupPresentationEvent) {}
    fn activate_persist_manager(&mut self, _on: bool) {}
    fn set_combat_apply(&mut self, _on: bool) {}
    fn set_load_progress(&mut self, _percent: Option<f32>) -> Option<u32> { None }
    fn restored_prop(&self, _name: &str) -> bool { false }
    fn begin_load(
        &mut self,
        world: &mut WorldState,
        words: &[String],
        vars: &Vars,
        at: &str,
    ) -> Result<LoadStep, String>;
    fn continue_load(
        &mut self,
        _world: &mut WorldState,
        _token: u64,
        _vars: &Vars,
    ) -> Result<Option<InitCall>, String> {
        Ok(None)
    }
}

/// Installed actor data for the ordered host. Immutable animation assets
/// may come from the bulk preparation pass, but its final gameplay state
/// is never used as the ordered result.
pub struct InstalledStartupAssets<'a> {
    game: &'a GameDir,
    source: &'a World,
    saved: Option<&'a SavedTraps>,
    kept: Option<&'a BTreeMap<String, KeptState>>,
    saved_props: Option<&'a BTreeMap<String, kq8_core::collide::Placement>>,
    restored_props: BTreeSet<String>,
    persist_props: bool,
    floor: Option<&'a dyn Fn(f32, f32) -> Option<f32>>,
    terrain: Option<&'a kq8_data::Terrain>,
    materials: Option<&'a kq8_data::terrain::Grid>,
    animated: Option<&'a Objects>,
    loaded_connor: Option<Placement>,
    loaded_buildings: Vec<kq8_core::collide::BuildingCollider>,
    loaded_animations: Vec<OrderedAnimation>,
    loaded_door_frames: Vec<OrderedDoorFrames>,
    loaded_catchers: Vec<(String, kq8_data::effects::CatcherSettings)>,
    loaded_emitters: Vec<(crate::load::EmitterAssets, Option<kq8_core::emitter::Emitter>)>,
    loaded_ground_animators: Vec<(kq8_data::effects::AnimatorSettings, kq8_core::ground_anim::GroundAnimator)>,
    loaded_audibles: Vec<kq8_core::sound::Audible>,
    loaded_music: Option<kq8_core::music::Music>,
    loaded_point_lights: Vec<(String, kq8_data::lights::PointLight)>,
    loaded_push_tiles: Vec<(String, i32)>,
    monster_types: Option<kq8_data::characters::MonsterTypes>,
    monster_lists: BTreeMap<u64, PendingMonsterList>,
    combat_apply: bool,
    animation_rng: kq8_core::emitter::Rng,
    effects_rng: kq8_core::emitter::Rng,
    progress: Option<Arc<AtomicU32>>,
    presentation: Vec<StartupPresentationEvent>,
    bounds: Option<BoundingBoxes>,
    contacts: Vec<RegistrationContact>,
    pending: BTreeMap<u64, PendingTrap>,
    next_token: u64,
}

struct PendingTrap {
    index: usize,
    next_contact: usize,
    init: Option<InitCall>,
    scripted: bool,
}

struct PendingMonsterList {
    label: String,
    section: Section,
    next: usize,
    count: usize,
    at: String,
}

impl<'a> InstalledStartupAssets<'a> {
    pub fn new(game: &'a GameDir, source: &'a World, saved: Option<&'a SavedTraps>) -> Self {
        Self { game, source, saved, kept: None, saved_props: None, restored_props: BTreeSet::new(), persist_props: true,
            floor: None, terrain: None, materials: None, animated: None, loaded_connor: None,
            loaded_buildings: Vec::new(), loaded_animations: Vec::new(), loaded_door_frames: Vec::new(),
            loaded_catchers: Vec::new(), loaded_emitters: Vec::new(), loaded_ground_animators: Vec::new(),
            loaded_audibles: Vec::new(), loaded_music: None, loaded_point_lights: Vec::new(),
            loaded_push_tiles: Vec::new(),
            monster_types: None, monster_lists: BTreeMap::new(), combat_apply: false,
            animation_rng: kq8_core::emitter::Rng::new(crate::anim_view::SEED), bounds: None,
            effects_rng: kq8_core::emitter::Rng::new(crate::effects_view::SEED),
            progress: None,
            presentation: Vec::new(),
            contacts: Vec::new(), pending: BTreeMap::new(), next_token: 0 }
    }

    pub fn with_progress(mut self, progress: Arc<AtomicU32>) -> Self {
        self.progress = Some(progress);
        self
    }

    pub fn presentation_events(&self) -> &[StartupPresentationEvent] {
        &self.presentation
    }

    pub fn with_saved_props(mut self, props: &'a BTreeMap<String, kq8_core::collide::Placement>) -> Self {
        self.saved_props = Some(props);
        self
    }

    pub fn with_terrain(mut self, terrain: &'a kq8_data::Terrain) -> Self {
        self.terrain = Some(terrain);
        self
    }

    pub fn with_materials(mut self, materials: &'a kq8_data::terrain::Grid) -> Self {
        self.materials = Some(materials);
        self
    }

    pub fn with_kept_states(mut self, kept: &'a BTreeMap<String, KeptState>) -> Self {
        self.kept = Some(kept);
        self
    }

    pub fn with_floor(mut self, floor: &'a dyn Fn(f32, f32) -> Option<f32>) -> Self {
        self.floor = Some(floor);
        self
    }

    pub fn with_contacts(mut self, contacts: Vec<RegistrationContact>) -> Self {
        self.contacts = contacts;
        self
    }

    /// The bulk pass is used solely as a cache of model-derived animation
    /// data. It must not provide final placements, identities or variables.
    pub fn with_animated_cache(mut self, prepared: &'a Objects) -> Result<Self, String> {
        let path = self.game.find("GAME/patch/BOUNDS.KQ")
            .ok_or("GAME/patch/BOUNDS.KQ not found")?;
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (bounds, problems) = BoundingBoxes::parse(&bytes);
        if bounds.entries.is_empty() {
            return Err(format!("{}: no collision boxes ({problems:?})", path.display()));
        }
        self.animated = Some(prepared);
        self.bounds = Some(bounds);
        Ok(self)
    }

    /// Connor's ordered placement for the later viewer handoff. Immutable
    /// model and animation data remain in the prepared cache.
    pub fn loaded_connor(&self) -> Option<&Placement> {
        self.loaded_connor.as_ref()
    }

    /// BSP colliders in the same order as the registered interior click targets.
    pub fn loaded_buildings(&self) -> &[kq8_core::collide::BuildingCollider] {
        &self.loaded_buildings
    }

    /// Prepared frame indices for each general animated actor, in load order.
    pub fn loaded_animations(&self) -> &[OrderedAnimation] {
        &self.loaded_animations
    }

    /// Catcher names and references in load order. Emitter lookup waits
    /// until the loading script finishes because emitters may arrive later.
    pub fn loaded_catchers(&self) -> &[(String, kq8_data::effects::CatcherSettings)] {
        &self.loaded_catchers
    }

    /// Emitter drawing inputs and already-created CPU particles, in load order.
    pub fn loaded_emitters(&self) -> &[(crate::load::EmitterAssets, Option<kq8_core::emitter::Emitter>)] {
        &self.loaded_emitters
    }

    /// Live world sound sources in load order, for the production sound handoff.
    pub fn loaded_audibles(&self) -> &[kq8_core::sound::Audible] {
        &self.loaded_audibles
    }

    /// The world's loaded tune stack, for the production sound handoff.
    pub fn loaded_music(&self) -> Option<&kq8_core::music::Music> {
        self.loaded_music.as_ref()
    }

    /// World point lights in load order, for the production lighting handoff.
    pub fn loaded_point_lights(&self) -> &[(String, kq8_data::lights::PointLight)] {
        &self.loaded_point_lights
    }

    /// Temple 3 tile positions in load order; class-specific behavior awaits Q228.
    pub fn loaded_push_tiles(&self) -> &[(String, i32)] {
        &self.loaded_push_tiles
    }

    /// Move the live script result out of this borrowed asset registrar.
    /// Frame data stays in the bulk cache; no placement or variable is
    /// copied from its final gameplay state.
    pub fn into_prepared(self, mut active: Active, scripts: Scripts, meter_percent: u32) -> Result<OrderedPrepared, String> {
        let catchers = self.resolved_catchers();
        if !self.loaded_push_tiles.is_empty() {
            active.world.push_tiles = Some(kq8_core::push_tile::PushTiles::from_entries(
                self.loaded_push_tiles.iter().cloned())?);
        }
        active.scripts = scripts;
        Ok(OrderedPrepared {
            active,
            connor: self.loaded_connor,
            buildings: self.loaded_buildings,
            animations: self.loaded_animations,
            door_frames: self.loaded_door_frames,
            catchers,
            emitters: self.loaded_emitters,
            ground_animators: self.loaded_ground_animators,
            audibles: self.loaded_audibles,
            music: self.loaded_music,
            point_lights: self.loaded_point_lights,
            push_tiles: self.loaded_push_tiles,
            presentation: self.presentation,
            meter_percent,
        })
    }

    /// Resolve catchers once the loading script has registered later
    /// emitters and interiors. The index refers to `loaded_emitters`.
    pub fn resolved_catchers(&self) -> Vec<(kq8_core::emitter::Catcher, usize)> {
        self.loaded_catchers.iter().filter_map(|(name, settings)| {
            let emitter = settings.emitter.as_deref().and_then(|target|
                self.loaded_emitters.iter().position(|(asset, live)|
                    live.is_some() && asset.name.eq_ignore_ascii_case(target)))?;
            let building = settings.interior.as_deref().and_then(|target|
                self.loaded_buildings.iter().find(|building|
                    building.name.eq_ignore_ascii_case(target)))?;
            Some((kq8_core::emitter::Catcher::new(name,
                building.bounds.0, building.bounds.1, building.placement), emitter))
        }).collect()
    }

    fn begin_emitter(&mut self, world: &mut WorldState, file: ResolvedFile, at: &str)
        -> Result<LoadStep, String>
    {
        use kq8_core::collide::{BoxCollider, ColliderKind, Placement as CorePlacement};
        let terrain = self.terrain.ok_or("ordered emitter needs installed terrain")?;
        let prepared = self.animated.ok_or("ordered emitter needs prepared particle models")?;
        let section = &file.sections[0];
        let mut placed = file.first;
        let key = placed.name.to_ascii_lowercase();
        if key.is_empty() || world.known.contains(&key) {
            return Err(format!("{}: emitter name {:?} is empty or already registered", file.label, placed.name));
        }
        let written = placed.position;
        let [x, y, _] = placed.position;
        placed.position = placed.grounded_position(|level|
            terrain.ground_at(level, x, y).map(|ground| ground.height));
        let settings = kq8_data::effects::EmitterSettings::from_section(section);
        for problem in &settings.problems {
            world.log(format!("{}[{}]: {problem}", file.label, placed.name));
        }
        let shape = settings.shape.as_ref().and_then(|shape| prepared.shapes.iter()
            .position(|(name, _)| name.eq_ignore_ascii_case(shape)));
        if settings.shape.is_some() && shape.is_none() {
            world.log(format!("{}[{}]: particle model {:?} is absent from the prepared cache",
                file.label, placed.name, settings.shape));
        }
        let particles = if shape.is_none() {
            None
        } else if let Some(follow) = settings.follow.as_deref() {
            world.place_of(follow).map(|target| kq8_core::emitter::Emitter::new_following(
                &placed.name, target.position, kq8_data::objects::angles_of(target.rotation),
                settings.clone(), &mut self.effects_rng))
        } else {
            Some(kq8_core::emitter::Emitter::new(&placed.name, placed.position,
                settings.clone(), &mut self.effects_rng))
        };
        let placement = CorePlacement {
            position: placed.position, rotation: kq8_data::objects::rotation(placed.angles),
        };
        world.register_loaded_prop(BoxCollider {
            name: placed.name.clone(), min: [0.0; 3], max: [0.0; 3], placement,
            kind: ColliderKind { collision_type: 0, collision_mask: 0,
                ball_stack: false, keep_on_ground: false },
        }, None);
        world.register_event_receiver(&placed.name);
        let init = section.get("script").map(str::trim)
            .filter(|script| !script.is_empty())
            .map(|script| (script.to_string(), vec![placed.name.clone(), "Init".into()]));
        let ground = [kq8_data::terrain::Level::Floor, kq8_data::terrain::Level::Surface]
            .map(|level| terrain.ground_at(level, x, y).map(|ground| ground.height));
        let asset = crate::load::EmitterAssets {
            name: placed.name.clone(), file: file.load.file,
            start_on_attack: false, start_on_projectile: false, start_on_load: false,
            written, position: placed.position, angles: placed.angles,
            settings, translucency: placed.translucency,
            haze: (placed.haze_solid, placed.haze_multiplier),
            too_far: placed.too_far,
            groups: [placed.groups_always, placed.groups_near, placed.groups_far],
            shape, ground,
        };
        world.log(format!("{at}: registered emitter {} from {} before Init at {:?}, {} particles",
            placed.name, file.label, placed.position,
            particles.as_ref().map_or(0, |emitter| emitter.particles.len())));
        self.loaded_emitters.push((asset, particles));
        Ok(LoadStep { result: "0".into(), init, continuation: None })
    }

    fn begin_general_anim(&mut self, world: &mut WorldState, mut file: ResolvedFile,
        class: &str, at: &str)
        -> Result<LoadStep, String>
    {
        use kq8_core::collide::{BoxCollider, ColliderKind, Placement as CorePlacement};
        let prepared = self.animated.ok_or("ordered animated object needs prepared frame data")?;
        let terrain = self.terrain.ok_or("ordered animated object needs installed terrain")?;
        let bounds = self.bounds.as_ref().ok_or("ordered animated object needs BOUNDS.KQ")?;
        let section = &file.sections[0];
        let key = file.first.name.to_ascii_lowercase();
        if key.is_empty() || world.known.contains(&key) {
            return Err(format!("{}: animated object name {:?} is empty or already registered",
                file.label, file.first.name));
        }
        let listed = kq8_data::objects::movement_loops(&file.sections, section)?
            .ok_or_else(|| format!("{}: {} has no animation list", file.label, file.first.name))?;
        let current = kq8_data::objects::current_loop(&file.sections, section)?
            .map_or(0, |line| line.movement);
        let recipe_index = animation_recipe(prepared, &file, &listed, None)?;
        let cached = &prepared.animated[recipe_index];
        let indexed: Vec<_> = listed.into_iter().zip(&cached.movements)
            .map(|((name, line), (_, _, i))| (name, line, *i)).collect();
        let [x, y, _] = file.first.position;
        file.first.position = file.first.grounded_position(|level|
            terrain.ground_at(level, x, y).map(|ground| ground.height));
        let shape = indexed.get(current).map_or("", |(_, line, _)| line.shape.as_str());
        let box_entry = bounds.lookup(&shape.to_ascii_lowercase())
            .or_else(|| bounds.lookup(&file.first.name));
        let (min, max) = box_entry.as_ref().map_or(([0.0; 3], [0.0; 3]), |entry| (entry.min, entry.max));
        let (collision_type, type_problem) = crate::load::collider_value(section,
            "colliderType", kq8_core::collide::DEFAULT_TYPE);
        let (collision_mask, mask_problem) = crate::load::collider_value(section,
            "colliderMask", kq8_core::collide::DEFAULT_MASK);
        for problem in [type_problem, mask_problem].into_iter().flatten() {
            world.log(format!("{}[{}]: {problem}", file.label, file.first.name));
        }
        let text = |key: &str| section.get(key)
            .map(|value| value.split(|ch: char| ch.is_whitespace() || ch == '#')
                .next().unwrap_or("").to_string())
            .filter(|value| !value.is_empty());
        let number = |key: &str| section.number(key).and_then(Result::ok);
        let placement = CorePlacement {
            position: file.first.position,
            rotation: kq8_data::objects::rotation(file.first.angles),
        };
        let mut asset = crate::load::AnimatedAssets {
            source_file: cached.source_file.clone(), placed: cached.placed, movements: indexed,
            alternate_lists: BTreeMap::new(), current,
            anim_names: (section.get("currAnimName").map(str::trim).map(str::to_string),
                section.get("nextAnimName").map(str::trim).map(str::to_string)),
            anim_pos: number("animPos").map(|value| value as f32),
            random: file.first.flags.as_deref()
                .and_then(|flags| flags.trim().parse::<u32>().ok())
                .is_some_and(|flags| flags & kq8_core::anim::RANDOM_START != 0),
            script: text("script"), once: false, character: None, lip_looks: Vec::new(),
        };
        let ranges = asset.append_alternate_lists();
        let binding = OrderedAnimation::from_actor(&file, recipe_index, &asset,
            prepared.object_animations.len())?;
        let movements = crate::actor_recipes::movements(&asset.movements, |index| {
            let animation = &prepared.object_animations[index];
            crate::actor_recipes::AnimationMotion {
                duration: animation.duration, steps: &animation.frame_transforms,
                first_in_file: animation.first_in_file, parts: &animation.frame_parts,
            }
        });
        let player = crate::actor_recipes::animated_player(&file.first.name, placement,
            &asset, movements, ranges, &mut self.animation_rng).player;
        let collider = BoxCollider {
            name: file.first.name.clone(), min, max, placement,
            kind: ColliderKind {
                collision_type: if box_entry.is_some() { collision_type } else { 0 },
                collision_mask: if box_entry.is_some() { collision_mask } else { 0 },
                ball_stack: number("collisionShape").is_some_and(|value| value == 1.0),
                keep_on_ground: file.first.keep_on_ground.level().is_some(),
            },
        };
        let clickable = (collision_type & kq8_core::click::CLICKABLE != 0 && box_entry.is_some()
            || asset.script.is_some()).then(|| {
            let mut click = kq8_core::active::Clickable::plain(&file.first.name,
                class, min, max, placement, collision_type);
            click.script = asset.script.clone();
            click.accepts_inventory = text("acceptsInventory");
            click.accept_all_items = number("acceptAllItems").is_some_and(|value| value != 0.0);
            click.too_far_away_action = number("tooFarAwayAction").map_or(0, |value| value as i64);
            click.do_not_point_at = number("doNotPointAt").is_some_and(|value| value != 0.0);
            click
        });
        let init = world.register_loaded_anim(kq8_core::active::AnimObject {
            player, script: asset.script, gone: false, character: None, translucency: None,
        }, collider, clickable);
        if init.is_none() {
            world.finish_saved_object_init(&file.first.name);
        }
        self.loaded_animations.push(binding);
        world.log(format!("{at}: registered animated object {} from {} before Init at {:?}",
            file.first.name, file.label, file.first.position));
        Ok(LoadStep { result: "0".into(), init, continuation: None })
    }

    fn begin_direct_character(&mut self, world: &mut WorldState, mut file: ResolvedFile, at: &str,
        listed: Option<(kq8_data::characters::MonsterLine, kq8_data::characters::MonsterType)>)
        -> Result<LoadStep, String>
    {
        let prepared = self.animated.ok_or("ordered character needs prepared animation data")?;
        let terrain = self.terrain.ok_or("ordered character needs installed terrain")?;
        let bounds = self.bounds.as_ref().ok_or("ordered character needs BOUNDS.KQ")?;
        if let Some((line, _)) = &listed {
            file.first.name = line.name.clone();
            file.first.position = line.position;
            file.first.angles[2] = line.heading;
            file.first.z_on_ground = (line.position[2] == -1.0)
                .then_some(kq8_data::terrain::Level::Floor);
            file.first.missing_loc = [false; 3];
        }
        let section = &file.sections[0];
        let name = file.first.name.clone();
        let key = name.to_ascii_lowercase();
        if key.is_empty() || world.known.contains(&key) {
            return Err(format!("{}: character name {name:?} is empty or already registered", file.label));
        }
        let keys = kq8_data::characters::CharacterKeys::from_section(section)
            .ok_or_else(|| format!("{}: no character keys", file.label))?;
        let anim_file = keys.anim_file.as_deref()
            .ok_or_else(|| format!("{}[{name}]: no animFile", file.label))?;
        let bytes = match self.source.load(anim_file) {
            Some(result) => result?.1,
            None => std::fs::read(self.game.find(&format!("GAME/Kq/{anim_file}"))
                .ok_or_else(|| format!("{}[{name}]: {anim_file} not found", file.label))?)
                .map_err(|e| format!("{}[{name}]: {anim_file}: {e}", file.label))?,
        };
        let list = kq8_data::characters::AnimList::parse(&bytes)?;
        let current = list.current(section.get("currAnimName"))?.movement;
        let skin = listed.as_ref().and_then(|(line, _)| line.skin.clone()).or_else(|| keys.skin.clone());
        let recipe_index = animation_recipe(prepared, &file, &list.movements, skin.as_ref())?;
        let cached = &prepared.animated[recipe_index];
        let mut indexed: Vec<_> = list.movements.into_iter().zip(&cached.movements)
            .map(|((name, line), (_, _, i))| (name, line, *i)).collect();
        indexed.extend(cached.movements.iter().filter(|(name, _, _)|
            name.starts_with(kq8_core::character_ai::IDLE_PREFIX)).cloned());
        let [x, y, _] = file.first.position;
        file.first.position = file.first.grounded_position(|level|
            terrain.ground_at(level, x, y).map(|ground| ground.height));
        if keys.class == kq8_data::characters::Class::MandragorRoot {
            let mut tree_name = name.clone();
            tree_name.pop();
            tree_name.push('t');
            if let (Some(offset), Some(tree)) =
                (keys.mandragor_offset, world.place_of(&tree_name))
            {
                let pose = kq8_core::character::mandragor_root_pose(tree, offset);
                file.first.position = pose.position;
                file.first.angles = [0.0; 3];
                file.first.z_on_ground = None;
                file.first.keep_on_ground = kq8_data::objects::KeepOnGround::Off;
                world.log(format!("{at}: Mandragor root {name} attached to {tree_name} at {:?}",
                    pose.position));
            }
        }
        let lips = match kq8_data::characters::Lips::of(&file.sections, &keys) {
            Some(Ok(lips)) => Some(lips),
            Some(Err(problem)) => {
                world.log(format!("{}[{name}]: lips: {problem}; no mouth change", file.label));
                None
            }
            None => None,
        };
        let world_mask = kq8_data::characters::shadow_mask_setting(
            &crate::option_settings::effective_script(self.game))
            .unwrap_or(kq8_data::characters::BUILT_IN_SHADOW_MASK);
        let character_assets = crate::load::CharacterAssets {
            box_type: listed.as_ref().map(|(_, kind)| kind.name.clone()).or_else(|| keys.monster_type.clone()),
            from: format!("{} ({at})", file.label),
            wanders: listed.as_ref().map_or(keys.wanders, |(line, kind)|
                line.movement.clone().or(kind.movement.clone()).wanders()),
            birth_delay: listed.as_ref().map_or(keys.birth_delay, |(line, kind)|
                line.birth_delay.or(kind.birth_delay)),
            unborn: indexed.iter().any(|(name, _, _)| name.eq_ignore_ascii_case("Birth"))
                && !indexed.iter().any(|(name, _, _)| name.eq_ignore_ascii_case("PreBirth")),
            lips, skin,
            ai: listed.as_ref().map_or_else(|| kq8_data::characters::AiSettings::from_keys(&keys),
                |(line, kind)| kq8_data::characters::AiSettings::from_line(&keys, line, kind)),
            fight: listed.as_ref().map(|(line, kind)|
                kq8_data::characters::FightSettings::from_line(&keys, line, kind, &prepared.items.types)),
            combat_scaled: self.combat_apply,
            casts_shadow: kq8_data::characters::casts_shadow(world_mask, keys.shadow_mask,
                true, file.first.translucency),
            keys,
        };
        let script = section.get("script").map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let (goodbye, welcome_back) = (character_assets.keys.goodbye, character_assets.keys.welcome_back);
        let mut asset = crate::load::AnimatedAssets {
            source_file: cached.source_file.clone(), placed: cached.placed,
            movements: indexed, alternate_lists: cached.alternate_lists.clone(), current,
            anim_names: (section.get("currAnimName").map(str::trim).map(str::to_string),
                section.get("nextAnimName").map(str::trim).map(str::to_string)),
            anim_pos: section.number("animPos").and_then(Result::ok).map(|v| v as f32),
            random: file.first.flags.as_deref().and_then(|v| v.trim().parse::<u32>().ok())
                .is_some_and(|flags| flags & kq8_core::anim::RANDOM_START != 0),
            script: script.clone(), once: false, character: Some(character_assets),
            lip_looks: Vec::new(),
        };
        let ranges = asset.append_alternate_lists();
        let binding = OrderedAnimation::from_actor(&file, recipe_index, &asset,
            prepared.object_animations.len())?;
        let movements = crate::actor_recipes::movements(&asset.movements, |index| {
            let animation = &prepared.object_animations[index];
            crate::actor_recipes::AnimationMotion {
                duration: animation.duration, steps: &animation.frame_transforms,
                first_in_file: animation.first_in_file, parts: &animation.frame_parts,
            }
        });
        let placement = kq8_core::collide::Placement {
            position: file.first.position,
            rotation: kq8_data::objects::rotation(file.first.angles),
        };
        let player = crate::actor_recipes::animated_player(&name, placement, &asset,
            movements, ranges, &mut self.animation_rng).player;
        let character = asset.character.as_ref().map(|assets| {
            let box_type = assets.box_type.as_deref();
            let bound = box_type.and_then(|kind| bounds.lookup(kind))
                .or_else(|| bounds.lookup(&name)).map(|entry| (entry.min, entry.max));
            crate::actor_recipes::character(&file.first, assets, &player, bound)
        });
        let init = world.register_loaded_character(kq8_core::active::AnimObject {
            player, script, gone: false, character, translucency: None,
        }, goodbye, welcome_back);
        self.loaded_animations.push(binding);
        world.log(format!("{at}: registered direct character {name} from {} before Init at {:?}",
            file.label, file.first.position));
        Ok(LoadStep { result: "0".into(), init, continuation: None })
    }

    fn begin_monster_list(&mut self, world: &mut WorldState, file: ResolvedFile,
        vars: &Vars, at: &str) -> Result<LoadStep, String>
    {
        let count = file.sections[0].number("numMonsters")
            .ok_or_else(|| format!("{}: no numMonsters", file.label))??;
        if !count.is_finite() || count < 0.0 || count.fract() != 0.0 {
            return Err(format!("{}: invalid numMonsters {count}", file.label));
        }
        if self.monster_types.is_none() {
            let path = self.game.find("GAME/Kq/Monstats.mtl")
                .ok_or("GAME/Kq/Monstats.mtl not found")?;
            let bytes = std::fs::read(path).map_err(|e| format!("Monstats.mtl: {e}"))?;
            let (types, problems) = kq8_data::characters::MonsterTypes::parse(&bytes);
            for problem in problems { world.log(format!("Monstats.mtl: {problem}")); }
            self.monster_types = Some(types);
        }
        let token = self.next_token;
        self.next_token = self.next_token.checked_add(1).ok_or("monster-list continuation ID overflow")?;
        world.log(format!("{at}: begin ordered monster list {} with {count} rows", file.label));
        self.monster_lists.insert(token, PendingMonsterList {
            label: file.label, section: file.sections[0].clone(),
            next: 0, count: count as usize, at: at.to_string(),
        });
        let init = self.next_monster_or_done(world, token, vars)?;
        Ok(LoadStep { result: "0".into(), init,
            continuation: self.monster_lists.contains_key(&token).then_some(token) })
    }

    fn next_monster_or_done(&mut self, world: &mut WorldState, token: u64,
        vars: &Vars) -> Result<Option<InitCall>, String>
    {
        loop {
            let Some(pending) = self.monster_lists.get_mut(&token) else { return Ok(None) };
            if pending.next == pending.count {
                world.log(format!("{}: finished ordered monster list {} ({} rows)",
                    pending.at, pending.label, pending.count));
                self.monster_lists.remove(&token);
                return Ok(None);
            }
            let row = format!("monster{}", pending.next);
            pending.next += 1;
            let (label, at, raw) = (pending.label.clone(), pending.at.clone(),
                pending.section.get(&row).map(str::to_string));
            let Some(raw) = raw else {
                world.log(format!("{label}: no {row}; nothing made"));
                continue;
            };
            let value = vars.expand_value(&raw)
                .map_err(|unknown| format!("{label} {row}: variable {unknown} is undefined"))?;
            let line = match kq8_data::characters::MonsterLine::parse(&row, &value) {
                Ok(line) => line,
                Err(problem) => {
                    world.log(format!("{label}: {problem}; nothing made"));
                    continue;
                }
            };
            let Some(kind) = self.monster_types.as_ref().and_then(|types|
                types.find(&line.type_name).map(|(kind, _)| kind.clone())) else {
                world.log(format!("{label} {row}: KQMonster::add - Monster type undefined ('{}'); nothing made",
                    line.type_name));
                continue;
            };
            let words = vec!["loadKQ".to_string(), kind.file.clone()];
            let source_at = format!("{label} {row} line 0");
            let resolved = resolve_installed_load(self.game, self.source, &words, vars, &source_at)?;
            let step = self.begin_direct_character(world, resolved, &at, Some((line, kind)))?;
            if let Some(init) = step.init { return Ok(Some(init)); }
        }
    }

    fn begin_interior(&mut self, world: &mut WorldState, file: ResolvedFile, at: &str)
        -> Result<LoadStep, String>
    {
        let terrain = self.terrain.ok_or("ordered interior needs installed terrain")?;
        let section = &file.sections[0];
        let mut placed = file.first;
        let key = placed.name.to_ascii_lowercase();
        if key.is_empty() || world.known.contains(&key) {
            return Err(format!("{}: interior name {:?} is empty or already registered", file.label, placed.name));
        }
        let shape = placed.shape.as_deref()
            .filter(|shape| shape.to_ascii_lowercase().ends_with(".dig"))
            .ok_or_else(|| format!("{}: interior {} needs a .dig shape", file.label, placed.name))?;
        let (_, bytes) = self.source.load(shape)
            .ok_or_else(|| format!("{}: interior shape {shape} not found", file.label))??;
        let dig = kq8_data::building::Building::parse(&bytes)
            .map_err(|error| format!("{}: {shape}: {error}", file.label))?;
        let [x, y, _] = placed.position;
        placed.position = placed.grounded_position(|level|
            terrain.ground_at(level, x, y).map(|ground| ground.height));
        let placement = kq8_core::collide::Placement {
            position: placed.position,
            rotation: kq8_data::objects::rotation(placed.angles),
        };
        let collider = kq8_core::collide::BuildingCollider::new(&placed.name, &dig, placement);
        let (collision_type, problem) = crate::load::collider_value(section,
            "colliderType", crate::load::BUILDING_TYPE);
        if let Some(problem) = problem {
            world.log(format!("{}[{}]: {problem}", file.label, placed.name));
        }
        let text = |key: &str| section.get(key)
            .map(|value| value.split(|ch: char| ch.is_whitespace() || ch == '#')
                .next().unwrap_or("").to_string())
            .filter(|value| !value.is_empty());
        let number = |key: &str| section.number(key).and_then(Result::ok);
        let building = kq8_core::active::ActiveBuilding {
            name: placed.name.clone(), collision_type,
            script: text("script"), accepts_inventory: text("acceptsInventory"),
            accept_all_items: number("acceptAllItems").is_some_and(|value| value != 0.0),
            too_far_away_action: number("tooFarAwayAction")
                .map_or(kq8_core::active::BUILDING_TOO_FAR_AWAY_ACTION, |value| value as i64),
            do_not_point_at: number("doNotPointAt").is_some_and(|value| value != 0.0),
            bounds: collider.bounds, placement,
        };
        let init = world.register_loaded_building(building);
        world.interior_lighting.insert(key.clone(),
            number("usingAltLighting").is_some_and(|value| value != 0.0));
        if let Some(value) = number("footsoundType") {
            world.footstep_types.insert(key, value as i64);
        }
        self.loaded_buildings.push(collider);
        world.log(format!("{at}: registered interior {} from {} before Init at {:?}",
            placed.name, file.label, placed.position));
        Ok(LoadStep { result: "0".into(), init, continuation: None })
    }

    fn begin_animated(&mut self, world: &mut WorldState, mut file: ResolvedFile,
        kind: crate::actor_recipes::AnimatedActorKind, at: &str) -> Result<LoadStep, String>
    {
        let prepared = self.animated.ok_or("ordered animated actor needs prepared animation data")?;
        let section = &file.sections[0];
        let movement_lines = kq8_data::objects::movement_loops(&file.sections, section)?
            .ok_or_else(|| format!("{}: {} has no animation list", file.label, file.first.name))?;
        let current = kq8_data::objects::current_loop(&file.sections, section)
            .ok().flatten().map_or(0, |line| line.movement);
        let mut indexed = Vec::with_capacity(movement_lines.len());
        for (name, line) in movement_lines {
            let index = prepared.doors.iter().flat_map(|actor| &actor.movements)
                .find(|(_, cached, _)| cached.shape.eq_ignore_ascii_case(&line.shape)
                    && cached.sequence.eq_ignore_ascii_case(&line.sequence))
                .map(|(_, _, index)| *index)
                .ok_or_else(|| format!("{}: no prepared animation {} / {} for {}",
                    file.label, line.shape, line.sequence, file.first.name))?;
            if prepared.door_animations.get(index).is_none() {
                return Err(format!("{}: prepared animation index {index} is missing", file.label));
            }
            indexed.push((name, line, index));
        }
        if let Some(terrain) = self.terrain {
            let [x, y, _] = file.first.position;
            file.first.position = file.first.grounded_position(|level|
                terrain.ground_at(level, x, y).map(|ground| ground.height));
        } else if file.first.position[2] == -1.0 {
            let [x, y, _] = file.first.position;
            file.first.position[2] = self.floor.and_then(|floor| floor(x, y))
                .ok_or_else(|| format!("{}: {} needs a floor height before registration", file.label, file.first.name))?;
        }
        let (mut fields, problems) = crate::actor_recipes::animated_actor_fields(
            section, file.first, indexed, current, kind);
        for problem in problems { world.log(format!("{}[{}]: {problem}", file.label, fields.placement.name)); }
        let bounds = self.bounds.as_ref().ok_or("ordered animated actor needs BOUNDS.KQ")?;
        fields.bounds = bounds.lookup(&fields.shape.to_ascii_lowercase())
            .or_else(|| bounds.lookup(&fields.placement.name))
            .map(|entry| (entry.min, entry.max));
        let movements = crate::actor_recipes::movements(&fields.movements, |index| {
            let animation = &prepared.door_animations[index];
            crate::actor_recipes::AnimationMotion {
                duration: animation.duration, steps: &animation.frame_transforms,
                first_in_file: true, parts: &[],
            }
        });
        let name = fields.placement.name.clone();
        let indices = fields.movements.iter().map(|(_, _, index)| *index).collect();
        let key = name.to_ascii_lowercase();
        if key.is_empty() || world.known.contains(&key) {
            return Err(format!("{}: animated actor name {name:?} is empty or already registered", file.label));
        }
        let init = match kind {
            crate::actor_recipes::AnimatedActorKind::Door =>
                world.register_loaded_door(crate::actor_recipes::door(&fields, movements)),
            crate::actor_recipes::AnimatedActorKind::Chest => {
                let settings = fields.chest.clone().expect("chest recipe has settings");
                world.register_loaded_chest(crate::actor_recipes::chest(&fields, settings, movements))
            }
            crate::actor_recipes::AnimatedActorKind::ScriptedObject =>
                world.register_loaded_object(crate::actor_recipes::scripted_object(&fields, movements)),
        };
        if init.is_none() {
            world.finish_saved_object_init(&name);
        }
        self.loaded_door_frames.push(OrderedDoorFrames { name: name.clone(), kind, indices });
        world.log(format!("{at}: registered animated {name} from {} before Init", file.label));
        Ok(LoadStep { result: "0".into(), init, continuation: None })
    }

    fn begin_plain_prop(&mut self, world: &mut WorldState, file: ResolvedFile, class: &str, at: &str)
        -> Result<LoadStep, String>
    {
        use kq8_core::collide::{BoxCollider, ColliderKind, Placement as CorePlacement};
        let terrain = self.terrain.ok_or("ordered still prop needs installed terrain")?;
        let bounds = self.bounds.as_ref().ok_or("ordered still prop needs BOUNDS.KQ")?;
        let section = &file.sections[0];
        let mut placed = file.first;
        let key = placed.name.to_ascii_lowercase();
        let persistent = class == "KQObject" || class == "KQBoulder";
        let saved = (self.persist_props && persistent).then(|| self.saved_props
            .and_then(|props| props.get(&key).copied())).flatten();
        if let Some(place) = saved {
            crate::actor_recipes::apply_kept_prop(&mut placed, place);
            world.log(format!("{at}: restored prop {} at {:?} before registration", placed.name, placed.position));
        }
        let shape = placed.shape.as_deref()
            .filter(|shape| shape.to_ascii_lowercase().ends_with(".kqs"))
            .ok_or_else(|| format!("{}: {class} {} needs a still .kqs shape", file.label, placed.name))?;
        let [x, y, _] = placed.position;
        placed.position = placed.grounded_position(|level|
            terrain.ground_at(level, x, y).map(|ground| ground.height));
        if key.is_empty() || world.known.contains(&key) {
            return Err(format!("{}: prop name {:?} is empty or already registered", file.label, placed.name));
        }
        let (collision_type, type_problem) = crate::load::collider_value(section, "colliderType", kq8_core::collide::DEFAULT_TYPE);
        let (collision_mask, mask_problem) = crate::load::collider_value(section, "colliderMask", kq8_core::collide::DEFAULT_MASK);
        for problem in [type_problem, mask_problem].into_iter().flatten() {
            world.log(format!("{}[{}]: {problem}", file.label, placed.name));
        }
        let text = |key: &str| section.get(key)
            .map(|v| v.split(|c: char| c.is_whitespace() || c == '#').next().unwrap_or("").to_string())
            .filter(|v| !v.is_empty());
        let number = |key: &str| section.number(key).and_then(Result::ok);
        let script = text("script");
        let box_entry = bounds.lookup(&shape.to_ascii_lowercase())
            .or_else(|| bounds.lookup(&placed.name));
        let (min, max) = box_entry.as_ref().map_or(([0.0; 3], [0.0; 3]), |entry| (entry.min, entry.max));
        let placement = CorePlacement {
            position: placed.position,
            rotation: kq8_data::objects::rotation(placed.angles),
        };
        let collider = BoxCollider {
            name: placed.name.clone(), min, max, placement,
            kind: ColliderKind {
                collision_type: if box_entry.is_some() { collision_type } else { 0 },
                collision_mask: if box_entry.is_some() { collision_mask } else { 0 },
                ball_stack: number("collisionShape").is_some_and(|v| v == 1.0),
                keep_on_ground: placed.keep_on_ground.level().is_some(),
            },
        };
        let clickable = (box_entry.is_some() && collision_type & kq8_core::click::CLICKABLE != 0
            || script.is_some()).then(|| {
            let mut actor = kq8_core::active::Clickable::plain(
                &placed.name, class, min, max, placement, collision_type);
            actor.script = script;
            actor.accepts_inventory = text("acceptsInventory");
            actor.accept_all_items = number("acceptAllItems").is_some_and(|v| v != 0.0);
            actor.too_far_away_action = number("tooFarAwayAction").map_or(0, |v| v as i64);
            actor.do_not_point_at = number("doNotPointAt").is_some_and(|v| v != 0.0);
            actor
        });
        if self.persist_props && persistent {
            world.prop_placements.insert(key.clone(), saved);
            world.persistent_stat_objects.insert(key);
        }
        let init = world.register_loaded_prop(collider, clickable);
        if saved.is_some() { self.restored_props.insert(placed.name.to_ascii_lowercase()); }
        world.log(format!("{at}: registered prop {} from {} before Init at {:?}, box {}",
            placed.name, file.label, placed.position, box_entry.is_some()));
        Ok(LoadStep { result: "0".into(), init, continuation: None })
    }

    fn begin_hazer(&mut self, world: &mut WorldState, mut file: ResolvedFile, at: &str)
        -> Result<LoadStep, String>
    {
        use kq8_core::collide::{BoxCollider, ColliderKind, Placement as CorePlacement};
        let section = &file.sections[0];
        let name = file.first.name.clone();
        let key = name.to_ascii_lowercase();
        if key.is_empty() || world.known.contains(&key) {
            return Err(format!("{}: KQHazer name {name:?} is empty or already registered", file.label));
        }
        let number = |key: &str| -> Result<f32, String> {
            let value = section.number(key).ok_or_else(||
                format!("{}[{name}]: KQHazer needs {key}", file.label))?
                .map_err(|error| format!("{}[{name}]: invalid {key}: {error}", file.label))? as f32;
            if !value.is_finite() { return Err(format!("{}[{name}]: {key} is not finite", file.label)); }
            Ok(value)
        };
        let radius = number("radius")?;
        let inner_radius = number("innerRadius")?;
        let center_factor = number("hazeCenterFactor")?;
        let mask = number("colliderMask")?;
        if mask < 0.0 || mask.fract() != 0.0 || mask > u32::MAX as f32 {
            return Err(format!("{}[{name}]: invalid colliderMask {mask}", file.label));
        }
        if let Some(terrain) = self.terrain {
            let [x, y, _] = file.first.position;
            file.first.position = file.first.grounded_position(|level|
                terrain.ground_at(level, x, y).map(|ground| ground.height));
        }
        let hazer = kq8_core::hazer::Hazer::new(name.clone(), file.first.position,
            radius, inner_radius, center_factor, mask as u32)?;
        world.register_loaded_prop(BoxCollider {
            name: name.clone(), min: [0.0; 3], max: [0.0; 3],
            placement: CorePlacement::at(file.first.position),
            kind: ColliderKind { collision_type: 0, collision_mask: 0,
                ball_stack: false, keep_on_ground: false },
        }, None);
        world.register_event_receiver(&name);
        world.log(format!("{at}: registered KQHazer {name} from {} at {:?}, radius {:.0}, inner {:.0}, factor {:.2}, mask {:#x}",
            file.label, hazer.center, hazer.radius, hazer.inner_radius,
            hazer.center_factor, hazer.collision_mask));
        world.hazers.push(hazer);
        let init = section.get("script").map(str::trim).filter(|name| !name.is_empty())
            .map(|script| (script.to_string(), vec![name, "Init".into()]));
        Ok(LoadStep { result: "0".into(), init, continuation: None })
    }

    fn begin_river_control(&mut self, world: &mut WorldState, file: ResolvedFile, at: &str)
        -> Result<LoadStep, String>
    {
        let section = &file.sections[0];
        let name = file.first.name;
        let key = name.to_ascii_lowercase();
        if key.is_empty() || world.known.contains(&key) {
            return Err(format!("{}: RiverControl name {name:?} is empty or already registered", file.label));
        }
        let number = |key: &str| section.number(key).and_then(Result::ok)
            .map(|value| value as f32).unwrap_or(0.0);
        let min = [number("BBMinX"), number("BBMinY"), number("BBMinZ")];
        let max = [number("BBMaxX"), number("BBMaxY"), number("BBMaxZ")];
        let placement = kq8_core::collide::Placement {
            position: file.first.position,
            rotation: kq8_data::objects::rotation(file.first.angles),
        };
        let mut control = kq8_core::active::Clickable::plain(
            &name, "RiverControl", min, max, placement, kq8_core::click::CLICKABLE);
        control.accepts_inventory = section.get("acceptsInventory").map(str::trim).map(str::to_string);
        let init = world.register_loaded_clickable(control);
        world.log(format!("{at}: registered RiverControl {name} from {} at {:?}, click box {:?}..{:?}",
            file.label, placement.position, min, max));
        Ok(LoadStep { result: "0".into(), init, continuation: None })
    }

    fn next_contact_or_init(&mut self, world: &mut WorldState, token: u64) -> Option<InitCall> {
        let pending = self.pending.get_mut(&token)?;
        while let Some(contact) = self.contacts.get(pending.next_contact) {
            pending.next_contact += 1;
            if let Some(call) = world.register_trap_contact(pending.index, contact) {
                return Some(call);
            }
        }
        if let Some(init) = pending.init.take() { return Some(init); }
        if !pending.scripted { world.finish_loaded_trap_init(pending.index); }
        self.pending.remove(&token);
        None
    }
}

impl StartupAssets for InstalledStartupAssets<'_> {
    fn read_script(&self, name: &str) -> Option<Vec<u8>> {
        self.source.load(name).and_then(Result::ok).map(|(_, bytes)| bytes)
    }

    fn prepare_world(&mut self, world: &mut WorldState) -> Result<(), String> {
        if world.items.types.types.is_empty() {
            let mut log = crate::log::Log::create("ordered-item-types")
                .map_err(|error| format!("ordered item types log: {error}"))?;
            log.quiet = true;
            world.items = crate::load::item_types(self.game, &mut log);
            if world.items.types.types.is_empty() {
                return Err("ordered startup found no installed item types".into());
            }
        }
        if world.heights.is_none() {
            let terrain = self.terrain.ok_or("ordered startup needs installed terrain for item heights")?.clone();
            world.heights = Some(Box::new(move |x, y, floor| {
                let level = if floor { kq8_data::terrain::Level::Floor }
                    else { kq8_data::terrain::Level::Surface };
                terrain.ground_at(level, x, y).map(|ground| ground.height)
            }));
        }
        Ok(())
    }

    fn presentation(&mut self, event: StartupPresentationEvent) {
        self.presentation.push(event);
    }

    fn activate_persist_manager(&mut self, on: bool) {
        self.persist_props = on;
    }

    fn set_combat_apply(&mut self, on: bool) {
        self.combat_apply = on;
    }

    fn set_load_progress(&mut self, percent: Option<f32>) -> Option<u32> {
        let meter = self.progress.as_ref()?;
        let now = meter.load(Ordering::Relaxed);
        let next = percent.map_or(now.saturating_add(1), |value|
            value.clamp(0.0, 100.0) as u32).min(100);
        meter.store(next, Ordering::Relaxed);
        Some(next)
    }

    fn restored_prop(&self, name: &str) -> bool {
        self.restored_props.contains(&name.to_ascii_lowercase())
    }

    fn begin_load(&mut self, world: &mut WorldState, words: &[String], vars: &Vars, at: &str) -> Result<LoadStep, String> {
        let mut file = resolve_installed_load(self.game, self.source, words, vars, at)?;
        if !file.unresolved.is_empty() {
            return Err(format!("{}: unresolved .kq values {:?}", file.label, file.unresolved));
        }
        let animated_class = file.first.class.as_deref().is_some_and(|class|
            ["KQDoor", "KQChest", "KQAnimObject"].iter()
                .any(|animated| class.eq_ignore_ascii_case(animated)));
        let kept = animated_class.then(|| self.kept
            .and_then(|states| states.get(&file.first.name.to_ascii_lowercase()))).flatten();
        if let Some(state) = kept {
            crate::actor_recipes::apply_kept_animated(&mut file.sections[0], &mut file.first, state);
            world.log(format!("{at}: restored animated {} movement {} phase {:.4} before registration",
                file.first.name, state.movement, state.phase));
        }
        let class_name = file.first.class.clone().unwrap_or_default();
        let class = class_name.as_str();
        if class.eq_ignore_ascii_case("KQMonsterManager") {
            return self.begin_monster_list(world, file, vars, at);
        }
        if class.eq_ignore_ascii_case("KQCamMover") {
            let terrain = self.terrain.ok_or("ordered camera needs installed terrain")?;
            let mut placed = file.first;
            if !placed.name.eq_ignore_ascii_case("KQCamera") {
                return Err(format!("{}: camera load has unexpected name {}", file.label, placed.name));
            }
            if world.known.contains("kqcamera") {
                return Err(format!("{}: KQCamera was already placed", file.label));
            }
            let [x, y, _] = placed.position;
            placed.position = placed.grounded_position(|level|
                terrain.ground_at(level, x, y).map(|ground| ground.height));
            world.register_loaded_prop(kq8_core::collide::BoxCollider {
                name: placed.name.clone(), min: [0.0; 3], max: [0.0; 3],
                placement: kq8_core::collide::Placement {
                    position: placed.position,
                    rotation: kq8_data::objects::rotation(placed.angles),
                },
                kind: kq8_core::collide::ColliderKind {
                    collision_type: 0, collision_mask: 0, ball_stack: false,
                    keep_on_ground: false,
                },
            }, None);
            world.log(format!("{at}: registered camera {} from {} at {:?}",
                placed.name, file.label, placed.position));
            return Ok(LoadStep { result: "0".into(), init: None, continuation: None });
        }
        if class.eq_ignore_ascii_case("KQConner") {
            let prepared = self.animated.and_then(|objects| objects.connor.as_ref())
                .ok_or("ordered Connor needs prepared model and animation data")?;
            let (min, max) = prepared.1.collision_box
                .ok_or("ordered Connor needs the installed collision box")?;
            let terrain = self.terrain.ok_or("ordered Connor needs installed terrain")?;
            let mut placed = file.first;
            if !placed.name.eq_ignore_ascii_case("Connor") {
                return Err(format!("{}: Connor load has unexpected name {}", file.label, placed.name));
            }
            if self.loaded_connor.is_some() || world.connor_at.is_some() {
                return Err(format!("{}: Connor was already placed", file.label));
            }
            let [x, y, _] = placed.position;
            placed.position = placed.grounded_position(|level|
                terrain.ground_at(level, x, y).map(|ground| ground.height));
            world.register_loaded_connor(placed.position, placed.angles[2]);
            let (start_items, problems) = crate::load::connor_inventory(&file.sections, &file.sections[0]);
            for problem in problems {
                world.log(format!("{at}: Connor inventory: {problem}"));
            }
            for item in start_items {
                world.items.add_named(&item.name, &item.kind, item.quantity, item.user_id,
                    kq8_core::item::Place::Carried("Connor".into()))
                    .map_err(|error| format!("{}: Connor inventory {}: {error}", file.label, item.name))?;
                world.register_event_receiver(&item.name);
                world.known.insert(item.name.to_ascii_lowercase());
                world.log(format!("{at}: Connor inventory registered {} ({})",
                    item.name, item.kind));
            }
            if !self.contacts.iter().any(|contact| contact.name.eq_ignore_ascii_case("Connor")) {
                self.contacts.push(RegistrationContact {
                    name: placed.name.clone(), collision_type: kq8_core::collide::CONNOR_TYPE,
                    collision_detail: 2, active: true, position: placed.position,
                    min, max, shape: kq8_core::trap::RegistrationShape::Balls(
                        kq8_core::collide::BallStack::from_box(min, max)),
                });
            }
            world.log(format!("{at}: registered Connor from {} before following loads at {:?}",
                file.label, placed.position));
            self.loaded_connor = Some(placed);
            return Ok(LoadStep { result: "0".into(), init: None, continuation: None });
        }
        if ["KQDoor", "KQChest", "KQAnimObject"].iter()
            .any(|candidate| class.eq_ignore_ascii_case(candidate))
        {
            if let Some(shape) = still_movement_shape(&file)? {
                file.first.shape = Some(shape);
                world.log(format!("{at}: {} is a single stopped movement; registered as still {class}",
                    file.first.name));
                return self.begin_plain_prop(world, file, class, at);
            }
        }
        if class.eq_ignore_ascii_case("KQDoor") {
            return self.begin_animated(world, file, crate::actor_recipes::AnimatedActorKind::Door, at);
        }
        if class.eq_ignore_ascii_case("KQChest") {
            return self.begin_animated(world, file, crate::actor_recipes::AnimatedActorKind::Chest, at);
        }
        if class.eq_ignore_ascii_case("KQAnimObject") {
            let current = kq8_data::objects::current_loop(&file.sections, &file.sections[0])
                .ok().flatten();
            if crate::actor_recipes::scripted_animated_role(&file.sections[0], current.as_ref(),
                kept.is_some_and(|state| state.collision_type.is_some()))
                == crate::actor_recipes::ScriptedAnimatedRole::Interactive
            {
                return self.begin_animated(world, file,
                    crate::actor_recipes::AnimatedActorKind::ScriptedObject, at);
            }
            return self.begin_general_anim(world, file, "KQAnimObject", at);
        }
        if class.eq_ignore_ascii_case("KQPushTile") {
            let name = file.first.name.clone();
            let tile_pos = file.first.tile_pos.ok_or_else(||
                format!("{}[{name}]: KQPushTile has no tilepos", file.label))?;
            let step = self.begin_general_anim(world, file, "KQPushTile", at)?;
            self.loaded_push_tiles.push((name, tile_pos));
            return Ok(step);
        }
        if class.eq_ignore_ascii_case(kq8_core::tile_objects::LAVA_CLASS) {
            let key = file.first.name.to_ascii_lowercase();
            let step = self.begin_general_anim(world, file, kq8_core::tile_objects::LAVA_CLASS, at)?;
            world.lava_tiles.insert(key, kq8_core::tile_objects::LavaTile::default());
            return Ok(step);
        }
        if class.eq_ignore_ascii_case(kq8_core::tile_objects::SWAMP_CLASS) {
            let key = file.first.name.to_ascii_lowercase();
            let tile = kq8_core::tile_objects::SwampTile::from_section(&file.sections[0])
                .ok_or("KQSwampTile keys could not be read")?;
            let animated = kq8_data::objects::movement_loops(&file.sections, &file.sections[0])?.is_some();
            let step = if animated {
                self.begin_general_anim(world, file, kq8_core::tile_objects::SWAMP_CLASS, at)?
            } else {
                self.begin_plain_prop(world, file, kq8_core::tile_objects::SWAMP_CLASS, at)?
            };
            world.swamp_tiles.insert(key, tile);
            return Ok(step);
        }
        if kq8_data::characters::Class::of(class).is_some() {
            return self.begin_direct_character(world, file, at, None);
        }
        if class.eq_ignore_ascii_case("KQObject") {
            return self.begin_plain_prop(world, file, "KQObject", at);
        }
        if class.eq_ignore_ascii_case("KQBoulder") {
            if file.first.shape.is_none() {
                file.first.shape = kq8_data::objects::current_loop(&file.sections, &file.sections[0])?
                    .map(|movement| movement.shape);
            }
            return self.begin_plain_prop(world, file, "KQBoulder", at);
        }
        if class.eq_ignore_ascii_case("KQInterior") {
            return self.begin_interior(world, file, at);
        }
        if class.eq_ignore_ascii_case("KQHazer") {
            return self.begin_hazer(world, file, at);
        }
        if class.eq_ignore_ascii_case("RiverControl") {
            return self.begin_river_control(world, file, at);
        }
        if class.eq_ignore_ascii_case("KQParticleCatcher") {
            let name = file.first.name;
            let key = name.to_ascii_lowercase();
            if key.is_empty() || world.known.contains(&key) {
                return Err(format!("{}: catcher name {name:?} is empty or already registered", file.label));
            }
            let settings = kq8_data::effects::CatcherSettings::from_section(&file.sections[0]);
            let init = file.sections[0].get("script")
                .map(str::trim).filter(|script| !script.is_empty())
                .map(|script| (script.to_string(), vec![name.clone(), "Init".into()]));
            world.known.insert(key);
            world.register_event_receiver(&name);
            world.log(format!("{at}: registered catcher {name} from {} with emitter {:?} and interior {:?}; references deferred",
                file.label, settings.emitter, settings.interior));
            self.loaded_catchers.push((name, settings));
            return Ok(LoadStep { result: "0".into(), init, continuation: None });
        }
        if class.eq_ignore_ascii_case("KQEmitter") {
            return self.begin_emitter(world, file, at);
        }
        if class.eq_ignore_ascii_case("KQTerrainAnimator") {
            let materials = self.materials.ok_or("ordered terrain animator needs installed materials")?;
            let name = file.first.name;
            let key = name.to_ascii_lowercase();
            if key.is_empty() || world.known.contains(&key) {
                return Err(format!("{}: terrain animator name {name:?} is empty or already registered", file.label));
            }
            let settings = kq8_data::effects::AnimatorSettings::from_section(&file.sections[0]);
            let (squares, mut notes) = kq8_core::ground_anim::choose_squares(&settings, materials);
            let (animator, more) = kq8_core::ground_anim::GroundAnimator::new(&name, &settings, squares, 0.0);
            notes.extend(more);
            notes.extend(settings.problems.iter().cloned());
            for note in notes { world.log(format!("{}[{name}]: {note}", file.label)); }
            let init = file.sections[0].get("script").map(str::trim)
                .filter(|script| !script.is_empty())
                .map(|script| (script.to_string(), vec![name.clone(), "Init".into()]));
            world.known.insert(key);
            world.register_event_receiver(&name);
            world.log(format!("{at}: registered terrain animator {name} from {} before Init; {} squares, {} cycle entries, running {}",
                file.label, animator.squares.len(), animator.cycle.len(), animator.running));
            self.loaded_ground_animators.push((settings, animator));
            return Ok(LoadStep { result: "0".into(), init, continuation: None });
        }
        if class.eq_ignore_ascii_case("KQAudibleObject") {
            let section = &file.sections[0];
            let name = file.first.name;
            let key = name.to_ascii_lowercase();
            if key.is_empty() || world.known.contains(&key) {
                return Err(format!("{}: sound object name {name:?} is empty or already registered", file.label));
            }
            let sound_file = section.get("soundFileName").map(str::trim)
                .filter(|value| !value.is_empty());
            let Some(sound_file) = sound_file else {
                world.log(format!("{at}: {}[{name}] has no soundFileName; left out", file.label));
                return Ok(LoadStep { result: "0".into(), init: None, continuation: None });
            };
            let number = |key: &str| section.get(key)
                .and_then(|value| value.split_whitespace().next()?.parse::<f32>().ok());
            let placed = number("isSound3D").is_some_and(|value| value != 0.0);
            let min = number("minDistance").unwrap_or(0.0);
            let max = number("maxDistance").unwrap_or(0.0);
            let position = file.first.position;
            let init = section.get("script").map(str::trim)
                .filter(|script| !script.is_empty())
                .map(|script| (script.to_string(), vec![name.clone(), "Init".into()]));
            world.register_loaded_prop(kq8_core::collide::BoxCollider {
                name: name.clone(), min: [0.0; 3], max: [0.0; 3],
                placement: kq8_core::collide::Placement::at(position),
                kind: kq8_core::collide::ColliderKind {
                    collision_type: 0, collision_mask: 0, ball_stack: false,
                    keep_on_ground: false,
                },
            }, None);
            world.register_event_receiver(&name);
            world.log(format!("{at}: registered sound object {name} from {} before Init at {:?}; file {sound_file}, placed {placed}, min {min:.0}, max {max:.0}",
                file.label, position));
            self.loaded_audibles.push(kq8_core::sound::Audible::new(
                &name, sound_file, placed, min, max, position));
            return Ok(LoadStep { result: "0".into(), init, continuation: None });
        }
        if class.eq_ignore_ascii_case("KQMusic") {
            let section = &file.sections[0];
            let name = file.first.name;
            let key = name.to_ascii_lowercase();
            if key.is_empty() || world.known.contains(&key) {
                return Err(format!("{}: music object name {name:?} is empty or already registered", file.label));
            }
            let count = section.get("nMusic")
                .and_then(|value| value.split_whitespace().next()?.parse::<usize>().ok())
                .unwrap_or(0);
            let names: Vec<_> = (0..count).filter_map(|i| {
                let value = section.get(&format!("music{i}")).map(str::trim)
                    .filter(|value| !value.is_empty());
                if value.is_none() {
                    world.log(format!("{at}: {}[{name}] has no music{i}; left out", file.label));
                }
                value.map(str::to_string)
            }).collect();
            let init = section.get("script").map(str::trim)
                .filter(|script| !script.is_empty())
                .map(|script| (script.to_string(), vec![name.clone(), "Init".into()]));
            world.register_loaded_prop(kq8_core::collide::BoxCollider {
                name: name.clone(), min: [0.0; 3], max: [0.0; 3],
                placement: kq8_core::collide::Placement::at(file.first.position),
                kind: kq8_core::collide::ColliderKind {
                    collision_type: 0, collision_mask: 0, ball_stack: false,
                    keep_on_ground: false,
                },
            }, None);
            world.register_event_receiver(&name);
            if let Some(old) = &self.loaded_music {
                world.log(format!("{at}: music object {name} replaces {}", old.object));
            }
            world.log(format!("{at}: registered music object {name} from {} before Init with {} tunes, bottom first: {:?}",
                file.label, names.len(), names));
            self.loaded_music = Some(kq8_core::music::Music::new(&name, &names));
            return Ok(LoadStep { result: "0".into(), init, continuation: None });
        }
        if class.eq_ignore_ascii_case("KQPointLight") {
            let name = file.first.name;
            let key = name.to_ascii_lowercase();
            if key.is_empty() || world.known.contains(&key) {
                return Err(format!("{}: point-light name {name:?} is empty or already registered", file.label));
            }
            let mut parsed = kq8_data::lights::Lights::default();
            parsed.add_sections(&file.label, &file.sections[0..1]);
            for problem in parsed.problems {
                world.log(format!("{at}: {problem}"));
            }
            let light = parsed.points.into_iter().next()
                .ok_or_else(|| format!("{}[{name}]: no valid point light", file.label))?;
            let init = file.sections[0].get("script").map(str::trim)
                .filter(|script| !script.is_empty())
                .map(|script| (script.to_string(), vec![name.clone(), "Init".into()]));
            world.register_loaded_prop(kq8_core::collide::BoxCollider {
                name: name.clone(), min: [0.0; 3], max: [0.0; 3],
                placement: kq8_core::collide::Placement::at(file.first.position),
                kind: kq8_core::collide::ColliderKind {
                    collision_type: 0, collision_mask: 0, ball_stack: false,
                    keep_on_ground: false,
                },
            }, None);
            world.register_event_receiver(&name);
            world.log(format!("{at}: registered point light {name} from {} before Init at {:?}, colour {:?}, begin {:.0}, end {:.0}",
                file.label, light.position, light.colour, light.begin, light.end));
            self.loaded_point_lights.push((name, light));
            return Ok(LoadStep { result: "0".into(), init, continuation: None });
        }
        if class.eq_ignore_ascii_case(kq8_data::conv_info::CLASS) {
            let mut info = kq8_data::conv_info::ConvInfo::from_section(&file.sections[0])
                .ok_or_else(|| format!("{}: invalid conversation-info class", file.label))?;
            info.name = file.first.name;
            let key = info.name.to_ascii_lowercase();
            if key.is_empty() || world.known.contains(&key) {
                return Err(format!("{}: conversation info name {:?} is empty or already registered",
                    file.label, info.name));
            }
            for problem in &info.problems {
                world.log(format!("{}[{}]: {problem}", file.label, info.name));
            }
            let init = file.sections[0].get("script")
                .map(str::trim).filter(|script| !script.is_empty())
                .map(|script| (script.to_string(), vec![info.name.clone(), "Init".into()]));
            world.register_event_receiver(&info.name);
            world.known.insert(key);
            world.log(format!("{at}: registered conversation info {} from {} with {} areas and {} cameras",
                info.name, file.label, info.areas.len(), info.cameras.len()));
            world.conv_infos.push(info);
            return Ok(LoadStep { result: "0".into(), init, continuation: None });
        }
        if class.eq_ignore_ascii_case("KQMap") {
            let mut keys = kq8_data::magic_map::MapKeys::from_section(&file.sections[0])
                .ok_or_else(|| format!("{}: no KQMap keys", file.label))??;
            keys.name = file.first.name;
            if keys.name.trim().is_empty() {
                return Err(format!("{}: map name is empty", file.label));
            }
            let mut picture = |name: &str| match crate::map_view::read_picture(self.game, name) {
                Ok(picture) => Some(picture),
                Err(problem) => {
                    world.log(format!("{at}: map picture {name}: {problem}; drawn black"));
                    None
                }
            };
            let blank = picture(&keys.blank_map);
            let full = picture(&keys.full_map);
            let game = self.game.clone();
            let reader: kq8_core::magic_map::IconReader = std::sync::Arc::new(move |name| {
                crate::map_view::read_picture(&game, name)
            });
            let haze = self.terrain.and_then(|terrain| terrain.settings.haze_distance).map(f64::from);
            let basename = file.label.rsplit(['/', '\\']).next().unwrap_or(&file.label);
            let mut map = kq8_core::magic_map::MapState::new(basename, keys, blank, full, haze, Some(reader));
            map.palettes = crate::map_view::read_palettes(self.game, &mut |line| {
                world.log(format!("{at}: {line}"));
                line
            });
            world.log(format!("{at}: registered map {} from {} before following commands; index {:?}, active {}",
                map.keys.name, file.label, map.index, map.active));
            world.known.insert(map.keys.name.to_ascii_lowercase());
            world.map = Some(map);
            return Ok(LoadStep { result: "0".into(), init: None, continuation: None });
        }
        if class.eq_ignore_ascii_case("KQPortal") {
            let mut keys = kq8_data::magic_map::PortalKeys::from_section(&file.sections[0])
                .ok_or_else(|| format!("{}: no KQPortal keys", file.label))?;
            keys.name = file.first.name.clone();
            if file.first.shape.is_none() {
                file.first.shape = kq8_data::objects::current_loop(&file.sections, &file.sections[0])?
                    .map(|movement| movement.shape);
            }
            let step = self.begin_plain_prop(world, file, "KQPortal", at)?;
            world.register_loaded_portal(keys);
            return Ok(step);
        }
        if class.eq_ignore_ascii_case("KQTerrain") {
            let prepared = self.terrain.ok_or("ordered terrain needs prepared ground")?;
            let settings = kq8_data::TerrainSettings::from_section(&file.sections[0])?;
            if settings.all != prepared.settings.all {
                return Err(format!("{}: terrain settings differ from prepared ground", file.label));
            }
            let key = file.first.name.to_ascii_lowercase();
            if key.is_empty() || world.known.contains(&key) {
                return Err(format!("{}: terrain name {:?} is empty or already registered", file.label, file.first.name));
            }
            world.known.insert(key);
            world.log(format!("{at}: registered terrain {} from {} using prepared ground",
                file.first.name, file.label));
            return Ok(LoadStep { result: "0".into(), init: None, continuation: None });
        }
        if class.eq_ignore_ascii_case("KQWorldInventory") {
            let count = file.sections[0].number("numItems")
                .ok_or_else(|| format!("{}: world inventory has no numItems", file.label))??;
            if !count.is_finite() || count < 0.0 || count.fract() != 0.0 {
                return Err(format!("{}: invalid world inventory numItems {count}", file.label));
            }
            if count != 0.0 {
                return Err(format!("{}: saved world inventory has {count} items; ordered item restoration is required", file.label));
            }
            let key = file.first.name.to_ascii_lowercase();
            if key.is_empty() || world.known.contains(&key) {
                return Err(format!("{}: world inventory name {:?} is empty or already registered", file.label, file.first.name));
            }
            world.known.insert(key);
            world.log(format!("{at}: registered empty world inventory {} from {}",
                file.first.name, file.label));
            return Ok(LoadStep { result: "0".into(), init: None, continuation: None });
        }
        if !class.eq_ignore_ascii_case("KQTrap") && !class.eq_ignore_ascii_case(kq8_core::spirit_trap::CLASS) {
            return Err(format!("{}: class {class} needs its own ordered actor registrar", file.label));
        }
        if file.first.position[2] == -1.0 {
            let [x, y, _] = file.first.position;
            if let Some(height) = self.floor.and_then(|floor| floor(x, y)).or_else(||
                self.terrain.and_then(|terrain| terrain.floor_at(x, y).map(|ground| ground.height))) {
                file.first.position[2] = height;
            } else {
                world.log(format!("{at}: trap {} at ({x:.0}, {y:.0}) is outside the floor grid; locZ remains -1",
                    file.first.name));
            }
        }
        let key = file.first.name.to_ascii_lowercase();
        if key.is_empty() || world.known.contains(&key) {
            return Err(format!("{}: trap name {:?} is empty or already registered", file.label, file.first.name));
        }
        let section = &file.sections[0];
        let (mask, problem) = crate::load::collider_value(section, "colliderMask", 0);
        if let Some(problem) = problem { world.log(format!("{}[{}]: {problem}", file.label, file.first.name)); }
        let mut trap = Trap::new(crate::actor_recipes::trap_settings(section, &file.first, mask));
        if let Some(saved) = self.saved { saved.restore_before_registration(&mut trap)?; }
        let (name, script, gone) = (trap.settings.name.clone(), trap.settings.script.clone(), trap.gone);
        let index = world.traps.len();
        world.known.insert(key);
        if !gone { world.register_event_receiver(&name); }
        world.traps.push(trap);
        world.log(format!("{at}: registered trap {name} from {} before Init; saved pending {:?}",
            file.label, world.traps[index].pending_occupants));
        let token = self.next_token;
        self.next_token = self.next_token.checked_add(1).ok_or("trap continuation ID overflow")?;
        self.pending.insert(token, PendingTrap {
            index, next_contact: 0, scripted: script.is_some(),
            init: script.map(|script| (script, vec![name, "Init".into()])),
        });
        let init = self.next_contact_or_init(world, token);
        Ok(LoadStep { result: "0".into(), init,
            continuation: self.pending.contains_key(&token).then_some(token) })
    }

    fn continue_load(&mut self, world: &mut WorldState, token: u64, _vars: &Vars) -> Result<Option<InitCall>, String> {
        if self.monster_lists.contains_key(&token) {
            return self.next_monster_or_done(world, token, _vars);
        }
        Ok(self.next_contact_or_init(world, token))
    }
}

#[derive(Clone, Copy)]
enum Continuation {
    World(u64),
    Assets(u64),
}

/// Delegates ordinary commands to the actual world. Only `loadKQ` crosses
/// into the asset registrar; the core interpreter retains control of `if`,
/// nested scripts, callback order and variable expansion.
pub struct StartupWorld<'a, A> {
    pub world: &'a mut WorldState,
    assets: &'a mut A,
    vars: Vars,
    calls: Vec<InitCall>,
    asset_continuations: Vec<u64>,
    continuations: BTreeMap<u64, Continuation>,
    next_continuation: u64,
    callback_depth: usize,
    failure: Option<String>,
    prepared: bool,
    persist_props: bool,
    region_items: Option<&'a kq8_core::item::RegionItems>,
    region_restored: bool,
    world_init_done: bool,
    region_next_no_name: Option<usize>,
    return_new_world: Option<Vec<u8>>,
    return_world_vars: Option<Vec<u8>>,
    saved_events: Option<&'a kq8_core::events::SavedEvents>,
    saved_listeners_prepared: bool,
    saved_events_merged: bool,
}

impl<'a, A: StartupAssets> StartupWorld<'a, A> {
    pub fn new(world: &'a mut WorldState, assets: &'a mut A) -> Self {
        Self {
            world,
            assets,
            vars: Vars::default(),
            calls: Vec::new(),
            asset_continuations: Vec::new(),
            continuations: BTreeMap::new(),
            next_continuation: 0,
            callback_depth: 0,
            failure: None,
            prepared: false,
            persist_props: true,
            region_items: None,
            region_restored: false,
            world_init_done: false,
            region_next_no_name: None,
            return_new_world: None,
            return_world_vars: None,
            saved_events: None,
            saved_listeners_prepared: false,
            saved_events_merged: false,
        }
    }

    /// A kept region supplies its saved items and the game-wide next-name
    /// counter before Init and Load. The generated return script restores
    /// items at its WorldInventory.kq line.
    pub fn with_region_items(mut self, saved: &'a kq8_core::item::RegionItems,
        next_no_name: usize) -> Self
    {
        self.region_items = Some(saved);
        self.region_next_no_name = Some(next_no_name);
        self
    }

    /// A kept region supplies the generated replacement for its first-visit
    /// `newWorld.cs`; the shared interpreter still executes it in place.
    pub fn with_return_new_world(mut self, script: Vec<u8>) -> Self {
        self.return_new_world = Some(script);
        self
    }

    /// Build the kept world's startup script from its saved load order.
    /// Each entry is a file stem and the progress value paired with that load.
    pub fn with_generated_return_new_world(self, clock: f64, map: &str,
        objects: &[(u8, String)]) -> Result<Self, String>
    {
        fn safe_stem(stem: &str) -> bool {
            !stem.is_empty() && !stem.starts_with('.') && !stem.ends_with('.')
                && !stem.contains("..") && stem.bytes().all(|b|
                    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        }
        if !clock.is_finite() || clock < 0.0 {
            return Err("saved world clock is invalid".into());
        }
        if !safe_stem(map) {
            return Err(format!("saved map name is invalid: {map:?}"));
        }
        let mut inventory_count = 0;
        let mut last_progress = 0;
        for (progress, name) in objects {
            if !safe_stem(name) || name.eq_ignore_ascii_case("WorldState") {
                return Err(format!("saved object name is invalid: {name:?}"));
            }
            if *progress > 100 || *progress < last_progress {
                return Err(format!("saved object {name} has invalid loading progress"));
            }
            last_progress = *progress;
            if name.eq_ignore_ascii_case("WorldInventory") {
                inventory_count += 1;
            }
        }
        if inventory_count != 1 {
            return Err("saved object order must contain WorldInventory exactly once".into());
        }
        let mut script = format!("setCurrentTime {clock}\nWorldVar.cs\n\
            loadKQ Terrain.kq\nloadKQ Connor.kq\nloadKQ KQCamera.kq\n\
            loadKQ {map}.kq\npermWrld.cs $KQGame::runOptimal\n");
        for (progress, name) in objects {
            script.push_str(&format!("setLoadProgress {progress}\nloadKQ {name}.kq\n"));
        }
        script.push_str("loadKQ WorldState.kq\nsetLoadProgress 100\n");
        Ok(self.with_return_new_world(script.into_bytes()))
    }

    pub fn with_saved_events(mut self, saved: &'a kq8_core::events::SavedEvents) -> Self {
        self.saved_events = Some(saved);
        self
    }

    /// Build the generated `WorldVar.cs` from the kept world's saved
    /// variable pairs, in their stored order.
    pub fn with_return_world_vars(mut self, world_name: &str,
        vars: &[(String, String)]) -> Result<Self, String>
    {
        if world_name.is_empty() {
            return Err("saved world name is empty".into());
        }
        let mut script = Vec::new();
        for (name, value) in vars {
            if !kq8_core::journey::belongs_to_world(name, world_name)
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b':')
            {
                return Err(format!("saved world variable has invalid name {name:?}"));
            }
            let words: Vec<_> = value.split_whitespace().collect();
            if value.len() > 4096 || words.len() + 2 > kq8_core::script::MAX_WORDS
                || words.join(" ") != *value
                || value.chars().any(|ch| ch.is_control()
                    || matches!(ch, ';' | '#' | '$' | '\'' | '"' | '(' | ')')) {
                return Err(format!("saved world variable {name} has unsafe script text"));
            }
            script.extend_from_slice(format!("set {name} {value}\n").as_bytes());
        }
        self.return_world_vars = Some(script);
        Ok(self)
    }

    /// Use the same interpreter and variables for `Init` and the full
    /// `Load`; `newWorld.cs` is an ordinary nested script in that Load.
    pub fn world_phase(&mut self, scripts: &mut Scripts, phase: &str) -> bool {
        if self.saved_events.is_some_and(|saved| !saved.valid()) {
            self.fail("world phase", "invalid saved world events".into());
            return false;
        }
        if self.region_items.is_some() && !self.world_init_done
            && phase.eq_ignore_ascii_case("Load") {
            self.fail("world phase", "saved region items require Init before Load".into());
            return false;
        }
        if !self.prepared {
            if let Err(error) = self.assets.prepare_world(self.world) {
                self.fail("world preparation", error);
                return false;
            }
            self.prepared = true;
            if let Some(next_no_name) = self.region_next_no_name {
                self.world.items.start_no_names_at(next_no_name);
            }
        }
        if let Some(saved) = self.region_items {
            if !saved.valid(self.world.items.no_name_counter()) {
                self.fail("world phase", "saved region items or next-name counter are invalid".into());
                return false;
            }
        }
        let ran = scripts.call("world.cs", &["KQWorld".into(), phase.into()], self);
        if ran && phase.eq_ignore_ascii_case("Init") {
            self.world_init_done = true;
        }
        if ran && phase.eq_ignore_ascii_case("Load") && self.saved_events.is_some()
            && !self.saved_events_merged {
            self.fail("world phase", "generated return script did not load WorldState.kq".into());
            return false;
        }
        if ran && phase.eq_ignore_ascii_case("Load") && self.return_new_world.is_some()
            && self.region_items.is_some() && !self.region_restored {
            self.fail("world phase", "generated return script did not load WorldInventory.kq".into());
            return false;
        }
        if ran && phase.eq_ignore_ascii_case("Init") && self.return_new_world.is_none()
            && self.region_items.is_some() {
            self.restore_region_items("after Init (first-visit replay bridge)");
        }
        ran
    }

    fn restore_region_items(&mut self, at: &str) {
        let saved = self.region_items.expect("called only for saved region items");
        let old_names: Vec<_> = self.world.items.objects.iter()
            .filter(|item| !item.permanent_startup)
            .map(|item| item.name.to_ascii_lowercase()).collect();
        let mut restored = self.world.items.clone();
        saved.restore(&mut restored);
        let mut unique = BTreeSet::new();
        if !restored.objects.iter().all(|item| unique.insert(item.name.to_ascii_lowercase())) {
            self.fail(at, "saved region item collides with a permanent item name".into());
            return;
        }
        let saved_names: Vec<_> = restored.objects.iter()
            .filter(|item| !item.permanent_startup)
            .map(|item| item.name.clone()).collect();
        self.world.items = restored;
        for name in old_names {
            self.world.remove_event_receiver(&name);
            self.world.known.remove(&name);
        }
        for name in &saved_names {
            self.world.known.insert(name.to_ascii_lowercase());
            self.world.register_event_receiver(name);
        }
        self.world.log(format!("{at}: restored {} saved region items", saved_names.len()));
        self.region_restored = true;
    }

    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    fn wrap(&mut self, continuation: Continuation) -> u64 {
        let id = self.next_continuation;
        self.next_continuation = self.next_continuation.checked_add(1).expect("startup continuation ID overflow");
        self.continuations.insert(id, continuation);
        id
    }

    fn fail(&mut self, at: &str, error: String) {
        let message = format!("{at}: ordered startup failed: {error}");
        self.world.log(message.clone());
        self.failure.get_or_insert(message);
    }
}

impl<A: StartupAssets> ScriptHost for StartupWorld<'_, A> {
    fn script_entered(&mut self, script: &str, _args: &[String]) {
        if script.eq_ignore_ascii_case("newWorld.cs") && !self.saved_listeners_prepared {
            if let Some(saved) = self.saved_events {
                match self.world.prepare_saved_listeners(saved) {
                    Ok(()) => self.saved_listeners_prepared = true,
                    Err(error) => self.fail("newWorld.cs", error),
                }
            }
        }
    }

    fn variables_changed(&mut self, vars: &Vars) {
        self.vars = vars.clone();
        self.world.variables_changed(vars);
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        if name.eq_ignore_ascii_case("newWorld.cs") {
            if let Some(script) = &self.return_new_world {
                return Some(script.clone());
            }
        }
        if name.eq_ignore_ascii_case("WorldVar.cs") {
            if let Some(script) = &self.return_world_vars {
                return Some(script.clone());
            }
        }
        self.assets.read_script(name).or_else(|| self.world.read(name))
    }

    fn world_command(&mut self, words: &[String], at: &str) -> Option<String> {
        if matches!(words, [command, file] if command.eq_ignore_ascii_case("loadKQ")
            && file.eq_ignore_ascii_case("WorldInventory.kq"))
            && self.region_items.is_some() && self.return_new_world.is_some() {
            if !self.world_init_done || self.region_restored || self.saved_events_merged
                || !self.persist_props
                || !at.to_ascii_lowercase().starts_with("newworld.cs line ") {
                self.fail(at, "saved WorldInventory load is out of sequence".into());
                return Some("1".into());
            }
            self.restore_region_items(at);
            return Some(if self.failure.is_some() { "1" } else { "0" }.into());
        }
        if matches!(words, [command, file] if command.eq_ignore_ascii_case("loadKQ")
            && file.eq_ignore_ascii_case("WorldState.kq")) && self.saved_events.is_some() {
            let saved = self.saved_events.expect("checked above");
            if !self.saved_listeners_prepared || self.saved_events_merged
                || saved.clock_seconds().is_some_and(|clock| self.world.now() as f32 != clock) {
                self.fail(at, "saved WorldState load is out of sequence or has the wrong clock".into());
                return Some("1".into());
            }
            match self.world.merge_saved_events(saved.clone()) {
                Ok(()) => {
                    self.saved_events_merged = true;
                    self.world.log(format!("{at}: merged saved WorldState.kq events before world Load suffix"));
                    return Some("0".into());
                }
                Err(error) => {
                    self.fail(at, error);
                    return Some("1".into());
                }
            }
        }
        if let Some(result) = presentation_command(words, &self.vars) {
            return match result {
                Ok(event) => {
                    self.world.log(format!("{at}: ordered presentation {event:?}"));
                    self.assets.presentation(event);
                    Some("0".into())
                }
                Err(error) => {
                    self.fail(at, error);
                    Some("1".into())
                }
            };
        }
        if self.callback_depth == 0 && words.first().is_some_and(|command| command == "move")
            && words.get(1).is_some_and(|name| self.assets.restored_prop(name))
            && kq8_data::world_script::parse_move(&words[1..]).is_ok()
        {
            self.world.log(format!("{at}: restored prop {} keeps saved placement; authored startup move skipped", words[1]));
            return Some("0".into());
        }
        if words.first().is_some_and(|command| command.eq_ignore_ascii_case("activatePersistMgr")) {
            return match words.get(1).and_then(|value| value.parse::<i64>().ok()) {
                Some(value) => {
                    self.assets.activate_persist_manager(value != 0);
                    self.persist_props = value != 0;
                    self.world.log(format!("{at}: activatePersistMgr {value}"));
                    Some("0".into())
                }
                None => {
                    self.fail(at, "activatePersistMgr needs a whole number".into());
                    Some("1".into())
                }
            };
        }
        if words.first().is_some_and(|command| command.eq_ignore_ascii_case("applyCombatLevel")) {
            return match words.get(1).map(String::as_str) {
                Some("0") | Some("1") => {
                    let on = words[1] == "1";
                    self.assets.set_combat_apply(on);
                    self.world.log(format!("{at}: applyCombatLevel {} for following character loads", u8::from(on)));
                    Some("0".into())
                }
                _ => {
                    self.fail(at, "applyCombatLevel needs 0 or 1".into());
                    Some("1".into())
                }
            };
        }
        if words.first().is_some_and(|command| command.eq_ignore_ascii_case("setLoadProgress")) {
            let percent = words.get(1).and_then(|value| value.parse::<f32>().ok());
            let value = self.assets.set_load_progress(percent);
            self.world.log(format!("{at}: setLoadProgress {:?} -> {:?}", percent, value));
            return Some("0".into());
        }
        if self.region_items.is_some() && self.persist_props && words.first().is_some_and(|command|
            command.eq_ignore_ascii_case("KQMonster::inventory") || command.eq_ignore_ascii_case("give")) {
            self.world.log(format!("{at}: region return keeps saved inventory in place of startup creation"));
            return Some(String::new());
        }
        if words.first().is_some_and(|command| command == "loadKQ") {
            match self.assets.begin_load(self.world, words, &self.vars, at) {
                Ok(step) => {
                    if let Some(init) = step.init { self.calls.push(init); }
                    if let Some(token) = step.continuation { self.asset_continuations.push(token); }
                    Some(step.result)
                }
                Err(error) => {
                    self.fail(at, error);
                    Some("1".into())
                }
            }
        } else {
            let before = self.world.items.objects.len();
            let result = self.world.world_command(words, at);
            if words.first().is_some_and(|command|
                command.eq_ignore_ascii_case("KQMonster::inventory")
                    || command.eq_ignore_ascii_case("give")) {
                for item in &mut self.world.items.objects[before..] {
                    item.permanent_startup = !self.persist_props;
                }
            }
            result
        }
    }

    fn log(&mut self, line: String) { self.world.log(line); }

    fn take_vars(&mut self) -> Vec<(String, String)> { self.world.take_vars() }

    fn take_calls(&mut self) -> Vec<InitCall> {
        let mut calls = self.world.take_calls();
        calls.append(&mut self.calls);
        calls
    }

    fn take_continuations(&mut self) -> Vec<u64> {
        let world = self.world.take_continuations();
        let assets = std::mem::take(&mut self.asset_continuations);
        let mut wrapped = Vec::with_capacity(world.len() + assets.len());
        for token in world { wrapped.push(self.wrap(Continuation::World(token))); }
        for token in assets { wrapped.push(self.wrap(Continuation::Assets(token))); }
        wrapped
    }

    fn resume_continuation(&mut self, token: u64) -> Option<InitCall> {
        let kind = *self.continuations.get(&token)?;
        let result = match kind {
            Continuation::World(id) => Ok(self.world.resume_continuation(id)),
            Continuation::Assets(id) => self.assets.continue_load(self.world, id, &self.vars),
        };
        match result {
            Ok(Some(call)) => Some(call),
            Ok(None) => { self.continuations.remove(&token); None },
            Err(error) => {
                self.fail("loadKQ continuation", error);
                self.continuations.remove(&token);
                None
            }
        }
    }

    fn call_returned(&mut self, script: &str, args: &[String]) {
        assert!(self.callback_depth > 0, "callback return without entry");
        self.callback_depth -= 1;
        self.world.call_returned(script, args);
        if self.saved_events.is_some() && args.get(1).is_some_and(|phase|
            phase.eq_ignore_ascii_case("Init")) {
            if let Some(name) = args.first() {
                self.world.finish_saved_object_init(name);
            }
        }
    }

    fn call_entered(&mut self, _script: &str, _args: &[String]) {
        self.callback_depth += 1;
    }

    fn event_done(&mut self) { self.world.event_done(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kq8_core::active::Active;
    use kq8_core::collide::{BallStack, CONNOR_TYPE};
    use kq8_core::trap::RegistrationShape;

    #[derive(Default)]
    struct Assets {
        calls: Vec<String>,
        progress: Vec<Option<f32>>,
    }

    impl StartupAssets for Assets {
        fn read_script(&self, name: &str) -> Option<Vec<u8>> {
            let text = match name.to_ascii_lowercase().as_str() {
                "world.cs" => "if test $2 == Init\n set World::Initialized yes\nendif\nif test $2 == Load\n newWorld.cs\n if test $First::Ready == yes\n  set World::AfterFirst yes\n endif\n allowShadows 0\nendif\n",
                "newworld.cs" => "loadKQ both.kq\nset World::AfterSecond $Second::Ready\n",
                "first.cs" => "if test $2 == Init\n set First::Ready yes\nendif\n",
                "second.cs" => "if test $2 == Init\n set Second::Ready yes\nendif\n",
                "progress.cs" => "setLoadProgress 40\nsetLoadProgress\nsetLoadProgress 100\n",
                _ => return None,
            };
            Some(text.as_bytes().to_vec())
        }

        fn set_load_progress(&mut self, percent: Option<f32>) -> Option<u32> {
            self.progress.push(percent);
            None
        }

        fn begin_load(&mut self, world: &mut WorldState, words: &[String], vars: &Vars, _: &str) -> Result<LoadStep, String> {
            assert_eq!(words, &["loadKQ", "both.kq"]);
            assert_eq!(vars.get("World::Initialized"), Some("yes"));
            world.known.insert("first".into());
            world.register_event_receiver("first");
            self.calls.push("registered first".into());
            Ok(LoadStep {
                result: "0".into(),
                init: Some(("first.cs".into(), vec!["first".into(), "Init".into()])),
                continuation: Some(0),
            })
        }

        fn continue_load(&mut self, world: &mut WorldState, token: u64, vars: &Vars) -> Result<Option<InitCall>, String> {
            assert_eq!(token, 0);
            if !world.known.contains("second") {
                assert_eq!(vars.get("First::Ready"), Some("yes"), "first Init precedes second registration");
                world.known.insert("second".into());
                world.register_event_receiver("second");
                self.calls.push("registered second".into());
                Ok(Some(("second.cs".into(), vec!["second".into(), "Init".into()])))
            } else {
                assert_eq!(vars.get("Second::Ready"), Some("yes"), "second Init precedes the following Load line");
                self.calls.push("completed both".into());
                Ok(None)
            }
        }
    }

    #[test]
    fn ordered_startup_dispatches_loading_meter_steps_in_script_order() {
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        let mut assets = Assets::default();
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("progress.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(assets.progress, [Some(40.0), None, Some(100.0)]);
    }

    #[test]
    fn presentation_requests_expand_variables_and_reject_bad_indices() {
        let mut vars = Vars::default();
        vars.set("KQWorld::background", "83".into());
        vars.set("KQWorld::loadingPalette", "swamp.ppl".into());
        let parse = |line: &str| presentation_command(
            &line.split_whitespace().map(str::to_string).collect::<Vec<_>>(), &vars).unwrap();
        assert_eq!(parse("newSky $KQWorld::background").unwrap(), StartupPresentationEvent::NewSky(83));
        assert_eq!(parse("loadPalette $KQWorld::loadingPalette 0").unwrap(),
            StartupPresentationEvent::LoadPalette { name: "swamp.ppl".into(), background: 0 });
        assert_eq!(parse("resetHazeColor 40 48 24").unwrap(),
            StartupPresentationEvent::ResetHazeColor([40, 48, 24]));
        assert!(parse("newSky 256").is_err());
        assert!(parse("resetHazeColor 40 48").is_err());
    }

    #[test]
    fn world_init_nested_load_and_each_object_init_keep_authored_order() {
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), Vec::<String>::new(), Vec::new());
        let mut assets = Assets::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        let mut scripts = Scripts::default();
        assert!(host.world_phase(&mut scripts, "Init"));
        assert!(host.world_phase(&mut scripts, "Load"));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(scripts.vars.get("World::AfterFirst"), Some("yes"));
        assert_eq!(scripts.vars.get("World::AfterSecond"), Some("yes"));
        assert!(!host.world.shadows_allowed, "the authored Load suffix reaches the live world command host");
        assert_eq!(host.assets.calls, ["registered first", "registered second", "completed both"]);
        assert!(host.world.known.contains("first"));
        assert!(host.world.known.contains("second"));
    }

    #[test]
    fn kept_region_items_replace_persistent_script_items_before_load() {
        use kq8_core::item::{Items, Place, RegionItems};

        struct ItemAssets;
        impl StartupAssets for ItemAssets {
            fn read_script(&self, name: &str) -> Option<Vec<u8>> {
                let script: &[u8] = match name.to_ascii_lowercase().as_str() {
                    "world.cs" => b"if test $2 == Load\n newWorld.cs\n set Region::Suffix yes\nendif\n",
                    "newworld.cs" => b"WorldVar.cs\npermWrld.cs\nset Region::FirstVisit yes\nKQMonster::inventory world Crystal 2 40 50 60\nKQMonster::inventory Goblin Crystal 4\n",
                    "permwrld.cs" => b"activatePersistMgr 0\nexist NoName1\nset Region::SavedVisibleDuringPermanent $Console::Return\nKQMonster::inventory world Crystal 1 10 20 30\nactivatePersistMgr 1\n",
                    "worldvar.cs" => b"set Region::Flag default\n",
                    _ => return None,
                };
                Some(script.to_vec())
            }
            fn begin_load(&mut self, _: &mut WorldState, words: &[String], _: &Vars, _: &str)
                -> Result<LoadStep, String> {
                if matches!(words, [command, file] if command == "loadKQ" && matches!(file.as_str(),
                    "Terrain.kq" | "Connor.kq" | "KQCamera.kq" | "regionMap.kq"
                        | "chest2.1.kq")) {
                    Ok(LoadStep { result: "0".into(), init: None, continuation: None })
                } else {
                    Err(format!("unexpected loadKQ: {words:?}"))
                }
            }
        }

        let (types, problems) = kq8_data::items::ItemTypes::parse(b"[InventoryItemTypeList]\nnumItems=1\nitem0=\tKQInventoryItemType\tINVITEM_Crystal\t3020\t50\t0\t0\t0\t0\t1\tHealthItem\tIDBMP_X\t13 0 0 1\tNoModeChange\t-1\t1\tnone\tnone\tnone\tcrystl.KQS\tnone\t250\t200\n");
        assert!(problems.is_empty(), "{problems:?}");
        let make_world = || {
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Goblin".into()], []);
            active.world.items = Items::new(types.clone(), []);
            active
        };
        let mut first = make_world();
        let mut first_assets = ItemAssets;
        let mut first_scripts = Scripts::default();
        let mut first_host = StartupWorld::new(&mut first.world, &mut first_assets);
        assert!(first_host.world_phase(&mut first_scripts, "Init"));
        assert!(first_host.world_phase(&mut first_scripts, "Load"));
        assert!(first_host.failure().is_none(), "{:?}", first_host.failure());
        assert_eq!(first_scripts.vars.get("Region::Flag"), Some("default"));
        assert_eq!(first_host.world.items.objects.len(), 3);
        assert!(first_host.world.items.get("NoName0").unwrap().permanent_startup);
        assert!(first_host.world.items.get("NoName2").unwrap().carried_by("Goblin"));
        let changed = first_host.world.items.objects.iter_mut()
            .find(|item| item.name == "NoName1").unwrap();
        changed.quantity = 7;
        changed.hidden = true;
        changed.place = Place::World { position: [400.0, 500.0, 600.0], angles: [0.0; 3] };
        first_host.world.items.objects.iter_mut()
            .find(|item| item.name == "NoName2").unwrap().quantity = 9;
        let saved = RegionItems::capture(&first_host.world.items, &Default::default());
        assert!(saved.valid(100));
        let mut event_source = Active::new(Vars::default(), Vec::new(), Vec::new(),
            ["NoName1".into()], []);
        event_source.world.register_event_receiver("NoName1");
        event_source.world.set_current_time(41.0).unwrap();
        event_source.world.queue.send(41.0, 4.0, "NoName1", "KQCueEvent", &[], "saved item");
        let saved_events = event_source.world.saved_events();

        let mut returned = make_world();
        let mut returned_assets = ItemAssets;
        let mut returned_scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut returned.world, &mut returned_assets)
            .with_region_items(&saved, 100)
            .with_generated_return_new_world(41.0, "regionMap",
                &[(61, "chest2.1".into()), (62, "WorldInventory".into())]).unwrap()
            .with_return_world_vars("Region", &[("Region::Flag".into(), "saved".into())]).unwrap()
            .with_saved_events(&saved_events);
        assert!(host.world_phase(&mut returned_scripts, "Init"));
        assert!(host.world_phase(&mut returned_scripts, "Load"), "{:?}", host.failure());
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(returned_scripts.vars.get("Region::SavedVisibleDuringPermanent"), Some("1"),
            "permanent startup runs before saved region inventory loads");
        assert!(host.world.known.contains("noname1"),
            "generated return script restores inventory before the Load suffix");
        assert_eq!(returned_scripts.vars.get("Region::Suffix"), Some("yes"));
        assert_eq!(returned_scripts.vars.get("Region::Flag"), Some("saved"));
        assert_eq!(returned_scripts.vars.get("Region::FirstVisit"), None,
            "the generated return script replaces the first-visit script");
        assert_eq!(host.world.items.objects.len(), 3,
            "persistent startup creation must not duplicate the saved item");
        assert!(host.world.items.get("NoName100").unwrap().permanent_startup);
        let restored = host.world.items.get("NoName1").unwrap();
        assert_eq!(restored.quantity, 7);
        assert!(restored.hidden);
        assert_eq!(restored.place, Place::World {
            position: [400.0, 500.0, 600.0], angles: [0.0; 3] });
        let carried = host.world.items.get("NoName2").unwrap();
        assert!(carried.carried_by("Goblin"));
        assert_eq!(carried.quantity, 9);
        assert!(host.world.known.contains("noname1"));
        assert_eq!(host.world.items.no_name_counter(), 101);
        assert_eq!(host.world.now(), 41.0);
        let events = serde_json::to_value(host.world.saved_events()).unwrap();
        let pending = events["waiting"].as_array().unwrap();
        assert!(pending.iter().any(|event| event["target"] == "NoName1"
            && event["kind"] == "KQCueEvent" && event["deadline"] == "45.000000"),
            "saved event keeps its absolute deadline: {pending:?}");
        let log = host.world.log.join("\n");
        assert!(log.find("merged saved WorldState.kq events").unwrap()
            < log.find("set Region::Suffix = 'yes'").unwrap(), "{log}");

        let mut invalid = make_world();
        let mut invalid_assets = ItemAssets;
        assert!(StartupWorld::new(&mut invalid.world, &mut invalid_assets)
            .with_return_world_vars("Region", &[("Region::Flag".into(), "saved; give Crystal 1".into())])
            .is_err());
        assert!(StartupWorld::new(&mut invalid.world, &mut invalid_assets)
            .with_return_world_vars("Region", &[("Other::Flag".into(), "saved".into())])
            .is_err());
    }

    #[test]
    fn generated_return_rejects_invalid_saved_load_order() {
        struct NoAssets;
        impl StartupAssets for NoAssets {
            fn read_script(&self, _: &str) -> Option<Vec<u8>> { None }
            fn begin_load(&mut self, _: &mut WorldState, _: &[String], _: &Vars, _: &str)
                -> Result<LoadStep, String> { unreachable!() }
        }
        let bad = [
            (f64::NAN, "regionMap", vec![(61, "WorldInventory".into())]),
            (41.0, "regionMap\nset Bad 1", vec![(61, "WorldInventory".into())]),
            (41.0, "../regionMap", vec![(61, "WorldInventory".into())]),
            (41.0, "regionMap", vec![(61, "../other".into()), (62, "WorldInventory".into())]),
            (41.0, "regionMap", vec![(61, "Other".into())]),
            (41.0, "regionMap", vec![(61, "WorldInventory".into()), (62, "worldinventory".into())]),
            (41.0, "regionMap", vec![(62, "Other".into()), (61, "WorldInventory".into())]),
            (41.0, "regionMap", vec![(61, "WorldInventory".into()), (62, "WorldState".into())]),
        ];
        for (clock, map, objects) in bad {
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
            let mut assets = NoAssets;
            assert!(StartupWorld::new(&mut active.world, &mut assets)
                .with_generated_return_new_world(clock, map, &objects).is_err(),
                "invalid generated return accepted: {clock:?} {map:?} {objects:?}");
        }
    }

    #[test]
    fn restored_prop_skips_outer_move_but_allows_inline_init_move() {
        use kq8_core::active::Clickable;
        use kq8_core::collide::{BoxCollider, ColliderKind, Placement as CorePlacement};

        struct SavedPropAssets;
        impl StartupAssets for SavedPropAssets {
            fn read_script(&self, _name: &str) -> Option<Vec<u8>> { None }
            fn restored_prop(&self, name: &str) -> bool { name.eq_ignore_ascii_case("SavedProp") }
            fn begin_load(&mut self, world: &mut WorldState, _: &[String], _: &Vars, _: &str)
                -> Result<LoadStep, String>
            {
                let placement = CorePlacement::at([1.0, 2.0, 3.0]);
                world.prop_placements.insert("savedprop".into(), Some(placement));
                let collider = BoxCollider {
                    name: "SavedProp".into(), min: [-1.0; 3], max: [1.0; 3], placement,
                    kind: ColliderKind { collision_type: 0, collision_mask: 0,
                        ball_stack: false, keep_on_ground: false },
                };
                let mut clickable = Clickable::plain("SavedProp", "KQObject",
                    [-1.0; 3], [1.0; 3], placement, 0);
                clickable.script = Some("savedprop.cs".into());
                let init = world.register_loaded_prop(collider, Some(clickable));
                Ok(LoadStep { result: "0".into(), init, continuation: None })
            }
        }

        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), Vec::<String>::new(), [
            ("fixture.cs".into(), b"loadKQ saved.kq\nmove SavedProp 0 40 50 60\n".to_vec()),
            ("savedprop.cs".into(), b"if test $2 == Init\n move SavedProp 0 10 20 30\nendif\n".to_vec()),
        ]);
        let mut assets = SavedPropAssets;
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("fixture.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(host.world.place_of("SavedProp").unwrap().position, [10.0, 20.0, 30.0]);
        let lines = host.world.log.join("\n");
        assert!(lines.contains("authored startup move skipped"), "{lines}");
    }

    #[test]
    fn kq_fields_expand_current_variables_and_keep_unknown_fields_visible() {
        let mut vars = Vars::default();
        vars.set("Start::X", "128".into());
        let (sections, unresolved) = resolve_fields(
            b"[Example]\nclassType=KQTrap\nlocX=$Start::X\nlocY=$Missing::Y\nlocZ=30\n",
            &vars,
        );
        assert_eq!(sections[0].get("locX"), Some("128"));
        assert_eq!(sections[0].get("locY"), Some("$Missing::Y"));
        assert_eq!(unresolved, [("Example".into(), "locY".into(), "$Missing::Y".into())]);
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_world_inventory_registers_in_every_region() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for region in kq8_data::game_dir::WORLDS {
            let source = World::open(&game, region).unwrap();
            let words = vec!["loadKQ".into(), "worldinv.kq".into()];
            let resolved = resolve_installed_load(&game, &source, &words, &Vars::default(), "inv_fixture.cs line 1").unwrap();
            assert_eq!(resolved.first.class.as_deref(), Some("KQWorldInventory"), "{region}");
            let name = resolved.first.name.to_ascii_lowercase();
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [],
                [("inv_fixture.cs".into(), b"loadKQ worldinv.kq\n".to_vec())]);
            let mut assets = InstalledStartupAssets::new(&game, &source, None);
            let mut scripts = Scripts::default();
            let mut host = StartupWorld::new(&mut active.world, &mut assets);
            assert!(scripts.call("inv_fixture.cs", &[], &mut host), "{region}");
            assert!(host.failure().is_none(), "{region}: {:?}", host.failure());
            assert!(host.world.known.contains(&name), "{region}: {name}");
            assert!(host.world.items.objects.is_empty(), "{region}: initial world inventory is empty");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_daventry_region_items_first_visit_replay_bridge() {
        use kq8_core::item::{Place, RegionItems};

        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-region-items-return").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let run = |saved: Option<&RegionItems>, next_no_name: usize| {
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()], []);
            let mut assets = InstalledStartupAssets::new(&game, &source, None)
                .with_terrain(&ground.terrain).with_materials(&ground.materials)
                .with_animated_cache(&prepared).unwrap();
            let mut scripts = Scripts::default();
            let mut host = StartupWorld::new(&mut active.world, &mut assets);
            if let Some(saved) = saved { host = host.with_region_items(saved, next_no_name); }
            assert!(host.world_phase(&mut scripts, "Init"), "Init: {:?}", host.failure());
            assert!(host.world_phase(&mut scripts, "Load"), "Load: {:?}", host.failure());
            assert!(host.failure().is_none(), "{:?}", host.failure());
            drop(host);
            active
        };
        let mut first = run(None, 0);
        let changed = first.world.items.objects.iter_mut()
            .find(|item| !item.permanent_startup && matches!(item.place, Place::World { .. }))
            .expect("Daventry has a save-owned world item");
        changed.quantity += 7;
        changed.hidden = true;
        let (name, quantity, place) = (changed.name.clone(), changed.quantity, changed.place.clone());
        let saved_world_names: BTreeSet<_> = first.world.items.objects.iter()
            .filter(|item| !item.permanent_startup && matches!(item.place, Place::World { .. }))
            .map(|item| item.name.to_ascii_lowercase()).collect();
        let saved = RegionItems::capture(&first.world.items, &Default::default());
        let next_no_name = first.world.items.no_name_counter() + 100;
        assert!(saved.valid(next_no_name));
        let returned = run(Some(&saved), next_no_name);
        let item = returned.world.items.get(&name).expect("saved item name survives");
        assert_eq!((item.quantity, &item.place, item.hidden), (quantity, &place, true));
        let returned_world_names: BTreeSet<_> = returned.world.items.objects.iter()
            .filter(|item| !item.permanent_startup && matches!(item.place, Place::World { .. }))
            .map(|item| item.name.to_ascii_lowercase()).collect();
        assert_eq!(returned_world_names, saved_world_names);
        assert!(returned.world.known.contains(&name.to_ascii_lowercase()));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_interiors_register_authored_collision_in_two_regions() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for (region, file) in [("Daventry", "WINDMILL.KQ"), ("Swamp", "shack2.kq")] {
            let source = World::open(&game, region).unwrap();
            let mut log = crate::log::Log::create("ordered-interior-check").unwrap();
            log.quiet = true;
            let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
            let words = vec!["loadKQ".into(), file.into()];
            let resolved = resolve_installed_load(&game, &source, &words, &Vars::default(), "building.cs line 1").unwrap();
            assert_eq!(resolved.first.class.as_deref(), Some("KQInterior"), "{region}/{file}");
            let name = resolved.first.name.clone();
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [],
                [("building.cs".into(), format!("loadKQ {file}\nexist {name}\nset Test::Exists $Console::Return\n").into_bytes())]);
            let mut assets = InstalledStartupAssets::new(&game, &source, None).with_terrain(&ground.terrain);
            let mut scripts = Scripts::default();
            let mut host = StartupWorld::new(&mut active.world, &mut assets);
            assert!(scripts.call("building.cs", &[], &mut host), "{region}/{file}");
            assert!(host.failure().is_none(), "{region}/{file}: {:?}", host.failure());
            assert_eq!(scripts.vars.get("Test::Exists"), Some("0"), "{region}/{file}");
            assert_eq!(host.world.buildings.len(), 1, "{region}/{file}");
            assert_eq!(host.world.place_of(&name), Some(host.world.buildings[0].placement));
            drop(host);
            assert_eq!(assets.loaded_buildings().len(), 1, "{region}/{file}");
            assert_eq!(assets.loaded_buildings()[0].name, name);
            assert_eq!(assets.loaded_buildings()[0].placement, active.world.buildings[0].placement);
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_general_animated_roles_register_from_live_load_fields() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-general-animations").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        for role in [crate::actor_recipes::ScriptedAnimatedRole::Ordinary,
            crate::actor_recipes::ScriptedAnimatedRole::Playing] {
            let (file, words) = prepared.animated.iter().filter_map(|actor| {
                let placed = &prepared.placed[actor.placed].0;
                if !placed.class.as_deref().is_some_and(|class| class.eq_ignore_ascii_case("KQAnimObject")) {
                    return None;
                }
                let words = vec!["loadKQ".into(), actor.source_file.clone(), placed.name.clone(),
                    "12000".into(), "23000".into(), "1000000".into()];
                let file = resolve_installed_load(&game, &source, &words, &Vars::default(), "animated.cs line 1").ok()?;
                let current = kq8_data::objects::current_loop(&file.sections, &file.sections[0]).ok().flatten();
                (crate::actor_recipes::scripted_animated_role(&file.sections[0], current.as_ref(), false)
                    == role).then_some((file, words))
            }).next().expect("installed Daventry actor for both general animation roles");
            let name = file.first.name.clone();
            let expected = file.first.grounded_position(|level|
                ground.terrain.ground_at(level, 12000.0, 23000.0).map(|height| height.height));
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
            let mut assets = InstalledStartupAssets::new(&game, &source, None)
                .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
            let step = assets.begin_load(&mut active.world, &words, &Vars::default(), "animated.cs line 1").unwrap();
            assert_eq!(step.result, "0");
            assert_eq!(active.world.anims.len(), 1);
            assert_eq!(active.world.anims[0].player.name, name);
            assert_eq!(active.world.place_of(&name).unwrap().position, expected);
            assert_eq!(assets.loaded_animations().len(), 1);
            assert!(!assets.loaded_animations()[0].indices.is_empty());
            assert!(assets.loaded_animations()[0].indices.iter().all(|&index|
                prepared.object_animations.get(index).is_some()));
            assert_eq!(step.init.is_some(), active.world.anims[0].script.is_some());
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_scriptless_animation_posts_saved_listener_lookup() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-scriptless-listener").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let (file, name) = prepared.animated.iter().find_map(|actor| {
            let placed = &prepared.placed[actor.placed].0;
            (placed.class.as_deref().is_some_and(|class| class.eq_ignore_ascii_case("KQAnimObject"))
                && actor.script.is_none())
                .then(|| (actor.source_file.clone(), placed.name.clone()))
        }).expect("installed scriptless animated object");
        let mut saved_value = serde_json::json!({
            "clock": "0.000000", "waiting": [], "next_seq": 0, "listeners": {}
        });
        saved_value["listeners"][name.as_str()] = "Observer".into();
        let saved: kq8_core::events::SavedEvents = serde_json::from_value(saved_value).unwrap();
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        active.world.register_event_receiver("Observer");
        active.world.prepare_saved_listeners(&saved).unwrap();
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
        let step = assets.begin_load(&mut active.world,
            &["loadKQ".into(), file], &Vars::default(), "newWorld.cs line 1").unwrap();
        assert!(step.init.is_none(), "selected object has no Init script");
        let pending = serde_json::to_value(active.world.saved_events()).unwrap();
        assert!(pending["waiting"].as_array().unwrap().iter().any(|event|
            event["target"] == name && event["kind"] == "KQLookupEvent"),
            "{name}: {pending}");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_cottage_catchers_wait_for_later_emitters() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let script = b"loadKQ Cottage2.kq\nloadKQ Cottage3.kq\nloadKQ Cottage4.kq\n";
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [],
            [("catchers.cs".into(), script.to_vec())]);
        let mut assets = InstalledStartupAssets::new(&game, &source, None);
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("catchers.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        for name in ["Cottage2", "Cottage3", "Cottage4"] {
            assert!(host.world.known.contains(&name.to_ascii_lowercase()), "{name}");
        }
        drop(host);
        assert_eq!(assets.loaded_catchers().len(), 3);
        for (index, (name, settings)) in assets.loaded_catchers().iter().enumerate() {
            assert_eq!(name, &format!("Cottage{}", index + 2));
            assert_eq!(settings.interior.as_deref(), Some("Cottage"));
            assert_eq!(settings.emitter.as_deref(), Some(format!("leaf{}", index + 1).as_str()));
        }
        assert!(assets.resolved_catchers().is_empty(), "no emitter was loaded yet");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_emitters_create_particles_and_activate_later_catcher() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-emitter-check").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
        for (index, file) in ["Cottage.kq", "Cottage2.kq", "leaf.kq", "strm1.kq"].into_iter().enumerate() {
            let words = vec!["loadKQ".into(), file.into()];
            let step = assets.begin_load(&mut active.world, &words, &Vars::default(), "effects.cs line 1").unwrap();
            assert_eq!(step.result, "0", "{file}");
            if index == 1 { assert!(assets.resolved_catchers().is_empty()); }
        }
        assert_eq!(assets.loaded_emitters().len(), 2);
        for (asset, live) in assets.loaded_emitters() {
            let live = live.as_ref().expect("installed emitter has a particle model");
            assert_eq!(live.name, asset.name);
            assert_eq!(live.loc, asset.position);
            assert_eq!(live.particles.len(), asset.settings.max_particles as usize);
            assert_eq!(active.world.place_of(&asset.name).unwrap().position, asset.position);
        }
        let catchers = assets.resolved_catchers();
        assert_eq!(catchers.len(), 1);
        assert_eq!(catchers[0].0.name, "Cottage2");
        assert_eq!(catchers[0].1, 0, "leaf1 was the first emitter loaded");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_conversation_info_registers_for_both_daventry_partners() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [],
            [("conversations.cs".into(), b"loadKQ wizinfo.kq\nloadKQ uglyinfo.kq\n".to_vec())]);
        let mut assets = InstalledStartupAssets::new(&game, &source, None);
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("conversations.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        let info = &host.world.conv_infos;
        assert_eq!(info.len(), 2);
        assert_eq!((info[0].partner(), info[0].areas.len(), info[0].cameras.len()),
            ("Wizard", 3, 7));
        assert_eq!((info[1].partner(), info[1].areas.len(), info[1].cameras.len()),
            ("Uglybeast", 2, 7));
        assert!(info.iter().all(|info| host.world.known.contains(&info.name.to_ascii_lowercase())));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_maps_register_current_picture_in_two_regions() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for (region, file, expected_index) in [("Daventry", "davmap.kq", 0), ("Swamp", "swmpMap.kq", 2)] {
            let source = World::open(&game, region).unwrap();
            let mut log = crate::log::Log::create("ordered-map-check").unwrap();
            log.quiet = true;
            let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
            let mut assets = InstalledStartupAssets::new(&game, &source, None).with_terrain(&ground.terrain);
            let words = vec!["loadKQ".into(), file.into()];
            let step = assets.begin_load(&mut active.world, &words, &Vars::default(), "newWorld.cs line 1").unwrap();
            assert_eq!(step.result, "0", "{region}");
            let map = active.world.map.as_ref().expect("map registered at loadKQ");
            assert_eq!(map.index, Some(expected_index), "{region}");
            assert_eq!(map.picture.len(), kq8_data::magic_map::MAP_SIZE.pow(2), "{region}");
            assert!(map.picture.iter().any(|&pixel| pixel != 0), "{region}: actual map pixels");
            assert_eq!(map.palettes.len(), kq8_data::magic_map::MAP_COUNT, "{region}");
            assert!(active.world.known.contains(&map.keys.name.to_ascii_lowercase()), "{region}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_direct_characters_register_live_actor_and_speaker() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-direct-characters").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
        for file in ["Girl.KQ", "wizard.kq", "Ugly.kq"] {
            let words = vec!["loadKQ".into(), file.into()];
            let resolved = resolve_installed_load(&game, &source, &words, &Vars::default(), "characters.cs line 1").unwrap();
            let name = resolved.first.name;
            let step = assets.begin_load(&mut active.world, &words, &Vars::default(), "characters.cs line 1").unwrap();
            assert_eq!(step.result, "0", "{file}");
            let index = active.world.character_index(&name).expect("live character actor");
            assert_eq!(active.world.monsters.last().unwrap().name, name, "{file}");
            assert_eq!(active.world.anims[index].player.base.position,
                active.world.monsters.last().unwrap().position, "{file}");
            assert!(active.world.anims[index].character.is_some(), "{file}");
            assert_eq!(step.init.is_some(), active.world.anims[index].script.is_some(), "{file}");
            assert!(active.world.known.contains(&name.to_ascii_lowercase()), "{file}");
        }
        assert_eq!(assets.loaded_animations().len(), 3);
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_monster_list_registers_each_row_with_live_fight() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-monster-list").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        active.world.combat_level = 1.5;
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
        assets.set_combat_apply(true);
        let words = vec!["loadKQ".into(), "MONSTERS.KQ".into()];
        let mut step = assets.begin_load(&mut active.world, &words, &Vars::default(), "newWorld.cs line 165").unwrap();
        let token = step.continuation.expect("monster list has further rows");
        let mut init_count = usize::from(step.init.take().is_some());
        while assets.monster_lists.contains_key(&token) {
            init_count += usize::from(assets.continue_load(&mut active.world, token, &Vars::default())
                .unwrap().is_some());
        }
        assert_eq!(active.world.monsters.len(), 52);
        assert_eq!(active.world.anims.len(), 52);
        assert_eq!(assets.loaded_animations().len(), 52);
        assert!(init_count > 0, "at least one monster has Init");
        assert!(active.world.anims.iter().all(|actor|
            actor.character.as_ref().is_some_and(|character|
                character.fight.as_ref().is_some_and(|fight| fight.combat_scaled))));
        assert!(active.world.anims.iter().any(|actor| {
            let fight = actor.character.as_ref().and_then(|character| character.fight.as_ref());
            fight.is_some_and(|fight| fight.stats.0[0] > fight.settings.stats[0])
        }), "entry combat factor was applied");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_ground_animators_choose_installed_squares() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-ground-animators").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let files: Vec<_> = source.entries_ending(".kq").into_iter().filter_map(|(name, _, bytes)| {
            let sections = kq_text::parse(&bytes.ok()?);
            sections.first().and_then(|section| section.get("classType"))
                .is_some_and(|class| class.eq_ignore_ascii_case("KQTerrainAnimator"))
                .then_some(name)
        }).take(3).collect();
        assert_eq!(files.len(), 3, "three installed animator records");
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_materials(&ground.materials);
        for file in &files {
            let words = vec!["loadKQ".into(), file.clone()];
            let step = assets.begin_load(&mut active.world, &words, &Vars::default(), "animators.cs line 1").unwrap();
            assert_eq!(step.result, "0", "{file}");
        }
        assert_eq!(assets.loaded_ground_animators.len(), files.len());
        for (settings, animator) in &assets.loaded_ground_animators {
            assert_eq!(animator.squares,
                kq8_core::ground_anim::choose_squares(settings, &ground.materials).0,
                "{}", animator.name);
            assert_eq!(animator.running, settings.start_now && !animator.cycle.is_empty() && animator.delay > 0.0);
            assert!(active.world.known.contains(&animator.name.to_ascii_lowercase()));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_world_sound_objects_register_at_live_load() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let files: Vec<_> = source.entries_ending(".kq").into_iter().filter_map(|(name, _, bytes)| {
            let sections = kq_text::parse(&bytes.ok()?);
            sections.first().and_then(|section| section.get("classType"))
                .is_some_and(|class| class.eq_ignore_ascii_case("KQAudibleObject"))
                .then_some(name)
        }).collect();
        assert!(files.len() >= 6, "Daventry sound sources in installed data");
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        let mut assets = InstalledStartupAssets::new(&game, &source, None);
        for file in &files {
            let words = vec!["loadKQ".into(), file.clone()];
            let resolved = resolve_installed_load(&game, &source, &words, &Vars::default(),
                "sounds.cs line 1").unwrap();
            let name = resolved.first.name.clone();
            let sound_file = resolved.sections[0].get("soundFileName").unwrap().trim();
            let step = assets.begin_load(&mut active.world, &words, &Vars::default(),
                "sounds.cs line 1").unwrap();
            assert_eq!(step.result, "0", "{file}");
            let sound = assets.loaded_audibles().last().unwrap();
            assert_eq!(sound.name, name, "{file}");
            assert_eq!(sound.file, sound_file, "{file}");
            assert_eq!(sound.position, resolved.first.position, "{file}");
            assert_eq!(active.world.place_of(&name).unwrap().position, sound.position, "{file}");
            assert!(active.world.known.contains(&name.to_ascii_lowercase()), "{file}");
        }
        assert_eq!(assets.loaded_audibles().len(), files.len());
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_world_music_registers_tune_in_each_region() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for region in ["Daventry", "DeadCity", "Barren", "Gnome", "IceWorld", "CastleD",
            "SnowExit", "Temple1", "Temple2", "Temple3", "Temple4", "Swamp"] {
            let source = World::open(&game, region).unwrap();
            let words = vec!["loadKQ".into(), "music.kq".into()];
            let resolved = resolve_installed_load(&game, &source, &words,
                &Vars::default(), "newWorld.cs line 1").unwrap();
            let expected = resolved.sections[0].get("music0").unwrap().trim();
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
            let mut assets = InstalledStartupAssets::new(&game, &source, None);
            let step = assets.begin_load(&mut active.world, &words,
                &Vars::default(), "newWorld.cs line 1").unwrap();
            assert_eq!(step.result, "0", "{region}");
            let music = assets.loaded_music().expect("music registered at loadKQ");
            assert_eq!(music.object, resolved.first.name, "{region}");
            assert_eq!(music.tunes.len(), 1, "{region}");
            assert_eq!(music.tunes[0].name, expected, "{region}");
            assert!(active.world.known.contains(&music.object.to_ascii_lowercase()), "{region}");
            assert_eq!(active.world.place_of(&music.object).unwrap().position,
                resolved.first.position, "{region}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_point_lights_register_from_dead_city_group() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "DeadCity").unwrap();
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        let mut assets = InstalledStartupAssets::new(&game, &source, None);
        for file in ["Plight01.kq", "facelt03.kq", "facelt04.kq", "facelt05.kq",
            "facelt06.kq", "facelt07.kq", "facelt08.kq"] {
            let words = vec!["loadKQ".into(), format!("light/{file}")];
            let resolved = resolve_installed_load(&game, &source, &words,
                &Vars::default(), "newWorld.cs line 1").unwrap();
            let mut expected = kq8_data::lights::Lights::default();
            expected.add_sections(&resolved.label, &resolved.sections[0..1]);
            let step = assets.begin_load(&mut active.world, &words,
                &Vars::default(), "newWorld.cs line 1").unwrap();
            assert_eq!(step.result, "0", "{file}");
            let (name, light) = assets.loaded_point_lights().last().unwrap();
            assert_eq!(name, &resolved.first.name, "{file}");
            assert_eq!(*light, expected.points[0], "{file}");
            assert_eq!(active.world.place_of(name).unwrap().position,
                resolved.first.position, "{file}");
        }
        assert_eq!(assets.loaded_point_lights().len(), 7);
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_secondary_floor_classes_register_per_instance_state() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for (region, files, class) in [
            ("Barren", ["lavatile.kq", "lavatile.kq"], kq8_core::tile_objects::LAVA_CLASS),
            ("Swamp", ["gastrap1.kq", "gastrap2.kq"], kq8_core::tile_objects::SWAMP_CLASS),
        ] {
            let source = World::open(&game, region).unwrap();
            let mut log = crate::log::Log::create("ordered-secondary-floor-classes").unwrap();
            log.quiet = true;
            let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
            let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
            let mut assets = InstalledStartupAssets::new(&game, &source, None)
                .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
            for (i, file) in files.into_iter().enumerate() {
                let name = format!("OrderedTile{i}");
                let words = vec!["loadKQ".into(), file.into(), name.clone(),
                    "50000".into(), "92600".into(), "-1".into()];
                let step = assets.begin_load(&mut active.world, &words,
                    &Vars::default(), "newWorld.cs line 1").unwrap();
                assert_eq!(step.result, "0", "{region}/{file}");
                assert!(active.world.known.contains(&name.to_ascii_lowercase()), "{region}/{file}");
                assert!(active.world.place_of(&name).is_some(), "{region}/{file}");
                if let Some(click) = active.world.clickables.iter().find(|click| click.name == name) {
                    assert!(click.class.eq_ignore_ascii_case(class), "{region}/{file}");
                }
                if class == kq8_core::tile_objects::LAVA_CLASS {
                    assert!(active.world.anim_index(&name).is_some(), "{region}/{file}");
                    assert_eq!(active.world.lava_tiles[&name.to_ascii_lowercase()],
                        kq8_core::tile_objects::LavaTile::default());
                } else {
                    assert!(active.world.swamp_tiles.contains_key(&name.to_ascii_lowercase()));
                }
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_gnome_boulder_registers_still_and_restores_placement() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Gnome").unwrap();
        let mut log = crate::log::Log::create("ordered-gnome-boulder").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let words = vec!["loadKQ".into(), "boulder.kq".into()];
        let resolved = resolve_installed_load(&game, &source, &words,
            &Vars::default(), "newWorld.cs line 318").unwrap();
        let name = resolved.first.name;
        let key = name.to_ascii_lowercase();
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
        let step = assets.begin_load(&mut active.world, &words,
            &Vars::default(), "newWorld.cs line 318").unwrap();
        assert_eq!(step.result, "0");
        assert!(active.world.known.contains(&key));
        assert!(active.world.anim_index(&name).is_none(), "boulder shows a still frame");
        assert!(active.world.place_of(&name).is_some(), "boulder has a physical location");
        assert!(active.world.persistent_stat_objects.contains(&key));

        let saved_place = kq8_core::collide::Placement::at([103_994.0, 90_758.0, 20_540.0]);
        let saved = BTreeMap::from([(key.clone(), saved_place)]);
        let mut restored = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        let mut restored_assets = InstalledStartupAssets::new(&game, &source, None)
            .with_saved_props(&saved).with_terrain(&ground.terrain)
            .with_animated_cache(&prepared).unwrap();
        restored_assets.begin_load(&mut restored.world, &words,
            &Vars::default(), "newWorld.cs line 318").unwrap();
        assert_eq!(restored.world.place_of(&name), Some(saved_place));
        assert!(restored_assets.restored_prop(&name));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_single_stopped_movements_register_as_still_props() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for (region, file) in [("IceWorld", "OpnDoor1.kq"), ("Temple1", "ivzbrdg1.kq")] {
            let source = World::open(&game, region).unwrap();
            let mut log = crate::log::Log::create("ordered-still-movement").unwrap();
            log.quiet = true;
            let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
            let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
            let words = vec!["loadKQ".into(), file.into()];
            let resolved = resolve_installed_load(&game, &source, &words,
                &Vars::default(), "newWorld.cs line 1").unwrap();
            let name = resolved.first.name.clone();
            let shape = still_movement_shape(&resolved).unwrap().expect("single stopped movement");
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
            let mut assets = InstalledStartupAssets::new(&game, &source, None)
                .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
            let step = assets.begin_load(&mut active.world, &words,
                &Vars::default(), "newWorld.cs line 1").unwrap();
            assert_eq!(step.result, "0", "{region}/{file}");
            assert!(shape.to_ascii_lowercase().ends_with(".kqs"), "{region}/{file}");
            assert!(active.world.known.contains(&name.to_ascii_lowercase()), "{region}/{file}");
            assert!(active.world.place_of(&name).is_some(), "{region}/{file}");
            assert!(active.world.anim_index(&name).is_none(), "{region}/{file}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_temple_three_push_tiles_register_authored_base_state() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Temple3").unwrap();
        let mut log = crate::log::Log::create("ordered-push-tiles").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let connor = &prepared.connor.as_ref().expect("Temple 3 Connor").1;
        for movement in ["tempush.anm/tempush", "tempush.anm/trypush"] {
            assert!(connor.movements.iter().any(|m| m.name.eq_ignore_ascii_case(movement)),
                "Temple 3 Connor must have {movement}");
        }
        for i in 1..=9 {
            let file = format!("order{i:02}.kq");
            let tile = prepared.animated.iter()
                .find(|actor| actor.source_file.ends_with(&file))
                .unwrap_or_else(|| panic!("missing prepared {file}"));
            let expected = format!("order{i}.bmp");
            for (_, _, animation_index) in &tile.movements {
                let animation = &prepared.object_animations[*animation_index];
                assert!(animation.looks.iter().any(|(_, look, _)| matches!(look,
                    crate::load::Look::Texture { name, .. }
                    if name.to_ascii_lowercase().ends_with(&expected))),
                    "{file} movement {animation_index} has no {expected} texture");
            }
        }
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], []);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
        let mut positions = BTreeSet::new();
        for i in 1..=9 {
            let file = format!("order{i:02}.kq");
            let words = vec!["loadKQ".into(), file.clone()];
            let resolved = resolve_installed_load(&game, &source, &words,
                &Vars::default(), "newWorld.cs line 1").unwrap();
            let name = resolved.first.name.clone();
            let tile_pos = resolved.first.tile_pos.expect("authored tilepos");
            let step = assets.begin_load(&mut active.world, &words,
                &Vars::default(), "newWorld.cs line 1").unwrap();
            assert_eq!(step.result, "0", "{file}");
            assert_eq!(assets.loaded_push_tiles().last(), Some(&(name.clone(), tile_pos)), "{file}");
            assert!(active.world.anim_index(&name).is_some(), "{file}");
            assert!(active.world.known.contains(&name.to_ascii_lowercase()), "{file}");
            if let Some(click) = active.world.clickables.iter().find(|click| click.name == name) {
                assert_eq!(click.class, "KQPushTile", "{file}");
            }
            positions.insert(tile_pos);
        }
        assert_eq!(positions, BTreeSet::from([11, 12, 13, 21, 22, 23, 31, 32, 33]));
        assert_eq!(assets.loaded_push_tiles().len(), 9);
        active.world.push_tiles = Some(kq8_core::push_tile::PushTiles::from_entries(
            assets.loaded_push_tiles().iter().cloned()).unwrap());
        let before = active.world.anims[active.world.anim_index("order01").unwrap()].player.placement().position;
        assert!(active.push_call_at("order01", [-1.0, 0.0]));
        assert_eq!(active.world.push_tiles.as_ref().unwrap().cells["order01"], 22);
        assert_eq!(active.world.anims[active.world.anim_index("order01").unwrap()].player.movement_name(), "right");
        for _ in 0..60 { active.update(); }
        let player = &active.world.anims[active.world.anim_index("order01").unwrap()].player;
        assert_eq!(player.movement_name(), "stop");
        assert!((player.placement().position[0] - before[0] - 780.0).abs() < 1.0);
        assert!((player.placement().position[1] - before[1]).abs() < 1.0);
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_hall_of_order_solution_reaches_door_script() {
        use kq8_core::active::Request;
        use kq8_core::door::DoorState;
        use kq8_core::kept_interactions::KeptInteractions;
        use kq8_core::push_tile::{PushTiles, TILE_NAMES};

        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Temple3").unwrap();
        let mut log = crate::log::Log::create("ordered-push-solution").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let cache = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let fresh = || prepare_installed_first_visit(&game, &source, &ground, &cache).unwrap().active;
        let mut active = fresh();
        active.take_log();
        // The documented 17 pushes from the untouched installed layout.
        let (north, south, east, west) = ([0., -1.], [0., 1.], [-1., 0.], [1., 0.]);
        let route = [
            (3, north), (8, west), (3, east), (5, south), (1, east), (7, west),
            (8, south), (6, west), (2, north), (5, south), (7, west), (3, east),
            (2, north), (2, east), (7, north), (1, south), (4, east),
        ];
        for (i, (number, axis)) in route.into_iter().enumerate() {
            assert!(active.push_call_at(TILE_NAMES[number - 1], axis));
            for _ in 0..30 { active.update(); }
            let tiles = active.world.push_tiles.as_ref().unwrap();
            assert_eq!(tiles.solved, i + 1 == route.len(), "push {}", i + 1);
        }
        for _ in 0..90 { active.update(); }
        let trace = active.take_log();
        assert_eq!(trace.iter().filter(|line| line.contains("script door03.cs door03a Cue 1 ")).count(), 1);
        assert_eq!(active.scripts.vars.get("Temple3::KeyDoor::Closed"), Some("false"));
        assert!(active.world.requests.iter().any(|r| matches!(r, Request::HandsOff { on: false, at }
            if at.contains("door03.cs"))));
        // Reload just the saved interaction records into fresh installed
        // actors twice. This checks both door leaves and actual tile poses.
        for round in 0..=2 {
            if round > 0 {
                let bytes = serde_json::to_vec(&KeptInteractions::take(&active.world)).unwrap();
                let saved: KeptInteractions = serde_json::from_slice(&bytes).unwrap();
                active = fresh();
                for door in &mut active.world.doors { saved.restore_door(door); }
                saved.restore_animations(&mut active.world);
            }
            for name in ["door03a", "door03b"] {
                let door = &active.world.doors[active.world.door_index(name).unwrap()];
                assert_eq!(door.door.state, DoorState::Opened, "{name} after reload {round}");
            }
            assert!(!active.push_call_at("order09", west));
            let tiles = active.world.push_tiles.as_ref().unwrap();
            assert!(tiles.solved && tiles.is_solved());
            for name in TILE_NAMES {
                let p = &active.world.anims[active.world.anim_index(name).unwrap()].player;
                assert_eq!(p.movement_name(), "stop");
                let expected = PushTiles::cell_center(tiles.cells[name]).unwrap();
                let actual = p.placement().position;
                assert!(actual.into_iter().zip(expected).all(|(a, b)| (a - b).abs() < 1.),
                    "{name} after reload {round}: {actual:?} expected {expected:?}");
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_camera_registers_location_and_script_move() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-daventry-camera").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [], [
            ("camera_load.cs".into(), b"loadKQ cam3rd.kq KQCamera 275026 197541 14930 0 0 -1.8\n".to_vec()),
            ("camera_move.cs".into(), b"move KQCamera 0 10 20 30 0 0 0.5\n".to_vec()),
        ]);
        let mut assets = InstalledStartupAssets::new(&game, &source, None).with_terrain(&ground.terrain);
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("camera_load.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        let initial = host.world.place_of("KQCamera").expect("camera location");
        assert_eq!(initial.position[0..2], [275026.0, 197541.0]);
        assert!(!host.world.prop_placements.contains_key("kqcamera"));
        assert!(scripts.call("camera_move.cs", &[], &mut host));
        assert_eq!(host.world.place_of("KQCamera").unwrap().position, [10.0, 20.0, 30.0]);
        assert!(host.world.requests.iter().any(|request| matches!(request,
            kq8_core::active::Request::Move { who, .. } if who == "KQCamera")));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_connor_registers_ordered_place_and_contact() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-daventry-connor").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let script = b"loadKQ Connor.kq same 12000 23000 -1 0 0 0.5\nexist Connor\nset Test::Exists $Console::Return\n";
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), [],
            [("connor_fixture.cs".into(), script.to_vec())]);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_materials(&ground.materials)
            .with_animated_cache(&prepared).unwrap();
        assets.prepare_world(&mut active.world).unwrap();
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("connor_fixture.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(scripts.vars.get("Test::Exists"), Some("0"));
        let ground_z = ground.terrain.floor_at(12000.0, 23000.0).unwrap().height;
        let expected = [12000.0, 23000.0, ground_z];
        assert_eq!(host.world.connor_at, Some(expected));
        assert_eq!(host.world.connor_heading, 0.5);
        assert_eq!(host.world.place_of("Connor").unwrap().position, expected);
        drop(host);
        assert_eq!(assets.loaded_connor().unwrap().position, expected);
        assert!(assets.contacts.iter().any(|contact|
            contact.name == "Connor" && contact.position == expected
                && contact.collision_type == kq8_core::collide::CONNOR_TYPE));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_terrain_registers_prepared_ground_at_load() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-daventry-terrain").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()],
            [("terrain_fixture.cs".into(),
                b"loadKQ terrain/terrain.kq\nexist Terrain\nset Test::TerrainExists $Console::Return\n".to_vec())]);
        let mut assets = InstalledStartupAssets::new(&game, &source, None).with_terrain(&ground.terrain);
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("terrain_fixture.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(scripts.vars.get("Test::TerrainExists"), Some("0"));
        assert!(host.world.log.iter().any(|line| line.contains("registered terrain")));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_ordered_world_load_audit() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-daventry-load-audit").unwrap();
        log.quiet = true;
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()], []);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_materials(&ground.materials)
            .with_animated_cache(&prepared).unwrap();
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        let init = host.world_phase(&mut scripts, "Init");
        let load = host.world_phase(&mut scripts, "Load");
        assert!(init && load && host.failure().is_none(),
            "ordered Daventry audit: Init={init}, Load={load}, failure={:?}", host.failure());
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_first_visit_handoff_owns_cross_region_cpu_state() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let mut checked_door_frames = 0;
        for region in ["Daventry", "DeadCity", "Barren", "Gnome", "IceWorld", "CastleD",
            "SnowExit", "Temple1", "Temple2", "Temple3", "Temple4", "Swamp"] {
            let source = World::open(&game, region).unwrap();
            let mut log = crate::log::Log::create("ordered-owned-handoff").unwrap();
            log.quiet = true;
            let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
            let cache = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
            let mut prepared = prepare_installed_first_visit(&game, &source, &ground, &cache)
                .unwrap_or_else(|error| panic!("{region} first visit: {error}"));
            // Derive a separate expectation from the actual source placement.
            // In particular the nine order tiles share a shape and sequence.
            let mut expected = Vec::new();
            let mut expect_actor = |name: &str, file: &str, texture: Option<String>| {
                let (slot, recipe) = cache.animated.iter().enumerate()
                    .find(|(_, a)| a.source_file.eq_ignore_ascii_case(file)
                        && cache.placed[a.placed].0.name.eq_ignore_ascii_case(name))
                    .unwrap_or_else(|| panic!("{region}: missing {name} in {file}"));
                let mut indices = Vec::new();
                for (_, _, index) in recipe.movements.iter().chain(recipe.alternate_lists.values().flatten()) {
                    if let Some(expected) = &texture {
                        assert!(cache.object_animations[*index].looks.iter().any(|(_, look, _)|
                            matches!(look, crate::load::Look::Texture { name, .. }
                                if name.to_ascii_lowercase().ends_with(expected.as_str()))),
                            "{region}: {name} frame {index} lacks {expected}");
                    }
                    indices.push(*index);
                }
                expected.push((name.to_string(), file.to_string(), slot, indices));
            };
            if region == "Barren" {
                expect_actor("Weirdling", "tw_weird.kq", None);
            } else if region == "Temple3" {
                for i in 1..=9 {
                    expect_actor(&format!("order{i:02}"), &format!("order{i:02}.kq"), Some(format!("order{i}.bmp")));
                }
            }
            drop(cache);
            drop(ground);
            drop(source);
            for (name, file, recipe, indices) in expected {
                let binding = prepared.animations.iter().find(|b| b.name.eq_ignore_ascii_case(&name))
                    .unwrap_or_else(|| panic!("{region}: missing ordered actor {name}"));
                assert_eq!(binding.source_file, file, "{region}: {name}");
                assert_eq!(binding.recipe_index, recipe, "{region}: {name}");
                assert_eq!(binding.indices, indices, "{region}: {name} drawing frames");
            }
            assert!(prepared.connor.is_some(), "{region}: Connor registered at the authored load");
            assert!(prepared.active.world.known.len() > 10, "{region}: live names retained");
            assert!(!prepared.animations.is_empty(), "{region}: prepared frame indices retained");
            checked_door_frames += prepared.door_frames.len();
            if region == "DeadCity" {
                let hazer = prepared.active.world.hazers.first().expect("Dead City's loaded LITEHAZE.KQ");
                assert_eq!(hazer.name.to_ascii_lowercase(), "litehaze");
                assert_eq!(hazer.center, [96_069.0, 168_737.0, 13_890.0]);
                assert_eq!((hazer.radius, hazer.inner_radius, hazer.center_factor, hazer.collision_mask),
                    (15_000.0, 3_000.0, 2.0, 4));
            }
            if region == "Temple3" {
                let tiles = prepared.active.world.push_tiles.as_ref().expect("Temple 3 Hall of Order tiles");
                assert_eq!(tiles.cells.len(), 9);
                assert_eq!(tiles.cells["order01"], 21);
                assert_eq!(tiles.cells["order09"], 22);
            }
            assert!(prepared.meter_percent > 0 && prepared.meter_percent <= 100,
                "{region}: scripted loading meter retained");
            assert!(prepared.presentation.iter().any(|event|
                matches!(event, StartupPresentationEvent::BlackOut)),
                "{region}: ordered presentation retained");
            assert!(prepared.active.run_script("worldvar.cs", &[]),
                "{region}: an installed script still runs after its source cache is dropped");
        }
        assert!(checked_door_frames > 0, "the grouped audit checked animated door/chest/object frames");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_ordered_all_worlds_load_audit() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let mut failures = Vec::new();
        for region in ["Daventry", "DeadCity", "Barren", "Gnome", "IceWorld", "CastleD",
            "SnowExit", "Temple1", "Temple2", "Temple3", "Temple4", "Swamp"] {
            let source = World::open(&game, region).unwrap();
            let mut log = crate::log::Log::create("ordered-all-worlds-load-audit").unwrap();
            log.quiet = true;
            let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
            let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()], []);
            let meter = Arc::new(AtomicU32::new(0));
            let mut assets = InstalledStartupAssets::new(&game, &source, None)
                .with_terrain(&ground.terrain).with_materials(&ground.materials)
                .with_animated_cache(&prepared).unwrap().with_progress(meter.clone());
            let mut scripts = Scripts::default();
            let mut host = StartupWorld::new(&mut active.world, &mut assets);
            let init = host.world_phase(&mut scripts, "Init");
            let load = host.world_phase(&mut scripts, "Load");
            if !init || !load || host.failure().is_some() {
                failures.push(format!("{region}: Init={init}, Load={load}, failure={:?}", host.failure()));
            }
        }
        assert!(failures.is_empty(), "ordered region audit:\n{}", failures.join("\n"));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_ordered_bulk_live_identity_parity_audit() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let mut failures = Vec::new();
        let mut log = crate::log::Log::create("ordered-bulk-parity-audit").unwrap();
        log.quiet = true;
        for region in ["Daventry", "DeadCity", "Barren", "Gnome", "IceWorld", "CastleD", "SnowExit",
            "Temple1", "Temple2", "Temple3", "Temple4", "Swamp"] {
            let source = World::open(&game, region).unwrap();
            log.detail(format!("=== {region} ordered/bulk startup audit ==="));
            let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
            let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
            let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()], []);
            let meter = Arc::new(AtomicU32::new(0));
            let mut assets = InstalledStartupAssets::new(&game, &source, None)
                .with_terrain(&ground.terrain).with_materials(&ground.materials)
                .with_animated_cache(&prepared).unwrap().with_progress(meter.clone());
            let mut scripts = Scripts::default();
            let mut host = StartupWorld::new(&mut active.world, &mut assets);
            let init = host.world_phase(&mut scripts, "Init");
            let load = host.world_phase(&mut scripts, "Load");
            let failure = host.failure().map(str::to_string);
            drop(host);
            if !init || !load || failure.is_some() {
                failures.push(format!("{region}: ordered phase failed: {failure:?}"));
                continue;
            }
            let progress = meter.load(Ordering::Relaxed);
            log.detail(format!("{region} ordered loading meter after Init/Load: {progress}%"));
            if progress == 0 || progress > 100 {
                failures.push(format!("{region}: loading meter ended at {progress}%"));
            }
            let presentation = assets.presentation_events();
            let script = source.load("world.cs").unwrap().unwrap().1;
            let sky = presentation.iter().filter_map(|event| match event {
                StartupPresentationEvent::NewSky(index) => Some(usize::from(*index)), _ => None,
            }).last();
            if sky != kq8_data::haze::new_sky(&script) {
                failures.push(format!("{region}: ordered sky {sky:?} differs from world.cs"));
            }
            let haze = presentation.iter().filter_map(|event| match event {
                StartupPresentationEvent::ResetHazeColor(rgb) => Some(rgb.map(f32::from)), _ => None,
            }).last();
            if haze != kq8_data::haze::reset_haze_color(&script) {
                failures.push(format!("{region}: ordered haze {haze:?} differs from world.cs"));
            }
            let blackout = presentation.iter().rposition(|event| matches!(event, StartupPresentationEvent::BlackOut));
            let screen = presentation.iter().rposition(|event| matches!(event, StartupPresentationEvent::SelectScreen(1)));
            let palette = presentation.iter().rposition(|event| matches!(event, StartupPresentationEvent::LoadPalette { .. }));
            if !matches!((blackout, screen, palette), (Some(a), Some(b), Some(c)) if a < b && b < c) {
                failures.push(format!("{region}: ordered screen handoff sequence {blackout:?}, {screen:?}, {palette:?}"));
            }
            if let Some(Some(StartupPresentationEvent::LoadPalette { name, background })) =
                palette.map(|index| presentation.get(index)) {
                let expected = scripts.vars.get("KQWorld::loadingPalette");
                if expected != Some(name.as_str()) || *background != 0 {
                    failures.push(format!("{region}: ordered palette {name:?}/{background} differs from script variable {expected:?}/0"));
                }
            }
            log.detail(format!("{region} ordered presentation: {} requests, sky {sky:?}, haze {haze:?}, blackout {blackout:?}, screen {screen:?}, palette {palette:?}",
                presentation.len()));
            let live: BTreeSet<_> = prepared.known.iter().map(|name| name.to_ascii_lowercase()).collect();
            let mut compare = |category: &str, bulk: Vec<String>, ordered: Vec<String>| {
                let bulk: BTreeSet<_> = bulk.into_iter().map(|name| name.to_ascii_lowercase()).collect();
                let ordered: BTreeSet<_> = ordered.into_iter().map(|name| name.to_ascii_lowercase()).collect();
                if bulk != ordered {
                    let missing: Vec<_> = bulk.difference(&ordered).take(5).cloned().collect();
                    let extra: Vec<_> = ordered.difference(&bulk).take(5).cloned().collect();
                    failures.push(format!("{region} {category}: bulk {}, ordered {}; missing {missing:?}, extra {extra:?}",
                        bulk.len(), ordered.len()));
                }
            };
            compare("characters", prepared.monsters.iter().map(|actor| actor.name.clone()).collect(),
                active.world.monsters.iter().map(|actor| actor.name.clone()).collect());
            let dormant: BTreeSet<_> = prepared.dormant.iter()
                .map(|(_, name, _)| name.to_ascii_lowercase()).collect();
            let live_placed: BTreeSet<_> = prepared.placed.iter().filter(|(_, _, unused)| !unused)
                .map(|(placed, _, _)| placed.name.to_ascii_lowercase()).collect();
            let conversation: BTreeSet<_> = active.world.conv_infos.iter()
                .map(|info| info.name.to_ascii_lowercase()).collect();
            let item_names: BTreeSet<_> = active.world.items.objects.iter()
                .map(|item| item.name.to_ascii_lowercase()).collect();
            let map_name = active.world.map.as_ref().map(|map| map.keys.name.to_ascii_lowercase());
            compare("all registered names", prepared.known.iter()
                .filter(|name| !dormant.contains(&name.to_ascii_lowercase())
                    || live_placed.contains(&name.to_ascii_lowercase()))
                .cloned().collect(),
                active.world.known.iter()
                    .filter(|name| !conversation.contains(&name.to_ascii_lowercase())
                        && !item_names.contains(&name.to_ascii_lowercase())
                        && map_name.as_deref() != Some(name.as_str()))
                    .cloned().collect());
            compare("buildings", prepared.buildings.iter().map(|actor| actor.name.clone()).collect(),
                assets.loaded_buildings.iter().map(|actor| actor.name.clone()).collect());
            compare("conversation", prepared.conv_infos.iter().map(|info| info.name.clone()).collect(),
                active.world.conv_infos.iter().map(|info| info.name.clone()).collect());
            compare("ground animators", prepared.animators.iter().map(|(name, _)| name.clone()).collect(),
                assets.loaded_ground_animators.iter().map(|(_, animator)| animator.name.clone()).collect());
            compare("sound sources", prepared.audibles.iter().filter(|source| !source.dormant)
                .map(|source| source.name.clone()).collect(),
                assets.loaded_audibles.iter().map(|source| source.name.clone()).collect());
            compare("music", prepared.music.iter().map(|music| music.object.clone()).collect(),
                assets.loaded_music.iter().map(|music| music.object.clone()).collect());
            compare("point lights", prepared.point_lights.iter().map(|(name, _)| name.clone()).collect(),
                assets.loaded_point_lights.iter().map(|(name, _)| name.clone()).collect());
            compare("catchers", prepared.catchers.iter().map(|(name, _)| name.clone()).collect(),
                assets.loaded_catchers.iter().map(|(name, _)| name.clone()).collect());
            compare("emitters", prepared.emitters.iter()
                .filter(|emitter| !emitter.start_on_attack && !emitter.start_on_projectile
                    && !emitter.start_on_load)
                .map(|emitter| emitter.name.clone()).collect(),
                assets.loaded_emitters.iter().map(|(emitter, _)| emitter.name.clone()).collect());
            drop(compare);
            let mut compare_positions = |category: &str, bulk: Vec<(String, [f32; 3])>,
                ordered: Vec<(String, [f32; 3])>| {
                let bulk: BTreeMap<_, _> = bulk.into_iter()
                    .map(|(name, position)| (name.to_ascii_lowercase(), position)).collect();
                let ordered: BTreeMap<_, _> = ordered.into_iter()
                    .map(|(name, position)| (name.to_ascii_lowercase(), position)).collect();
                for (name, before) in bulk {
                    if let Some(after) = ordered.get(&name) {
                        let difference = (0..3).map(|axis| (before[axis] - after[axis]).abs())
                            .fold(0.0_f32, f32::max);
                        if difference > 0.5 {
                            failures.push(format!("{region} {category} {name}: bulk {before:?}, ordered {after:?}, max delta {difference:.1}"));
                        }
                    }
                }
            };
            compare_positions("characters", prepared.monsters.iter()
                .map(|actor| (actor.name.clone(), actor.position)).collect(),
                active.world.monsters.iter().map(|actor| (actor.name.clone(), actor.position)).collect());
            compare_positions("doors", prepared.doors.iter().filter(|actor| !actor.object && actor.chest.is_none()
                && live.contains(&actor.placement.name.to_ascii_lowercase()))
                .map(|actor| (actor.placement.name.clone(), actor.placement.position)).collect(),
                active.world.doors.iter().map(|actor| (actor.door.name.clone(), actor.door.player.base.position)).collect());
            compare_positions("chests", prepared.doors.iter().filter(|actor| actor.chest.is_some()
                && live.contains(&actor.placement.name.to_ascii_lowercase()))
                .map(|actor| (actor.placement.name.clone(), actor.placement.position)).collect(),
                active.world.chests.iter().map(|actor| (actor.chest.name.clone(), actor.chest.player.base.position)).collect());
            compare_positions("scripted objects", prepared.doors.iter().filter(|actor| actor.object
                && live.contains(&actor.placement.name.to_ascii_lowercase()))
                .map(|actor| (actor.placement.name.clone(), actor.placement.position)).collect(),
                active.world.objects.iter().map(|actor| (actor.player.name.clone(), actor.player.base.position)).collect());
            compare_positions("animated props", prepared.animated.iter().filter(|actor| actor.character.is_none()
                && !prepared.placed[actor.placed].2)
                .map(|actor| (prepared.placed[actor.placed].0.name.clone(), prepared.placed[actor.placed].0.position)).collect(),
                active.world.anims.iter().filter(|actor| actor.character.is_none())
                    .map(|actor| (actor.player.name.clone(), actor.player.base.position)).collect());
            compare_positions("buildings", prepared.buildings.iter()
                .map(|actor| (actor.name.clone(), actor.placement.position)).collect(),
                assets.loaded_buildings.iter().map(|actor| (actor.name.clone(), actor.placement.position)).collect());
            compare_positions("sound sources", prepared.audibles.iter().filter(|source| !source.dormant)
                .map(|source| (source.name.clone(), source.position)).collect(),
                assets.loaded_audibles.iter().map(|source| (source.name.clone(), source.position)).collect());
            compare_positions("point lights", prepared.point_lights.iter()
                .map(|(name, light)| (name.clone(), light.position)).collect(),
                assets.loaded_point_lights.iter().map(|(name, light)| (name.clone(), light.position)).collect());
            compare_positions("emitters", prepared.emitters.iter()
                .filter(|emitter| !emitter.start_on_attack && !emitter.start_on_projectile
                    && !emitter.start_on_load)
                .map(|emitter| (emitter.name.clone(), emitter.position)).collect(),
                assets.loaded_emitters.iter().map(|(emitter, _)| (emitter.name.clone(), emitter.position)).collect());
            let ordered_camera = active.world.place_of("KQCamera").map(|place| place.position);
            match (prepared.camera_start, ordered_camera) {
                (Some(bulk), Some(ordered)) => {
                    let delta = (0..3).map(|axis| (bulk[axis] - ordered[axis]).abs())
                        .fold(0.0_f32, f32::max);
                    log.detail(format!("{region} startup camera: bulk {bulk:?}, ordered {ordered:?}, max delta {delta:.1}"));
                    if delta > 0.5 {
                        failures.push(format!("{region} camera: bulk {bulk:?}, ordered {ordered:?}, max delta {delta:.1}"));
                    }
                }
                (None, None) => log.detail(format!("{region} startup camera: absent in both loaders")),
                (bulk, ordered) => failures.push(format!("{region} camera presence: bulk {bulk:?}, ordered {ordered:?}")),
            }
            let world_item_summary = |items: &kq8_core::item::Items| {
                let mut counts = BTreeMap::<(String, i64, String, bool), usize>::new();
                for item in items.objects.iter().filter(|item|
                    matches!(item.place, kq8_core::item::Place::World { .. })) {
                    let place = format!("{:?}", item.place);
                    *counts.entry((item.kind.to_ascii_lowercase(), item.quantity, place,
                        item.permanent_startup)).or_default() += 1;
                }
                counts
            };
            let bulk_items = world_item_summary(&prepared.items);
            let ordered_items = world_item_summary(&active.world.items);
            let missing_items: Vec<_> = bulk_items.iter().filter(|(kind, count)|
                ordered_items.get(*kind).copied().unwrap_or(0) < **count).take(4).collect();
            let extra_items: Vec<_> = ordered_items.iter().filter(|(kind, count)|
                bulk_items.get(*kind).copied().unwrap_or(0) < **count).take(4).collect();
            log.detail(format!("{region} world items: bulk {}, ordered {}, missing examples {missing_items:?}, extra examples {extra_items:?}; all item objects bulk {}, ordered {}",
                bulk_items.values().sum::<usize>(), ordered_items.values().sum::<usize>(),
                prepared.items.objects.len(), active.world.items.objects.len()));
            if !missing_items.is_empty() {
                failures.push(format!("{region} missing bulk world items in ordered startup: {missing_items:?}"));
            }
            if !extra_items.is_empty() {
                failures.push(format!("{region} extra world items in ordered startup: {extra_items:?}"));
            }
            for item in &prepared.connor_inventory.0 {
                let present = active.world.items.get(&item.name).is_some_and(|actual|
                    actual.kind.eq_ignore_ascii_case(&item.kind) && actual.quantity == item.quantity
                        && actual.carried_by("Connor"));
                if !present {
                    failures.push(format!("{region} missing Connor.kq item {} ({}, {})",
                        item.name, item.kind, item.quantity));
                }
            }
            let bulk_vars: BTreeMap<_, _> = prepared.vars.iter()
                .map(|(name, value)| (name.to_ascii_lowercase(), value.to_string())).collect();
            let ordered_vars: BTreeMap<_, _> = scripts.vars.iter()
                .map(|(name, value)| (name.to_ascii_lowercase(), value.to_string())).collect();
            let mismatched: Vec<_> = bulk_vars.iter().filter_map(|(name, value)| {
                let actual = ordered_vars.get(name)?;
                (value != actual).then(|| format!("{name}: bulk {value:?}, ordered {actual:?}"))
            }).collect();
            let missing: Vec<_> = bulk_vars.keys().filter(|name| !ordered_vars.contains_key(*name))
                .cloned().collect();
            let extra: Vec<_> = ordered_vars.keys().filter(|name| !bulk_vars.contains_key(*name))
                .cloned().collect();
            log.detail(format!("{region} startup variables: bulk {}, ordered {}, shared differing {}, missing {}, extra {}",
                bulk_vars.len(), ordered_vars.len(), mismatched.len(), missing.len(), extra.len()));
            for difference in mismatched.iter().take(8) {
                log.detail(format!("{region} variable difference: {difference}"));
            }
            let prefix = format!("{}::", region.to_ascii_lowercase());
            let missing_region: Vec<_> = missing.into_iter()
                .filter(|name| name.starts_with(&prefix)).collect();
            if !missing_region.is_empty() {
                failures.push(format!("{region} missing region-scoped variables: {missing_region:?}"));
            }
            if let Some(item) = active.world.items.objects.iter_mut().find(|item|
                !item.permanent_startup && matches!(item.place, kq8_core::item::Place::World { .. })) {
                item.quantity += 3;
                item.hidden = true;
            }
            let save_owned_world = |items: &kq8_core::item::Items| -> BTreeMap<_, _> {
                items.objects.iter().filter(|item| !item.permanent_startup
                    && matches!(item.place, kq8_core::item::Place::World { .. }))
                    .map(|item| (item.name.to_ascii_lowercase(),
                        (item.kind.to_ascii_lowercase(), item.quantity,
                            format!("{:?}", item.place), item.hidden)))
                    .collect()
            };
            let expected_saved = save_owned_world(&active.world.items);
            let saved = kq8_core::item::RegionItems::capture(&active.world.items, &Default::default());
            let next_no_name = active.world.items.no_name_counter() + 1_000;
            if !saved.valid(next_no_name) {
                failures.push(format!("{region}: captured region items failed validation"));
                continue;
            }
            let mut returned = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()], []);
            let mut returning_assets = InstalledStartupAssets::new(&game, &source, None)
                .with_terrain(&ground.terrain).with_materials(&ground.materials)
                .with_animated_cache(&prepared).unwrap();
            let mut returning_scripts = Scripts::default();
            let mut returning_host = StartupWorld::new(&mut returned.world, &mut returning_assets)
                .with_region_items(&saved, next_no_name);
            let return_init = returning_host.world_phase(&mut returning_scripts, "Init");
            let return_load = return_init && returning_host.world_phase(&mut returning_scripts, "Load");
            let return_failure = returning_host.failure().map(str::to_string);
            drop(returning_host);
            if !return_init || !return_load || return_failure.is_some() {
                failures.push(format!("{region} region return: Init={return_init}, Load={return_load}, failure={return_failure:?}"));
                continue;
            }
            let actual_saved = save_owned_world(&returned.world.items);
            log.detail(format!("{region} first-visit replay item bridge: saved {}, restored {}, next name {}",
                expected_saved.len(), actual_saved.len(), returned.world.items.no_name_counter()));
            if expected_saved != actual_saved {
                failures.push(format!("{region} region return world item mismatch: expected {}, restored {}",
                    expected_saved.len(), actual_saved.len()));
            }
        }
        assert!(failures.is_empty(), "ordered/bulk live identity parity:\n{}", failures.join("\n"));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_portal_registers_with_authored_alias() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-daventry-portal").unwrap();
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let words = vec!["loadKQ".into(), "DAVGATE4.KQ".into(), "PortalProbe".into(),
            "10".into(), "20".into(), "30".into()];
        let resolved = resolve_installed_load(&game, &source, &words, &Vars::default(), "portal_fixture.cs line 1").unwrap();
        let expected = kq8_data::magic_map::PortalKeys::from_section(&resolved.sections[0])
            .expect("installed portal keys");
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()],
            [("portal_fixture.cs".into(),
                b"loadKQ DAVGATE4.KQ PortalProbe 10 20 30\nexist PortalProbe\nset Test::PortalExists $Console::Return\n".to_vec())]);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_terrain(&ground.terrain).with_animated_cache(&prepared).unwrap();
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("portal_fixture.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(scripts.vars.get("Test::PortalExists"), Some("0"));
        let actual = host.world.portals.get("portalprobe").expect("portal registered");
        assert_eq!(actual.name, "PortalProbe");
        assert_eq!(actual.world, expected.world);
        assert_eq!(actual.dest_connor_loc, expected.dest_connor_loc);
        assert!(!host.world.prop_placements.contains_key("portalprobe"), "portals are not saved as ordinary props");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_files_resolve_from_world_sources_with_call_overrides() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for (region, file, class) in [
            ("Daventry", "Alchdoor.KQ", "KQDoor"),
            ("Daventry", "Connor.kq", "KQConner"),
            ("Daventry", "cam3rd.kq", "KQCamMover"),
            ("Daventry", "worldinv.kq", "KQWorldInventory"),
            ("IceWorld", "teletrap.kq", "KQTrap"),
            ("temple3", "order01.kq", "KQPushTile"),
        ] {
            let world = World::open(&game, region).unwrap();
            let words = vec!["loadKQ".into(), file.into(), "ProbeAlias".into(),
                "10".into(), "20".into(), "30".into()];
            let resolved = resolve_installed_load(&game, &world, &words, &Vars::default(), "newWorld.cs line 7").unwrap();
            assert_eq!(resolved.load.from, "newWorld.cs");
            assert_eq!(resolved.load.line, 7);
            assert_eq!(resolved.first.name, "ProbeAlias", "{region}/{file}");
            assert_eq!(resolved.first.position, [10., 20., 30.], "{region}/{file}");
            assert_eq!(resolved.first.angles, [0.; 3], "{region}/{file}");
            assert!(resolved.first.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(class)), "{region}/{file}: {:?}", resolved.first.class);
            assert!(!resolved.sections.is_empty());
            assert!(!resolved.label.is_empty());
            if region == "temple3" { assert_eq!(resolved.first.tile_pos, Some(21)); }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_animated_actors_register_in_authored_script_order() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-daventry-animated").unwrap();
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let script = b"loadKQ Alchdoor.KQ\nexist Alchdoor\nset Test::DoorExists $Console::Return\nloadKQ smlchst3.kq\nexist smlchst3\nset Test::ChestExists $Console::Return\nloadKQ smlchst1.kq\nexist smlchst1\nset Test::ObjectExists $Console::Return\n";
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()],
            [("ordered_fixture.cs".into(), script.to_vec())]);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_animated_cache(&prepared).unwrap();
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("ordered_fixture.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(scripts.vars.get("Test::DoorExists"), Some("0"), "{}", host.world.log.join("\n"));
        assert_eq!(scripts.vars.get("Test::ChestExists"), Some("0"), "{}", host.world.log.join("\n"));
        assert_eq!(scripts.vars.get("Test::ObjectExists"), Some("0"), "{}", host.world.log.join("\n"));
        assert_eq!(host.world.doors.len(), 1);
        assert_eq!(host.world.chests.len(), 1);
        assert_eq!(host.world.objects.len(), 1);
        assert_eq!(host.world.doors[0].door.name, "Alchdoor");
        assert_eq!(host.world.chests[0].chest.name, "smlchst3");
        assert_eq!(host.world.objects[0].player.name, "smlchst1");
        assert!(host.world.doors[0].bounds.is_some() && host.world.chests[0].bounds.is_some());
        let lines = host.world.log.join("\n");
        let door = lines.find("registered animated Alchdoor").unwrap();
        let chest = lines.find("registered animated smlchst3").unwrap();
        let object = lines.find("registered animated smlchst1").unwrap();
        assert!(door < chest && chest < object, "{lines}");
        let door_script = host.world.doors[0].script.as_deref().expect("installed door script");
        let door_init = lines.find(&format!("runs {door_script} Alchdoor Init"))
            .unwrap_or_else(|| panic!("missing inline door Init: {lines}"));
        let next_door_line = lines.find("set Test::DoorExists = '0'").unwrap();
        assert!(door < door_init && door_init < next_door_line && next_door_line < chest,
            "door registration and Init must finish before the next load: {lines}");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_scripted_object_restores_kept_fields_before_init() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Daventry").unwrap();
        let mut log = crate::log::Log::create("ordered-daventry-kept-object").unwrap();
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let name = "smlchst1";
        let movement = prepared.doors.iter()
            .find(|actor| actor.placement.name.eq_ignore_ascii_case(name))
            .expect("installed scripted chest in animation cache")
            .movements.iter().find(|(_, loop_, _)| loop_.speed != 0.0)
            .expect("scripted chest has a playing movement").0.clone();
        let position = [12000.0, 23000.0, 34000.0];
        let mut kept = BTreeMap::new();
        kept.insert(name.into(), KeptState {
            name: name.into(), movement: movement.clone(), phase: 0.25,
            waiting: None,
            placement: kq8_core::collide::Placement {
                position, rotation: kq8_data::objects::rotation([0.0, 0.0, 0.5]),
            },
            collision_type: Some(0),
        });
        let script = b"loadKQ smlchst1.kq\nexist smlchst1\nset Test::Restored $Console::Return\n";
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()],
            [("ordered_kept_fixture.cs".into(), script.to_vec())]);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_animated_cache(&prepared).unwrap().with_kept_states(&kept);
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("ordered_kept_fixture.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(scripts.vars.get("Test::Restored"), Some("0"));
        assert_eq!(host.world.objects.len(), 1);
        let object = &host.world.objects[0];
        assert_eq!(object.player.base.position, position, "saved placement must not be grounded again");
        assert_eq!(object.collision_type, 0, "saved non-clickable collider keeps its scripted role");
        let lines = host.world.log.join("\n");
        let restored = lines.find("restored animated smlchst1").expect("saved substitution log");
        let registered = lines.find("registered animated smlchst1").expect("actor registration log");
        let next_line = lines.find("set Test::Restored = '0'").expect("next script line");
        assert!(restored < registered && registered < next_line, "{lines}");
        assert!(lines[restored..registered].contains(&format!("movement {movement}")), "{lines}");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_plain_prop_load_move_and_persistence() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let source = World::open(&game, "Barren").unwrap();
        let mut log = crate::log::Log::create("ordered-barren-prop").unwrap();
        let ground = crate::load::load_ground(&game, &source, &mut log).unwrap();
        let prepared = crate::load::load_objects(&game, &source, &ground.terrain, &mut log, None, None);
        let script = b"set Barren::Seller::xPos 145447\nset Barren::Seller::yPos 132566\nset Barren::Seller::zPos 20000\nloadKQ anvil.kq ProbeAnvil 145447 132566 20000 0 0 0\nexist ProbeAnvil\nset Test::PropExists $Console::Return\nmove ProbeAnvil 0 145500 132600 20000\nactivatePersistMgr 0\nloadKQ anvil.kq PermanentAnvil 145447 132566 20000 0 0 0\nactivatePersistMgr 1\nloadKQ anvil.kq SavedAnvil 145447 132566 20000 0 0 0\nmove SavedAnvil 0 145600 132700 20000\n";
        let mut saved_props = BTreeMap::new();
        saved_props.insert("permanentanvil".into(), kq8_core::collide::Placement::at([151000.0, 134000.0, 21000.0]));
        saved_props.insert("savedanvil".into(), kq8_core::collide::Placement::at([152000.0, 135000.0, 22000.0]));
        let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(), ["Connor".into()],
            [("ordered_prop_fixture.cs".into(), script.to_vec())]);
        let mut assets = InstalledStartupAssets::new(&game, &source, None)
            .with_animated_cache(&prepared).unwrap().with_terrain(&ground.terrain)
            .with_saved_props(&saved_props);
        let mut scripts = Scripts::default();
        let mut host = StartupWorld::new(&mut active.world, &mut assets);
        assert!(scripts.call("ordered_prop_fixture.cs", &[], &mut host));
        assert!(host.failure().is_none(), "{:?}", host.failure());
        assert_eq!(scripts.vars.get("Test::PropExists"), Some("0"));
        assert_eq!(host.world.place_of("ProbeAnvil").unwrap().position, [145500.0, 132600.0, 20000.0]);
        assert_eq!(host.world.prop_placements["probeanvil"].unwrap().position,
            [145500.0, 132600.0, 20000.0], "a later move is saved for a persistent prop");
        assert_eq!(host.world.place_of("PermanentAnvil").unwrap().position,
            [145447.0, 132566.0, 20000.0], "permanent scenery ignores saved placement");
        assert!(!host.world.prop_placements.contains_key("permanentanvil"));
        assert_eq!(host.world.place_of("SavedAnvil").unwrap().position,
            [152000.0, 135000.0, 22000.0], "persistent prop restores its final placement");
        assert_eq!(host.world.prop_placements["savedanvil"].unwrap().position,
            [152000.0, 135000.0, 22000.0]);
        let lines = host.world.log.join("\n");
        assert!(lines.contains("restored prop SavedAnvil keeps saved placement; authored startup move skipped"), "{lines}");
        assert!(lines.find("registered prop ProbeAnvil").unwrap()
            < lines.find("set Test::PropExists = '0'").unwrap(), "{lines}");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_elevator_traps_register_before_init_and_keep_saved_names_pending() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for (region, name, position, top) in [
            ("Barren", "portalt6.01", [12900., 30450., 3000.], 7000.),
            ("IceWorld", "portalt6", [308600., 306850., 17000.], 1500.),
        ] {
            let source = World::open(&game, region).unwrap();
            let authored_load = if region == "Barren" {
                "loadKQ portalt6.kq portalt6.01 12900 30450 3000 0 0 0"
            } else {
                "loadKQ teletrap.kq"
            };
            let make_active = || {
                let mut active = Active::new(Vars::default(), Vec::new(), Vec::new(),
                    ["Connor".to_string()],
                    [("start.cs".to_string(), format!("{authored_load}\nset Test::After ready\n").into_bytes())]);
                active.world.register_event_receiver("Connor");
                active
            };
            let mut active = make_active();
            let mut assets = InstalledStartupAssets::new(&game, &source, None);
            let mut scripts = Scripts::default();
            let mut host = StartupWorld::new(&mut active.world, &mut assets);
            assert!(scripts.call("start.cs", &[], &mut host), "{region}");
            assert!(host.failure().is_none(), "{region}: {:?}", host.failure());
            assert_eq!(scripts.vars.get("Test::After"), Some("ready"));
            let trap = &host.world.traps[0];
            assert_eq!(trap.settings.name, name);
            assert_eq!(trap.settings.position, position);
            assert_eq!(trap.settings.max[2], top);
            assert_eq!(trap.settings.mask, 4);
            assert!(trap.inside.is_empty() && trap.pending_occupants.is_empty());
            let log = host.world.log.join("\n");
            let init = log.find(&format!("runs {} {name} Init", trap.settings.script.as_deref().unwrap()))
                .unwrap_or_else(|| panic!("{region}: missing inline Init: {log}"));
            let after = log.find("set Test::After = 'ready'").unwrap();
            assert!(init < after, "{region}: Init must finish before next script line");
            let saved_events = serde_json::to_string(&host.world.saved_events()).unwrap();
            assert!(saved_events.contains("KQLookupEvent") && saved_events.contains(name), "{region}: {saved_events}");

            if region == "Barren" {
                let mut saved_trap = trap.clone();
                saved_trap.inside.push("Connor".into());
                saved_trap.settings.mask = 0;
                let saved = SavedTraps::capture([&saved_trap]);
                let mut restored = make_active();
                let mut assets = InstalledStartupAssets::new(&game, &source, Some(&saved));
                let mut scripts = Scripts::default();
                let mut host = StartupWorld::new(&mut restored.world, &mut assets);
                assert!(scripts.call("start.cs", &[], &mut host));
                assert!(host.failure().is_none(), "{:?}", host.failure());
                let trap = &host.world.traps[0];
                assert_eq!(trap.settings.mask, 0, "saved fields precede Init");
                assert_eq!(trap.pending_occupants, ["Connor"]);
                assert!(trap.inside.is_empty(), "a saved name is not live contact");
                let mut saved_live_trap = trap.clone();
                let script = trap.settings.script.clone().unwrap();
                assert_eq!(host.world.world_command(&["KQConner::inTrap".into(), name.into()], "test"), Some("0".into()));

                let min = [-200., -200., 0.];
                let max = [200., 200., 1300.];
                saved_live_trap.settings.mask = 4;
                let saved_contact = SavedTraps::capture([&saved_live_trap]);
                let contact = RegistrationContact {
                    name: "Connor".into(), collision_type: CONNOR_TYPE,
                    collision_detail: 2, active: true, position,
                    min, max, shape: RegistrationShape::Balls(BallStack::from_box(min, max)),
                };
                for (active_contact, detail, place, attached) in [
                    (true, 2, position, true),
                    (false, 2, position, false),
                    (true, 1, position, false),
                    (true, 2, [0., 0., 0.], false),
                ] {
                    let mut restored = make_active();
                    let mut c = contact.clone();
                    c.active = active_contact;
                    c.collision_detail = detail;
                    c.position = place;
                    let mut assets = InstalledStartupAssets::new(&game, &source, Some(&saved_contact)).with_contacts(vec![c]);
                    let mut scripts = Scripts::default();
                    let mut host = StartupWorld::new(&mut restored.world, &mut assets);
                    assert!(scripts.call("start.cs", &[], &mut host));
                    assert!(host.failure().is_none(), "{:?}", host.failure());
                    let trap = &host.world.traps[0];
                    assert_eq!(trap.inside.iter().any(|n| n.eq_ignore_ascii_case("Connor")), attached);
                    assert_eq!(trap.pending_occupants.is_empty(), attached);
                    assert_eq!(host.world.world_command(&["KQConner::inTrap".into(), name.into()], "test"),
                        Some(u8::from(attached).to_string()));
                    assert!(!host.world.log.join("\n").contains("portalt6.01 On Connor"),
                        "saved contact must attach silently");
                }

                let mut fresh = make_active();
                let mut assets = InstalledStartupAssets::new(&game, &source, None).with_contacts(vec![contact]);
                let mut scripts = Scripts::default();
                let mut host = StartupWorld::new(&mut fresh.world, &mut assets);
                assert!(scripts.call("start.cs", &[], &mut host));
                assert!(host.failure().is_none(), "{:?}", host.failure());
                let log = host.world.log.join("\n");
                let on = log.find(&format!("runs {script} portalt6.01 On Connor"))
                    .unwrap_or_else(|| panic!("missing synchronous On: {log}"));
                let init = log.find(&format!("resumes synchronous {script} portalt6.01 Init"))
                    .unwrap_or_else(|| panic!("missing post-contact Init: {log}"));
                let after = log.find("set Test::After = 'ready'").unwrap();
                assert!(on < init && init < after, "contact callback, Init, next Load line: {log}");
            }
        }
    }
}
