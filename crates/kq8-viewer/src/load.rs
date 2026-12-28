//! Finding a model, its textures and the palette in the game files, and
//! turning them into plain triangle lists and RGBA images. No Bevy here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use kq8_data::game_dir::{VOLUMES, WORLDS};
use kq8_data::palette::Rgb;
use kq8_data::shape::{bounds, Triangle};
use kq8_data::{Bitmap, GameDir, Lighting, MaterialKind, Palette, Shape, VolArchive};

use crate::log::Log;

/// The archives and installed loose patches of one world, opened once.
pub struct World {
    pub name: String,
    /// Initial decode value; live image recipes retain their source inputs.
    brightness: u8,
    palette_output: kq8_data::palette::Output,
    vols: Vec<(String, std::sync::Arc<VolArchive>)>,
    patches: BTreeMap<String, PathBuf>,
    /// Textures already read and converted, by name and palette (2,855
    /// loads were 264 textures in Daventry; the user asked for faster
    /// loading, 2026-10-23).
    textures: std::sync::Mutex<std::collections::HashMap<(String, u64), Look>>,
    /// Model files already read and parsed, by the name asked for, with
    /// where they were found and their size (974 reads were 863 files in
    /// Daventry; one parse also lets the packer share a file's points).
    shapes: std::sync::Mutex<std::collections::HashMap<String, ParsedModel>>,
    /// Small entries already unpacked (under `KEEP_UNPACKED` bytes: the
    /// palette was unpacked 235 times in Daventry, each object's `.kq` once
    /// per copy), by their label.
    unpacked: std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>,
    /// Stored palettes before brightness, by what was asked for (each still model read
    /// the world's palette again: 235 times in Daventry).
    palettes: std::sync::Mutex<std::collections::HashMap<Option<String>, [Rgb; 256]>>,
}

/// Entries up to this size are kept once unpacked (models and textures
/// have their own caches).
const KEEP_UNPACKED: usize = 64 * 1024;

/// A model file parsed: where it was found, the parse, its size.
type ParsedModel = (String, std::sync::Arc<Shape>, usize);

impl World {
    pub fn palette_values(&self) -> crate::live_palette::Values {
        crate::live_palette::Values { brightness:self.brightness,output:self.palette_output }
    }

    pub fn open(game: &GameDir, name: &str) -> Result<Self, String> {
        let canonical = WORLDS
            .iter()
            .find(|w| w.eq_ignore_ascii_case(name))
            .ok_or(format!("unknown world '{name}'; known: {}", WORLDS.join(", ")))?;
        let mut vols = Vec::new();
        for v in VOLUMES {
            if let Some(path) = game.volume_path(canonical, v) {
                let a = VolArchive::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                vols.push((v.to_string(), std::sync::Arc::new(a)));
            }
        }
        let patches = game.patch_files(canonical).map_err(|e| format!("{canonical}/patch: {e}"))?;
        Ok(World { name: canonical.to_string(), brightness: crate::option_settings::brightness(game), palette_output: crate::option_settings::palette_output(game), vols, patches, textures: Default::default(), shapes: Default::default(), unpacked: Default::default(), palettes: Default::default() })
    }

    /// Reads the installed patch first, then the first archive entry (any case).
    /// A patch read error must not silently select the older archive copy.
    pub fn load(&self, name: &str) -> Option<Result<(String, Vec<u8>), String>> {
        if let Some(path) = self.patches.get(&name.to_ascii_lowercase()) {
            let label = self.patch_label(path);
            return Some(std::fs::read(path)
                .map_err(|e| format!("{label}: {e}"))
                .map(|data| (label, data)));
        }
        self.vols.iter().find_map(|(v, a)| {
            let e = a.find(name)?;
            let label = format!("vol:{}/{v}/{}", self.name, e.name);
            Some(self.unpack(a, e, &label).map(|data| (label, data)))
        })
    }

    fn patch_label(&self, path: &Path) -> String {
        format!("{}/patch/{}", self.name, path.file_name().unwrap().to_string_lossy())
    }

    /// Keep only the panel archive alive for the gameplay HUD.
    pub fn gui_files(&self) -> GuiFiles {
        GuiFiles {
            world: self.name.clone(),
            archive: self.vols.iter().find(|(v, _)| v == "8gui").map(|(_, a)| a.clone()),
        }
    }

    /// Unpacks entry `e` of archive `a`, small ones only once.
    fn unpack(&self, a: &VolArchive, e: &kq8_data::vol::VolEntry, label: &str) -> Result<Vec<u8>, String> {
        if let Some(data) = self.unpacked.lock().unwrap().get(label) {
            return Ok(data.clone());
        }
        let _t = crate::timeline::Timer::new(crate::timeline::Counter::Unpack);
        crate::timeline::seen(crate::timeline::Counter::Unpack, label);
        let data = a.unpack(e).map(|u| u.data).map_err(|e| e.to_string())?;
        if data.len() <= KEEP_UNPACKED {
            self.unpacked.lock().unwrap().insert(label.to_string(), data.clone());
        }
        Ok(data)
    }

    /// Every entry whose name ends with `ext` (any case), unpacked, with
    /// its file name and source label. Patches replace all archive copies
    /// of the same name and can also introduce new names.
    pub fn entries_ending(&self, ext: &str) -> Vec<(String, String, Result<Vec<u8>, String>)> {
        let ext = ext.to_ascii_lowercase();
        let patches = self.patches.iter().filter(|(name, _)| name.ends_with(&ext)).map(|(_, path)| {
            let label = self.patch_label(path);
            let data = std::fs::read(path).map_err(|e| format!("{label}: {e}"));
            (path.file_name().unwrap().to_string_lossy().into_owned(), label, data)
        });
        let archives = self.vols
            .iter()
            .flat_map(|(v, a)| {
                a.entries().iter().filter(|e| {
                    let name = e.name.to_ascii_lowercase();
                    name.ends_with(&ext) && !self.patches.contains_key(&name)
                }).map(move |e| {
                    let label = format!("vol:{}/{v}/{}", self.name, e.name);
                    let data = self.unpack(a, e, &label);
                    (e.name.clone(), label, data)
                })
            });
        patches.chain(archives).collect()
    }
}

/// Region artwork uses the world's palette. Loose copies override its
/// 8gui.vol, followed by the shared files used when a region has no copy.
pub struct GuiFiles {
    world: String,
    archive: Option<std::sync::Arc<VolArchive>>,
}

impl GuiFiles {
    pub fn read(&self, game: &GameDir, name: &str) -> Option<(String, Vec<u8>)> {
        let loose = |folder: &str| {
            let path = format!("{folder}/{name}");
            let bytes = std::fs::read(game.find(&path)?).ok()?;
            Some((path, bytes))
        };
        loose(&format!("{}/8gui", self.world))
            .or_else(|| loose(&format!("data/{}/8gui", self.world)))
            .or_else(|| {
                let a = self.archive.as_ref()?;
                let e = a.find(name)?;
                Some((
                    format!("vol:{}/8gui/{}", self.world, e.name),
                    a.unpack(e).ok()?.data,
                ))
            })
            .or_else(|| loose("GAME/8Gui"))
            .or_else(|| loose("GAME/Resource"))
    }
}

/// Everything the window needs, already converted.
pub struct Model {
    pub label: String,
    /// One group per material index that has triangles.
    pub groups: Vec<Group>,
    /// Model-space bounds in game units (Z up).
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Which sequence was drawn and why, for the log.
    pub frame_note: String,
    /// Buildings only: the light maps of all surfaces in one picture (M1
    /// 5c, `building_light`); `None` for models.
    pub light_atlas: Option<crate::building_light::LightAtlas>,
    /// Buildings only: each surface's corners in model space (game units),
    /// for the walls' haze (M1 6f, object-lighting.md rule 29); empty for
    /// models.
    pub surfaces: Vec<Vec<[f32; 3]>>,
    /// The lights the model carries in the shown frame (object-lighting.md
    /// rule 26b, M1 7c-1), model space.
    pub lights: Vec<kq8_data::shape::ModelLight>,
    /// Buildings with a usable `.dil` only: what point lights on its
    /// surfaces need (M1 7d, rule 16).
    pub wall_light: Option<std::sync::Arc<crate::wall_lights::WallData>>,
    pub alternate_light: Option<std::sync::Arc<crate::alternate_lighting::LightChoice>>,
    /// The ball stored in its `.kqs` file (radius, centre in its own
    /// space; `characters.md` rule 37 (2), Q135); `None` for buildings.
    pub ball: Option<(f32, [f32; 3])>,
}

pub struct Group {
    pub material: i32,
    pub triangles: Vec<Triangle>,
    pub look: Look,
    /// How the material is lit and hazed (object-lighting.md rules 7, 20).
    pub shading: Shading,
    /// Buildings only: per triangle, its corners' coordinates in the
    /// building's light picture (same corner order); empty for models.
    pub light_uvs: Vec<[[f32; 2]; 3]>,
}

/// How a model material is lit and hazed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shading {
    /// object-lighting.md rule 7.
    pub lighting: Lighting,
    /// Material flag `0x10000`: half the haze (rule 20).
    pub haze_halved: bool,
}

impl Shading {
    /// Full brightness, normal haze (buildings, missing materials).
    pub const PLAIN: Shading = Shading { lighting: Lighting::None, haze_halved: false };
}

/// A model material's lighting kind (object-lighting.md rule 7) and haze
/// flag (rule 20). Shading bits the note doesn't cover, or no material:
/// full brightness (STAND-IN; no model material in the data has other
/// bits).
pub fn material_shading(m: Option<&kq8_data::Material>) -> Shading {
    Shading {
        lighting: m.and_then(|m| m.lighting()).unwrap_or(Lighting::None),
        haze_halved: m.is_some_and(|m| m.flags & 0x10000 != 0),
    }
}

/// Which animation frame to draw: (sequence/loop name, start 0..1, repeats).
pub type StartAt<'a> = Option<(&'a str, f32, bool)>;

#[derive(Clone)]
pub enum Look {
    Texture { name: String, width: u32, height: u32, rgba: Vec<u8>, indexed: Option<std::sync::Arc<IndexedTexture>> },
    Color([u8; 3]),
    /// No usable material: drawn in a warning colour.
    Missing(String),
}

/// Immutable palette inputs accompany the current decoded colours. Live
/// palette changes always rebuild from these stored bytes (Q186 rule 4).
#[derive(Clone, Debug)]
pub struct PaletteColors {
    pub source: std::sync::Arc<[Rgb; 256]>,
    shown: [Rgb; 256],
}

impl PaletteColors {
    fn new(source: [Rgb; 256], brightness: u8, output: kq8_data::palette::Output) -> Self {
        Self { source: std::sync::Arc::new(source), shown: kq8_data::palette::for_output(source, brightness, output) }
    }
}

impl std::ops::Deref for PaletteColors {
    type Target = [Rgb; 256];
    fn deref(&self) -> &Self::Target { &self.shown }
}

#[derive(Clone, Debug)]
pub struct IndexedTexture {
    pub pixels: std::sync::Arc<[u8]>,
    pub palette: std::sync::Arc<[Rgb; 256]>,
    pub transparent_zero: bool,
}

impl IndexedTexture {
    fn of(bitmap: &Bitmap, palette: &PaletteColors) -> Option<std::sync::Arc<Self>> {
        (bitmap.bit_count == 8).then(|| std::sync::Arc::new(Self {
            pixels: bitmap.pixels.clone().into(), palette: palette.source.clone(), transparent_zero: false,
        }))
    }
}

pub fn load_model(
    game: &GameDir,
    world: &World,
    model: &str,
    palette_spec: Option<&str>,
    start: StartAt,
    log: &mut Log,
) -> Result<Model, String> {
    let _t = crate::timeline::Timer::new(crate::timeline::Counter::Model);
    crate::timeline::seen(crate::timeline::Counter::Parse, model);
    let (label, shape, size) = model_shape(game, world, model)?;
    log.summary(format!("model: {label} ({size} bytes)"));
    let (rest, frame_note) = match start {
        None => (shape.rest_sequence(), "first frame".to_string()),
        Some((name, at, repeat)) => match shape.start_sequence(name, at, repeat) {
            Some(f) => {
                // Frame transforms are steps the whole object makes during
                // an animation (models-and-textures.md Q1 b). Starting past
                // frame 0 would mean the earlier steps have been taken;
                // they are not applied here, so say whether there are any.
                let first = f.sequence - f.frame;
                let moving = (first + 1..=f.sequence).any(|q| {
                    shape.sequences.get(q).is_some_and(|s| s.transform.p != [0.0; 3] || s.transform.rotates())
                });
                (
                    f.sequence,
                    format!(
                        "frame {} of {} in loop '{name}'{}{}",
                        f.frame,
                        f.frames,
                        if f.fell_back { " (no loop by that name; first loop used)" } else { "" },
                        if moving { " WARNING: earlier frames move the object; those steps are not applied" } else { "" }
                    ),
                )
            }
            None => (shape.rest_sequence(), format!("loop '{name}' has no frames; first frame")),
        },
    };
    let geometry = shape.geometry(rest);
    log.summary(format!(
        "shape: v{} nodes={} sequences={} loops={} meshes={} lights={} rest_sequence={}",
        shape.version,
        shape.nodes.len(),
        shape.sequences.len(),
        shape.loops.len(),
        shape.meshes.len(),
        shape.lights.len(),
        rest
    ));
    for p in &geometry.problems {
        log.summary(format!("  geometry problem: {p}"));
    }
    // A start frame with no triangles is drawn as nothing (the Wizard's
    // magic map: `Map1.KQS` frame 0 is empty, the map appears as `Map1`
    // plays); its box is then every frame's together (ours). No triangles
    // in any frame: no model.
    let (min, max) = match bounds(&geometry.triangles) {
        Some(b) => b,
        None => {
            let all: Vec<Triangle> = (0..shape.sequences.len()).flat_map(|q| shape.geometry(q).triangles).collect();
            let b = bounds(&all).ok_or(format!("{label}: sequence {rest} ({frame_note}) has no triangles, nor any other frame"))?;
            log.summary(format!("{label}: sequence {rest} ({frame_note}) has no triangles: nothing drawn in it; box from all {} frames", shape.sequences.len()));
            b
        }
    };
    log.summary(format!(
        "rest pose: triangles={} min=({:.1}, {:.1}, {:.1}) max=({:.1}, {:.1}, {:.1}) (game units, Z up)",
        geometry.triangles.len(),
        min[0], min[1], min[2], max[0], max[1], max[2]
    ));

    let palette = load_palette(world, palette_spec, game, log)?;
    let list = shape.materials.as_ref().map(|m| m.materials.as_slice()).unwrap_or(&[]);
    let mut by_material: BTreeMap<i32, Vec<Triangle>> = BTreeMap::new();
    for t in geometry.triangles {
        by_material.entry(t.material).or_default().push(t);
    }
    let mut groups = Vec::new();
    for (index, triangles) in by_material {
        let look = match usize::try_from(index).ok().and_then(|i| list.get(i)) {
            None => Look::Missing(format!("material index {index} not in list of {}", list.len())),
            Some(m) => match m.kind() {
                MaterialKind::Texture => load_texture(world, game, &m.texture, &palette, log),
                MaterialKind::Rgb => Look::Color(m.rgb),
                k => Look::Missing(format!("material kind {k:?}")),
            },
        };
        let what = match &look {
            Look::Texture { name, width, height, .. } => format!("texture {name} {width}x{height}"),
            Look::Color(c) => format!("colour {c:?}"),
            Look::Missing(why) => format!("MISSING ({why}), drawn magenta"),
        };
        let m = usize::try_from(index).ok().and_then(|i| list.get(i));
        let shading = material_shading(m);
        log.summary(format!(
            "  material {index}: flags={} triangles={} {shading:?} -> {what}",
            m.map_or("-".into(), |m| format!("0x{:X}", m.flags)),
            triangles.len()
        ));
        groups.push(Group { material: index, triangles, look, shading, light_uvs: Vec::new() });
    }
    let lights = shape.sequence_lights(rest);
    if !lights.is_empty() {
        log.summary(format!("  carries {} light(s) in its shown frame (rule 26b)", lights.len()));
    }
    Ok(Model { label, groups, min, max, frame_note, light_atlas: None, surfaces: Vec::new(), lights, wall_light: None, alternate_light: None, ball: Some((shape.radius, shape.center)) })
}

/// The movements M2 uses: step 2b (connor-movement.md "Which movement
/// plays"), the falls of step 2c/2e (connor-physics.md "Falling off an
/// edge"), the crash (2d-4), the jumps (2e), the start and stop transitions (2g,
/// connor-movement.md "Starting and stopping") and wading (2h, water.md).
/// Transitions to or via a movement not listed here are skipped. M4 4e-7
/// adds his gestures; M5 5c-4 his flinch and deaths from a hit.
pub const CONNOR_MOVEMENTS: [&str; 61] = [
    "stop",
    "walk",
    "run",
    "back",
    "left",
    "right",
    "jumphold",
    "jumpend",
    "jumpdie",
    "crash",
    "stopwalk",
    "stoprun",
    "walkstopleft",
    "stopwalkstop",
    "walkstopright",
    "runstopright",
    "runstopleft",
    "stoprunstop",
    "jump",
    "runJump",
    "runJumpHold",
    "runJumpDie",
    "jumprun",
    "jumpstop",
    "backJump",
    "backJumpHold",
    "backJumpEnd",
    "backJumpDie",
    "waterwalk",
    "waterrun",
    "walkwaterwalk",
    "waterwalkwalk",
    "runwaterrun",
    "waterrunrun",
    // Pushing (M3 3j, pushing.md rule 6) and its stops.
    "push",
    "pushleft",
    "pushright",
    // His gestures (M4 4e-7, conversation.md rule 18: lip-sync codes 8-15).
    "gesturea",
    "gestureb",
    "gesturec",
    "gestured",
    "gesturee",
    "gesturef",
    "gestureg",
    "gestureh",
    // Hit (M5 5c-4, fighting.md rule 29): the flinch, the deaths.
    "react",
    "reactback",
    "die",
    "dropweapon",
    "firedie",
    "icedie",
    // Leaving and arriving through portals (M6 6e-4b, world-change.md
    // rules 4, 20; the portal files' enterAnim / exitAnim from his own
    // list).
    "teleportdown",
    "teleportup",
    "out",
    "portal",
    "portalx",
    "walkend",
    // The stone jumps of the tile states (batch 2 D-4, tile-puzzle.md
    // rule 11; Dead City, Swamp, Barren).
    "tilejump1",
    "tilejump2",
    "tilebackjump",
    "tilebackjump2",
];

/// Weapon lists loaded after a pickup need their own attack and swap
/// movements as well as Connor's common movement set. Missing names are
/// skipped by `connor_set` for a weapon file; the base list stays strict.
const LATE_WEAPON_MOVEMENTS: [&str; 9] = [
    "attack", "attack2", "attackb", "attack3", "away", "away2", "wait", "catch", "rise",
];

/// One of Connor's movements: its animation and playback speed.
pub struct ConnorMovement {
    pub name: &'static str,
    pub first_person: bool,
    /// Index into `ConnorAssets::animations`.
    pub animation: usize,
    pub speed: f32,
    /// The `loop=` start position (`anim-scripts.md` rule 5, Q138 e).
    pub start: f32,
    /// True = repeats; false = plays once.
    pub repeat: bool,
    /// `loop=` 6th field: can be cut short.
    pub cut_short: bool,
    /// Its `transitionN` lines whose movements are all loaded.
    pub transitions: Vec<kq8_core::connor::Transition>,
    /// Its `cueN` lines (M3 3h-4).
    pub cues: Vec<(f32, String)>,
}

pub struct ConnorAssets {
    pub base_list: String,
    pub movements: Vec<ConnorMovement>,
    pub animations: Vec<Animation>,
    /// `MASK/Connor.sae`.
    pub keys: Vec<kq8_data::action_map::Binding>,
    /// `MASK/Camera.sae`.
    pub camera_keys: Vec<kq8_data::action_map::Binding>,
    /// His collision box, the `Connor` entry of `GAME/patch/BOUNDS.KQ`
    /// (connor-physics.md "Collision shape"); `None` if it can't be read.
    pub collision_box: Option<([f32; 3], [f32; 3])>,
    /// His mouth (M4 4a-6, `talking.md` rule 18): the face texture
    /// `baseLip=` and the looks of `lip0`..`lip7` of his `lips=` list
    /// (`None` where missing); `None` without them.
    pub lips: Option<(String, Vec<Option<Look>>)>,
    /// What the potions change on him (M5 5g-5, `potions.md` rules 25,
    /// 30).
    pub potion_looks: PotionLooks,
    /// The weapons whose sets were not loaded, and what loading one while
    /// playing needs (M6 6c-2).
    pub late: Option<LateSets>,
}

/// M6 6c-2: what the viewer needs to load a weapon's movement set while
/// playing (a weapon given that no file of this world names): the game
/// folder, the world, Connor's palette and face texture, and for each such
/// weapon its item type (lower case, `invitem_…`) and list file.
pub struct LateSets {
    pub game: GameDir,
    pub world: String,
    pub palette: PaletteColors,
    pub lip_base: Option<String>,
    pub sets: Vec<(String, String)>,
    /// First-person tables are read on demand when that view selects the file.
    pub first_person_files: std::collections::BTreeSet<String>,
}

/// A movement list file (`conSword.anm`): from the world's archives, else
/// `GAME/Kq` (M5 5c fix; M6 6c-2).
pub fn read_set(game: &GameDir, world: &World, file: &str) -> Vec<kq8_data::kq_text::Section> {
    let bytes = match world.load(file) {
        Some(Ok((_, b))) => Some(b),
        _ => game.find(&format!("GAME/Kq/{file}")).and_then(|p| std::fs::read(p).ok()),
    };
    bytes.map(|b| kq8_data::kq_text::parse(&b)).unwrap_or_default()
}

/// Inventory rule 8: load changed persistent entries even if this world's
/// startup files do not mention the weapon that originally received them.
fn changed_third_person_banks(original: &kq8_data::characters::ConnorAnimLists,
    current: &kq8_data::characters::ConnorAnimLists) -> std::collections::BTreeSet<String> {
    let mut files = std::collections::BTreeSet::new();
    if let Some(file) = current.stowed.as_ref().filter(|file|
        original.stowed.as_ref().is_none_or(|old| !old.eq_ignore_ascii_case(file))) {
        files.insert(file.to_ascii_lowercase());
    }
    for (before, after) in [(&original.hand, &current.hand), (&original.ranged, &current.ranged)] {
        for (item, file) in after {
            if kq8_data::characters::ConnorAnimLists::equipped(before, item)
                .is_none_or(|old| !old.eq_ignore_ascii_case(file)) {
                files.insert(file.to_ascii_lowercase());
            }
        }
    }
    files
}

#[cfg(test)]
pub(crate) fn temple_armor_late_fixture(game: &GameDir) -> LateSets {
    let world = World::open(game, "temple1").expect("original Temple1 archives");
    let mut log = Log::create("armour-late-fixture").unwrap();
    let palette = load_palette(&world, Some("temple01.ppl"), game, &mut log).unwrap();
    LateSets { game: game.clone(), world: world.name.clone(), palette, lip_base: None,
        sets: Vec::new(), first_person_files: Default::default() }
}

#[cfg(test)]
#[path = "temple_armor_load_tests.rs"]
mod temple_armor_load_tests;

/// The `I_` version of a texture this world has (`potions.md` rule 29):
/// for a set loaded while playing (M6 6c-2).
pub fn ghost_texture(world: &World, texture: &str, palette: &PaletteColors) -> Option<Look> {
    load_ghost_texture(world, texture, palette)
}

/// Connor's skin and face lists and the pictures the potions need (M5
/// 5g-5): his `skinList` and `lipsList`, his body skin's texture (the
/// skin list's entry for no bits, `curSkin=0`), the Strength entry's
/// texture, and every face set of the face list (`<name>0`..`<name>7`).
#[derive(Default)]
pub struct PotionLooks {
    pub skins: kq8_data::characters::SkinList,
    pub arm_skins: kq8_data::characters::SkinList,
    pub arm_materials: Vec<(String, Look)>,
    pub faces: kq8_data::characters::SkinList,
    pub body_skin: Option<String>,
    pub iron: Option<(String, Look)>,
    /// H-1: the skin list's other pictures (the worn armour's, lower
    /// case), those this world has.
    pub armour: Vec<(String, Look)>,
    pub face_sets: Vec<(String, Vec<Option<Look>>)>,
    /// M5 5g-6: his textures' `I_` versions in this world (his texture's
    /// name, lower case; the `I_` picture with entry 0 see-through).
    pub ghosts: Vec<(String, Look)>,
}

/// The parsed model an animation was cut from and its loop's first
/// sequence ("Animation memory" step 1): the frames' meshes live only on
/// the graphics card, and shadows build a shown frame's points from this.
#[derive(Clone)]
pub struct FrameShape {
    pub shape: std::sync::Arc<Shape>,
    pub first: usize,
}

/// Every frame of one animation loop, for drawing it in turn (M2 step 2b).
pub struct Animation {
    /// Where its frames came from (step 1).
    pub source: Option<FrameShape>,
    /// One look and shading per material index used by any frame.
    pub looks: Vec<(i32, Look, Shading)>,
    /// Its frames (drawn from `source` on the graphics card, Animation
    /// memory step 4; their triangles are no longer built here).
    pub frame_count: usize,
    /// Loop length in seconds.
    pub duration: f32,
    /// The frames' whole-body steps added up (model space).
    pub step_sum: [f32; 3],
    /// Each frame's own step (model space), frame 0 first.
    pub frame_steps: Vec<[f32; 3]>,
    /// The loop starts at the file's first frame (`objects.md` "Loops"
    /// rule 6a: its wrap adds the last frame's step).
    pub first_in_file: bool,
    /// How its frames are made of parts (the parts count, 2026-10-22).
    pub part_stats: kq8_data::shape::PartStats,
    /// Each frame's whole step, turn included (doors turn by these;
    /// doors.md rule 24).
    pub frame_transforms: Vec<kq8_data::shape::Transform>,
    /// Each frame's lights (object-lighting.md rule 26b, M1 7c-1), model
    /// space.
    pub frame_lights: Vec<Vec<kq8_data::shape::ModelLight>>,
    /// The ball stored in its `.kqs` file (radius, centre in its own
    /// space; `characters.md` rule 37 (2), Q135).
    pub ball: (f32, [f32; 3]),
    /// Each frame's named model parts and their own places
    /// (`ranged-weapons.md` rule 24; M5 5f-2).
    pub frame_parts: Vec<kq8_data::shape::FrameParts>,
}

/// One movement set's own versions of Connor's movements (M2; the
/// weapons' sets: M5 5c fix, 5d fix 9): each of [`CONNOR_MOVEMENTS`] the
/// list `set_list` (in `sections`) has, its animation read once (shared by
/// shape and sequence through `index_of`), named `<file>/<name>` for a
/// weapon's list (`file`), plain for his own. Used at start-up and, for a
/// weapon given while playing, by the viewer (M6 6c).
#[allow(clippy::too_many_arguments)]
pub fn connor_set(
    game: &GameDir,
    world: &World,
    palette: &PaletteColors,
    log: &mut Log,
    sections: &[kq8_data::kq_text::Section],
    set_list: &str,
    file: Option<&str>,
    entire_list: bool,
    movements: &mut Vec<ConnorMovement>,
    animations: &mut Vec<Animation>,
    index_of: &mut BTreeMap<String, usize>,
) -> Result<(), String> {
    use kq8_data::kq_text;
    let words = if entire_list {
        let table = sections.iter().find(|s| s.name.eq_ignore_ascii_case(set_list))
            .ok_or_else(|| format!("missing Connor movement list {set_list}"))?;
        let count = table.number("nMovement").ok_or("missing nMovement")??;
        if !count.is_finite() || count < 1.0 || count.fract() != 0.0 || count > table.entries.len() as f64 {
            return Err(format!("{set_list}: invalid nMovement {count}"));
        }
        (0..count as usize).map(|i| {
            let key = format!("Movement{i}");
            table.get(&key).map(|name| kq8_core::connor::intern(name.trim()))
                .ok_or_else(|| format!("{set_list} has no {key}"))
        }).collect::<Result<Vec<_>, _>>()?
    } else if file.is_some() {
        CONNOR_MOVEMENTS.iter().copied().chain(LATE_WEAPON_MOVEMENTS).collect()
    } else {
        CONNOR_MOVEMENTS.to_vec()
    };
    let mut missing = Vec::new();
    for &word in &words {
        let mut with_ask = sections.to_vec();
        with_ask.extend(kq_text::parse(format!("[ConnorAsks]\nanimLoops={set_list}\ncurrAnimName={word}\n").as_bytes()));
        let c = kq8_data::objects::current_loop(&with_ask, with_ask.last().unwrap())?.ok_or("no animation list")?;
        if c.fell_back {
            if file.is_none() {
                return Err(format!("Conner.anm has no movement called {word}"));
            }
            missing.push(word);
            continue;
        }
        let name = match file {
            Some(f) => kq8_core::connor::intern(&kq8_core::connor::special_movement_name(f, word)),
            None => word,
        };
        let key = format!("{}|{}", c.shape.to_ascii_lowercase(), c.sequence.to_ascii_lowercase());
        let animation = match index_of.get(&key) {
            Some(&i) => i,
            None => {
                log.quiet = true;
                let a = load_animation(game, world, &c.shape, &c.sequence, palette, log);
                log.quiet = false;
                animations.push(a?);
                index_of.insert(key, animations.len() - 1);
                animations.len() - 1
            }
        };
        let a = &animations[animation];
        let speed_now = if a.duration > 0.0 {
            (a.step_sum[0].powi(2) + a.step_sum[1].powi(2)).sqrt() / a.duration * c.speed
        } else {
            0.0
        };
        log.summary(format!(
            "connor: movement {name} = movement {} loop={} {} speed {} repeat {}: {} frames, {:.4} s, steps ({:.1}, {:.1}, {:.1}) -> {speed_now:.1} units/s",
            c.movement, c.shape, c.sequence, c.speed, c.repeat, a.frame_count, a.duration, a.step_sum[0], a.step_sum[1], a.step_sum[2]
        ));
        // Transitions: only those whose movements are loaded
        // (connor-movement.md "Starting and stopping").
        let known = |n: &str| words.iter().copied().find(|k| k.eq_ignore_ascii_case(n));
        let mut transitions = Vec::new();
        for t in &c.transitions {
            let line = format!("{} {} {} {}", t.from, t.to, t.to_phase, t.via);
            match (known(&t.to), known(&t.via)) {
                (Some(to), Some(via)) => {
                    log.summary(format!("connor: {name}: transition {line}"));
                    transitions.push(kq8_core::connor::Transition { from: t.from, to, to_phase: t.to_phase, via });
                }
                _ => log.summary(format!("connor: {name}: transition {line} skipped (movement not loaded)")),
            }
        }
        for p in &c.transition_problems {
            log.summary(format!("connor: {name}: {p}"));
        }
        if !c.cues.is_empty() {
            let cues: Vec<String> = c.cues.iter().map(|(ph, a)| format!("{ph} {a}")).collect();
            log.detail(format!("connor: {name}: cues {}", cues.join(", ")));
        }
        for p in &c.cue_problems {
            log.summary(format!("connor: {name}: {p}"));
        }
        if !c.repeat || !c.transitions.is_empty() {
            let steps: Vec<String> =
                a.frame_steps.iter().map(|p| format!("({:.2}, {:.2}, {:.2})", p[0], p[1], p[2])).collect();
            log.detail(format!("connor: {name}: can be cut short {}; frame steps {}", c.unknown != 0, steps.join(" ")));
        }
        movements.push(ConnorMovement {
            name,
            first_person: entire_list,
            animation,
            speed: c.speed,
            start: c.start,
            repeat: c.repeat,
            cut_short: c.unknown != 0,
            transitions,
            cues: c.cues.clone(),
        });
    }
    if let Some(f) = file {
        log.summary(format!("connor: weapon set {f}: its own versions of his movements loaded; not in it (his own play): {missing:?}"));
    }
    Ok(())
}

/// Loads all frames of loop `loop_name` of `model`. Frame transforms are
/// whole-body steps, not drawn (models-and-textures.md Q1 b); they are
/// added up into `step_sum` (connor-movement.md "Forward speed comes from
/// the animation").
pub fn load_animation(
    game: &GameDir,
    world: &World,
    model: &str,
    loop_name: &str,
    palette: &PaletteColors,
    log: &mut Log,
) -> Result<Animation, String> {
    load_animation_skinned(game, world, model, loop_name, palette, None, log)
}

/// [`load_animation`] with a character's skin swap (`characters.md` rule
/// 4): wherever the model uses texture `skin.0`, `skin.1` is drawn instead
/// (names compared ignoring capitals, as for the mouth textures, rule 25).
pub fn load_animation_skinned(
    game: &GameDir,
    world: &World,
    model: &str,
    loop_name: &str,
    palette: &PaletteColors,
    skin: Option<&(String, String)>,
    log: &mut Log,
) -> Result<Animation, String> {
    let _t = crate::timeline::Timer::new(crate::timeline::Counter::Animation);
    crate::timeline::seen(crate::timeline::Counter::Parse, model);
    let (label, shape, _) = model_shape(game, world, model)?;
    let named = shape
        .loops
        .iter()
        .find(|l| usize::try_from(l.name).ok().and_then(|n| shape.names.get(n)).is_some_and(|n| n.eq_ignore_ascii_case(loop_name)));
    // A name not in the model: the first loop plays (objects.md Q13 b).
    let l = match named {
        Some(l) => l,
        None => {
            let first = shape.loops.first().ok_or(format!("{label}: no loops"))?;
            let name = usize::try_from(first.name).ok().and_then(|n| shape.names.get(n)).map_or("?", |n| n.as_str());
            log.summary(format!("{label}: no loop called '{loop_name}'; using the first loop '{name}' (objects.md Q13 b)"));
            first
        }
    };
    let (first, count) = (l.first_sequence.max(0) as usize, l.sequence_count.max(0) as usize);
    let mut step_sum = [0.0f32; 3];
    let mut frame_steps = Vec::with_capacity(count);
    let mut frame_transforms = Vec::with_capacity(count);
    let mut frame_lights = Vec::with_capacity(count);
    let mut frame_parts = Vec::with_capacity(count);
    let mut turning = 0;
    for seq in first..first + count {
        let s = shape.sequences.get(seq).ok_or(format!("{label}: loop '{loop_name}' runs past the sequences"))?;
        if s.transform.rotates() {
            turning += 1;
        }
        for (sum, v) in step_sum.iter_mut().zip(s.transform.p) {
            *sum += v;
        }
        frame_steps.push(s.transform.p);
        frame_transforms.push(s.transform);
        frame_lights.push(shape.sequence_lights(seq));
        frame_parts.push(shape.part_transforms(seq));
    }
    let frame_count = count;
    let list = shape.materials.as_ref().map(|m| m.materials.as_slice()).unwrap_or(&[]);
    // The materials any frame's faces use (step 4g: from the meshes, not
    // from built triangles).
    let used: std::collections::BTreeSet<i32> = (first..first + count)
        .filter_map(|seq| shape.sequences.get(seq))
        .filter_map(|s| usize::try_from(s.mesh_subsequence).ok().and_then(|i| shape.subsequences.get(i)))
        .flat_map(|sub| shape.nodes.iter().skip(sub.first_node.max(0) as usize).take(sub.node_count.max(0) as usize))
        .filter_map(|node| usize::try_from(node.mesh).ok().and_then(|m| shape.meshes.get(m)))
        .flat_map(|mesh| mesh.faces.iter().map(|f| f.material))
        .collect();
    let looks = used
        .into_iter()
        .map(|index| {
            let material = usize::try_from(index).ok().and_then(|i| list.get(i));
            let look = match material {
                None => Look::Missing(format!("material index {index} not in list of {}", list.len())),
                Some(m) => match m.kind() {
                    MaterialKind::Texture => match skin.filter(|(from, _)| from.eq_ignore_ascii_case(&m.texture)) {
                        Some((from, to)) => {
                            log.summary(format!("{model}: skin swap: texture {from} drawn as {to} (characters.md rule 4)"));
                            load_texture(world, game, to, palette, log)
                        }
                        None => load_texture(world, game, &m.texture, palette, log),
                    },
                    MaterialKind::Rgb => Look::Color(m.rgb),
                    k => Look::Missing(format!("material kind {k:?}")),
                },
            };
            (index, look, material_shading(material))
        })
        .collect();
    let lit = frame_lights.iter().filter(|l| !l.is_empty()).count();
    log.detail(format!(
        "animation {label} loop '{loop_name}': {count} frames, {:.4} s, steps add up to ({:.1}, {:.1}, {:.1}){}{}",
        l.duration,
        step_sum[0],
        step_sum[1],
        step_sum[2],
        if turning > 0 { format!("; {turning} frame steps also turn (not applied)") } else { String::new() },
        if lit > 0 { format!("; carries lights in {lit} frame(s) (rule 26b)") } else { String::new() }
    ));
    let part_stats = kq8_data::shape::part_stats(&shape, first, count);
    let (duration, ball) = (l.duration, (shape.radius, shape.center));
    let source = Some(FrameShape { shape: shape.clone(), first });
    Ok(Animation { source, looks, frame_count, duration, step_sum, frame_steps, first_in_file: first == 0, frame_transforms, frame_lights, ball, frame_parts, part_stats })
}

/// The world's haze (object-lighting.md rules 18, 19): `hazeDistance` and
/// `visibleDistance` from `TERRAIN.KQ` (no terrain or missing: 20,000 and
/// 25,500, the note's defaults) and `resetHazeColor` from `world.cs`
/// (missing: black, STAND-IN), snapped to the nearest colour of the
/// palette `world.cs` loads (`KQWorld::loadingPalette`, else
/// `<world>.ppl`; rule 23); the background is that palette's entry
/// `newSky n` (rule 31; missing: black, STAND-IN).
/// Also returns the selected source RGB for later palette updates.
pub fn load_haze_with_source(game: &GameDir, world: &World, settings: Option<&kq8_data::TerrainSettings>, log: &mut Log) -> (kq8_data::haze::Haze,Rgb) {
    use kq8_data::haze::{new_sky, palette_haze_colour, reset_haze_color, Haze, NO_TERRAIN_HAZE_DISTANCE, NO_TERRAIN_VISIBLE_DISTANCE};
    let start = settings.and_then(|s| s.haze_distance).unwrap_or(NO_TERRAIN_HAZE_DISTANCE);
    let visible = settings.and_then(|s| s.visible_distance).unwrap_or(NO_TERRAIN_VISIBLE_DISTANCE);
    let script = match world.load("world.cs") {
        Some(Ok((label, bytes))) => {
            log.detail(format!("haze colour and background from {label}"));
            Some(bytes)
        }
        _ => {
            log.summary(format!("haze: no world.cs in {}; haze colour and background black", world.name));
            None
        }
    };
    let palette_name = world_palette_name(world, "loadingPalette").unwrap_or_else(|| format!("{}.ppl", world.name));
    // Match resetHazeColor against the stored palette, then adjust the chosen
    // entry. Brightness must not change which authored palette index it selects.
    let palette = match stored_palette(world, Some(&palette_name), game, log) {
        Ok(p) => Some(p),
        Err(e) => {
            log.summary(format!("haze: palette {palette_name}: {e}; haze colour and background black"));
            None
        }
    };
    let screen = |c: Rgb| kq8_data::palette::hardware_fog(c,world.brightness,world.palette_output).map(|v| f32::from(v)/255.0);
    let mut colour = [0.0; 3];
    let mut source_colour = [0; 3];
    match (script.as_deref().and_then(reset_haze_color), &palette) {
        (Some(want), Some(p)) => {
            let i = palette_haze_colour(p, want);
            source_colour = p[i];
            colour = screen(p[i]);
            log.summary(format!(
                "haze colour: resetHazeColor {} {} {} -> {palette_name} entry {i} = ({}, {}, {}) (nearest of entries 10-244)",
                want[0], want[1], want[2], p[i][0], p[i][1], p[i][2]
            ));
        }
        (None, _) => log.summary("haze colour: no resetHazeColor line; black"),
        _ => {}
    }
    let mut background = [0.0; 3];
    match (script.as_deref().and_then(new_sky), &palette) {
        (Some(n), Some(p)) => {
            background = p[n].map(|v| f32::from(v)/255.0);
            log.summary(format!("background: newSky {n} -> {palette_name} entry {n} = ({}, {}, {})", p[n][0], p[n][1], p[n][2]));
        }
        (None, _) => log.summary("background: no newSky line; black"),
        _ => {}
    }
    let mut haze = Haze::new(start, visible, colour);
    haze.background = background;
    log.summary(format!(
        "haze: hazeDistance {start:.0}, visibleDistance {visible:.0} -> haze full at {:.0}{}",
        haze.end,
        if settings.is_none() { " (no terrain: the note's defaults)" } else { "" }
    ));
    (haze,source_colour)
}

/// The lights for models on hardware (object-lighting.md rule 1): the
/// files the world's `swtohwlt.cs` loads with `loadKQ`, from
/// `data/<World>/KQ/<path>` or, failing that, the world's archives. No
/// script or no file: logged, and that part stays dark (no light).
pub fn load_object_lights(game: &GameDir, world: &World, log: &mut Log) -> kq8_data::lights::Lights {
    use kq8_data::{kq_text, lights};
    let mut out = lights::Lights::default();
    let script = match world.load("swtohwlt.cs") {
        Some(Ok((label, bytes))) => {
            let files = lights::load_kq_lines(&bytes);
            log.summary(format!("object light: {label} loads {files:?}"));
            files
        }
        Some(Err(e)) => {
            log.summary(format!("object light: swtohwlt.cs: {e}; no lights"));
            return out;
        }
        None => {
            log.summary(format!("object light: no swtohwlt.cs in {}; no lights", world.name));
            return out;
        }
    };
    for path in script {
        let rel = format!("data/{}/KQ/{path}", world.name);
        let found = match game.find(&rel).filter(|p| p.is_file()) {
            Some(p) => std::fs::read(&p).map(|b| (rel, b)).map_err(|e| e.to_string()),
            None => {
                let base = path.rsplit(['/', '\\']).next().unwrap_or(&path);
                world.load(base).unwrap_or_else(|| Err(format!("{path} not found")))
            }
        };
        match found {
            Ok((label, bytes)) => {
                out.add_sections(&path, &kq_text::parse(&bytes));
                log.detail(format!("  object light file {path}: {label}"));
            }
            Err(e) => log.summary(format!("  object light file {path}: {e}")),
        }
    }
    for p in &out.problems {
        log.summary(format!("  object light problem: {p}"));
    }
    out
}

/// A model name is looked up in the world's archives, then in
/// `GAME/Common`; a path to a loose file also works.
/// A model file found (`find_model`) and parsed, once per world read.
fn model_shape(game: &GameDir, world: &World, model: &str) -> Result<(String, std::sync::Arc<Shape>, usize), String> {
    let key = model.to_ascii_lowercase();
    if let Some(found) = world.shapes.lock().unwrap().get(&key) {
        return Ok(found.clone());
    }
    let (label, bytes) = find_model(game, world, model)?;
    let parsing = Instant::now();
    let shape = std::sync::Arc::new(Shape::parse(&bytes).map_err(|e| format!("{label}: {e}"))?);
    crate::timeline::add(crate::timeline::Counter::Parse, parsing);
    let found = (label, shape, bytes.len());
    world.shapes.lock().unwrap().insert(key, found.clone());
    Ok(found)
}

fn find_model(game: &GameDir, world: &World, model: &str) -> Result<(String, Vec<u8>), String> {
    if let Some(found) = world.load(model) {
        return found;
    }
    for rel in [format!("GAME/Common/{model}"), model.to_string()] {
        if let Some(path) = game.find(&rel).filter(|p| p.is_file()) {
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            return Ok((rel, bytes));
        }
    }
    if Path::new(model).is_file() {
        let bytes = std::fs::read(model).map_err(|e| format!("{model}: {e}"))?;
        return Ok((model.to_string(), bytes));
    }
    Err(format!("model '{model}' not found in world {} or GAME/Common", world.name))
}

/// Default: `<world>.ppl` from the world's archives (measured best for
/// Daventry; see docs/behaviour/QUESTIONS.md Q3).
fn load_palette(world: &World, spec: Option<&str>, game: &GameDir, log: &mut Log) -> Result<PaletteColors, String> {
    stored_palette(world, spec, game, log).map(|p| PaletteColors::new(p, world.brightness, world.palette_output))
}

fn stored_palette(world: &World, spec: Option<&str>, game: &GameDir, log: &mut Log) -> Result<[Rgb; 256], String> {
    let key = spec.map(str::to_ascii_lowercase);
    if let Some(p) = world.palettes.lock().unwrap().get(&key) {
        return Ok(*p);
    }
    let palette = read_palette(world, spec, game, log)?;
    world.palettes.lock().unwrap().insert(key, palette);
    Ok(palette)
}

/// `load_palette` without the cache.
fn read_palette(world: &World, spec: Option<&str>, game: &GameDir, log: &mut Log) -> Result<[Rgb; 256], String> {
    let (label, bytes) = match spec {
        Some(s) => match world.load(s) {
            Some(r) => r?,
            None => {
                let path = game.find(s).ok_or(format!("palette '{s}' not found"))?;
                (s.to_string(), std::fs::read(&path).map_err(|e| e.to_string())?)
            }
        },
        None => {
            let name = format!("{}.ppl", world.name);
            world.load(&name).ok_or(format!("default palette {name} not found; pass --palette"))??
        }
    };
    let pal = Palette::parse(&bytes).map_err(|e| format!("{label}: {e}"))?;
    let shown = kq8_data::palette::for_output(pal.shown_colors(), world.brightness, world.palette_output);
    let changed = shown.iter().zip(pal.shown_colors()).filter(|(a, b)| **a != *b).count();
    log.summary(format!("palette: {label} ({:?}, {} entries); brightness {} palette factor {:.3}, {changed} entries changed; display gamma not applied",
        pal.format, pal.entry_count, world.brightness, 0.3 + 1.4 * f32::from(world.brightness) / 100.0));
    // As stored, entry 0 black (models-and-textures.md Q3, Q22).
    Ok(pal.shown_colors())
}

/// Textures are looked up in the current world first, then in every other
/// world (models in GAME/Common have no textures next to them; Q4).
fn load_texture(world: &World, game: &GameDir, name: &str, palette: &PaletteColors, log: &mut Log) -> Look {
    let _t = crate::timeline::Timer::new(crate::timeline::Counter::Texture);
    crate::timeline::seen(crate::timeline::Counter::Texture, name);
    // Read each texture once per palette.
    let key = (name.to_ascii_lowercase(), palette_key(palette));
    if let Some(look) = world.textures.lock().unwrap().get(&key) {
        return look.clone();
    }
    let look = read_texture(world, game, name, palette, log);
    world.textures.lock().unwrap().insert(key, look.clone());
    look
}

/// A number that tells palettes apart (for the texture cache).
fn palette_key(palette: &PaletteColors) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    palette.source.hash(&mut h);
    palette.shown.hash(&mut h);
    h.finish()
}

/// `load_texture` without the cache.
fn read_texture(world: &World, game: &GameDir, name: &str, palette: &PaletteColors, log: &mut Log) -> Look {
    let mut found = world.load(name);
    if found.is_none() {
        for other in WORLDS.iter().filter(|w| **w != world.name) {
            let opening = Instant::now();
            let opened = World::open(game, other);
            crate::timeline::add(crate::timeline::Counter::OtherWorlds, opening);
            if let Ok(w) = opened {
                found = w.load(name);
                if found.is_some() {
                    log.summary(format!("  texture {name}: not in {}, using {other}'s copy", world.name));
                    break;
                }
            }
        }
    }
    let (label, bytes) = match found {
        None => return Look::Missing(format!("texture '{name}' not found")),
        Some(Err(e)) => return Look::Missing(format!("texture '{name}': {e}")),
        Some(Ok(x)) => x,
    };
    let bmp = match Bitmap::parse(&bytes) {
        Ok(b) => b,
        Err(e) => return Look::Missing(format!("{label}: {e}")),
    };
    let rgba = to_rgba(&bmp, palette);
    let histogram = bmp.index_histogram();
    // Pixels using the 20 entries a 256-colour screen would swap (0-9,
    // 246-255; Q3), and entry 0 alone (drawn black, Q22).
    let edge = histogram.map(|h| h[..10].iter().chain(&h[246..]).sum::<u32>());
    let index0 = histogram.map_or(0, |h| h[0]);
    // For images with their own colour table: how many of the colours the
    // image actually uses differ from the world palette (0 = no difference),
    // both as drawn (entry 0 black, Q22).
    let own_vs_world = match (&bmp.embedded_palette, histogram) {
        (Some(own), Some(h)) => {
            let used = (0..256).filter(|&i| h[i] > 0);
            let drawn = |i: usize| if i == 0 { Some([0, 0, 0]) } else { own.get(i).copied().map(|c| kq8_data::palette::brightness_color(c, world.brightness)) };
            let differ = used.filter(|&i| drawn(i) != Some(palette[i])).count();
            format!(" own_palette=yes used_colours_differing_from_world_palette={differ}")
        }
        _ => " own_palette=no".into(),
    };
    log.summary(format!(
        "  texture {label}: {:?} {}x{} {}-bit mipmaps={} flags=0x{:X} pixels_using_entries_0-9_246-255={} pixels_using_entry_0={index0}{own_vs_world}",
        bmp.format,
        bmp.width,
        bmp.height,
        bmp.bit_count,
        bmp.mip_count,
        bmp.flags,
        edge.map_or("-".into(), |n| n.to_string())
    ));
    Look::Texture { name: label, width: bmp.width, height: bmp.height, rgba, indexed: IndexedTexture::of(&bmp, palette) }
}

/// `potions.md` rule 29 (M5 5g-6): an `I_` texture from this world only,
/// its entry-0 pixels see-through (alpha 0: the holes of its mesh).
fn load_ghost_texture(world: &World, name: &str, palette: &PaletteColors) -> Option<Look> {
    let (label, bytes) = world.load(name)?.ok()?;
    let bmp = Bitmap::parse(&bytes).ok()?;
    let mut rgba = to_rgba(&bmp, palette);
    if bmp.bit_count == 8 {
        for (px, &i) in rgba.chunks_mut(4).zip(&bmp.pixels) {
            if i == 0 {
                px[3] = 0;
            }
        }
    }
    let indexed = IndexedTexture::of(&bmp, palette).map(|mut source| {
        std::sync::Arc::make_mut(&mut source).transparent_zero = true;
        source
    });
    Some(Look::Texture { name: label, width: bmp.width, height: bmp.height, rgba, indexed })
}

/// Level 0 as RGBA, top row first. 8-bit images use the given palette,
/// also when they carry their own (Q42).
fn to_rgba(bmp: &Bitmap, palette: &[Rgb; 256]) -> Vec<u8> {
    match bmp.bit_count {
        // models-and-textures.md "System colours" (Q42, traced): a
        // texture's own colour table is thrown away; every 8-bit texture is
        // drawn through the world palette in use.
        8 => bmp.pixels.iter().flat_map(|&i| {
            let c = palette[i as usize];
            [c[0], c[1], c[2], 255]
        }).collect(),
        _ => bmp.pixels.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
    }
}

/// The ground of a world, ready to draw: triangles grouped by texture.
pub struct Ground {
    pub terrain: kq8_data::Terrain,
    pub groups: Vec<GroundGroup>,
    /// The material image (`terrm.dib`): one material per square.
    pub materials: kq8_data::terrain::Grid,
    /// Orientation code per material (direction table).
    pub orientation: Vec<u32>,
    /// Texture name per material, if it is a texture.
    pub textures: Vec<Option<String>>,
    /// `KQWorld::terrainPalette`.
    pub palette: PaletteColors,
    /// Squares a ground animator draws instead (M3 step 3b-3).
    pub animated: std::collections::BTreeSet<(usize, usize)>,
    /// The light or shadow map drawn on the ground (M1 step 4c,
    /// terrain-lighting.md); full brightness if none.
    pub light: kq8_data::lightmap::LightMap,
    /// `useDynamicLighting` from `Options.cs` (terrain-lighting.md rule 2;
    /// the game's start value 0 if missing): point lights paint the ground
    /// (object-lighting.md rule 26, M1 7e).
    pub dynamic: bool,
    /// The other map of the pair (light map when `dynamic`, else the
    /// shadow map), for F9 (M1 7j); full brightness if none.
    pub other_light: kq8_data::lightmap::LightMap,
}

/// The ground animators of a world (M3 step 3b-3, emitters.md "Ground
/// animators"), ready to run and draw.
pub struct GroundAnimAssets {
    pub animators: Vec<kq8_core::ground_anim::GroundAnimator>,
    /// The material image as loaded; the animators change their copy.
    pub materials: kq8_data::terrain::Grid,
    /// Triangles of each animated square for each material it can show.
    pub triangles: BTreeMap<((usize, usize), u8), Vec<kq8_data::terrain::GroundTriangle>>,
    /// The look of each of those materials (`None`: not a texture, the
    /// square is not drawn while it shows it).
    pub looks: BTreeMap<u8, Option<Look>>,
    /// Animated squares where the floor grid differs from the surface
    /// (see-through in the U key's "both" view).
    pub floor_differs: std::collections::BTreeSet<(usize, usize)>,
}

pub struct GroundGroup {
    pub label: String,
    pub triangles: Vec<kq8_data::terrain::GroundTriangle>,
    pub look: Look,
}

/// Reads `data/<World>/KQ/Terrain/TERRAIN.KQ` and everything it names
/// (rules: docs/behaviour/terrain.md).
pub fn load_ground(game: &GameDir, world: &World, log: &mut Log) -> Result<Ground, String> {
    use kq8_data::terrain::{parse_directions, Grid};
    use kq8_data::{kq_text, MaterialList, Terrain, TerrainSettings};

    let rel = format!("data/{}/KQ/Terrain/TERRAIN.KQ", world.name);
    let path = game.find(&rel).ok_or(format!("{rel} not found"))?;
    let text = std::fs::read(&path).map_err(|e| format!("{rel}: {e}"))?;
    let sections = kq_text::parse(&text);
    let section = sections
        .iter()
        .find(|s| s.get("classType").is_some_and(|c| c.eq_ignore_ascii_case("KQTerrain")))
        .ok_or(format!("{rel}: no section with classType=KQTerrain"))?;
    let settings = TerrainSettings::from_section(section)?;
    log.summary(format!(
        "terrain: {rel} groundScale={} (square {} units) heightBMPScale={}",
        settings.ground_scale,
        settings.square_size(),
        settings.height_scale
    ));

    // Images, list and direction table: next to TERRAIN.KQ first, then the
    // world's archives (where the images and the list are found).
    let fetch = |name: &str| -> Result<(String, Vec<u8>), String> {
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let loose = format!("data/{}/KQ/Terrain/{base}", world.name);
        if let Some(p) = game.find(&loose).filter(|p| p.is_file()) {
            return std::fs::read(&p).map(|b| (loose, b)).map_err(|e| e.to_string());
        }
        world.load(base).ok_or(format!("'{name}' not found for {}", world.name))?
    };
    let grid = |name: &str| -> Result<Grid, String> {
        let (at, bytes) = fetch(name)?;
        let b = Bitmap::parse(&bytes).map_err(|e| format!("{at}: {e}"))?;
        Grid::from_bitmap(&b).map_err(|e| format!("{at}: {e}"))
    };
    let mut terrain = Terrain::new(settings.clone(), grid(&settings.height_image)?)?;
    // The floor grid, the ground under water (water.md "Two ground grids").
    match &settings.floor_image {
        Some(name) => match grid(name).and_then(|floor| terrain.clone().with_floor(floor)) {
            Ok(t) => {
                terrain = t;
                let floor = terrain.floor.as_ref().unwrap();
                let pairs = terrain.heights.values().iter().zip(floor.values());
                let (mut higher, mut lower) = (0, 0);
                for (s, f) in pairs {
                    higher += usize::from(f > s);
                    lower += usize::from(f < s);
                }
                log.summary(format!(
                    "  floor grid: {name}; corners where the floor is lower than the surface {lower}, higher {higher}"
                ));
            }
            Err(e) => log.summary(format!("  floor grid: {name} NOT loaded ({e}); floor = surface")),
        },
        None => log.summary("  floor grid: none (no floorBMPName); floor = surface"),
    }
    let materials = grid(&settings.material_image)?;
    // Ground flags per material (water.md "Ground flags from envInfo.kq").
    let env_name = settings
        .all
        .iter()
        .find(|(k, v)| k.eq_ignore_ascii_case("envinfoName") && !v.is_empty())
        .map_or("envInfo.kq".to_string(), |(_, v)| v.clone());
    match fetch(&env_name) {
        Ok((at, bytes)) => {
            let flags = kq8_data::envinfo::parse(&bytes);
            match terrain.clone().with_ground_flags(&materials, &flags) {
                Ok(t) => {
                    terrain = t;
                    let count = |mask: u32| terrain.square_flags.iter().filter(|f| *f & mask != 0).count();
                    use kq8_data::envinfo::{FAST_POISON, LIQUID, POISON, SWAMP, WATER};
                    // Liquid squares with the surface above the floor somewhere.
                    let (nx, _) = terrain.squares();
                    let size = settings.square_size();
                    let deep = terrain
                        .square_flags
                        .iter()
                        .enumerate()
                        .filter(|(_, f)| *f & LIQUID != 0)
                        .filter(|(k, _)| {
                            let (x, y) = (((k % nx) as f32 + 0.5) * size, ((k / nx) as f32 + 0.5) * size);
                            let (s, f) = (terrain.height_at(x, y), terrain.floor_at(x, y));
                            s.zip(f).is_some_and(|(s, f)| s.height > f.height)
                        })
                        .count();
                    log.summary(format!(
                        "  ground flags: {at}: {} materials; liquid squares {} (water {}, poison {}, fastpoison/lava {}, swamp {}), {deep} with the surface above the floor at their centre",
                        flags.len(),
                        count(LIQUID),
                        count(WATER),
                        count(POISON),
                        count(FAST_POISON),
                        count(SWAMP)
                    ));
                }
                Err(e) => log.summary(format!("  ground flags: {at}: NOT used ({e}); no water anywhere")),
            }
        }
        Err(e) => log.summary(format!("  ground flags: {env_name} NOT found ({e}); no water anywhere")),
    }
    let (list_at, list_bytes) = fetch(&settings.material_list)?;
    let list = MaterialList::parse(&list_bytes).map_err(|e| format!("{list_at}: {e}"))?;
    let mut orientation = vec![0u32; list.materials.len()];
    match &settings.material_direction {
        Some(name) => {
            let (at, bytes) = fetch(name)?;
            let records = parse_directions(&bytes).map_err(|e| format!("{at}: {e}"))?;
            for r in &records {
                if let Some(slot) = orientation.get_mut(r.index as usize) {
                    *slot = r.direction;
                }
            }
            log.summary(format!("  direction table {at}: {} records", records.len()));
        }
        None => log.summary("  no direction table: every texture drawn as stored (code 0)"),
    }

    let palette_name = world_palette_name(world, "terrainPalette").unwrap_or_else(|| {
        let fallback = format!("{}.ppl", world.name);
        log.summary(format!("  world.cs names no KQWorld::terrainPalette; using {fallback}"));
        fallback
    });
    let palette = load_palette(world, Some(&palette_name), game, log)?;

    let triangles = terrain.ground_triangles(&materials, &orientation)?;
    let textures = list
        .materials
        .iter()
        .map(|m| (m.kind() == MaterialKind::Texture && !m.texture.is_empty()).then(|| m.texture.clone()))
        .collect();
    let mut by_texture: BTreeMap<String, (String, Vec<kq8_data::terrain::GroundTriangle>)> = BTreeMap::new();
    let mut skipped: BTreeMap<String, usize> = BTreeMap::new();
    for t in triangles {
        let m = list.materials.get(t.material as usize);
        match m {
            Some(m) if m.kind() == MaterialKind::Texture && !m.texture.is_empty() => {
                by_texture
                    .entry(m.texture.to_ascii_lowercase())
                    .or_insert_with(|| (m.texture.clone(), Vec::new()))
                    .1
                    .push(t);
            }
            other => {
                let why = other.map_or("material not in list".into(), |m| format!("kind {:?} flags 0x{:X}", m.kind(), m.flags));
                *skipped.entry(why).or_default() += 1;
            }
        }
    }
    let drawn: usize = by_texture.values().map(|(_, v)| v.len()).sum();
    log.summary(format!(
        "  ground: {} triangles drawn ({} squares) using {} textures; skipped triangles: {:?}",
        drawn,
        drawn / 2,
        by_texture.len(),
        skipped
    ));
    let mut groups = Vec::new();
    for (_, (name, tris)) in by_texture {
        let look = load_texture(world, game, &name, &palette, log);
        if let Look::Missing(why) = &look {
            log.summary(format!("  MISSING {why} ({} triangles drawn magenta)", tris.len()));
        }
        groups.push(GroundGroup { label: name, triangles: tris, look });
    }
    let dynamic = use_dynamic_lighting(game);
    let why = match options_dynamic_lighting(game) {
        Some(on) if DYNAMIC_OVERRIDE.get().is_some() => format!("--dynamic {}", if on { "on" } else { "off" }),
        Some(on) => format!("Options.cs useDynamicLighting {}", u8::from(on)),
        None => "no useDynamicLighting in Options.cs, the game's start value 0".into(),
    };
    let light = load_light_map(world, &settings, &fetch, dynamic, &why, log);
    // The other one, for F9 (M1 7j).
    let other_light = load_light_map(world, &settings, &fetch, !dynamic, "kept for F9", log);
    Ok(Ground { terrain, groups, materials, orientation, textures, palette, animated: Default::default(), light, dynamic, other_light })
}

/// The viewer's `--dynamic on|off` (M1 7d), which stands in for
/// `Options.cs` (the game's files are never written).
static DYNAMIC_OVERRIDE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Sets `--dynamic`; call before loading.
pub fn override_dynamic_lighting(on: bool) {
    let _ = DYNAMIC_OVERRIDE.set(on);
}

/// `useDynamicLighting` as `Options.cs` sets it, if it does (or as
/// `--dynamic` says).
fn options_dynamic_lighting(game: &GameDir) -> Option<bool> {
    if let Some(on) = DYNAMIC_OVERRIDE.get() {
        return Some(*on);
    }
    kq8_data::lightmap::use_dynamic_lighting(&crate::option_settings::effective_script(game))
}

/// `useDynamicLighting` in effect: `Options.cs`, else the game's start
/// value 0 (terrain-lighting.md rule 2).
pub fn use_dynamic_lighting(game: &GameDir) -> bool {
    options_dynamic_lighting(game).unwrap_or(false)
}

/// A file found by name: (where, bytes).
type Fetched = Result<(String, Vec<u8>), String>;

/// A ground light map (terrain-lighting.md rules 1-6): the hardware pair
/// (we draw like the Glide/Direct3D renderers), the shadow map for
/// `dynamic` (`useDynamicLighting 1`), else the light map; `why` says why
/// (for the log). No name, or a file that can't be used: full brightness
/// (rule 4).
fn load_light_map(
    world: &World,
    settings: &kq8_data::TerrainSettings,
    fetch: &dyn Fn(&str) -> Fetched,
    dynamic: bool,
    why: &str,
    log: &mut Log,
) -> kq8_data::lightmap::LightMap {
    use kq8_data::lightmap::{self, Kind, LightMap};
    let kind = Kind::for_dynamic_lighting(dynamic);
    let full = LightMap::full(settings);
    let Some(name) = lightmap::file_name(settings, true, kind) else {
        log.summary(format!(
            "  ground light: {kind:?} map ({why}); {} has no file name: full brightness (side {}, spacing {})",
            world.name, full.side, full.spacing
        ));
        return full;
    };
    let map = fetch(name).and_then(|(at, bytes)| match LightMap::parse(&bytes, settings) {
        Ok(m) => Ok((at, m)),
        Err(e) => Err(format!("{at}: {e}")),
    });
    match map {
        Ok((at, map)) => {
            let red = map.histograms()[1];
            let hist: Vec<String> = red.iter().enumerate().filter(|(_, n)| **n > 0).map(|(v, n)| format!("{v} x{n}")).collect();
            log.summary(format!(
                "  ground light: {kind:?} map {name} ({why}): {at}, count {} = {} x {}, spacing {} units; red {}",
                map.values().len(),
                map.side,
                map.side,
                map.spacing,
                hist.join(", ")
            ));
            map
        }
        Err(e) => {
            log.summary(format!("  ground light: {kind:?} map {name} NOT used ({e}); full brightness"));
            full
        }
    }
}

/// Chooses each ground animator's squares (in load order, from the
/// materials as loaded), starts them at game time 0, and loads what drawing
/// their squares needs (M3 step 3b-3). Marks the squares in
/// `ground.animated`, so the normal ground mesh leaves their surface out.
pub fn prepare_ground_animation(
    game: &GameDir,
    world: &World,
    ground: &mut Ground,
    animators: Vec<(String, kq8_data::effects::AnimatorSettings)>,
    log: &mut Log,
) -> GroundAnimAssets {
    use kq8_core::ground_anim::{choose_squares, GroundAnimator};
    let mut running = Vec::new();
    for (name, settings) in animators {
        let (squares, mut notes) = choose_squares(&settings, &ground.materials);
        let (a, more) = GroundAnimator::new(&name, &settings, squares, 0.0);
        notes.extend(more);
        notes.extend(settings.problems.iter().cloned());
        // Which materials its squares had, for the log.
        let mut had: BTreeMap<u8, usize> = BTreeMap::new();
        for &(i, j) in &a.squares {
            *had.entry(ground.materials.get(i, j).unwrap()).or_default() += 1;
        }
        let how = match &settings.grid_blocks {
            Some(b) => format!("{} listed squares", b.len()),
            None => format!("materials {:?} minus {} excluded squares", settings.orig_textures, settings.exclude.len()),
        };
        log.summary(format!(
            "ground animator [{name}]: {} squares ({how}; their materials {had:?}); cycle {:?} every {} s, repeat {}, {}{}",
            a.squares.len(),
            a.cycle,
            a.delay,
            a.repeat,
            if a.running { "started" } else { "NOT started" },
            if notes.is_empty() { String::new() } else { format!("; notes: {}", notes.join("; ")) }
        ));
        running.push((a, settings.exclude.clone()));
    }
    // Excluded squares: does any animator draw them anyway? (emitters.md
    // "Edge cases": (45, 57) at Daventry's stream never animates.)
    let mut excluded_by: BTreeMap<(i64, i64), Vec<&str>> = BTreeMap::new();
    for (a, exclude) in &running {
        for &sq in exclude {
            excluded_by.entry(sq).or_default().push(a.name.as_str());
        }
    }
    for ((i, j), names) in &excluded_by {
        let by: Vec<&str> = running
            .iter()
            .filter(|(b, _)| b.squares.iter().any(|&(x, y)| (x as i64, y as i64) == (*i, *j)))
            .map(|(b, _)| b.name.as_str())
            .collect();
        log.summary(format!("  excluded square ({i}, {j}) (by {} animators): animated by {by:?}", names.len()));
    }
    let animators: Vec<GroundAnimator> = running.into_iter().map(|(a, _)| a).collect();
    // Every material each animated square can show: its own, and the
    // cycles of the animators that change it.
    let mut triangles = BTreeMap::new();
    let mut needed = std::collections::BTreeSet::new();
    let mut floor_differs = std::collections::BTreeSet::new();
    // Squares whose own turn differs from a cycle material's (where the Q50
    // stand-in changes the picture), per animator.
    let mut kept_turn: Vec<String> = Vec::new();
    let terrain = &ground.terrain;
    for a in &animators {
        for &(i, j) in &a.squares {
            ground.animated.insert((i, j));
            let own = ground.materials.get(i, j).unwrap();
            // The square keeps its own material's orientation whatever it
            // shows: the user's check of our viewer against the data (shore
            // and corner squares are one texture in up to four turns, the
            // animation frames are stored unturned). Stand-in until Q50;
            // emitters.md rules 2 and 6 read as "the new material's turn".
            let code = ground.orientation.get(own as usize).copied().unwrap_or(0);
            let possible = a.cycle.iter().chain(&a.alternate).copied();
            if possible.clone().any(|m| ground.orientation.get(m as usize).copied().unwrap_or(0) != code) {
                kept_turn.push(a.name.clone());
            }
            for m in std::iter::once(own).chain(possible) {
                needed.insert(m);
                // Cut into the light map's cells, like the rest of the ground (M1 step 4c).
                let cells = 1usize << terrain.settings.light_scale;
                triangles.entry(((i, j), m)).or_insert_with(|| terrain.square_cells(kq8_data::terrain::Level::Surface, i, j, m, code, cells));
            }
            let corners = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
            if corners.iter().any(|&(x, y)| terrain.point_height_on(kq8_data::terrain::Level::Floor, x, y) != terrain.point_height(x, y)) {
                floor_differs.insert((i, j));
            }
        }
    }
    let mut per: BTreeMap<String, usize> = BTreeMap::new();
    for name in kept_turn {
        *per.entry(name).or_default() += 1;
    }
    log.summary(format!(
        "ground animation: squares keeping their own turn where a cycle material has another (Q50 stand-in): {} {per:?}",
        per.values().sum::<usize>()
    ));
    let mut looks = BTreeMap::new();
    for m in needed {
        let look = match ground.textures.get(m as usize).cloned().flatten() {
            Some(name) => {
                log.quiet = true;
                let look = load_texture(world, game, &name, &ground.palette, log);
                log.quiet = false;
                if let Look::Missing(why) = &look {
                    log.summary(format!("  ground animation: material {m}: MISSING {why} (drawn magenta)"));
                }
                Some(look)
            }
            None => {
                log.summary(format!("  ground animation: material {m} is not a texture; squares showing it are not drawn"));
                None
            }
        };
        looks.insert(m, look);
    }
    log.summary(format!(
        "ground animation: {} animators ({} running), {} animated squares ({} over a different floor), {} materials",
        animators.len(),
        animators.iter().filter(|a| a.running).count(),
        ground.animated.len(),
        floor_differs.len(),
        looks.len()
    ));
    GroundAnimAssets { animators, materials: ground.materials.clone(), triangles, looks, floor_differs }
}

/// `set KQWorld::<setting> <name>` in the world's `world.cs`, e.g.
/// `terrainPalette` or `objectPalette` (models-and-textures.md, Q3). The
/// first such line is used; Daventry's 8-bit and high-colour branches name
/// the same file.
fn world_palette_name(world: &World, setting: &str) -> Option<String> {
    let (_, bytes) = world.load("world.cs")?.ok()?;
    let text: String = bytes.iter().map(|&b| b as char).collect();
    let key = format!("KQWorld::{setting}");
    text.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        (w.next()?.eq_ignore_ascii_case("set") && w.next()?.eq_ignore_ascii_case(&key))
            .then(|| w.next().map(str::to_string))
            .flatten()
    })
}

/// The game-play screen's palette (bars, caption strip, fonts): the
/// paths to try, best first, and a line for the log (`interface.md`
/// rules 1c, 1e, 1f, Q118). The file is the world's
/// `KQWorld::objectPalette` from `world.cs`; if that one is missing the
/// panels keep the last palette that loaded, so `loadingPalette`, then
/// the interior, terrain and Connor ones follow. Each name is looked up
/// in the world's `resource` folder, then `GAME/Resource` (the copies are
/// the same).
pub fn screen_palette_paths(game: &GameDir, world: &str) -> (Vec<String>, String) {
    const SETTINGS: [&str; 5] = ["objectPalette", "loadingPalette", "interiorPalette", "terrainPalette", "connorPalette"];
    let w = match World::open(game, world) {
        Ok(w) => w,
        Err(e) => return (Vec::new(), format!("world.cs not read ({e})")),
    };
    let mut names: Vec<(&str, String)> = Vec::new();
    for s in SETTINGS {
        if let Some(n) = world_palette_name(&w, s).filter(|n| !names.iter().any(|(_, m)| m.eq_ignore_ascii_case(n))) {
            names.push((s, n));
        }
    }
    let note = if names.is_empty() {
        "world.cs names no KQWorld:: palette".to_string()
    } else {
        names.iter().map(|(s, n)| format!("KQWorld::{s} {n}")).collect::<Vec<_>>().join(", ")
    };
    let paths = names.iter().flat_map(|(_, n)| [format!("{world}/resource/{n}"), format!("GAME/Resource/{n}")]).collect();
    (paths, note)
}

/// Daventry's (or any world's) placed objects: each different model once,
/// plus where each copy goes.
/// A world's map file (M6 6d-2, `magic-map.md` rule 3): where it was
/// read, its keys, and the terrain's `hazeDistance` (rule 13).
pub struct MapFile {
    pub label: String,
    pub keys: kq8_data::magic_map::MapKeys,
    pub haze: Option<f64>,
}

/// Geometry prepared from the same files and placement rules as the
/// startup scene, but registered only when the named object comes in.
#[derive(Default)]
pub struct WaitingCollision {
    pub object: Option<kq8_core::collide::BoxCollider>,
    pub camera_box: Option<kq8_core::collide::BoxCollider>,
    pub interior: Option<(kq8_core::collide::BuildingCollider, kq8_core::active::ActiveBuilding)>,
}

pub struct Objects {
    /// Realm name for world-scoped script variables.
    pub realm: String,
    /// The original type table and available files for `KQMonster::add`.
    pub monster_types: Option<kq8_data::characters::MonsterTypes>,
    pub monster_add_targets: std::collections::BTreeSet<String>,
    pub terrain_changes: kq8_core::ground_anim::GroundChanges,
    pub contact_scripts: Vec<(String, String)>,
    /// Carried state read by destination Init scripts (e.g. Daventry's girl.cs).
    pub arriving_flags: Option<(BTreeMap<String, bool>, bool)>,
    pub arriving_help: Option<kq8_core::starting_help::History>,
    pub kept_interactions: kq8_core::kept_interactions::KeptInteractions,
    pub object_copies: Vec<kq8_core::object_checkpoint::ObjectCopy>,
    pub prop_placements: BTreeMap<String, Option<kq8_core::collide::Placement>>,
    /// The world's animations packed for the graphics card (step 4),
    /// made after reading (`world_build::pack_world`).
    pub pack: Option<crate::anim_gpu::WorldPack>,
    /// The world's shadow mask (`setShadowMask` in `Options.cs`, else the
    /// built-in 1; `characters.md` rule 36).
    pub shadow_world_mask: u32,
    pub shadows_allowed: bool,
    /// (shape name as first written, model in model space).
    pub shapes: Vec<(String, Model)>,
    /// A placement, the index of its model in `shapes`, and whether it is
    /// an unused object (in a `.kq` file no start-up script loads; drawn
    /// only with the H key, viewer only).
    pub placed: Vec<(kq8_data::objects::Placement, usize, bool)>,
    /// Loaded objects that have a position but nothing we can draw: shown
    /// as markers on request (viewer only, not a game rule).
    pub markers: Vec<Marker>,
    /// Connor, if the world script loads him: placement, animations, keys.
    pub connor: Option<(kq8_data::objects::Placement, ConnorAssets)>,
    /// Where the world script puts the camera object `KQCamera`, if anywhere.
    pub camera_start: Option<[f32; 3]>,
    /// Every building the start-up scripts load (hidden ones too: hiding
    /// only changes the drawing), as colliders (M2 step 2d-3).
    pub buildings: Vec<kq8_core::collide::BuildingCollider>,
    /// Each building's collision type (default 0x28), same order.
    pub building_types: Vec<u32>,
    /// Each building as a click target (M3 step 3g-2), same order.
    pub building_clicks: Vec<kq8_core::active::ActiveBuilding>,
    pub waiting_collision: BTreeMap<String, WaitingCollision>,
    /// Placed objects other than buildings and doors whose collision type
    /// blocks the camera's view (bit 0x8 or 0x1000), by their box (2f-2).
    pub view_boxes: Vec<kq8_core::collide::BoxCollider>,
    /// Every other placed object that collides with Connor (box from
    /// `BOUNDS.KQ`, type and mask rule; hidden ones too), M2 step 2d-5.
    /// Doors are not in it (their boxes move; `door_view.rs`).
    pub objects: Vec<kq8_core::collide::BoxCollider>,
    /// The doors the start-up scripts load (M3 step 3a), and the chests
    /// (3e-4: same movements and drawing; `DoorAssets::chest` is set).
    pub doors: Vec<DoorAssets>,
    /// The doors' animations, each different one once.
    pub door_animations: Vec<Animation>,
    /// Objects other than doors with the clickable bit 0x20 and a box.
    pub clickables: Vec<kq8_core::active::Clickable>,
    /// Every loaded object's name (for scripts: "unknown object").
    pub known: Vec<String>,
    /// The variables the start-up scripts left.
    pub vars: kq8_data::world_script::Vars,
    /// Every `.cs` of the world: (file name, bytes).
    pub scripts: Vec<(String, Vec<u8>)>,
    /// Connor's `attackDist` from `GAME/Kq/Connor.kq` (doors.md rule 11).
    pub attack_dist: Option<f32>,
    /// Connor's `stats=` and `level=` from `GAME/Kq/Connor.kq` (3i-6).
    pub connor_stats: Option<(String, Option<String>)>,
    /// What `Connor.kq` gives the fight (M5 5c-4, `fighting.md` rules 24,
    /// 39–41).
    pub connor_fight: Option<kq8_core::fight::ConnorFight>,
    /// Connor's start inventory from `Connor.kq` (M4 4c-2,
    /// `inventory.md` rule 4): per item its section name, type,
    /// quantity and `userId`, in list order; and the problems met.
    pub connor_inventory: (Vec<ConnorItem>, Vec<String>),
    /// What the start-up scripts give Connor (`conStart.cs`: items,
    /// `setLevel`, a stats event), in script order, done when play starts
    /// (DESIGN "Connor's levels checked", L-1).
    pub connor_start: Vec<kq8_core::connor_start::StartLine>,
    /// Every placed object's `stats=` line (3i-6): name, the line.
    pub object_stats: Vec<(String, String)>,
    pub object_stat_defaults: BTreeMap<String, kq8_core::stats::Stats>,
    pub persistent_stat_objects: std::collections::BTreeSet<String>,
    pub interior_lighting: BTreeMap<String, bool>,
    pub swamp_tiles: BTreeMap<String, kq8_core::tile_objects::SwampTile>,
    pub lava_tiles: BTreeMap<String, kq8_core::tile_objects::LavaTile>,
    pub object_projectiles: BTreeMap<String, kq8_core::tile_objects::ObjectProjectile>,
    /// The placed `KQMonster`s (M4 4a-2, `talking.md` rule 6): name,
    /// place after `move`, script.
    pub monsters: Vec<kq8_core::active::Monster>,
    /// Characters prepared for a script's loadKQ: they can speak once
    /// loaded (2026-10-22).
    pub dormant_monsters: Vec<kq8_core::active::Monster>,
    /// The message files and voice lookup, and `Options.cs`'s `set`
    /// lines (M4 4a-2), filled in by `main.rs`.
    pub talk: Option<(kq8_core::talk::Talk, Vec<(String, String)>)>,
    /// `GAME/patch/BOUNDS.KQ`, for the draw-distance balls (M1 7a);
    /// `None` if it could not be read.
    pub game_bounds: Option<kq8_data::bounds::BoundingBoxes>,
    /// The emitters the start-up scripts load (M3 step 3b-1).
    pub emitters: Vec<EmitterAssets>,
    /// The particle catchers (M3 step 3b-2): name and settings.
    pub catchers: Vec<(String, kq8_data::effects::CatcherSettings)>,
    /// The traps (M3 step 3d-2), where the start-up scripts left them.
    pub traps: Vec<kq8_core::trap::Trap>,
    /// The conversation info objects (`KQConvInfo`, M4 4e-3).
    pub conv_infos: Vec<kq8_data::conv_info::ConvInfo>,
    /// `KQAudibleObject`s the start-up scripts load (M3 step 3h-3,
    /// sound.md rules 43-44).
    pub audibles: Vec<kq8_core::sound::Audible>,
    /// Objects prepared for a script's `loadKQ` while playing (M3 3k-4):
    /// lower-case file name, object name.
    pub dormant: Vec<(String, String, Option<String>)>,
    /// The files a script may load while playing as new copies (M5 5d-3):
    /// read and built at the start like an unused object, hidden.
    pub templates: Vec<TemplateAssets>,
    /// The world's music object (`KQMusic`, `music.kq`; M3 step 3h-5,
    /// sound.md rule 57), if a start-up script loads one.
    pub music: Option<kq8_core::music::Music>,
    /// Each building's `footsoundType` by lower-case name, `None` if it
    /// has none (M3 3h-4, sound.md rule 39).
    pub footsounds: BTreeMap<String, Option<i64>>,
    /// `KQPointLight` objects the start-up scripts load (object-lighting.md
    /// rules 24, 25; M1 7c-1): name and light.
    pub point_lights: Vec<(String, kq8_data::lights::PointLight)>,
    /// The ground animators in load order (M3 step 3b-3).
    pub animators: Vec<(String, kq8_data::effects::AnimatorSettings)>,
    /// Placed objects whose current movement plays (M3 step 3c).
    pub animated: Vec<AnimatedAssets>,
    /// Their animations, each (model, loop) once.
    pub object_animations: Vec<Animation>,
    /// Model index for drawing and the same sequence's timing for loadAnim.
    pub script_shapes: BTreeMap<String, (usize, kq8_core::door::DoorMovement)>,
    /// The item types and the item objects the start-up scripts made (M3
    /// step 3e-3; items.md rule 9).
    pub items: kq8_core::item::Items,
    /// A disk save prepared trap names before this world is constructed.
    pub saved_trap_item_registration: bool,
    /// Each item type that can appear in this world (`IDName`) -> its
    /// model in `shapes`.
    pub item_shapes: BTreeMap<String, usize>,
    /// Corpse shapes of the fighters (`fighting.md` rule 32; M5 5c-7), and
    /// their bolts' (rule 36; 5c-9): lower-case shape name -> model slot.
    pub corpse_shapes: BTreeMap<String, usize>,
    /// The projectile files the fighters shoot (M5 5c-9), by lower-case name.
    pub projectiles: BTreeMap<String, kq8_data::characters::ProjectileKeys>,
    /// The objects whose `groupsAlways` has bit 2048 (M5 5g-7).
    pub reveal_objects: Vec<String>,
    /// The pictures the world's `KQObject::changeBmp` lines swap in, by
    /// lower-case name (`characters.md` rule 4a; batch 2 D-6).
    pub swap_looks: Vec<(String, Look)>,
    /// The world's placed portals' keys (M6 6e-6).
    pub portals: Vec<kq8_data::magic_map::PortalKeys>,
    /// The `KQPortal` files in `GAME/Kq` (the teleporters'), by file name
    /// (M6 6e-6c).
    pub portal_files: Vec<(String, kq8_data::magic_map::PortalKeys)>,
    /// The shield's orbits (`orbit1.kq`–`orbit3.kq`, M5 5g-4) and their
    /// model slots.
    pub orbit: Vec<(kq8_data::characters::OrbitKeys, Option<usize>)>,
    /// Lines about items at load, for `items.log`.
    pub item_lines: Vec<String>,
    /// The world's magic map (M6 6d-2): the last `<x>map.kq` a start-up
    /// script loads (`magic-map.md` rule 3).
    pub map: Option<MapFile>,
    /// Lines about characters at load, for `characters.log` (M4 4d-2).
    pub character_lines: Vec<String>,
    /// The ground, for z -1 / -2 of items made while playing.
    pub ground: Option<kq8_data::Terrain>,
    /// `KQWorld::MaxMonsters` from `world.cs` (`character-movement.md`
    /// rule 20; M5 5a-4).
    pub max_monsters: Option<usize>,
}

/// A placed object whose movement plays (M3 step 3c; objects.md "Animated
/// objects at load"). It stays in `Objects::placed` (collision, logs) but
/// is drawn by `anim_view.rs`, not as a still model.
pub struct AnimatedAssets {
    /// The .kq file supplying this actor, including monster-list actors.
    pub source_file: String,
    /// Index into `Objects::placed`.
    pub placed: usize,
    /// Every movement in list order (M3 step 3i-4): name, `loop=` line
    /// and cues, index into `Objects::object_animations`.
    pub movements: Vec<(String, kq8_data::objects::CurrentLoop, usize)>,
    /// Complete named lists a world script can select for this actor.
    pub alternate_lists: BTreeMap<String, Vec<(String, kq8_data::objects::CurrentLoop, usize)>>,
    /// The movement shown at load (`currAnimName`, else movement 0).
    pub current: usize,
    /// `currAnimName` and `nextAnimName` as written (`anim-scripts.md`
    /// rule 3).
    pub anim_names: (Option<String>, Option<String>),
    /// `animPos` (`objects.md` "Animated objects at load" rule 4).
    pub anim_pos: Option<f32>,
    /// `flags` bit 8: random start and speed.
    pub random: bool,
    /// `script=`, if any.
    pub script: Option<String>,
    /// `classType=KQAnimOnce` (`anim-scripts.md` rule 11; M5 5d-1).
    pub once: bool,
    /// A character's own values (M4 4d-2), `None` for other objects.
    pub character: Option<CharacterAssets>,
    /// A character's mouth textures `lip0`…`lip7` (M4 4d-5, rule 25),
    /// coloured with the object palette; `None` where one is missing.
    pub lip_looks: Vec<Option<Look>>,
}

impl AnimatedAssets {
    /// Core and the GPU share one immutable index space for this actor's
    /// frames. Name lookups only see the range of the selected list.
    pub fn append_alternate_lists(&mut self) -> BTreeMap<String, std::ops::Range<usize>> {
        let mut ranges = BTreeMap::new();
        for (file, list) in std::mem::take(&mut self.alternate_lists) {
            let start = self.movements.len();
            self.movements.extend(list);
            ranges.insert(file, start..self.movements.len());
        }
        ranges
    }
}

/// A file a script may load while playing as new copies (M5 5d-3; plan
/// 5d): built at the start (hidden, at its own place), with what core
/// needs for a copy.
pub struct TemplateAssets {
    /// Lower-case file name, as `loadKQ` names it.
    pub file: String,
    /// Index into `Objects::placed` (its model slot is there).
    pub placed: usize,
    pub name: String,
    pub script: Option<String>,
    /// Its `BOUNDS.KQ` box (by shape, then name), its collision type and
    /// mask.
    pub bounds: Option<([f32; 3], [f32; 3])>,
    pub collider_type: u32,
    pub collider_mask: u32,
    /// Animated (in `Objects::animated`): 5d-4.
    pub animated: bool,
}

/// An emitter (`classType=KQEmitter`) as loaded (docs/behaviour/emitters.md).
#[derive(Clone)]
pub struct EmitterAssets {
    pub name: String,
    /// The authored `.kq` file, used by an attack's `fireFile` reference.
    pub file: String,
    /// Prepared during load, but started only by a Dragon head's `attack2`.
    pub start_on_attack: bool,
    /// Prepared during load, but started for each live projectile naming it.
    pub start_on_projectile: bool,
    /// Prepared during load, but started by a script's later `loadKQ`.
    pub start_on_load: bool,
    /// The position as the file or the `loadKQ` line gives it, and after
    /// the usual placement rules (and any `move`).
    pub written: [f32; 3],
    pub position: [f32; 3],
    pub angles: [f32; 3],
    pub settings: kq8_data::effects::EmitterSettings,
    /// `translucency` (256 = solid), read like any object's.
    pub translucency: f32,
    /// `b_hazeSolid` and `hazeMultiplier`, read like any object's
    /// (object-lighting.md rule 30).
    pub haze: (bool, f32),
    /// `tooFar` and groupsAlways / groupsActive3D / groupsActive3DFar,
    /// for the draw distance (rules 36, 37).
    pub too_far: f32,
    pub groups: [u32; 3],
    /// The particle model: index into `Objects::shapes`.
    pub shape: Option<usize>,
    /// Floor and surface heights under the emitter, for the log.
    pub ground: [Option<f32>; 2],
}

/// A door (`classType=KQDoor`) as loaded (docs/behaviour/doors.md).
pub struct DoorAssets {
    /// Its place after the ground rules.
    pub placement: kq8_data::objects::Placement,
    pub calls_on_connor_contact: bool,
    /// Every movement in list order: name, `loop=` line and cues, index
    /// into `Objects::door_animations`.
    pub movements: Vec<(String, kq8_data::objects::CurrentLoop, usize)>,
    /// The movement shown when loaded (`currAnimName`).
    pub current: usize,
    /// `currAnimName` and `nextAnimName` as written (`anim-scripts.md`
    /// rule 3).
    pub anim_names: (Option<String>, Option<String>),
    /// `animPos` (`objects.md` "Animated objects at load" rule 4).
    pub anim_pos: Option<f32>,
    /// Shape of that movement (for the box lookup).
    pub shape: String,
    pub script: Option<String>,
    pub collider_type: u32,
    pub collider_mask: u32,
    pub accepts_inventory: Option<String>,
    pub accept_all_items: bool,
    pub too_far_away_action: i64,
    pub do_not_point_at: bool,
    /// Its `BOUNDS.KQ` box (own space), found in `finish`.
    pub bounds: Option<([f32; 3], [f32; 3])>,
    /// A `KQChest`'s own keys (M3 step 3e-4); `None` for a door.
    pub chest: Option<kq8_core::chest::ChestSettings>,
    /// A scripted animated object (3e-5), not a door.
    pub object: bool,
}

/// What `place_door` places.
#[derive(Clone, Copy, PartialEq)]
enum Mover {
    Door,
    Chest,
    /// A clickable `KQAnimObject` with a script whose movement is still
    /// when loaded (3e-5).
    Object,
}

/// A building's collision type when its `.kq` gives none (camera.md
/// "Obstacles").
pub const BUILDING_TYPE: u32 = 0x28;

/// Collision type bits that block the camera's view line (camera.md
/// "Obstacles").
pub const VIEW_BLOCKING: u32 = 0x8 | 0x1000;

/// What collision needs to know about a placed object (M2 step 2d-5,
/// connor-physics.md "Collision shape").
struct CollisionInfo {
    /// The shape name as the object gives it (an animated object: the
    /// shape of the movement it has when it is loaded).
    shape: String,
    collider_type: u32,
    collider_mask: u32,
    calls_on_connor_contact: bool,
    /// `script=` and the click keys (`doors.md` rules 12-16), for a
    /// clickable one (3f).
    script: Option<String>,
    accepts_inventory: Option<String>,
    accept_all_items: bool,
    too_far_away_action: i64,
    do_not_point_at: bool,
    /// `footsoundType=` (buildings, `sound.md` rule 39; M3 3h-4).
    footsound_type: Option<i64>,
    /// `collisionShape=1`: a ball stack (M3 3j).
    ball_stack: bool,
    /// A character (M4 4d-2): the name its box is looked up by first
    /// (characters.md rule 9); `Some(None)` = by its name only.
    character_box: Option<Option<String>>,
}

/// `colliderType` / `colliderMask` from an object's section: a whole
/// number (decimal, or hex with `0x`) at the start of the value; anything
/// after it (`97`, two tabs, `#World, Click, Attack` in Barren and IceWorld) is a
/// comment (our reading). `default` if missing. A value that can't be read
/// gives the default and a problem text.
pub(crate) fn collider_value(s: &kq8_data::kq_text::Section, key: &str, default: u32) -> (u32, Option<String>) {
    let Some(full) = s.get(key) else { return (default, None) };
    let v = full.split(|c: char| c.is_whitespace() || c == '#').next().unwrap_or("");
    let parsed = match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => v.parse::<i64>().ok().map(|n| n as u32),
    };
    match parsed {
        Some(n) => (n, None),
        None => (default, Some(format!("{key}={full} is not a whole number; default {default:#x} used"))),
    }
}

pub struct Marker {
    pub name: String,
    pub class: String,
    /// After the same ground rules as drawn objects.
    pub position: [f32; 3],
    /// True: a character in an `.anm` file (drawn by the game, not by us
    /// yet). False: no model at all (traps, sounds, paths...).
    pub anm: bool,
}

/// Reads the objects the world's start-up scripts load, in script order,
/// and loads the models they name (rules: docs/behaviour/objects.md).
/// `terrain` gives the ground rules and, for the log, how far each placed
/// model's lowest point is from the ground under it.
#[derive(Clone, Debug)]
pub enum ItemLoad {
    Region(kq8_core::item::RegionItems),
    Slot { objects: Vec<kq8_core::item::ItemObject>, next_name: usize, order: u64, first_person_banks: Vec<String>, third_person_banks: Vec<String> },
}

/// A world Connor arrives in through a world change (M6 6e-3,
/// `world-change.md` rules 18, 21).
#[derive(Debug, Clone)]
pub struct Arrival {
    pub items: Option<ItemLoad>,
    /// Inventory rule 8: actual persistent entries, independent of whether
    /// Temple Armour is still carried. Installed defaults remain for old slots.
    pub third_person_lists: Option<kq8_data::characters::ConnorAnimLists>,
    /// The game-wide `NoName<n>` counter carried over (rule 18): the new
    /// world's start names nothing below it.
    pub no_name_from: usize,
    /// The arriving portal's own list and movement (`exitAnmFile`,
    /// `exitAnim`; M6 6e-7), loaded for the Special state.
    pub exit_movement: Option<(String, String)>,
    /// A kept world (M6 6e-8): its variables (rule 13, set after the
    /// world's own start values) and the objects that left it (rule 12,
    /// not loaded again), lower case.
    pub kept_vars: Vec<(String, String)>,
    pub gone: std::collections::BTreeSet<String>,
    /// Original model files for corpses retained by this world. Their
    /// living monsters may have been omitted by `gone` on reload.
    pub corpse_shapes: Vec<String>,
    /// Bitmap pairs on saved combat corpses, which may belong to monsters
    /// skipped by `gone` when this world is rebuilt.
    pub corpse_skins: Vec<(String, String)>,
    /// Files a script's `loadKQ` brought in on an earlier visit (rule 12),
    /// lower case, in order: loaded again after the start script (rule
    /// 14.5), as objects in the world from the start.
    pub came_in: Vec<String>,
    pub object_copies: Vec<kq8_core::object_checkpoint::ObjectCopy>,
    /// Kept animated and scripted objects' state by lower-case name (DESIGN
    /// K-2, rules 12, 15): put into their `.kq` values when they load.
    pub states: BTreeMap<String, kq8_core::active::KeptState>,
    pub prop_placements: BTreeMap<String, kq8_core::collide::Placement>,
    /// The kept maps by map index (rule 16): this world's own, when it was
    /// visited before, replaces its shipped file.
    pub kept_maps: BTreeMap<usize, (String, kq8_data::magic_map::MapKeys, String)>,
}

/// Recover the open gate's collider in saves written after an older loader
/// dropped its zero override. The installed `switch01.cs` removes bits 9312
/// from `keepgate` when it sets `Swamp::Tower::gateOpen` to 1; its authored
/// collider 8224 consequently becomes zero.
fn restore_legacy_swamp_keepgate(world_name: &str, arrival: &mut Option<Arrival>) -> bool {
    if !world_name.eq_ignore_ascii_case("Swamp") { return false; }
    let Some(arrival) = arrival else { return false };
    if !arrival.kept_vars.iter().any(|(name, value)|
        name.eq_ignore_ascii_case("Swamp::Tower::gateOpen") && value == "1") {
        return false;
    }
    let Some(gate) = arrival.states.get_mut("keepgate") else { return false };
    if gate.collision_type.is_some() || !gate.movement.eq_ignore_ascii_case("open")
        || gate.phase < 1.0 || gate.waiting.is_some() {
        return false;
    }
    gate.collision_type = Some(0);
    true
}

/// `arrival`: `Some` for a world change: `conStart.cs` is not run (rule
/// 21: only a developer start sets `$Testing`; Connor brings his own
/// things), and the `NoName` counter goes on from the carried one.
/// `progress`: the scripts' `setLoadProgress` percent, for the loading
/// screen (M6 6e-4a, `world-change.md` rule 24).
pub fn load_objects(game: &GameDir, world: &World, terrain: &kq8_data::Terrain, log: &mut Log, mut arrival: Option<Arrival>, progress: Option<std::sync::Arc<std::sync::atomic::AtomicU32>>) -> Objects {
    use kq8_data::world_script::{LoadKq, LoadName};
    if restore_legacy_swamp_keepgate(&world.name, &mut arrival) {
        log.summary("world change: recovered open Swamp keepgate collider from an older save");
    }
    // Where the time goes (the user's question, 2026-10-23).
    crate::timeline::reset();
    let mut phases: Vec<(&str, u128)> = Vec::new();
    let mut since = Instant::now();
    let mut phase = |what: &'static str, since: &mut Instant| {
        phases.push((what, since.elapsed().as_millis()));
        *since = Instant::now();
    };

    let palette_name = world_palette_name(world, "objectPalette").unwrap_or_else(|| {
        let fallback = format!("{}.ppl", world.name);
        log.summary(format!("objects: world.cs names no KQWorld::objectPalette; using {fallback}"));
        fallback
    });
    log.summary(format!("objects: palette {palette_name} (KQWorld::objectPalette)"));
    let all_scripts: Vec<(String, String)> = world
        .entries_ending(".cs")
        .into_iter()
        .filter_map(|(n, _, b)| b.ok().map(|b| (n, b.iter().map(|&c| (c as char).to_ascii_lowercase()).collect())))
        .collect();
    let mut change_lists = Vec::new();
    for (script, source) in &all_scripts {
        for line in source.lines() {
            let mut words = line.split('#').next().unwrap_or("").split_whitespace();
            if let (Some("kqmonster::changeanmfile"), Some(who), Some(file)) = (words.next(), words.next(), words.next()) {
                if file.ends_with(".anm") { change_lists.push((script.clone(), who.to_owned(), file.to_owned())); }
            }
            let mut words = line.split('#').next().unwrap_or("").split_whitespace();
            if let (Some("kqmonster::setstate"), Some(who), Some("special"), Some(items)) =
                (words.next(), words.next(), words.next(), words.next())
            {
                for item in items.trim_matches(['\'', '"']).split(',') {
                    if let Some(file) = item.strip_prefix("animlist=").filter(|f| f.ends_with(".anm")) {
                        change_lists.push((script.clone(), who.to_owned(), file.to_owned()));
                    }
                }
            }
        }
    }
    // Files a script loads while playing with `loadKQ <file>` (M3 3k-4).
    let mut load_targets = std::collections::BTreeSet::new();
    let mut copy_targets = std::collections::BTreeSet::new();
    for line in all_scripts.iter().flat_map(|(_, text)| text.lines()) {
        let mut words = line.split('#').next().unwrap_or("").split_whitespace();
        if words.next() != Some("loadkq") { continue; }
        let Some(path) = words.next() else { continue };
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        load_targets.insert(file.to_string());
        if words.next().is_some() { copy_targets.insert(file.to_string()); }
    }
    // Q210: the Dragon body creates this box after both heads are
    // permanently defeated. The operation comes from the class, not a
    // script's `loadKQ` line, so prepare its installed file explicitly.
    if world.name.eq_ignore_ascii_case("IceWorld") {
        load_targets.insert("dragdbox.kq".into());
    }
    // KQMonster::add can use any Monstats type whose file is in this
    // world, including types neither placed nor named by an authored
    // script. Prepare their hidden models before the unused-file pass.
    let add_commands: Vec<(String, Vec<String>)> = all_scripts.iter().flat_map(|(script, text)| {
        text.lines().filter_map(move |line| {
            let words: Vec<String> = line.split('#').next().unwrap_or("").split_whitespace().map(str::to_string).collect();
            (words.first().is_some_and(|w| w == "kqmonster::add")).then(|| (script.clone(), words[1..].to_vec()))
        })
    }).collect();
    let mut monster_add_targets = std::collections::BTreeSet::new();
    let mut monster_types = None;
    if let Some(Ok(bytes)) = game.find("GAME/Kq/Monstats.mtl").map(std::fs::read) {
        let (types, problems) = kq8_data::characters::MonsterTypes::parse(&bytes);
        for problem in problems { log.summary(format!("characters: Monstats.mtl: {problem}")); }
        for kind in &types.types {
            let file = kind.file.to_ascii_lowercase();
            if world.patches.contains_key(&file)
                || world.vols.iter().any(|(_, archive)| archive.find(&kind.file).is_some()) {
                monster_add_targets.insert(file);
            }
        }
        for (script, words) in &add_commands {
            match kq8_data::characters::MonsterLine::from_command(words) {
                Ok(line) => match types.find(&line.type_name) {
                    Some((kind, _)) if !monster_add_targets.contains(&kind.file.to_ascii_lowercase()) =>
                        log.summary(format!("characters: {script}: KQMonster::add type {} file {} not in the world", line.type_name, kind.file)),
                    Some(_) => {},
                    None => log.summary(format!("characters: {script}: KQMonster::add type {} undefined", line.type_name)),
                },
                Err(problem) => log.summary(format!("characters: {script}: {problem}")),
            }
        }
        monster_types = Some(types);
        log.summary(format!("characters: {} Monstats type files available for KQMonster::add before play; {} authored add commands", monster_add_targets.len(), add_commands.len()));
    } else if !add_commands.is_empty() {
        log.summary("characters: KQMonster::add files cannot be prepared: GAME/Kq/Monstats.mtl could not be read");
    }
    let mut items = item_types(game, log);
    // M6 6e-7: the movements of portals' own lists: this world's portals'
    // enterAnmFile / enterAnim (leaving), the arriving portal's exitAnmFile
    // / exitAnim (world-change.md rules 4, 5.2, 20.3).
    let mut portal_movements: Vec<(String, String)> = Vec::new();
    for (name, _, bytes) in world.entries_ending(".kq") {
        let Ok(bytes) = bytes else { continue };
        // Only files that say they are portals are parsed.
        if !bytes.windows(8).any(|w| w.eq_ignore_ascii_case(b"KQPortal")) {
            continue;
        }
        if let Some(k) = kq8_data::kq_text::parse(&bytes).iter().find_map(kq8_data::magic_map::PortalKeys::from_section) {
            if let (Some(file), Some(anim)) = (k.enter_anm_file.clone(), k.enter_anim.clone()) {
                log.detail(format!("portal file {name}: enter movement {anim} from {file}"));
                portal_movements.push((file, anim));
            }
        }
    }
    if let Some((file, anim)) = arrival.as_ref().and_then(|a| a.exit_movement.clone()) {
        portal_movements.push((file, anim));
    }
    if let Some(a) = &arrival {
        items.start_no_names_at(a.no_name_from);
        log.summary(format!("world change: NoName counter from {} (world-change.md rule 18); conStart.cs not run (rule 21)", a.no_name_from));
    }
    let mut placer = Placer {
        arriving_third_person_lists: arrival.as_ref().and_then(|a| a.third_person_lists.clone()),
        saved_third_person_banks: match arrival.as_ref().and_then(|a| a.items.as_ref()) {
            Some(ItemLoad::Slot { third_person_banks, .. }) => third_person_banks.iter().map(|name| name.to_ascii_lowercase()).collect(),
            _ => Default::default(),
        },
        saved_first_person_banks: match arrival.as_ref().and_then(|a| a.items.as_ref()) {
            Some(ItemLoad::Slot { first_person_banks, .. }) => first_person_banks.iter().map(|name| name.to_ascii_lowercase()).collect(),
            _ => Default::default(),
        },
        gone: arrival.as_ref().map(|a| a.gone.clone()).unwrap_or_default(),
        saved_corpse_skins: arrival.as_ref().map(|a| a.corpse_skins.clone()).unwrap_or_default(),
        gone_skipped: Vec::new(),
        kept_states: arrival.as_ref().map(|a| a.states.clone()).unwrap_or_default(),
        saved_copies: arrival.as_ref().map(|a| a.object_copies.iter().map(|copy| (copy.name.to_ascii_lowercase(), copy.clone())).collect()).unwrap_or_default(),
        restored_copies: Default::default(),
        saved_props: arrival.as_ref().map(|a| a.prop_placements.clone()).unwrap_or_default(),
        prop_placements: BTreeMap::new(),
        persist_props: true,
        restoring_region_items: matches!(arrival.as_ref().and_then(|a| a.items.as_ref()), Some(ItemLoad::Region(_))),
        kept_applied: Vec::new(),
        portal_movements,
        skip_con_start: arrival.is_some(),
        progress,
        map: None,
        load_targets,
        copy_targets,
        monster_add_targets,
        dormant: Vec::new(),
        dormant_traps: Vec::new(),
        template_files: Vec::new(),
        used_no_place: Vec::new(),
        recipe_only: false,
        game,
        world,
        terrain,
        log,
        palette_name,
        all_scripts,
        change_lists,
        interior_palette: None,
        shapes: Vec::new(),
        index_of: BTreeMap::new(),
        placed: Vec::new(),
        collision: Vec::new(),
        markers: Vec::new(),
        river_controls: Vec::new(),
        connor: None,
        attack_dist: None,
        connor_stats: None,
        connor_fight: None,
        connor_inventory: (Vec::new(), Vec::new()),
        connor_start: Vec::new(),
        object_stats: Vec::new(),
        object_stat_defaults: BTreeMap::new(),
        persistent_stat_objects: Default::default(),
        interior_lighting: BTreeMap::new(),
        swamp_tiles: BTreeMap::new(),
        lava_tiles: BTreeMap::new(),
        object_projectiles: BTreeMap::new(),
        monsters: Vec::new(),
        dormant_monsters: Vec::new(),
        doors: Vec::new(),
        door_animations: Vec::new(),
        door_animation_index: BTreeMap::new(),
        emitters: Vec::new(),
        catchers: Vec::new(),
        traps: Vec::new(),
        conv_infos: Vec::new(),
        audibles: Vec::new(),
        music: None,
        point_lights: Vec::new(),
        animators: Vec::new(),
        animated: Vec::new(),
        object_animations: Vec::new(),
        object_animation_index: BTreeMap::new(),
        object_palette: None,
        located: BTreeMap::new(),
        skipped: BTreeMap::new(),
        unused_skipped: BTreeMap::new(),
        by_class: BTreeMap::new(),
        flag_values: BTreeMap::new(),
        hidden_values: BTreeMap::new(),
        missing_loc_counts: BTreeMap::new(),
        kq_variables: BTreeMap::new(),
        move_notes: BTreeMap::new(),
        sections: 0,
        raised: 0,
        fell_back: 0,
        on_ground_marker: 0,
        ignored_numbers: 0,
        unused_placed: 0,
        several_positions: 0,
        items,
        corpse_shapes: BTreeMap::new(),
        orbit: Vec::new(),
        reveal_objects: Vec::new(),
        portals: Vec::new(),
        portal_files: Vec::new(),
        drop_kinds: Vec::new(),
        projectiles: BTreeMap::new(),
        combat_apply: false,
        item_lines: Vec::new(),
        monster_types,
        pending_line: None,
        list_files: Default::default(),
        character_lines: Vec::new(),
        shadow_world_mask: None,
        shadows_allowed: true,
    };

    // M6 6e-6c: the portal files in GAME/Kq, for a script's loadKQ.
    if let Some(dir) = game.find("GAME/Kq") {
        let mut paths: Vec<_> = std::fs::read_dir(dir).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).collect()).unwrap_or_default();
        paths.sort();
        for path in paths {
            let Some(name) = path.file_name().and_then(|n| n.to_str()).filter(|n| n.to_ascii_lowercase().ends_with(".kq")).map(str::to_string) else { continue };
            let Ok(bytes) = std::fs::read(&path) else { continue };
            if let Some(k) = kq8_data::kq_text::parse(&bytes).iter().find_map(kq8_data::magic_map::PortalKeys::from_section) {
                placer.portal_files.push((name, k));
            }
        }
    }
    // Only what the world's start-up scripts load is in the world
    // (objects.md "Where a world's objects come from", Q16), placed while
    // the scripts run so `getLoc` and `move` see them (Q20).
    phase("scripts scanned, portal files read", &mut since);
    let mut script = kq8_data::world_script::run("newWorld.cs", &mut placer);
    placer.shadows_allowed = load_shadow_switch(world, script.vars.clone(), placer.shadows_allowed);
    placer.log.summary(format!("world.cs Load: allowShadows {}", u8::from(placer.shadows_allowed)));
    // M6 6e-8 (world-change.md rules 12, 14.5): a kept world's objects
    // that scripts loaded while playing (Daventry's `waterfa2.kq`) are
    // loaded again after the start script, so they are in the world from
    // the start and get their `Init` with the others (rule 15).
    for file in arrival.as_ref().map(|a| a.came_in.as_slice()).unwrap_or_default() {
        let load = LoadKq {
            file: file.clone(),
            name: LoadName::Keep,
            position: None,
            angles: None,
            ignored_numbers: 0,
            from: "kept world (world-change.md rule 14.5)".into(),
            line: 0,
            inside_if: false,
        };
        placer.log.summary(format!("world change: kept world: loadKQ {file} again (loaded while playing on an earlier visit; rules 12, 14.5)"));
        placer.place(&load, None, false, &script.vars);
        script.loads.push(load);
    }
    // Named runtime instances are distinct even when they share a source file.
    for copy in arrival.as_ref().map(|a| a.object_copies.as_slice()).unwrap_or_default() {
        if placer.restored_copies.contains(&copy.name.to_ascii_lowercase()) { continue; }
        let load = LoadKq {
            file: copy.file.clone(), name: LoadName::Rename(copy.name.clone()),
            position: Some(copy.placement.position), angles: Some(kq8_data::objects::angles_of(copy.placement.rotation)),
            ignored_numbers: 0, from: "kept ordinary copy".into(), line: 0, inside_if: false,
        };
        placer.log.summary(format!("world change: kept copy: loadKQ {} as {} at {:?}", copy.file, copy.name, copy.placement.position));
        placer.place(&load, None, false, &script.vars);
        script.loads.push(load);
    }
    phase("start-up scripts run (objects placed and loaded)", &mut since);
    let log = &mut *placer.log;
    log.summary(format!(
        "world scripts: ran {:?}; missing scripts {:?}; {} loadKQ lines ({} inside if-blocks); unreadable lines {}; other commands (not run): {:?}",
        script.scripts,
        script.missing_scripts,
        script.loads.len(),
        script.loads.iter().filter(|l| l.inside_if).count(),
        script.bad_lines.len(),
        script.other_commands
    ));
    log.summary(format!(
        "  variables: {} set lines, {} at the end; unknown variables used: {:?}; getLoc lines {} (object not found: {}); move lines {}",
        script.sets,
        script.vars.len(),
        script.unknown_vars,
        script.getlocs,
        script.getloc_not_found.len(),
        script.moves
    ));
    for b in &script.bad_lines {
        log.summary(format!("  unreadable: {b}"));
    }
    for g in &script.getloc_not_found {
        log.summary(format!("  getLoc of an object not loaded (variable left as it was): {g}"));
    }

    // Unused objects: `.kq` files that no start-up script loads. Not in
    // the game's world at the start; drawn only with the H key so they can
    // be looked at (viewer only, not a game rule). Same rules as loaded
    // objects otherwise, with the file's own position and angles.
    let loaded_files: std::collections::BTreeSet<String> = script
        .loads
        .iter()
        .map(|l| l.file.rsplit(['/', '\\']).next().unwrap_or(&l.file).to_ascii_lowercase())
        .collect();
    playing_templates(&mut placer, &script.loads);
    for (name, label, bytes) in world.entries_ending(".kq") {
        let loaded = loaded_files.contains(&name.to_ascii_lowercase());
        if placer.list_files.contains(&name.to_ascii_lowercase()) {
            continue;
        }
        let Ok(bytes) = bytes else { continue };
        let recipe_only = if loaded {
            let parsed = kq8_data::kq_text::parse(&bytes);
            let ordinary = parsed.first().and_then(|s| s.get("classType")).is_some_and(|class| {
                ["KQObject", "KQAnimObject", "KQAnimOnce", "KQPaddleObject"].iter().any(|c| class.eq_ignore_ascii_case(c))
            });
            if !ordinary || !placer.load_targets.contains(&name.to_ascii_lowercase())
                || placer.template_files.iter().any(|(file, _)| file.eq_ignore_ascii_case(&name)) { continue; }
            true
        } else { false };
        let load = LoadKq {
            file: name.clone(),
            name: LoadName::Keep,
            position: None,
            angles: None,
            ignored_numbers: 0,
            from: "(no start-up script)".into(),
            line: 0,
            inside_if: false,
        };
        placer.recipe_only = recipe_only;
        placer.place(&load, Some((label, bytes)), true, &script.vars);
        placer.recipe_only = false;
    }
    // A Dragon head names these effect files with `fireFile`; they are not
    // in a start-up script. Load their particle model now, but do not put
    // either emitter in the world until the head starts `attack2`.
    if world.name.eq_ignore_ascii_case("IceWorld") {
        for file in ["draglfir.kq", "dragrfir.kq"] {
            let Some((label, bytes)) = world.load(file).and_then(Result::ok) else {
                placer.log.summary(format!("Dragon fire {file}: file not found"));
                continue;
            };
            let sections = kq8_data::kq_text::parse(&bytes);
            let Some(section) = sections.iter().find(|s| s.get("classType").is_some_and(|v| v.eq_ignore_ascii_case("KQEmitter"))) else {
                placer.log.summary(format!("Dragon fire {file}: no KQEmitter section"));
                continue;
            };
            let load = LoadKq { file: file.into(), name: LoadName::Keep, position: None, angles: None,
                ignored_numbers: 0, from: "(Dragon head fireFile)".into(), line: 0, inside_if: false };
            let placement = kq8_data::objects::Placement::from_load(section, &load);
            placer.place_emitter(&label, section, &placement, &load);
            if let Some(effect) = placer.emitters.last_mut() {
                effect.start_on_attack = true;
                placer.log.summary(format!("Dragon fire {file}: prepared {} with particle model {:?}", effect.name, effect.settings.shape));
            }
        }
    }
    // The world's scripts, for running them while the game plays (M3).
    phase("unused objects placed and loaded", &mut since);
    let mut scripts: Vec<(String, Vec<u8>)> = world.entries_ending(".cs").into_iter().filter_map(|(n, _, b)| b.ok().map(|b| (n, b))).collect();
    // Then the game-wide ones (`walk_la.cs`, ... in `GAME/Kq`, traps.md
    // "Data used"): searched after the world's folders, so a world's own
    // script of the same name wins (models-and-textures.md "Which one
    // wins"; `GAME/patch` before `GAME/Kq`: the note's likely reading).
    let mut shared = 0;
    for folder in ["GAME/patch", "GAME/Kq"] {
        let Some(dir) = game.find(folder) else { continue };
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
        files.sort();
        for path in files {
            let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
            if !name.to_ascii_lowercase().ends_with(".cs") || scripts.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path) {
                scripts.push((name, bytes));
                shared += 1;
            }
        }
    }
    placer.log.summary(format!("scripts for play: {} from the world, {shared} game-wide (GAME/patch, GAME/Kq)", scripts.len() - shared));
    // Object projectile impact effects use ordinary shared loadAnim scripts.
    // Discover their recipes with the same world-before-shared precedence.
    let projectile_scripts: Vec<_>=placer.projectiles.values().filter_map(|p|p.script.clone()).collect();
    for name in projectile_scripts {
        if !placer.all_scripts.iter().any(|(n,_)|n.eq_ignore_ascii_case(&name)) {
            if let Some((name,bytes))=scripts.iter().find(|(n,_)|n.eq_ignore_ascii_case(&name)) {
                placer.all_scripts.push((name.clone(),bytes.iter().map(|b|(*b as char).to_ascii_lowercase()).collect()));
            }
        }
    }
    // anim-scripts.md rule 34 (Q157): the shapes `loadObject` makes while
    // playing, ready as the corpses' are (drawn by `item_view`).
    let mut object_shapes = std::collections::BTreeSet::new();
    for (name, bytes) in &scripts {
        for line in String::from_utf8_lossy(bytes).lines() {
            let mut w = line.split('#').next().unwrap_or("").split_whitespace();
            if w.next().is_some_and(|c| c.eq_ignore_ascii_case("loadObject")) {
                if let Some(file) = w.nth(1).filter(|f| f.to_ascii_lowercase().ends_with(".kqs") || f.to_ascii_lowercase().ends_with(".dts")) {
                    if object_shapes.insert(file.to_ascii_lowercase()) {
                        placer.load_corpse_shape(file, &format!("loadObject in {name}"));
                    }
                }
            }
        }
    }
    if !object_shapes.is_empty() {
        placer.log.summary(format!("loadObject shapes made ready (anim-scripts.md rule 34): {object_shapes:?}"));
    }
    // Supply the surviving objects before preparing their model, click box
    // and body transform. Init will see the restored names and scripts.
    if let Some(items) = arrival.as_mut().and_then(|a| a.items.take()) {
        match items {
            ItemLoad::Region(saved) => saved.restore(&mut placer.items),
            ItemLoad::Slot { objects, next_name, order, .. } => placer.items.restore_objects(objects, next_name, order),
        }
    }
    let (item_shapes, item_lines) = placer.item_models(&script);
    let items = std::mem::take(&mut placer.items);
    let gone_skipped = std::mem::take(&mut placer.gone_skipped);
    let kept_applied = std::mem::take(&mut placer.kept_applied);
    if let Some(a) = arrival.as_ref().filter(|a| !a.kept_vars.is_empty() || !a.gone.is_empty() || !a.states.is_empty()) {
        placer.log.summary(format!(
            "world change: kept world: {} variables set over the start values (rules 13-14); {} objects that left it not loaded again: {:?} (rule 12); {} of {} kept object states put back: {:?} (K-2)",
            a.kept_vars.len(),
            gone_skipped.len(),
            gone_skipped,
            kept_applied.len(),
            a.states.len(),
            kept_applied
        ));
    }
    phase("scripts for play read, item models", &mut since);
    placer.log.summary(format!(
        "objects read, by phase: {}; inside them: {}",
        phases.iter().map(|(w, ms)| format!("{w} {ms} ms")).collect::<Vec<_>>().join(", "),
        crate::timeline::counters_line()
    ));
    placer.log.detail(format!("archive entries unpacked more than once (most first): {:?}", crate::timeline::most_repeated(crate::timeline::Counter::Unpack, 25)));
    // Projectile files reference a separate emitter recipe. Its shape is
    // needed before the renderer builds meshes, but no effect starts until
    // an individual bolt enters the world.
    let projectile_effects: std::collections::BTreeSet<String> = placer.projectiles.values()
        .filter_map(|p| p.emitter.clone()).collect();
    for file in projectile_effects {
        let Some((label, bytes)) = world.load(&file).and_then(Result::ok) else {
            placer.log.summary(format!("projectile emitter {file}: file not found"));
            continue;
        };
        let sections = kq8_data::kq_text::parse(&bytes);
        let Some(section) = sections.iter().find(|s| s.get("classType").is_some_and(|v| v.eq_ignore_ascii_case("KQEmitter"))) else {
            placer.log.summary(format!("projectile emitter {file}: no KQEmitter section"));
            continue;
        };
        let load = LoadKq { file: file.clone(), name: LoadName::Keep, position: None, angles: None,
            ignored_numbers: 0, from: "(projectile emitter)".into(), line: 0, inside_if: false };
        let placement = kq8_data::objects::Placement::from_load(section, &load);
        placer.place_emitter(&label, section, &placement, &load);
        if let Some(effect) = placer.emitters.last_mut() {
            effect.start_on_projectile = true;
            placer.log.summary(format!("projectile emitter {file}: prepared {} with particle model {:?}", effect.name, effect.settings.shape));
        }
    }
    if let Some(saved) = &arrival {
        for shape in &saved.corpse_shapes {
            placer.load_corpse_shape(shape, "saved corpse");
        }
    }
    let mut objects = placer.finish();
    if let Some(arrival) = &arrival {
        objects.object_copies.sort_by_key(|copy| arrival.object_copies.iter().position(|saved| saved.name.eq_ignore_ascii_case(&copy.name)).unwrap_or(usize::MAX));
    }
    objects.scripts = scripts;
    objects.vars = script.vars;
    // M6 6e-8 (world-change.md rules 13, 14): a kept world's variables over
    // its own start values, before its objects' Init.
    if let Some(a) = &arrival {
        for (n, v) in &a.kept_vars {
            objects.vars.set(n, v.clone());
        }
    }
    objects.items = items;
    objects.item_shapes = item_shapes;
    objects.item_lines = item_lines;
    objects.ground = Some(terrain.clone());
    objects.max_monsters = world_palette_name(world, "MaxMonsters").and_then(|v| v.parse().ok());
    objects
}

/// The item type list (`GAME/Kq/Invinfo.itl`, items.md rule 1) and each
/// type's click box: its shape in `GAME/patch/BOUNDS.KQ`, lower-cased as
/// for objects (M3 step 3e-3).
pub(crate) fn item_types(game: &GameDir, log: &mut Log) -> kq8_core::item::Items {
    let types = match game.find("GAME/Kq/Invinfo.itl").map(std::fs::read) {
        Some(Ok(bytes)) => {
            let (t, problems) = kq8_data::items::ItemTypes::parse(&bytes);
            for p in &problems {
                log.summary(format!("items: Invinfo.itl: {p}"));
            }
            t
        }
        _ => {
            log.summary("items: GAME/Kq/Invinfo.itl could not be read: no item types");
            Default::default()
        }
    };
    let table = match game.find("GAME/patch/BOUNDS.KQ").map(std::fs::read) {
        Some(Ok(bytes)) => kq8_data::bounds::BoundingBoxes::parse(&bytes).0,
        _ => Default::default(),
    };
    let boxes: Vec<(String, [f32; 3], [f32; 3])> = types
        .types
        .iter()
        .filter_map(|t| {
            let shape = t.shape.to_ascii_lowercase();
            table.lookup(&shape).map(|e| (shape, e.min, e.max))
        })
        .collect();
    log.summary(format!("items: {} item types, {} with a click box", types.types.len(), boxes.len()));
    kq8_core::item::Items::new(types, boxes)
}

/// Where a remembered object is drawn, so a `move` can change it.
#[derive(Clone, Copy)]
enum Drawn {
    Model(usize),
    Marker(usize),
    /// A door, chest or scripted object: its index in `doors`.
    Door(usize),
    Nothing,
}

/// A loaded object by name: its current place (after the ground rules)
/// and what was drawn for it.
struct Located {
    position: [f32; 3],
    angles: [f32; 3],
    drawn: Drawn,
}

/// Places objects one by one as the scripts load them, and keeps the
/// numbers for the log.
struct Placer<'a> {
    arriving_third_person_lists: Option<kq8_data::characters::ConnorAnimLists>,
    saved_third_person_banks: std::collections::BTreeSet<String>,
    saved_first_person_banks: std::collections::BTreeSet<String>,
    /// Objects that left this world on an earlier visit (M6 6e-8), lower
    /// case, and those skipped.
    gone: std::collections::BTreeSet<String>,
    saved_corpse_skins: Vec<(String, String)>,
    gone_skipped: Vec<String>,
    /// A kept world's object states (K-2), and the names they were put on.
    kept_states: BTreeMap<String, kq8_core::active::KeptState>,
    saved_copies: BTreeMap<String, kq8_core::object_checkpoint::ObjectCopy>,
    restored_copies: std::collections::BTreeSet<String>,
    saved_props: BTreeMap<String, kq8_core::collide::Placement>,
    prop_placements: BTreeMap<String, Option<kq8_core::collide::Placement>>,
    persist_props: bool,
    restoring_region_items: bool,
    kept_applied: Vec<String>,
    /// Portals' own lists' movements for the Special state (M6 6e-7).
    portal_movements: Vec<(String, String)>,
    /// A world change (M6 6e-3): `conStart.cs` is not run.
    skip_con_start: bool,
    /// The loading meter's percent (M6 6e-4a).
    progress: Option<std::sync::Arc<std::sync::atomic::AtomicU32>>,
    game: &'a GameDir,
    world: &'a World,
    terrain: &'a kq8_data::Terrain,
    /// The world's map file (M6 6d-2).
    map: Option<MapFile>,
    log: &'a mut Log,
    palette_name: String,
    /// Every script of the world (lower case), to tell which name a file.
    all_scripts: Vec<(String, String)>,
    /// Source script, target (possibly $1), and requested ANM filename.
    change_lists: Vec<(String, String, String)>,
    /// Buildings use KQWorld::interiorPalette (buildings.md); loaded on first use.
    interior_palette: Option<Result<PaletteColors, String>>,
    shapes: Vec<(String, Model)>,
    index_of: BTreeMap<String, Option<usize>>,
    placed: Vec<(kq8_data::objects::Placement, usize, bool)>,
    /// One for each entry of `placed`.
    collision: Vec<CollisionInfo>,
    markers: Vec<Marker>,
    river_controls: Vec<kq8_core::active::Clickable>,
    connor: Option<(kq8_data::objects::Placement, ConnorAssets)>,
    attack_dist: Option<f32>,
    connor_stats: Option<(String, Option<String>)>,
    connor_fight: Option<kq8_core::fight::ConnorFight>,
    connor_inventory: (Vec<ConnorItem>, Vec<String>),
    connor_start: Vec<kq8_core::connor_start::StartLine>,
    object_stats: Vec<(String, String)>,
    object_stat_defaults: BTreeMap<String, kq8_core::stats::Stats>,
    persistent_stat_objects: std::collections::BTreeSet<String>,
    interior_lighting: BTreeMap<String, bool>,
    swamp_tiles: BTreeMap<String, kq8_core::tile_objects::SwampTile>,
    lava_tiles: BTreeMap<String, kq8_core::tile_objects::LavaTile>,
    object_projectiles: BTreeMap<String, kq8_core::tile_objects::ObjectProjectile>,
    monsters: Vec<kq8_core::active::Monster>,
    /// Characters prepared for a script's loadKQ (2026-10-22).
    dormant_monsters: Vec<kq8_core::active::Monster>,
    doors: Vec<DoorAssets>,
    door_animations: Vec<Animation>,
    door_animation_index: BTreeMap<String, usize>,
    emitters: Vec<EmitterAssets>,
    catchers: Vec<(String, kq8_data::effects::CatcherSettings)>,
    traps: Vec<kq8_core::trap::TrapSettings>,
    conv_infos: Vec<kq8_data::conv_info::ConvInfo>,
    audibles: Vec<kq8_core::sound::Audible>,
    /// Files named by `loadKQ <file>` in the world's scripts, lower case
    /// (M3 3k-4).
    load_targets: std::collections::BTreeSet<String>,
    /// Files scripts can load with their own name or placement.
    copy_targets: std::collections::BTreeSet<String>,
    /// Character type files named by a script's `KQMonster::add`.
    monster_add_targets: std::collections::BTreeSet<String>,
    dormant: Vec<(String, String, Option<String>)>,
    dormant_traps: Vec<String>,
    /// (file, index into `placed`) of each template (M5 5d-3).
    template_files: Vec<(String, usize)>,
    /// (file, index into `placed`): the first start-up placement of each
    /// file with no place of its own (F-6, `playing_templates`).
    used_no_place: Vec<(String, usize)>,
    /// Hidden recipe for a file already live; it must not become dormant.
    recipe_only: bool,
    music: Option<kq8_core::music::Music>,
    point_lights: Vec<(String, kq8_data::lights::PointLight)>,
    animators: Vec<(String, kq8_data::effects::AnimatorSettings)>,
    animated: Vec<AnimatedAssets>,
    object_animations: Vec<Animation>,
    object_animation_index: BTreeMap<String, Option<usize>>,
    object_palette: Option<Result<PaletteColors, String>>,
    /// Loaded objects by lower-case name (the last one loaded wins).
    located: BTreeMap<String, Located>,
    skipped: BTreeMap<String, usize>,
    unused_skipped: BTreeMap<String, usize>,
    by_class: BTreeMap<String, usize>,
    flag_values: BTreeMap<String, usize>,
    hidden_values: BTreeMap<String, usize>,
    missing_loc_counts: BTreeMap<String, usize>,
    /// `.kq` values that were `$variables`: replaced / unknown.
    kq_variables: BTreeMap<String, usize>,
    /// What happened to `move` lines.
    move_notes: BTreeMap<String, usize>,
    sections: usize,
    raised: usize,
    fell_back: usize,
    on_ground_marker: usize,
    ignored_numbers: usize,
    unused_placed: usize,
    several_positions: usize,
    /// Item types and the item objects made so far (3e-3).
    items: kq8_core::item::Items,
    /// Corpse shapes loaded (M5 5c-7).
    corpse_shapes: BTreeMap<String, usize>,
    /// The objects Clarity reveals (M5 5g-7).
    reveal_objects: Vec<String>,
    /// The world's portals (M6 6e-6).
    portals: Vec<kq8_data::magic_map::PortalKeys>,
    /// The portal files in GAME/Kq (M6 6e-6c).
    portal_files: Vec<(String, kq8_data::magic_map::PortalKeys)>,
    /// The shield's orbits (M5 5g-4).
    orbit: Vec<(kq8_data::characters::OrbitKeys, Option<usize>)>,
    /// The item types the fighters drop (M5 5c-8).
    drop_kinds: Vec<String>,
    /// The projectile files read (M5 5c-9).
    projectiles: BTreeMap<String, kq8_data::characters::ProjectileKeys>,
    /// `applyCombatLevel` is on (M5 5c-10, `fighting.md` rule 3).
    combat_apply: bool,
    /// Lines about items, for `items.log`.
    item_lines: Vec<String>,
    /// `GAME/Kq/Monstats.mtl`, read when a monster list is first loaded
    /// (characters.md rule 4).
    monster_types: Option<kq8_data::characters::MonsterTypes>,
    /// The monster-list line whose type file `place` is placing now.
    pending_line: Option<PendingLine>,
    /// Type files placed through the monster list (lower case): not
    /// shown again as unused objects.
    list_files: std::collections::BTreeSet<String>,
    /// Lines for `characters.log` written while loading.
    character_lines: Vec<String>,
    /// The world's shadow mask (`setShadowMask` in `Options.cs`, else
    /// 1), read when first needed (characters.md rule 36).
    shadow_world_mask: Option<u32>,
    shadows_allowed: bool,
}

/// The shadow switch in world.cs's Load branch runs after newWorld.cs.
/// Evaluate its conditions with the ordinary interpreter, but record only
/// this setting. The scenery has already been loaded, so newWorld.cs is
/// an empty call here and other engine commands have no side effects.
fn load_shadow_switch(world: &World, vars: kq8_data::world_script::Vars, initial: bool) -> bool {
    struct Switch<'a> { world: &'a World, allowed: bool }
    impl kq8_core::script::ScriptHost for Switch<'_> {
        fn read(&self, name: &str) -> Option<Vec<u8>> {
            if name.eq_ignore_ascii_case("newWorld.cs") { return Some(Vec::new()); }
            self.world.load(name)?.ok().map(|(_, bytes)| bytes)
        }
        fn world_command(&mut self, words: &[String], _: &str) -> Option<String> {
            if words[0] == "allowShadows" {
                self.allowed = words.get(1).is_some_and(|v| kq8_core::script::number_value(v) != 0.0);
            }
            Some("0".into())
        }
        fn log(&mut self, _: String) {}
    }
    let mut host = Switch { world, allowed: initial };
    kq8_core::script::Scripts::new(vars).call("world.cs", &["KQWorld".into(), "Load".into()], &mut host);
    host.allowed
}

/// A monster-list line being placed (characters.md rule 4): the line, and
/// the values its `@` fields take from the type.
struct PendingLine {
    line: kq8_data::characters::MonsterLine,
    type_name: String,
    wander: kq8_data::characters::Wander,
    birth_delay: f32,
    from: String,
    /// Its type (for the `@` fields of the movement rules, M5 5a-1).
    kind: kq8_data::characters::MonsterType,
}

/// A character's `.anm` file, read: the list, and the bytes to attach.
struct LoadedAnm {
    list: kq8_data::characters::AnimList,
    bytes: Vec<u8>,
}

/// What the viewer and core need to know about a character (M4 4d-2,
/// characters.md), beyond what every animated object has.
#[derive(Debug, Clone)]
pub struct CharacterAssets {
    pub keys: kq8_data::characters::CharacterKeys,
    /// The name its box is looked up by first (rule 9): the monster
    /// list's type, else `monsterType`.
    pub box_type: Option<String>,
    /// Where it came from: its own file, or a monster-list line.
    pub from: String,
    /// May wander once active (M5): the list's movement field, else
    /// `wanders`.
    pub wanders: bool,
    /// Seconds before Wait (rule 12): the list's value, else the key's.
    pub birth_delay: f32,
    /// The list has `Birth` (and no `PreBirth`): not drawn, not solid
    /// until born (rule 16).
    pub unborn: bool,
    /// Its mouth textures (rule 25), if it has `lips=`.
    pub lips: Option<kq8_data::characters::Lips>,
    /// The skin swap (rule 4): the list's, else the keys'.
    pub skin: Option<(String, String)>,
    /// It casts a shadow (rule 36), as tested at load.
    pub casts_shadow: bool,
    /// What its movement rules use (`character-movement.md`; M5 5a-1).
    pub ai: kq8_data::characters::AiSettings,
    /// What it brings to the fight (`fighting.md` rule 2; M5 5c-1): only
    /// for a monster-list line.
    pub fight: Option<kq8_data::characters::FightSettings>,
    /// Loaded while `applyCombatLevel` was on (rule 3; M5 5c-10).
    pub combat_scaled: bool,
}

impl kq8_data::world_script::Host for Placer<'_> {
    fn activate_persist_manager(&mut self, on: bool) {
        self.persist_props = on;
    }

    fn load_progress(&mut self, percent: Option<f32>) {
        use std::sync::atomic::Ordering;
        if let Some(p) = &self.progress {
            // No number: one step on (rule 24).
            let now = p.load(Ordering::Relaxed);
            let next = percent.map_or(now + 1, |v| v.clamp(0.0, 100.0) as u32).min(100);
            p.store(next, Ordering::Relaxed);
        }
    }

    fn apply_combat_level(&mut self, on: bool, at: &str) {
        self.combat_apply = on;
        self.log.summary(format!("fight: {at}: applyCombatLevel {}: characters loaded from here on get the combat level (fighting.md rule 3)", u8::from(on)));
    }

    fn allow_shadows(&mut self, on: bool, at: &str) {
        self.shadows_allowed = on;
        self.log.summary(format!("{at}: allowShadows {} at world load", u8::from(on)));
    }

    fn set_mon_use_gravity(&mut self, name: &str, on: bool, at: &str) {
        let actor = self.animated.iter_mut().rev().find(|actor|
            self.placed[actor.placed].0.name.eq_ignore_ascii_case(name) && actor.character.is_some());
        match actor {
            Some(actor) => {
                actor.character.as_mut().unwrap().keys.gravity = on;
                self.character_lines.push(format!("{at}: setMonUseGravity {name} {} (characters.md rule 8)", u8::from(on)));
            }
            None => self.character_lines.push(format!("{at}: setMonUseGravity {name}: loaded character not found")),
        }
    }

    fn connor_line(&mut self, words: &[String], at: &str) -> bool {
        // `sendEvent <delay> <target> ...`: only those to Connor are kept.
        let for_connor = !words[0].eq_ignore_ascii_case("sendEvent") || words.get(2).is_some_and(|t| t.eq_ignore_ascii_case("Connor"));
        if for_connor {
            self.connor_start.push(kq8_core::connor_start::StartLine::Command { words: words.to_vec(), at: at.to_string() });
        }
        for_connor
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        if self.skip_con_start && base.eq_ignore_ascii_case("conStart.cs") {
            return None;
        }
        self.world.load(base).and_then(Result::ok).map(|(_, b)| b)
    }

    fn load(&mut self, load: &kq8_data::world_script::LoadKq, vars: &kq8_data::world_script::Vars) {
        self.place(load, None, false, vars);
    }

    fn locate(&self, name: &str) -> Option<([f32; 3], [f32; 3])> {
        self.located.get(&name.to_ascii_lowercase()).map(|l| (l.position, l.angles))
    }

    fn set_hidden(&mut self, name: &str, hidden: bool, at: &str) {
        // An item object (`KQObject::setHidden $NewInvItem 1`, Daventry's
        // `BirthdaySuit`): not drawn, can't be clicked.
        if let Some(i) = self.items.index(name) {
            self.items.objects[i].hidden = hidden;
            self.item_lines.push(format!("{at}: setHidden {name} {}", u8::from(hidden)));
            return;
        }
        self.hide(name, hidden, at);
    }

    /// Items made and changed by the start-up scripts (items.md rule 9;
    /// `objects.md` Q17 rule 2 for z -1 / -2).
    fn item_command(&mut self, words: &[String], at: &str) -> Option<String> {
        use kq8_data::terrain::Level;
        use kq8_core::item::{read_make, Place};
        let command = words[0].to_ascii_lowercase();
        if command == "kqmonster::inventory" || command == "give" {
            if self.persist_props && self.restoring_region_items {
                // A kept world loads these objects by name. Its original
                // world-inventory creation lines are absent on return.
                return Some(String::new());
            }
            let m = match read_make(words) {
                Ok(m) => m,
                Err(e) => {
                    self.item_lines.push(format!("{at}: {e}; nothing made"));
                    return None;
                }
            };
            let place = match m.position.filter(|_| m.in_world()) {
                Some(mut p) => {
                    if p[2] == -1.0 || p[2] == -2.0 {
                        let level = if p[2] == -1.0 { Level::Floor } else { Level::Surface };
                        match self.terrain.ground_at(level, p[0], p[1]) {
                            Some(g) => p[2] = g.height,
                            None => self.item_lines.push(format!("{at}: z {} outside the ground; kept", p[2])),
                        }
                    }
                    Place::World { position: p, angles: m.angles }
                }
                None => Place::Carried(m.who.clone()),
            };
            return match self.items.make(&m.kind, m.quantity, place) {
                Ok(o) => {
                    o.permanent_startup = !self.persist_props;
                    let name = o.name.clone();
                    if o.carried_by("Connor") {
                        self.connor_start.push(kq8_core::connor_start::StartLine::Item { name: name.clone(), at: at.to_string() });
                    }
                    self.item_lines.push(format!("{at}: made {}; NewInvItem = {name}", self.items.describe(&name)));
                    Some(name)
                }
                Err(e) => {
                    self.item_lines.push(format!("{at}: ERROR {}: {e}; nothing made", words.join(" ")));
                    None
                }
            };
        }
        // `KQObject::setScript` / `setDontLook <name> <value>`.
        let (Some(name), Some(value)) = (words.get(1), words.get(2)) else {
            self.item_lines.push(format!("{at}: usage: '{}'", words.join(" ")));
            return None;
        };
        let Some(i) = self.items.index(name) else {
            if command == "kqobject::setscript" {
                return self.set_character_script(name, value, words, at);
            }
            self.item_lines.push(format!("{at}: {}: not an item; not run at load", words.join(" ")));
            return None;
        };
        let o = &mut self.items.objects[i];
        if command == "kqobject::setscript" {
            o.script = (!value.eq_ignore_ascii_case("none")).then(|| value.clone());
        } else {
            o.do_not_point_at = value.parse::<f64>() != Ok(0.0);
        }
        self.item_lines.push(format!("{at}: {}", words.join(" ")));
        None
    }

    /// `move <who> <flags> x y z [rx ry rz]` (objects.md Q20 d).
    fn move_object(&mut self, m: &kq8_data::world_script::Move) {
        // Restoring a world reconstructs its start-up objects. A startup
        // move must not apply again over the final placement from disk.
        if self.prop_placements.get(&m.who.to_ascii_lowercase()).is_some_and(Option::is_some) {
            return;
        }
        let at = format!("{} line {}", m.from, m.line);
        let note = |placer: &mut Self, what: &str, detail: String| {
            *placer.move_notes.entry(what.to_string()).or_default() += 1;
            placer.log.detail(format!("move {} ({at}): {what}{detail}", m.who));
        };
        let Some(l) = self.located.get(&m.who.to_ascii_lowercase()) else {
            note(self, "object not loaded, not moved", String::new());
            return;
        };
        if m.flags > 3 {
            note(self, "unknown flags, not moved", format!(" (flags {})", m.flags));
            return;
        }
        let (relative_position, relative_turn) = (m.flags & 1 != 0, m.flags & 2 != 0);
        let (old_position, old_angles, drawn) = (l.position, l.angles, l.drawn);
        let position = if relative_position {
            if old_angles != [0.0; 3] {
                // Along the world axes, not the object's own (objects.md Q21).
                note(self, "relative move of a turned object (along the world axes, Q21)", String::new());
            }
            [old_position[0] + m.position[0], old_position[1] + m.position[1], old_position[2] + m.position[2]]
        } else {
            if m.position[2] == -1.0 || m.position[2] == -2.0 {
                // Whether `move` puts -1/-2 on the ground is not traced (Q17 correction).
                note(self, "absolute z of -1/-2 kept as written (not traced)", String::new());
            }
            m.position
        };
        let angles = if !relative_turn {
            m.turn
        } else if m.turn == [0.0; 3] {
            old_angles
        } else if old_angles[..2] == [0.0; 2] && m.turn[..2] == [0.0; 2] {
            // Two turns about the same (vertical) axis add up, whatever the
            // order: the only case applied.
            note(self, "relative turn about Z added", format!(" {:?}", m.turn));
            [0.0, 0.0, old_angles[2] + m.turn[2]]
        } else {
            // How turns add up is not traced.
            note(self, "relative turn not applied (not traced)", format!(" {:?}", m.turn));
            old_angles
        };
        note(
            self,
            "moved",
            format!(
                ": flags {} from ({:.0}, {:.0}, {:.0}) to ({:.0}, {:.0}, {:.0}), angles {:?}",
                m.flags, old_position[0], old_position[1], old_position[2], position[0], position[1], position[2], angles
            ),
        );
        if let Some(l) = self.located.get_mut(&m.who.to_ascii_lowercase()) {
            l.position = position;
            l.angles = angles;
        }
        match drawn {
            Drawn::Model(i) => {
                self.placed[i].0.position = position;
                self.placed[i].0.angles = angles;
            }
            Drawn::Marker(i) => self.markers[i].position = position,
            Drawn::Door(i) => {
                self.doors[i].placement.position = position;
                self.doors[i].placement.angles = angles;
            }
            Drawn::Nothing => {}
        }
    }
}

/// F-6: after the start-up run, a file the start-up scripts loaded with
/// no place of its own, and that a script run while playing loads too,
/// gets its first placement as a template (M5 5d-3), so the copy can be
/// made (`azrieltp.cs`'s torches and flames, placed at the start by
/// `permwrld.cs`). Files only the start-up scripts load are left alone.
fn playing_templates(placer: &mut Placer, start_up: &[kq8_data::world_script::LoadKq]) {
    let start_up_scripts: std::collections::BTreeSet<String> = start_up.iter().map(|l| l.from.to_ascii_lowercase()).collect();
    let playing: std::collections::BTreeSet<String> = placer
        .all_scripts
        .iter()
        .filter(|(n, _)| !start_up_scripts.contains(&n.to_ascii_lowercase()))
        .flat_map(|(_, t)| t.lines())
        .filter_map(|l| {
            let mut w = l.split('#').next().unwrap_or("").split_whitespace();
            (w.next() == Some("loadkq")).then(|| w.next()).flatten().map(|f| f.rsplit(['/', '\\']).next().unwrap_or(f).to_string())
        })
        .collect();
    for (file, k) in std::mem::take(&mut placer.used_no_place) {
        if !playing.contains(&file) || placer.template_files.iter().any(|(f, _)| *f == file) {
            continue;
        }
        let name = placer.placed[k].0.name.clone();
        placer.template_files.push((file.clone(), k));
        placer.log.summary(format!("template {file}[{name}]: loaded at the start with no place of its own and loaded again while playing: its first placement kept as the template (F-6)"));
    }
}

/// One item of Connor's start inventory (M4 4c-2).
#[derive(Debug, Clone)]
pub struct ConnorItem {
    /// Its section name, which becomes the item object's name.
    pub name: String,
    pub kind: String,
    pub quantity: i64,
    pub user_id: i64,
}

/// `inventory=<section>` of Connor's section, that section's `numItems`
/// and `ItemName<k>`, each naming a `KQInventoryItem` section with
/// `itemType`, `quantity` and `userId` (`inventory.md` rule 4; read from
/// the data).
pub(crate) fn connor_inventory(file: &[kq8_data::kq_text::Section], connor: &kq8_data::kq_text::Section) -> (Vec<ConnorItem>, Vec<String>) {
    let mut problems = Vec::new();
    let find = |name: &str| file.iter().find(|s| s.name.eq_ignore_ascii_case(name));
    let Some(list) = connor.get("inventory").map(str::trim) else { return (Vec::new(), vec!["no inventory= key".into()]) };
    let Some(list) = find(list) else { return (Vec::new(), vec![format!("no section [{list}]")]) };
    let n = list.number("numItems").and_then(Result::ok).unwrap_or(0.0) as usize;
    let mut items = Vec::new();
    for k in 0..n {
        let Some(name) = list.get(&format!("ItemName{k}")).map(str::trim) else {
            problems.push(format!("[{}] has no ItemName{k}", list.name));
            continue;
        };
        let Some(s) = find(name) else {
            problems.push(format!("no section [{name}]"));
            continue;
        };
        let Some(kind) = s.get("itemType").map(str::trim) else {
            problems.push(format!("[{name}] has no itemType"));
            continue;
        };
        let num = |key: &str, default: i64| s.number(key).and_then(Result::ok).map_or(default, |v| v as i64);
        items.push(ConnorItem { name: name.to_string(), kind: kind.to_string(), quantity: num("quantity", 1), user_id: num("userId", -1) });
    }
    (items, problems)
}

impl Placer<'_> {
    /// `KQObject::setScript <character> <file>` in a start-up script
    /// (Daventry's `newWorld.cs`: "sprigan by knights tomb is in
    /// monsters.kq but needs a special cs file"): the character placed
    /// so far under that name runs `<file>` from now on (`none` removes
    /// it). **From the data**, no behaviour note (Q154).
    fn set_character_script(&mut self, name: &str, value: &str, words: &[String], at: &str) -> Option<String> {
        let script = (!value.eq_ignore_ascii_case("none")).then(|| value.to_string());
        let mut found = false;
        // Swamp's twelve safe tiles receive their script after loadKQ in
        // newWorld.cs. This class decision must see the attachment before
        // either startup Init or the first contact/Reveal event.
        if let Some(tile)=self.swamp_tiles.get_mut(&name.to_ascii_lowercase()) {
            tile.has_script=script.is_some();
            for ((placed,_,unused),info) in self.placed.iter().zip(&mut self.collision) {
                if !unused && placed.name.eq_ignore_ascii_case(name) {info.script=script.clone();}
            }
            found=true;
        }
        for m in self.monsters.iter_mut().filter(|m| m.name.eq_ignore_ascii_case(name)) {
            m.script = script.clone();
            found = true;
        }
        for a in self.animated.iter_mut().filter(|a| self.placed[a.placed].0.name.eq_ignore_ascii_case(name)) {
            a.script = script.clone();
            found = true;
        }
        let line = if found { format!("{at}: {}: character script now {script:?}", words.join(" ")) } else { format!("{at}: {}: not an item or a character; not run at load", words.join(" ")) };
        self.item_lines.push(line.clone());
        self.character_lines.push(line);
        None
    }

    /// A shape drawn where the game puts it (a corpse, a bolt; `fighting.md`
    /// rules 32, 36), loaded once into `corpse_shapes`.
    fn load_corpse_shape(&mut self, shape: &str, who: &str) {
        let key = shape.to_ascii_lowercase();
        if self.corpse_shapes.contains_key(&key) {
            return;
        }
        let slot = match self.index_of.get(&key) {
            Some(slot) => *slot,
            None => {
                let slot = self.load_shape(shape, None, None, None);
                self.index_of.insert(key.clone(), slot);
                slot
            }
        };
        match slot {
            Some(i) => {
                self.corpse_shapes.insert(key, i);
            }
            None => self.character_lines.push(format!("[{who}]: shape {shape} could not be loaded")),
        }
    }

    /// A projectile file (`fighting.md` rule 36; `ranged-weapons.md` rules
    /// 26, 29), read once: its keys, and its shape's `BOUNDS.KQ` box.
    /// Returns its shape's name. `who`: for the log.
    fn load_projectile(&mut self, file: &str, who: &str) -> Option<String> {
        let key = file.to_ascii_lowercase();
        if !self.projectiles.contains_key(&key) {
            let keys = match self.world.load(file) {
                Some(Ok((_, b))) => kq8_data::kq_text::parse(&b).first().and_then(kq8_data::characters::ProjectileKeys::from_section),
                _ => None,
            };
            match keys {
                Some(mut k) => {
                    if let Some(d) = &k.drain {
                        self.load_targets.extend([d.segment.to_ascii_lowercase(), d.end.to_ascii_lowercase()]);
                    }
                    let table = self.game.find("GAME/patch/BOUNDS.KQ").and_then(|p| std::fs::read(p).ok()).map(|b| kq8_data::bounds::BoundingBoxes::parse(&b).0);
                    k.bounds = k.shape.as_ref().and_then(|s| table.as_ref()?.lookup(&s.to_ascii_lowercase())).map(|e| (e.min, e.max));
                    self.character_lines.push(format!(
                        "[{who}]: shoots {file}: shape {:?} (box {:?}), speed {}, range {}, mask 0x{:X}, weaponType {:?}, part {:?}, emitter {:?} (ranged-weapons.md rule 26){}",
                        k.shape,
                        k.bounds,
                        k.speed,
                        k.max_distance,
                        k.collider_mask,
                        k.weapon_type,
                        k.mesh_name,
                        k.emitter,
                        if k.hammer { format!("; KQHammer: modifier {}, minDamage {}, maxDamage {} (azriel-hammer.md rule 6)", k.modifier, k.min_damage, k.max_damage) } else { String::new() }
                    ));
                    self.projectiles.insert(key.clone(), k);
                }
                None => self.character_lines.push(format!("[{who}]: could not read projectile file {file}")),
            }
        }
        self.projectiles.get(&key).and_then(|k| k.shape.clone())
    }

    /// Connor (M2 steps 2a, 2b; docs/DESIGN.md): the world script loads
    /// `connor.kq`, which is not in the world archives but in
    /// `GAME/Kq/Connor.kq` (connor-physics.md "Data used"). Placed by the
    /// script line with the usual ground rules. His movements come from
    /// `GAME/Kq/Conner.anm` (connor-movement.md), coloured with
    /// `KQWorld::connorPalette`; his keys from `MASK/Connor.sae`.
    fn place_connor(&mut self, load: &kq8_data::world_script::LoadKq) {
        use kq8_data::kq_text;
        let at = format!("{} line {}", load.from, load.line);
        let read = |rel: &str| -> Result<Vec<u8>, String> {
            let path = self.game.find(rel).ok_or(format!("{rel} not found in the game folder"))?;
            std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
        };
        let result = (|| -> Result<(kq8_data::objects::Placement, ConnorAssets), String> {
            let file = kq_text::parse(&read("GAME/Kq/Connor.kq")?);
            let section = file.first().ok_or("GAME/Kq/Connor.kq has no section")?;
            let mut p = kq8_data::objects::Placement::from_load(section, load);
            self.attack_dist = section.number("attackDist").and_then(Result::ok).map(|v| v as f32);
            self.connor_stats = section.get("stats").map(|s| (s.to_string(), section.get("level").map(str::to_string)));
            // fighting.md rules 24, 39-41 (M5 5c-4): his ouch sound, the big
            // swing's factors, the hand weapons' movement lists.
            let num = |k: &str, d: f32| section.number(k).and_then(Result::ok).map_or(d, |v| v as f32);
            let original_third_person = kq8_data::characters::ConnorAnimLists::from_file(&file, section, false);
            let third_person = self.arriving_third_person_lists.clone().unwrap_or_else(|| original_third_person.clone());
            let first_person = kq8_data::characters::ConnorAnimLists::from_file(&file, section, true);
            // Preserve the original bare-name table for old slots and a model
            // retained during refresh. A changed base is a qualified bank.
            let base_list = original_third_person.stowed.clone().unwrap_or_else(|| "Conner.anm".into());
            let changed_third_person = changed_third_person_banks(&original_third_person, &third_person);
            // ranged-weapons.md rules 10, 17, 21 (M5 5f-4): the ranged
            // weapons' lists, the shoot offsets by item, the start values.
            let shoot_offsets = kq8_data::characters::shoot_offsets(section);
            let start_offset = [num("shootOffsetX", 0.0), num("shootOffsetY", 0.0), num("shootOffsetZ", 0.0)];
            let start_projectile = section.get("projectileFile").map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
            self.log.summary(format!(
                "connor: ranged (ranged-weapons.md rules 10, 17, 21): {} lists ({}); {} shoot offsets; start projectile {start_projectile:?}, offset {start_offset:?}",
                third_person.ranged.len(),
                third_person.ranged.iter().map(|(w, a)| format!("{w} {a}")).collect::<Vec<_>>().join(", "),
                shoot_offsets.len()
            ));
            self.log.summary(format!(
                "connor: first-person lists from Connor.kq: stowed {:?}, {} hand and {} ranged",
                first_person.stowed, first_person.hand.len(), first_person.ranged.len()
            ));
            self.connor_fight = Some(kq8_core::fight::ConnorFight {
                ouch_sound: section.get("ouchSound").map_or(kq8_core::fight::DEFAULT_OUCH.to_string(), |s| s.trim().to_string()),
                min_damage_factor: num("minDamageFactor", 1.0),
                max_damage_factor: num("maxDamageFactor", 1.0),
                third_person,
                first_person,
                list_refresh_pending: false,
                shoot_offsets,
                start_projectile,
                start_offset,
            });
            self.connor_inventory = connor_inventory(&file, section);
            let (terrain, [x, y, _]) = (&self.terrain, p.position);
            p.position = p.grounded_position(|level| terrain.ground_at(level, x, y).map(|g| g.height));
            let (keys, problems) = kq8_data::action_map::parse(&read("Connor.sae")?);
            for pr in &problems {
                self.log.summary(format!("connor: Connor.sae: {pr}"));
            }
            let anm = kq_text::parse(&read(&format!("GAME/Kq/{base_list}"))?);
            let list = anm.first().map(|s| s.name.clone()).ok_or_else(|| format!("{base_list} has no section"))?;
            let palette_name = world_palette_name(self.world, "connorPalette").unwrap_or_else(|| format!("{}.ppl", self.world.name));
            self.log.quiet = true;
            let palette = load_palette(self.world, Some(&palette_name), self.game, self.log);
            self.log.quiet = false;
            let palette = palette?;
            let (camera_keys, problems) = kq8_data::action_map::parse(&read("Camera.sae")?);
            for pr in &problems {
                self.log.summary(format!("connor: Camera.sae: {pr}"));
            }
            let collision_box = match self.game.find("GAME/patch/BOUNDS.KQ").map(std::fs::read) {
                Some(Ok(bytes)) => {
                    let (table, _) = kq8_data::bounds::BoundingBoxes::parse(&bytes);
                    let found: Vec<_> = table.find_all("Connor").collect();
                    if found.len() != 1 {
                        self.log.summary(format!("connor: BOUNDS.KQ has {} entries called Connor; using the first", found.len()));
                    }
                    found.first().map(|e| (e.min, e.max))
                }
                _ => None,
            };
            match collision_box {
                Some((min, max)) => self.log.summary(format!("connor: collision box from BOUNDS.KQ: {min:?} .. {max:?}")),
                None => self.log.summary("connor: no Connor entry read from GAME/patch/BOUNDS.KQ; the mover's built-in copy is used"),
            }
            // His mouth (M4 4a-6, talking.md rule 18): `baseLip`, and
            // `lip0`..`lip7` of the section `lips=` names.
            let lip_names = section.get("baseLip").zip(section.get("lips")).and_then(|(base, list)| {
                let s = file.iter().find(|s| s.name.eq_ignore_ascii_case(list.trim()))?;
                Some((base.trim().to_string(), (0..8).map(|n| s.get(&format!("lip{n}")).map(|v| v.trim().to_string())).collect::<Vec<_>>()))
            });
            let lips = lip_names.map(|(base, names)| {
                self.log.summary(format!("connor: mouth: baseLip {base}, lips {names:?} (talking.md rule 18)"));
                self.log.quiet = true;
                let looks = names.iter().map(|n| n.as_ref().map(|n| load_texture(self.world, self.game, n, &palette, self.log))).collect();
                self.log.quiet = false;
                (base, looks)
            });
            if lips.is_none() {
                self.log.summary("connor: Connor.kq gives no baseLip / lips: his mouth won't move");
            }
            // potions.md rules 25, 30 (M5 5g-5): his skin and face lists.
            let list_of = |key: &str| section.get(key).and_then(|n| file.iter().find(|s| s.name.eq_ignore_ascii_case(n.trim()))).and_then(kq8_data::characters::SkinList::from_section).unwrap_or_default();
            let mut potion_looks = PotionLooks {
                skins: list_of("skinList"), arm_skins: list_of("skinList_firstperson"),
                faces: list_of("lipsList"), ..Default::default()
            };
            self.log.quiet = true;
            let arm_names: std::collections::BTreeSet<_> = potion_looks.arm_skins.entries.iter()
                .map(|(name, _)| name.to_ascii_lowercase()).collect();
            for name in arm_names {
                if self.world.load(&name).is_some() {
                    let look = load_texture(self.world, self.game, &name, &palette, self.log);
                    if matches!(look, Look::Texture { .. }) {
                        potion_looks.arm_materials.push((name, look));
                    }
                }
            }
            potion_looks.body_skin = potion_looks.skins.exact(0).map(str::to_string);
            if let Some(iron) = potion_looks.skins.bit_of("INVITEM_Strength").and_then(|b| potion_looks.skins.exact(b)).map(str::to_string) {
                let look = load_texture(self.world, self.game, &iron, &palette, self.log);
                potion_looks.iron = Some((iron, look));
            }
            // H-1: every other entry's picture, for the armour he wears.
            let mut skins: Vec<String> = potion_looks.skins.entries.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
            skins.sort();
            skins.dedup();
            let known = |n: &String| potion_looks.body_skin.as_ref().is_some_and(|b| b.eq_ignore_ascii_case(n)) || potion_looks.iron.as_ref().is_some_and(|(i, _)| i.eq_ignore_ascii_case(n));
            for name in skins.into_iter().filter(|n| !known(n)) {
                if self.world.load(&name).is_some() {
                    let look = load_texture(self.world, self.game, &name, &palette, self.log);
                    if matches!(look, Look::Texture { .. }) {
                        potion_looks.armour.push((name, look));
                    }
                }
            }
            let mut names: Vec<String> = potion_looks.faces.entries.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
            names.sort();
            names.dedup();
            for name in names {
                // Only this world's pictures (some sets exist in no world).
                let set = (0..8)
                    .map(|n| format!("{name}{n}.bmp"))
                    .map(|f| self.world.load(&f).is_some().then(|| load_texture(self.world, self.game, &f, &palette, self.log)).filter(|l| matches!(l, Look::Texture { .. })))
                    .collect();
                potion_looks.face_sets.push((name, set));
            }
            self.log.quiet = false;
            self.log.summary(format!(
                "connor: skin list {} entries, body skin {:?}, Strength skin {:?}, {} armour skins in this world (H-1); face list {} entries, face sets {:?} (pictures found: {:?}) (potions.md rules 25, 30)",
                potion_looks.skins.entries.len(),
                potion_looks.body_skin,
                potion_looks.iron.as_ref().map(|(n, l)| (n.clone(), matches!(l, Look::Texture { .. }))),
                potion_looks.armour.len(),
                potion_looks.faces.entries.len(),
                potion_looks.face_sets.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(),
                potion_looks.face_sets.iter().map(|(_, s)| s.iter().filter(|l| l.is_some()).count()).collect::<Vec<_>>()
            ));
            let lip_base = lips.as_ref().map(|(b, _)| b.clone());
            let mut assets =
                ConnorAssets { base_list, movements: Vec::new(), animations: Vec::new(), keys, camera_keys, collision_box, lips, potion_looks, late: None };
            let mut index_of: BTreeMap<String, usize> = BTreeMap::new();
            // His own set (Conner.anm), then each hand weapon's (M5 5c fix:
            // **stand-in**, see `weapon_sets`), loaded as `<file>/<name>`.
            let mut sets = vec![(anm.clone(), list.to_string(), None)];
            let (weapons, late) = self.weapon_sets();
            sets.extend(weapons);
            // A restored controller may still play the bank from before an
            // armour change. Load both its retained bank and the current table
            // before save restoration validates/reconstructs that controller.
            for file in changed_third_person.iter().chain(&self.saved_third_person_banks) {
                if sets.iter().any(|(_, _, loaded)| loaded.as_ref().is_some_and(|name| name.eq_ignore_ascii_case(file))) {
                    continue;
                }
                let sections = read_set(self.game, self.world, file);
                let list = sections.first().ok_or_else(|| format!("saved third-person bank {file} is unavailable"))?.name.clone();
                sets.push((sections, list, Some(file.clone())));
            }
            self.log.summary(format!("connor: weapon sets not loaded now, loaded when the weapon is given (M6 6c-2): {:?}", late.iter().map(|(_, f)| f.clone()).collect::<Vec<_>>()));
            let mut first_person_files: std::collections::BTreeSet<String> = self.connor_fight.as_ref().map(|f| {
                let fp = &f.first_person;
                fp.stowed.iter().chain(fp.hand.iter().chain(&fp.ranged).map(|(_, name)| name))
                    .map(|name| name.to_ascii_lowercase()).collect()
            }).unwrap_or_default();
            for (sections, set_list, file) in &sets {
                connor_set(self.game, self.world, &palette, self.log, sections, set_list, file.as_deref(), false, &mut assets.movements, &mut assets.animations, &mut index_of)?;
            }
            // Only filenames in the installed first-person catalogue can be
            // read from a slot. Later equipment changes use the remaining set.
            for file in &self.saved_first_person_banks {
                if !first_person_files.remove(file) { continue; }
                let sections = read_set(self.game, self.world, file);
                let list = sections.first().ok_or_else(|| format!("saved first-person bank {file} is unavailable"))?;
                connor_set(self.game, self.world, &palette, self.log, &sections, &list.name, Some(file), true,
                    &mut assets.movements, &mut assets.animations, &mut index_of)?;
            }
            assets.late = Some(LateSets { game: self.game.clone(), world: self.world.name.clone(), palette: palette.clone(), lip_base, sets: late, first_person_files });
            self.special_movements(&anm, &list, &palette, &mut assets, &mut index_of);
            // potions.md rule 29 (M5 5g-6): the `I_` versions of his
            // textures that this world has (the first two letters replaced).
            let mut names: Vec<String> = assets.animations.iter().flat_map(|a| a.looks.iter()).filter_map(|(_, l, _)| match l {
                Look::Texture { name, .. } => Some(name.rsplit(['/', '\\']).next().unwrap_or(name).to_ascii_lowercase()),
                _ => None,
            }).collect();
            names.sort();
            names.dedup();
            for name in names {
                let Some(ghost) = name.get(2..).map(|rest| format!("i_{rest}")) else { continue };
                if let Some(look) = load_ghost_texture(self.world, &ghost, &palette) {
                    assets.potion_looks.ghosts.push((name, look));
                }
            }
            self.log.summary(format!("connor: I_ textures for Invisible: {:?} (potions.md rule 29)", assets.potion_looks.ghosts.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()));
            self.log.summary(format!("connor: palette {palette_name}; {} key bindings from Connor.sae", assets.keys.len()));
            Ok((p, assets))
        })();
        match result {
            Ok((p, assets)) => {
                self.log.summary(format!(
                    "connor: loaded by {at} at ({:.0}, {:.0}, {:.0}) angles ({:.2}, {:.2}, {:.2})",
                    p.position[0], p.position[1], p.position[2], p.angles[0], p.angles[1], p.angles[2]
                ));
                self.located.insert(
                    p.name.to_ascii_lowercase(),
                    Located { position: p.position, angles: p.angles, drawn: Drawn::Nothing },
                );
                self.connor = Some((p, assets));
            }
            Err(e) => self.log.summary(format!("connor: not loaded ({at}): {e}")),
        }
    }

    /// `KQObject::setHidden` from the scripts (objects.md Q18).
    fn hide(&mut self, name: &str, hidden: bool, at: &str) {
        let drawn = self.located.get(&name.to_ascii_lowercase()).map(|l| l.drawn);
        let what = match drawn {
            Some(Drawn::Model(i)) => {
                self.placed[i].0.hidden = hidden;
                "applied"
            }
            Some(_) => "object has no model (nothing to hide)",
            None => "object not loaded",
        };
        *self.hidden_values.entry(format!("setHidden {}: {what}", u8::from(hidden))).or_default() += 1;
        self.log.detail(format!("setHidden {name} {} ({at}): {what}", u8::from(hidden)));
    }

    /// M6 6d-2 (`magic-map.md` rule 3): a `loadKQ` of a map file, which is
    /// in `GAME/Kq`, not in the world's archives: it becomes the world's
    /// map (one at a time; a later one replaces it). `false` if the file is
    /// not there or not a `KQMap`.
    fn take_map(&mut self, load: &kq8_data::world_script::LoadKq, base: &str) -> bool {
        let rel = format!("GAME/Kq/{base}");
        let Some(bytes) = self.game.find(&rel).and_then(|p| std::fs::read(p).ok()) else { return false };
        let file = kq8_data::kq_text::parse(&bytes);
        match file.first().and_then(kq8_data::magic_map::MapKeys::from_section) {
            Some(Ok(keys)) => {
                let haze = self.terrain.settings.haze_distance.map(f64::from);
                self.log.summary(format!(
                    "map: {} line {}: {rel} [{}] is the world's map (magic-map.md rule 3): index {:?}, pictures {} / {}, fogRadius {:?}, hazeDistance {haze:?}{}",
                    load.from,
                    load.line,
                    keys.name,
                    keys.index(),
                    keys.blank_map,
                    keys.full_map,
                    keys.fog_radius,
                    if self.map.is_some() { "; replaces the one loaded before" } else { "" }
                ));
                self.map = Some(MapFile { label: rel, keys, haze });
                true
            }
            Some(Err(e)) => {
                self.log.summary(format!("map: {rel}: {e}; no map"));
                true
            }
            None => false,
        }
    }

    /// A kept object's state put into its section and placement (DESIGN
    /// K-2): `currAnimName`, `nextAnimName`, `animPos`, `colliderType` (a
    /// scripted object's) replace the file's; its place and turn as kept,
    /// with no ground rule applied again (the kept place is the final one).
    fn apply_kept(&mut self, label: &str, s: &mut kq8_data::kq_text::Section, p: &mut kq8_data::objects::Placement, k: &kq8_core::active::KeptState) {
        crate::actor_recipes::apply_kept_animated(s, p, k);
        self.log.summary(format!(
            "world change: kept world: {label}[{}] loads as left (rules 12, 15): currAnimName={} nextAnimName={} animPos={:.4} at ({:.0}, {:.0}, {:.0}) angles ({:.3}, {:.3}, {:.3}){}",
            p.name,
            k.movement,
            k.waiting.as_deref().unwrap_or(""),
            k.phase,
            p.position[0],
            p.position[1],
            p.position[2],
            p.angles[0],
            p.angles[1],
            p.angles[2],
            k.collision_type.map_or(String::new(), |t| format!(" colliderType={t} ({t:#x})"))
        ));
        self.kept_applied.push(p.name.clone());
    }

    /// One object from a `loadKQ` line (or an unused `.kq` file).
    fn place(
        &mut self,
        load: &kq8_data::world_script::LoadKq,
        preloaded: Option<(String, Vec<u8>)>,
        unused: bool,
        vars: &kq8_data::world_script::Vars,
    ) {
        use kq8_data::kq_text;
        use kq8_data::objects::Placement;

        let base = load.file.rsplit(['/', '\\']).next().unwrap_or(&load.file);
        if !unused && base.eq_ignore_ascii_case("connor.kq") && self.world.load(base).is_none() {
            self.place_connor(load);
            return;
        }
        // A path like `light/Plight01.kq` may be a loose file in
        // `data/<World>/KQ/` (where the sun files are, object-lighting.md
        // rule 1).
        let loose = || {
            let rel = format!("data/{}/KQ/{}", self.world.name, load.file.replace('\\', "/"));
            let path = self.game.find(&rel).filter(|p| p.is_file())?;
            Some(std::fs::read(&path).map(|b| (rel, b)).map_err(|e| e.to_string()))
        };
        let (label, bytes) = match preloaded.map(Ok).or_else(|| self.world.load(base)).or_else(loose) {
            Some(Ok(x)) => x,
            _ => {
                if !unused && self.take_map(load, base) {
                    return;
                }
                self.log.detail(format!("skip {} line {}: {} not found", load.from, load.line, load.file));
                *self.skipped_map(unused).entry("loaded file not found".into()).or_default() += 1;
                return;
            }
        };
        let mut file = kq_text::parse(&bytes);
        // Values can be `$variables` too (objects.md Q20 b).
        for section in &mut file {
            for (k, v) in &mut section.entries {
                if !v.trim_start().starts_with('$') {
                    continue;
                }
                match vars.expand_value(v) {
                    Ok(text) => {
                        self.log.detail(format!("{label}[{}]: {k}={v} -> {text}", section.name));
                        *self.kq_variables.entry("replaced".into()).or_default() += usize::from(!unused);
                        *v = text;
                    }
                    Err(name) => {
                        self.log.detail(format!("{label}[{}]: {k}={v}: unknown variable {name}, kept as written", section.name));
                        *self.kq_variables.entry(format!("unknown {name}")).or_default() += usize::from(!unused);
                    }
                }
            }
        }
        // A world's monster list (characters.md rules 3, 4): each line
        // places its type's file.
        if !unused && file.first().and_then(|s| s.get("classType")).is_some_and(|c| c.trim().eq_ignore_ascii_case("KQMonsterManager")) {
            self.place_monster_list(&label, &file, load, vars);
            return;
        }
        // A character (M4 4d-2, rule 6): its movement list comes from
        // `animFile`; attached to the file as if the file carried it, so
        // the animated-object rules below apply unchanged.
        let character_keys = file.first().and_then(kq8_data::characters::CharacterKeys::from_section);
        let mut character_list = None;
        if let Some(keys) = &character_keys {
            match keys.anim_file.as_deref().map(|a| (a, self.read_anm(a))) {
                Some((_, Ok(list))) => {
                    file[0].entries.insert(0, ("animLoops".to_string(), list.list.name.clone()));
                    file.extend(kq_text::parse(&list.bytes));
                    character_list = Some(list.list);
                }
                Some((a, Err(e))) => self.character_lines.push(format!("{label}[{}]: animFile {a}: {e}; not drawn (marker)", file[0].name)),
                None => self.character_lines.push(format!("{label}[{}]: no animFile; not drawn (marker)", file[0].name)),
            }
        }
        if file.iter().filter(|x| x.get("locX").is_some()).count() > 1 {
            self.several_positions += 1;
            self.log.detail(format!("note {label}: several sections have a position; the first section is the object"));
        }
        // The object is the file's first section; the other sections
        // (animation lists, movements) belong to it.
        if file.is_empty() {
            return;
        }
        let mut p = Placement::from_load(&file[0], load);
        let defaults = match file[0].get("stats") {
            Some(line) => {
                let (stats, problems) = kq8_core::stats::Stats::parse(&line.split_whitespace().collect::<Vec<_>>());
                for problem in problems { self.log.summary(format!("stats prototype {label}: {problem}")); }
                stats
            }
            None if p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQDoor")) => kq8_core::stats::Stats([kq8_core::stats::DOOR_HEALTH, 0, 0, 0, 0]),
            None => kq8_core::stats::Stats::default(),
        };
        self.object_stat_defaults.insert(base.to_ascii_lowercase(), defaults);
        // A monster-list line (rule 4): renamed, its position and heading
        // replace the file's; z −1 = on the ground (the floor grid, as a
        // `loadKQ` −1); any other z as written, then `keepOnGround`.
        let pending = self.pending_line.take();
        if let Some(l) = &pending {
            p.name = l.line.name.clone();
            p.position = l.line.position;
            p.angles[2] = l.line.heading;
            p.z_on_ground = (l.line.position[2] == -1.0).then_some(kq8_data::terrain::Level::Floor);
            p.missing_loc = [false; 3];
        }
        if !unused {
            if let Some(copy) = self.saved_copies.get(&p.name.to_ascii_lowercase()) {
                if !base.eq_ignore_ascii_case(&copy.file) || self.restored_copies.contains(&p.name.to_ascii_lowercase()) {
                    // The saved instance replaced this name, or was already rebuilt.
                    return;
                }
                p.position = copy.placement.position;
                p.angles = kq8_data::objects::angles_of(copy.placement.rotation);
                p.keep_on_ground = kq8_data::objects::KeepOnGround::Off;
                p.z_on_ground = None;
                p.missing_loc = [false; 3];
                self.gone.remove(&p.name.to_ascii_lowercase());
                self.restored_copies.insert(p.name.to_ascii_lowercase());
                self.persistent_stat_objects.insert(p.name.to_ascii_lowercase());
            }
        }
        // M6 6e-8 (world-change.md rule 12): it left this world on an
        // earlier visit (deleted, taken, dead): not loaded again.
        if !unused && self.gone.contains(&p.name.to_ascii_lowercase()) {
            self.gone_skipped.push(p.name.clone());
            return;
        }
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQInterior")) {
            self.interior_lighting.insert(p.name.to_ascii_lowercase(), file[0].number("usingAltLighting").and_then(Result::ok).is_some_and(|value| value != 0.0));
        }
        if !unused && self.persist_props && !p.name.eq_ignore_ascii_case("Connor")
            && p.class.as_deref().and_then(kq8_data::characters::Class::of).is_none() {
            self.persistent_stat_objects.insert(p.name.to_ascii_lowercase());
        }
        // DESIGN K-2 (world-change.md rules 12, 15): a kept world's object
        // loads with the values it had when Connor left.
        if let Some(k) = self.kept_states.get(&p.name.to_ascii_lowercase()).filter(|_| !unused).cloned() {
            self.apply_kept(&label, &mut file[0], &mut p, &k);
        }
        // KQBoulder is loaded below as a still physical prop too. Its
        // script/physical placement must survive a saved-world reload.
        if !unused && self.persist_props && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQObject") || c.eq_ignore_ascii_case("KQBoulder")) {
            let key = p.name.to_ascii_lowercase();
            let saved = self.saved_props.get(&key).copied();
            if let Some(place) = saved {
                crate::actor_recipes::apply_kept_prop(&mut p, place);
                self.log.detail(format!("restored prop {} at {:?}", p.name, p.position));
            }
            self.prop_placements.insert(key, saved);
        }
        let s = &file[0];
        if !unused {
            let key=p.name.to_ascii_lowercase();
            if let Some(tile)=kq8_core::tile_objects::SwampTile::from_section(s) {self.swamp_tiles.insert(key.clone(),tile);}
            if p.class.as_deref().is_some_and(|c|c.eq_ignore_ascii_case(kq8_core::tile_objects::LAVA_CLASS)) {self.lava_tiles.insert(key,Default::default());}
            if p.class.as_deref().is_some_and(|c|c.eq_ignore_ascii_case("KQObject")) {
                if let Some(shooter)=kq8_core::tile_objects::ObjectProjectile::from_section(s) {
                    if let Some(shape)=self.load_projectile(&shooter.file,&p.name) {self.load_corpse_shape(&shape,&p.name);}
                    self.object_projectiles.insert(p.name.to_ascii_lowercase(),shooter);
                }
            }
        }
        let mut character = character_keys.zip(character_list).map(|(keys, list)| {
            let lips = match kq8_data::characters::Lips::of(&file, &keys) {
                Some(Ok(l)) => Some(l),
                Some(Err(e)) => {
                    self.character_lines.push(format!("[{}]: lips: {e}; no mouth change", p.name));
                    None
                }
                None => None,
            };
            let unborn = list.has("Birth") && !list.has("PreBirth");
            CharacterAssets {
                box_type: pending.as_ref().map(|l| l.type_name.clone()).or_else(|| keys.monster_type.clone()),
                from: pending.as_ref().map_or_else(|| format!("{label} ({} line {})", load.from, load.line), |l| l.from.clone()),
                wanders: pending.as_ref().map_or(keys.wanders, |l| l.wander.wanders()),
                birth_delay: pending.as_ref().map_or(keys.birth_delay, |l| l.birth_delay),
                unborn,
                lips,
                skin: pending.as_ref().and_then(|l| l.line.skin.clone()).or_else(|| keys.skin.clone()),
                ai: pending.as_ref().map_or_else(|| kq8_data::characters::AiSettings::from_keys(&keys), |l| kq8_data::characters::AiSettings::from_line(&keys, &l.line, &l.kind)),
                fight: pending.as_ref().map(|l| kq8_data::characters::FightSettings::from_line(&keys, &l.line, &l.kind, &self.items.types)),
                combat_scaled: self.combat_apply,
                keys,
                casts_shadow: false,
            }
        });
        // fighting.md rule 32 (M5 5c-7): its corpse shapes, ready for its death.
        if let Some(f) = character.as_ref().and_then(|c| c.fight.clone()) {
            self.drop_kinds.extend(f.drops.iter().map(|d| d.name.clone()));
            // fighting.md rule 36 (M5 5c-9): the projectile it shoots.
            let bolt_shape = f.projectile.clone().and_then(|file| self.load_projectile(&file, &p.name));
            for shape in [f.dead_dts, f.ided_kqs, f.projd_kqs, bolt_shape].into_iter().flatten() {
                self.load_corpse_shape(&shape, &p.name);
            }
        }
        // Missing locX/locY/locZ are 0 (objects.md Q19); only the file's
        // own position can have gaps.
        if load.position.is_none() && p.missing_loc.contains(&true) {
            let missing: Vec<&str> =
                ["locX", "locY", "locZ"].iter().zip(p.missing_loc).filter(|(_, m)| *m).map(|(k, _)| *k).collect();
            self.log.detail(format!("{label}[{}]: no {} in the file, taken as 0", p.name, missing.join("/")));
            *self.missing_loc_counts.entry(missing.join("/")).or_default() += usize::from(!unused);
        }
        if load.ignored_numbers > 0 && !unused {
            self.ignored_numbers += 1;
            self.log.detail(format!(
                "{label}[{}] ({} line {}): {} extra number(s) after x y z ignored, angles 0 0 0 (Q20 e)",
                p.name, load.from, load.line, load.ignored_numbers
            ));
        }
        if unused {
            // Templates for script copies sit at (0, 0, 0): nothing to see
            // there; one a script loads is kept as a template (M5 5d-3).
            if p.position == [0.0; 3] && !self.load_targets.contains(&base.to_ascii_lowercase()) && !self.monster_add_targets.contains(&base.to_ascii_lowercase()) {
                *self.unused_skipped.entry("at (0, 0, 0) (template)".into()).or_default() += 1;
                return;
            }
            let base_lc = base.to_ascii_lowercase();
            let named_in: Vec<&str> =
                self.all_scripts.iter().filter(|(_, t)| t.contains(&base_lc)).map(|(n, _)| n.as_str()).collect();
            self.log.detail(format!(
                "unused object {label}[{}] at ({:.0}, {:.0}, {:.0}); file named in scripts: {}",
                p.name,
                p.position[0],
                p.position[1],
                p.position[2],
                if named_in.is_empty() { "none".to_string() } else { named_in.join(", ") }
            ));
        } else {
            self.sections += 1;
        }
        if let Some(h) = s.get("hidden").filter(|_| !unused) {
            let with = if p.shape.is_some() || s.get("animLoops").is_some() { "with a model" } else { "no model" };
            *self.hidden_values.entry(format!("hidden={h} in the file ({with})")).or_default() += 1;
            self.log.detail(format!("[{}] hidden={h} groupsAlways={} -> drawn at the start: {}", p.name, p.groups_always, p.drawn()));
        }
        if load.inside_if {
            self.log.summary(format!("  NOTE {label}: loaded inside an if-block ({} line {}); placed anyway", load.from, load.line));
        }
        // A trap (M3 step 3d-2, traps.md rules 1 and 2): no model, its
        // position as written (keepOnGround ignored), a z of -1 on the
        // floor grid; it stays an invisible-object marker.
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQTrap") || c.eq_ignore_ascii_case(kq8_core::spirit_trap::CLASS)) {
            self.place_trap(&label, s, p);
            return;
        }
        // A conversation info object (M4 4e-3, conversation.md rule 3): no
        // model, no place of its own; its spot, areas and cameras.
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(kq8_data::conv_info::CLASS)) {
            if let Some(info) = kq8_data::conv_info::ConvInfo::from_section(s) {
                self.character_lines.push(format!(
                    "{label}[{}]: conversation info for {}: spot ({:.0}, {:.0}, {:.0}), {} areas, {} cameras{}",
                    info.name,
                    info.partner(),
                    info.spot[0],
                    info.spot[1],
                    info.spot[2],
                    info.areas.len(),
                    info.cameras.len(),
                    if info.problems.is_empty() { String::new() } else { format!("; problems: {}", info.problems.join("; ")) }
                ));
                self.conv_infos.push(info);
                *self.by_class.entry("KQConvInfo (conversation info, M4)".into()).or_default() += 1;
                return;
            }
        }
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQPointLight")) {
            self.place_point_light(&label, s, p);
            return;
        }
        // A copy prepared for a script's `loadKQ <file>` while playing
        // (M3 3k-4): the file is named by such a line and has a place of
        // its own.
        // No place of its own: (0, 0, 0) before the ground raise below
        // (objects.md Q19 rules 2-3: Dead City's `paddle2`, lifted to 912,
        // is still a template).
        let no_place = p.position == [0.0; 3];
        let dormant = unused && !self.recipe_only && !no_place && self.load_targets.contains(&base.to_ascii_lowercase());
        if dormant {
            let script = s.get("script").map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
            self.dormant.push((base.to_ascii_lowercase(), p.name.clone(), script));
            self.log.summary(format!("dormant {label}[{}]: prepared for a script's loadKQ (M3 3k-4)", p.name));
        }
        // A trap a script loads while playing (`ax.cs`'s `henchtp.kq`): its
        // box built as at the start (`objects.md` rule 6), switched off
        // until the `loadKQ` (traps.md rules 1, 2).
        if dormant && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQTrap") || c.eq_ignore_ascii_case(kq8_core::spirit_trap::CLASS)) {
            self.dormant_traps.push(p.name.to_ascii_lowercase());
            self.place_trap(&label, s, p);
            return;
        }
        if (!unused || dormant) && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQAudibleObject")) {
            self.place_audible(&label, s, p);
            if dormant {
                if let Some(a) = self.audibles.last_mut() {
                    a.dormant = true;
                }
            }
            return;
        }
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQMusic")) {
            self.place_music(&label, s, p);
            return;
        }

        // Ground rules, when the object is loaded, so `getLoc` sees the
        // result: loadKQ z of -1 = on the floor, -2 = on the surface
        // (objects.md Q17, water.md); otherwise keepOnGround raises onto
        // its grid, never lowers (Q10).
        let (terrain, [x, y, _]) = (self.terrain, p.position);
        let height = |level| terrain.ground_at(level, x, y).map(|g| g.height);
        let grounded = p.grounded_position(height);
        let level = p.ground_level();
        if p.z_on_ground.is_some() {
            self.log.detail(format!(
                "put [{}] on the {:?} grid (loadKQ z={:.0}, keepOnGround={:?}): z={}",
                p.name,
                level.unwrap(),
                p.position[2],
                p.keep_on_ground,
                level.and_then(height).map_or("none (outside the grid, kept as written)".into(), |g| format!("{g:.0}"))
            ));
            if level.and_then(height).is_some_and(|g| g != grounded[2]) {
                self.log.detail(format!(
                    "  then raised [{}] by keepOnGround onto the {:?} grid at z={:.0}",
                    p.name,
                    p.keep_on_ground.level().unwrap(),
                    grounded[2]
                ));
            }
            self.on_ground_marker += usize::from(!unused);
            p.position = grounded;
        } else if grounded != p.position {
            self.log.detail(format!(
                "raised [{}] from z={:.0} onto the {:?} grid at z={:.0}",
                p.name,
                p.position[2],
                level.unwrap(),
                grounded[2]
            ));
            self.raised += usize::from(!unused);
            p.position = grounded;
        }
        if !unused && character.as_ref().is_some_and(|c| c.keys.class == kq8_data::characters::Class::MandragorRoot) {
            let mut tree_name = p.name.clone();
            tree_name.pop();
            tree_name.push('t');
            if let (Some(offset), Some(tree)) = (
                character.as_ref().and_then(|c| c.keys.mandragor_offset),
                self.located.get(&tree_name.to_ascii_lowercase()),
            ) {
                let tree_pose = kq8_core::collide::Placement {
                    rotation: kq8_data::objects::rotation(tree.angles),
                    position: tree.position,
                };
                let pose = kq8_core::character::mandragor_root_pose(tree_pose, offset);
                p.position = pose.position;
                p.angles = [0.0; 3];
                p.z_on_ground = None;
                p.keep_on_ground = kq8_data::objects::KeepOnGround::Off;
                self.log.detail(format!(
                    "Mandragor root [{}] attached to [{}] at ({:.0}, {:.0}, {:.0}) from rotated offset ({:.0}, {:.0}, {:.0})",
                    p.name, tree_name, p.position[0], p.position[1], p.position[2],
                    offset[0], offset[1], offset[2],
                ));
            } else {
                self.log.detail(format!("Mandragor root [{}]: tree [{}] or offset unavailable; original attachment pending", p.name, tree_name));
            }
        }
        let key = p.name.to_ascii_lowercase();
        if let Some(v) = s.get("stats").filter(|_| !unused) {
            self.object_stats.push((p.name.clone(), v.to_string()));
        }
        // A character prepared for a script's loadKQ (not placed now): it
        // joins the speakers when loaded (2026-10-22, the Castle's Lucreto).
        if unused && self.load_targets.contains(&base.to_ascii_lowercase()) && p.class.as_deref().and_then(kq8_data::characters::Class::of).is_some() {
            let script = s.get("script").map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
            let keys = kq8_data::characters::CharacterKeys::from_section(s);
            let (goodbye, welcome_back) = keys.map_or((None, None), |k| (k.goodbye, k.welcome_back));
            self.dormant_monsters.push(kq8_core::active::Monster { name: p.name.clone(), position: p.position, script, goodbye, welcome_back });
        }
        if !unused {
            self.located.insert(key.clone(), Located { position: p.position, angles: p.angles, drawn: Drawn::Nothing });
            if p.class.as_deref().and_then(kq8_data::characters::Class::of).is_some() {
                let script = s.get("script").map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
                // conversation.md rule 20: its goodbye and welcome-back lines.
                let keys = kq8_data::characters::CharacterKeys::from_section(s);
                let (goodbye, welcome_back) = keys.map_or((None, None), |k| (k.goodbye, k.welcome_back));
                self.monsters.push(kq8_core::active::Monster { name: p.name.clone(), position: p.position, script, goodbye, welcome_back });
            }
            // 4d-7a: does it cast a shadow (characters.md rule 36)? The
            // world's mask from Options.cs (else the built-in 1);
            // The startup scripts' current allowShadows switch.
            if let Some(c) = character.as_mut() {
                let world_mask = *self.shadow_world_mask.get_or_insert_with(|| {
                    kq8_data::characters::shadow_mask_setting(&crate::option_settings::effective_script(self.game)).unwrap_or(kq8_data::characters::BUILT_IN_SHADOW_MASK)
                });
                let casts = kq8_data::characters::casts_shadow(world_mask, c.keys.shadow_mask, self.shadows_allowed, p.translucency);
                c.casts_shadow = casts;
                self.character_lines.push(format!(
                    "shadow [{}]: {} (world mask {world_mask} AND shadowMask {} = {}; translucency {}; allowShadows {}) (rule 36; drawn on the terrain, 4d-7b-2)",
                    p.name,
                    if casts { "CASTS a shadow" } else { "no shadow" },
                    c.keys.shadow_mask,
                    world_mask & c.keys.shadow_mask,
                    p.translucency, u8::from(self.shadows_allowed)
                ));
            }
            // 4d-6a: how far above the ground grids a character starts
            // (characters.md rule 8: gravity would bring it down).
            if let Some(c) = &character {
                let [x, y, z] = p.position;
                let show = |g: Option<kq8_data::terrain::Ground>| g.map_or("none".to_string(), |g| format!("{:.0} (gap {:.0})", g.height, z - g.height));
                self.character_lines.push(format!(
                    "gravity check [{}]: z {z:.0}; floor grid {}, surface {}; gravity {}, keepOnGround {:?}, flyingObject {}",
                    p.name,
                    show(self.terrain.floor_at(x, y)),
                    show(self.terrain.height_at(x, y)),
                    if c.keys.gravity { "on" } else { "off" },
                    p.keep_on_ground,
                    u8::from(c.keys.flying)
                ));
            }
        }
        // RiverControl has no model or script. Its .kq box is still a
        // clickable part of the original Dead City world.
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("RiverControl")) {
            let number = |key: &str| s.number(key).and_then(Result::ok).map(|n| n as f32).unwrap_or(0.0);
            let min = [number("BBMinX"), number("BBMinY"), number("BBMinZ")];
            let max = [number("BBMaxX"), number("BBMaxY"), number("BBMaxZ")];
            let placement = kq8_core::collide::Placement {
                position: p.position,
                rotation: kq8_data::objects::rotation(p.angles),
            };
            let mut control = kq8_core::active::Clickable::plain(
                &p.name, "RiverControl", min, max, placement, kq8_core::click::CLICKABLE,
            );
            control.accepts_inventory = s.get("acceptsInventory").map(str::trim).map(str::to_string);
            self.log.detail(format!("river control [{}]: clickable box {:?}..{:?}, accepts {:?}",
                p.name, min, max, control.accepts_inventory));
            self.river_controls.push(control);
            return;
        }

        // Animated objects name their model through their current
        // animation, shown at its start frame (objects.md "Animated
        // objects at load").
        let mut animation = None;
        // Dead City's scale.kq has both shapeName and an animation list.
        // Its displayed model comes from the selected movement (sclf.kqs).
        let anim_object = p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQAnimObject"));
        let anim_door = p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQDoor")
            || c.eq_ignore_ascii_case("KQChest"));
        // characters.md rules 2, 6: animFile supplies the character's
        // movements even when its .kq also names a static shape (Sylph).
        if p.shape.is_none() || anim_object || anim_door || character.is_some() {
            match kq8_data::objects::current_loop(&file, s) {
                Ok(Some(c)) => {
                    p.shape = Some(c.shape.clone());
                    animation = Some(c);
                }
                Ok(None) => {}
                Err(e) if p.shape.is_some() => {
                    self.log.detail(format!("{label}[{}]: animation lookup failed: {e}; using the named model", p.name));
                }
                Err(e) => {
                    self.log.detail(format!("skip {label}[{}]: animation lookup failed: {e}", p.name));
                    *self.skipped_map(unused).entry("animation lookup failed".into()).or_default() += 1;
                    return;
                }
            }
        }
        // An emitter has no model of its own (it stays an invisible-object
        // marker); its particles are drawn by `effects_view.rs`.
        if p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQEmitter"))
            && (!unused || (!self.recipe_only && self.load_targets.contains(&base.to_ascii_lowercase()))) {
            self.place_emitter(&label, s, &p, load);
            // A restored runtime copy is already live in core's saved
            // object list. Prepare its effect for effects_step, which can
            // follow the current animated target instead of this static
            // placement snapshot.
            if unused || self.saved_copies.contains_key(&p.name.to_ascii_lowercase()) {
                self.emitters.last_mut().unwrap().start_on_load = true;
            }
        }
        // A particle catcher: no model; its names are looked up once all
        // start-up scripts have run (emitters.md "Particle catchers" rule 2).
        // potions.md rule 31 (M5 5g-7): an object Clarity reveals.
        // Batch 2 D-6: a copy prepared for a script's loadKQ too (Dead
        // City's `tileshow`); core calls it only once it is in the world.
        if (!unused || dormant) && p.groups_always & kq8_core::potions::REVEAL_BIT != 0 && !self.reveal_objects.iter().any(|n| n.eq_ignore_ascii_case(&p.name)) {
            self.reveal_objects.push(p.name.clone());
        }
        // M6 6e-6: a portal's keys, under its placed name, for the Portal
        // state (world-change.md rules 1-6).
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQPortal")) {
            if let Some(mut keys) = kq8_data::magic_map::PortalKeys::from_section(s) {
                keys.name = p.name.clone();
                self.portals.push(keys);
            }
        }
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQParticleCatcher")) {
            self.catchers.push((p.name.clone(), kq8_data::effects::CatcherSettings::from_section(s)));
        }
        // A ground animator: no model; it changes ground squares (3b-3).
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQTerrainAnimator")) {
            self.animators.push((p.name.clone(), kq8_data::effects::AnimatorSettings::from_section(s)));
        }
        if !unused && animation.is_some() && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQDoor")) {
            self.place_door(&label, &file, p, Mover::Door);
            return;
        }
        // A chest (3e-4): moves and is drawn like a door.
        if !unused && animation.is_some() && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQChest")) {
            self.place_door(&label, &file, p, Mover::Chest);
            return;
        }
        // A clickable animated object with a script, still when loaded
        // (3e-5: `smlchst1`, `jar1`, the baskets): its script may play
        // another movement. A restored scripted object keeps that role even
        // if its saved movement has a nonzero playback speed.
        let kept_collider = self.kept_states.get(&p.name.to_ascii_lowercase())
            .is_some_and(|state| state.collision_type.is_some());
        if !unused && p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQAnimObject")) {
            match crate::actor_recipes::scripted_animated_role(s, animation.as_ref(), kept_collider) {
                crate::actor_recipes::ScriptedAnimatedRole::Interactive => {
                    self.place_door(&label, &file, p, Mover::Object);
                    return;
                }
                crate::actor_recipes::ScriptedAnimatedRole::Playing => self.log.detail(format!("object {label}[{}]: scripted and clickable, but its movement plays at load: left to anim_view (not clickable yet)", p.name)),
                crate::actor_recipes::ScriptedAnimatedRole::Ordinary => {}
            }
        }
        let reason = if p.has_matrix_key {
            Some("uses an RMat key (not supported)".to_string())
        } else {
            match &p.shape {
                None => Some(format!(
                    "no model ({})",
                    if s.get("animFile").is_some() { "uses an .anm file" } else { "no shapeName or animLoops" }
                )),
                Some(sh) if sh.to_ascii_lowercase().ends_with(".dig") && s.get("material").is_none() => {
                    Some("building without material=".to_string())
                }
                Some(sh) if sh.to_ascii_lowercase().ends_with(".dig") => None,
                Some(sh) if !sh.to_ascii_lowercase().ends_with(".kqs") => {
                    Some(format!("shapeName is not a .kqs ({})", sh.rsplit('.').next().unwrap_or("")))
                }
                Some(_) => None,
            }
        };
        if let Some(r) = reason {
            self.log.detail(format!("skip {label}[{}]: {r}", p.name));
            if p.shape.is_none() && !unused {
                self.markers.push(Marker {
                    name: p.name.clone(),
                    class: p.class.clone().unwrap_or_else(|| "?".into()),
                    position: p.position,
                    anm: s.get("animFile").is_some(),
                });
                if let Some(l) = self.located.get_mut(&key) {
                    l.drawn = Drawn::Marker(self.markers.len() - 1);
                }
            }
            *self.skipped_map(unused).entry(r).or_default() += 1;
            return;
        }
        let shape = p.shape.clone().unwrap();
        // One model per (file, start frame) combination.
        let model_key = match &animation {
            Some(c) => format!("{}|{}|{}|{}", shape.to_ascii_lowercase(), c.sequence.to_ascii_lowercase(), c.start, c.repeat),
            None => shape.to_ascii_lowercase(),
        };
        let start = animation.as_ref().map(|c| (c.sequence.as_str(), c.start, c.repeat));
        let material_list = s.get("material").map(str::to_string);
        let alternate = s.get("althwLightmapName").map(str::trim).filter(|name| !name.is_empty());
        let model_key = match &material_list {
            Some(m) => format!("{model_key}|{}", m.to_ascii_lowercase()),
            None => model_key,
        };
        let model_key = alternate.map_or_else(|| model_key.clone(), |name| format!("{model_key}|alt:{}", name.to_ascii_lowercase()));
        let slot = match self.index_of.get(&model_key) {
            Some(slot) => *slot,
            None => {
                let slot = self.load_shape(&shape, material_list.as_deref(), start, alternate);
                self.index_of.insert(model_key, slot);
                slot
            }
        };
        let Some(i) = slot else {
            self.log.detail(format!("skip {label}[{}]: model {shape} could not be loaded", p.name));
            *self.skipped_map(unused).entry("model could not be loaded".into()).or_default() += 1;
            return;
        };
        let class = p.class.clone().unwrap_or("?".into());
        let boulder = class.eq_ignore_ascii_case("KQBoulder");
        if let Some(c) = &animation {
            self.log.detail(format!(
                "animated {label}[{}]: movement {}{} loop={} {} start={} speed={} repeat={} fourth={} -> {}{}",
                p.name,
                c.movement,
                if c.fell_back { " (no usable currAnimName: movement 0)" } else { "" },
                c.shape,
                c.sequence,
                c.start,
                c.speed,
                c.repeat,
                c.unknown,
                self.shapes[i].1.frame_note,
                p.flags.as_ref().map_or(String::new(), |f| format!(" flags={f}"))
            ));
            if c.fell_back && !unused {
                self.fell_back += 1;
            }
        }
        if let Some(f) = p.flags.clone().filter(|_| !unused) {
            *self.flag_values.entry(f).or_default() += 1;
        }
        if unused {
            self.unused_placed += 1;
        } else {
            *self.by_class.entry(if animation.is_some() { format!("{class} (animated)") } else { class }).or_default() += 1;
        }
        // Buildings default to type 0x28 (camera.md "Obstacles"), other
        // objects to 0x41.
        let default_type = if shape.to_ascii_lowercase().ends_with(".dig") { BUILDING_TYPE } else { kq8_core::collide::DEFAULT_TYPE };
        let (collider_type, problem_t) = collider_value(s, "colliderType", default_type);
        let (collider_mask, problem_m) = collider_value(s, "colliderMask", kq8_core::collide::DEFAULT_MASK);
        for problem in [problem_t, problem_m].into_iter().flatten() {
            self.log.summary(format!("collision: {label}[{}]: {problem}", p.name));
        }
        let text = |k: &str| s.get(k).map(|v| v.split(|c: char| c.is_whitespace() || c == '#').next().unwrap_or("").to_string()).filter(|v| !v.is_empty());
        let number = |k: &str| s.number(k).and_then(Result::ok);
        self.collision.push(CollisionInfo {
            shape,
            collider_type,
            collider_mask,
            calls_on_connor_contact: number("conCollisionAction").is_some_and(|v| v != 0.0),
            script: text("script"),
            accepts_inventory: text("acceptsInventory"),
            accept_all_items: number("acceptAllItems").is_some_and(|v| v != 0.0),
            // clicking.md rule 10: buildings default to 1, others to 0.
            too_far_away_action: number("tooFarAwayAction").map_or(if default_type == BUILDING_TYPE { kq8_core::active::BUILDING_TOO_FAR_AWAY_ACTION } else { 0 }, |v| v as i64),
            do_not_point_at: number("doNotPointAt").is_some_and(|v| v != 0.0),
            footsound_type: number("footsoundType").map(|v| v as i64),
            ball_stack: number("collisionShape").is_some_and(|v| v == 1.0),
            character_box: character.as_ref().map(|c| c.box_type.clone()),
        });
        let flags = p.flags.clone();
        // F-6: a file the start-up scripts load with no place of its own
        // may still be copied by a script while playing (`permwrld.cs`'s
        // torches, `azrieltp.cs`): its first placement is remembered and
        // made a template after the start-up run (`playing_templates`).
        let base_lc = base.to_ascii_lowercase();
        if !unused && ["locX", "locY", "locZ"].iter().all(|k| file[0].get(k).is_none()) && !self.used_no_place.iter().any(|(f, _)| *f == base_lc) {
            self.used_no_place.push((base_lc, self.placed.len()));
        }
        // A scripted copy may override an object's authored position, as
        // when the feather is placed on either one of the scales.
        let source = base.to_ascii_lowercase();
        let ordinary_dormant = dormant && !boulder
            && !p.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("KQDoor") || c.eq_ignore_ascii_case("KQChest"))
            && p.class.as_deref().and_then(kq8_data::characters::Class::of).is_none();
        let can_copy = (no_place && self.load_targets.contains(&source))
            || (anim_object && self.copy_targets.contains(&source)) || ordinary_dormant || self.recipe_only;
        if unused && can_copy && !self.template_files.iter().any(|(f, _)| f.eq_ignore_ascii_case(base)) {
            self.template_files.push((base.to_ascii_lowercase(), self.placed.len()));
            self.log.summary(format!("template {label}[{}]: kept for a script's loadKQ while playing (M5 5d-3)", p.name));
        }
        self.placed.push((p, i, unused));
        // A movement that plays (speed not 0), or more than one movement
        // (a script may switch it, 3i-4): every movement's frames (3c).
        // Not a `KQBoulder`: it controls its own animation (shown still
        // in the original), not studied yet (objects.md Q51 rule 8, step
        // 3r-2).
        let movement_count = kq8_data::objects::movement_loops(&file, s).ok().flatten().map_or(0, |m| m.len());
        if let Some(c) = animation.as_ref().filter(|c| c.speed != 0.0 || movement_count > 1) {
            if boulder {
                self.log.summary(format!(
                    "animated {label}[{}]: class KQBoulder: movement {} not played, drawn still at its start (objects.md Q51 rule 8)",
                    self.placed.last().map_or("?", |(p, _, _)| p.name.as_str()),
                    c.movement
                ));
            } else {
                self.place_animated(base, &label, &file, c, flags.as_deref(), character.clone());
            }
        }
        if let (false, Some(l)) = (unused, self.located.get_mut(&key)) {
            l.drawn = Drawn::Model(self.placed.len() - 1);
        }
    }

    /// The hand weapons' movement sets Connor switches to when one is
    /// ready (M5 5c fix, **stand-in**: `fighting.md` rule 39 and
    /// `inventory.md` rule 9 say the weapon is readied, not what it plays;
    /// the user saw the fists-up stance, and `confists.anm` holds a whole
    /// set: Q138): for each `ShortAnimList` entry whose weapon is in the
    /// world or named in a world script (`Fists` always), its file's
    /// sections, list name and file.
    /// The weapons left out: their item type (lower case) and list file
    /// (M6 6c-2: loaded when given).
    #[allow(clippy::type_complexity)]
    fn weapon_sets(&mut self) -> (Vec<(Vec<kq8_data::kq_text::Section>, String, Option<String>)>, Vec<(String, String)>) {
        let Some(f) = &self.connor_fight else { return (Vec::new(), Vec::new()) };
        let mut late = Vec::new();
        let kinds: Vec<String> = self.items.objects.iter().map(|o| o.kind.to_ascii_lowercase()).collect();
        // ranged-weapons.md rule 10 (M5 5f-4): the ranged weapons' lists
        // too, for those this world's object files name (a monster's drop:
        // `sprgnbow`'s Small Crossbow in `MONSTERS.KQ`); `NoRanged` is his
        // own list.
        let mut kq_text = String::new();
        for (_, _, bytes) in self.world.entries_ending(".kq") {
            if let Ok(b) = bytes {
                kq_text.push_str(&String::from_utf8_lossy(&b).to_ascii_lowercase());
            }
        }
        let mut sets = Vec::new();
        let all: Vec<(String, String, bool)> = f.third_person.hand.iter().map(|(w, a)| (w.clone(), a.clone(), false)).chain(f.third_person.ranged.iter().map(|(w, a)| (w.clone(), a.clone(), true))).collect();
        for (weapon, file, ranged) in all {
            if ranged && weapon.eq_ignore_ascii_case("NoRanged") {
                continue;
            }
            let kind = format!("{}{weapon}", kq8_data::items::PREFIX).to_ascii_lowercase();
            // Also a weapon a world script names (made or given after
            // Connor is loaded: `WorldInv.cs`'s dagger and small axe; the
            // user's check, 5d fix 9).
            let w = weapon.to_ascii_lowercase();
            let named = self.all_scripts.iter().find(|(_, t)| t.to_ascii_lowercase().contains(&w)).map(|(n, _)| n.clone());
            let in_files = ranged && kq_text.contains(&kind);
            if !weapon.eq_ignore_ascii_case("Fists") && !kinds.contains(&kind) && named.is_none() && !in_files {
                late.push((kind, file));
                continue;
            }
            if let Some(n) = &named {
                self.log.summary(format!("connor: weapon set {file} ({weapon}): named in {n}"));
            }
            let sections = read_set(self.game, self.world, &file);
            match sections.first().map(|s| s.name.clone()) {
                Some(name) => sets.push((sections, name, Some(file))),
                None => self.log.summary(format!("connor: weapon set {file} ({weapon}): not found")),
            }
        }
        (sets, late)
    }

    /// The movements Connor's Special state can play (M3 step 3i-7,
    /// `anim-scripts.md` rule 16), found in the world's scripts
    /// (`KQMonster::setState Connor special <list>`): his own beyond
    /// [`CONNOR_MOVEMENTS`] from `Conner.anm`, and those of the lists named
    /// by `AnimList=` (read from the world's archives, else `GAME/Kq`),
    /// loaded as `<list>/<movement>`. Their transitions are not used
    /// (logged); their cues are.
    fn special_movements(
        &mut self,
        anm: &[kq8_data::kq_text::Section],
        list: &str,
        palette: &PaletteColors,
        assets: &mut ConnorAssets,
        index_of: &mut BTreeMap<String, usize>,
    ) {
        use kq8_data::kq_text;
        // What the scripts ask for: (list file or None, movement word).
        let mut wanted: std::collections::BTreeSet<(Option<String>, String)> = Default::default();
        if self.world.name.eq_ignore_ascii_case("DeadCity") {
            for m in ["onscale1", "onscale2", "offscale1", "offscale2"] {
                wanted.insert((Some("conscale.anm".into()), m.into()));
            }
            for m in ["dipShield", "dipLock"] {
                wanted.insert((Some("river.anm".into()), m.into()));
            }
        }
        if let Some(Ok((_, bytes))) = self.world.load("PRweeper.kq") {
            if let Some(drain) = kq_text::parse(&bytes).iter().find_map(kq8_data::characters::ProjectileKeys::from_section).and_then(|k| k.drain) {
                wanted.insert((None, drain.hurt_anim.to_ascii_lowercase()));
            }
        }
        let mut lines = 0;
        for (_, text) in &self.all_scripts {
            // A different callback (e.g. TalkComplete) can use the list
            // selected in Init. Prepare the possible lists for this script;
            // only the executed changeAnmFile selects one at runtime.
            let lists: std::collections::BTreeSet<_> = text.lines()
                .filter(|line| line.contains("kqmonster::changeanmfile"))
                .filter_map(|line| {
                let mut words = line.split('#').next()?.split_whitespace();
                if words.next()? != "kqmonster::changeanmfile" || words.next()? != "connor" {
                    return None;
                }
                let file = words.next()?;
                (file != "conner.anm" && file.ends_with(".anm")).then_some(file)
            }).collect();
            for line in text.lines().map(|l| l.split('#').next().unwrap_or("")) {
                let words: Vec<&str> = line.split_whitespace().collect();
                let Some(i) = words.windows(3).position(|w| w[0] == "kqmonster::setstate" && w[1] == "connor" && w[2] == "special") else { continue };
                lines += 1;
                let items = words[i + 3..].join(",").replace('\'', "");
                let record = std::cell::RefCell::new(Vec::new());
                let resolve = |l: Option<&str>, w: &str| -> Option<&'static str> {
                    if l.is_none() && !lists.is_empty() {
                        for file in &lists {
                            record.borrow_mut().push((Some((*file).to_string()), w.to_string()));
                        }
                        // Keep a base-list alternative only if it exists.
                        // Scene-only movements are absent from Conner.anm.
                        if !anm.first().is_some_and(|base| base.entries.iter()
                            .any(|(_, name)| name.eq_ignore_ascii_case(w))) {
                            return Some("");
                        }
                    }
                    record.borrow_mut().push((l.map(str::to_string), w.to_string()));
                    Some("")
                };
                kq8_core::connor::special_steps(&items, &resolve);
                wanted.extend(record.into_inner());
            }
        }
        // A scripted movement that is not in Conner.anm at all belongs to
        // the weapon he holds then (Swamp's Henchman: `special kill2`, which
        // only five hand weapons' lists have; Conner.anm has no such name).
        // Which weapon that will be is not known here: load each one's own.
        if let Some(f) = &self.connor_fight {
            let in_list = |sections: &[kq_text::Section], word: &str| sections.first().is_some_and(|s| s.entries.iter()
                .any(|(key, name)| key.to_ascii_lowercase().starts_with("movement") && name.trim().eq_ignore_ascii_case(word)));
            let words: Vec<String> = wanted.iter().filter(|(file, word)| file.is_none() && !in_list(anm, word)).map(|(_, word)| word.clone()).collect();
            if !words.is_empty() {
                for (_, file) in &f.third_person.hand {
                    let sections = read_set(self.game, self.world, file);
                    for word in words.iter().filter(|word| in_list(&sections, word)) {
                        wanted.insert((Some(file.clone()), word.clone()));
                    }
                }
            }
        }
        // pushing.md rule 11g (Q173): a `KQPaddleObject` (Dead City's
        // `paddle2`, loaded by a script) plays these itself; no script
        // line names them.
        let paddle = self.load_targets.iter().any(|f| {
            self.world.load(f).and_then(Result::ok).is_some_and(|(_, bytes)| {
                kq_text::parse(&bytes).first().and_then(|s| s.get("classType")).is_some_and(|c| c.trim().eq_ignore_ascii_case(kq8_core::active::PADDLE_CLASS))
            })
        });
        if paddle {
            for m in ["pushccw", "pushcw", "pushoff", "pushoff2"] {
                wanted.insert((Some("padpush.anm".to_string()), m.to_string()));
            }
        }
        // Q228: Hall of Order pushes are handled by KQPushTile itself,
        // so no installed script names Connor's four push movements.
        if self.world.name.eq_ignore_ascii_case("Temple3") {
            for m in ["tempush", "trypush", "tempushf", "trypushf"] {
                wanted.insert((Some("tempush.anm".to_string()), m.to_string()));
            }
        }
        // fighting.md rules 39-40 (M5 5c-5): the swings of each hand
        // weapon's list (Connor.kq's ShortAnimList); **stand-in**: only
        // these come from the weapon's list, the rest stays Conner.anm.
        if let Some(f) = &self.connor_fight {
            // 5d fix 10 (the user's check: the dagger's draw and sheath were
            // cut short): drawing starts with his own `away` (the hand to
            // the holster) and putting away ends with his own `out`, from
            // Conner.anm, in every world, not only where a script names them
            // (Swamp's sword and hammer had neither: the user's check).
            for m in ["away", "out", "throw"] {
                wanted.insert((None, m.to_string()));
            }
            for (_, file) in &f.third_person.hand {
                for m in kq8_core::fight::SWINGS {
                    wanted.insert((Some(file.clone()), m.to_string()));
                }
                // The swap (ranged-weapons.md rule 6, M5 5f-3); `away`
                // before a conversation (conversation.md rule 7).
                for m in ["draw", "undraw", "away", "away2", "out"] {
                    wanted.insert((Some(file.clone()), m.to_string()));
                }
            }
            // ranged-weapons.md rules 6, 20 (M5 5f-4): the ranged lists'
            // swap and shot.
            for (w, file) in &f.third_person.ranged {
                if w.eq_ignore_ascii_case("NoRanged") {
                    continue;
                }
                for m in ["attack", "away", "away2", "out"] {
                    wanted.insert((Some(file.clone()), m.to_string()));
                }
                // azriel-hammer.md rules 1, 3 (M6 6b-3): the throw's wait
                // and catch.
                if w.eq_ignore_ascii_case("AzrielHammer") {
                    for m in ["wait", "catch"] {
                        wanted.insert((Some(file.clone()), m.to_string()));
                    }
                }
            }
        }
        // M6 6e-7: the portals' own lists (world-change.md rules 4, 20.3).
        for (file, anim) in &self.portal_movements {
            if !file.eq_ignore_ascii_case("conner.anm") {
                wanted.insert((Some(file.clone()), anim.clone()));
            }
        }
        // ropeandhook.md rule 13 (M6 6a-3): the rope list, in worlds whose
        // scripts have rope places.
        if self.all_scripts.iter().any(|(_, t)| t.to_ascii_lowercase().contains("kqconner::setrope")) {
            for m in kq8_core::rope::ROPE_MOVEMENTS {
                wanted.insert((Some(kq8_core::rope::ROPE_LIST.to_string()), m.to_string()));
            }
        }
        let mut loaded = Vec::new();
        let mut problems = Vec::new();
        let mut files: BTreeMap<String, Option<Vec<kq_text::Section>>> = BTreeMap::new();
        for (file, word) in wanted {
            let (sections, list_name, loaded_name) = match &file {
                None => {
                    if CONNOR_MOVEMENTS.iter().any(|m| m.eq_ignore_ascii_case(&word)) {
                        continue;
                    }
                    (anm.to_vec(), list.to_string(), None)
                }
                Some(f) => {
                    let sections = files.entry(f.clone()).or_insert_with(|| {
                        let bytes = match self.world.load(f) {
                            Some(Ok((_, b))) => Some(b),
                            _ => self.game.find(&format!("GAME/Kq/{f}")).and_then(|p| std::fs::read(p).ok()),
                        };
                        bytes.map(|b| kq_text::parse(&b))
                    });
                    let Some(sections) = sections.clone() else {
                        problems.push(format!("{f}: not found"));
                        continue;
                    };
                    let Some(name) = sections.first().map(|s| s.name.clone()) else {
                        problems.push(format!("{f}: no section"));
                        continue;
                    };
                    (sections, name, Some(f.clone()))
                }
            };
            let mut with_ask = sections;
            with_ask.extend(kq_text::parse(format!("[ConnorAsks]\nanimLoops={list_name}\ncurrAnimName={word}\n").as_bytes()));
            let c = match kq8_data::objects::current_loop(&with_ask, with_ask.last().unwrap()) {
                Ok(Some(c)) if !c.fell_back => c,
                _ => {
                    problems.push(format!("{}: no movement {word}", file.as_deref().unwrap_or("Conner.anm")));
                    continue;
                }
            };
            // The movement's name as its list spells it.
            let spelled = with_ask
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case(&list_name))
                .and_then(|s| s.get(&format!("Movement{}", c.movement)))
                .unwrap_or(&word)
                .to_string();
            let name = match &loaded_name {
                Some(f) => kq8_core::connor::special_movement_name(f, &spelled),
                None => spelled,
            };
            if assets.movements.iter().any(|m| m.name.eq_ignore_ascii_case(&name)) {
                continue;
            }
            let key = format!("{}|{}", c.shape.to_ascii_lowercase(), c.sequence.to_ascii_lowercase());
            let animation = match index_of.get(&key) {
                Some(&i) => i,
                None => {
                    self.log.quiet = true;
                    let a = load_animation(self.game, self.world, &c.shape, &c.sequence, palette, self.log);
                    self.log.quiet = false;
                    match a {
                        Ok(a) => {
                            assets.animations.push(a);
                            index_of.insert(key, assets.animations.len() - 1);
                            assets.animations.len() - 1
                        }
                        Err(e) => {
                            problems.push(format!("{name}: {} {}: {e}", c.shape, c.sequence));
                            continue;
                        }
                    }
                }
            };
            if !c.transitions.is_empty() {
                self.log.detail(format!("connor: special {name}: {} transition(s) not used", c.transitions.len()));
            }
            let a = &assets.animations[animation];
            self.log.detail(format!(
                "connor: special {name}: loop={} {} start {} speed {} repeat {} cut short {}: {} frames, {:.4} s, steps ({:.1}, {:.1}, {:.1}), cues {:?}",
                c.shape, c.sequence, c.start, c.speed, c.repeat, c.unknown != 0, a.frame_count, a.duration, a.step_sum[0], a.step_sum[1], a.step_sum[2], c.cues
            ));
            assets.movements.push(ConnorMovement {
                name: kq8_core::connor::intern(&name),
                first_person: false,
                animation,
                speed: c.speed,
                start: c.start,
                repeat: c.repeat,
                cut_short: c.unknown != 0,
                transitions: Vec::new(),
                cues: c.cues.clone(),
            });
            loaded.push(name);
        }
        self.log.summary(format!(
            "connor: special state (anim-scripts.md rule 16): {lines} setState lines in the scripts; {} movements loaded {loaded:?}; problems {problems:?}",
            loaded.len()
        ));
    }

    /// A door (M3 step 3a; docs/behaviour/doors.md): every movement with
    /// its cues and all frames of its shape (with their frame steps, which
    /// turn the door), and the keys clicking needs. Drawn and moved by
    /// `door_view.rs`, not as a still copy.
    fn place_door(&mut self, label: &str, file: &[kq8_data::kq_text::Section], p: kq8_data::objects::Placement, kind: Mover) {
        let s = &file[0];
        let movements = match kq8_data::objects::movement_loops(file, s) {
            Ok(Some(m)) => m,
            Ok(None) => return,
            Err(e) => {
                self.log.summary(format!("door {label}[{}]: movements could not be read: {e}; not placed", p.name));
                return;
            }
        };
        let current = kq8_data::objects::current_loop(file, s).ok().flatten().map_or(0, |c| c.movement);
        let (game, world) = (self.game, self.world);
        let palette_name = self.palette_name.clone();
        let log = &mut *self.log;
        let palette = self.object_palette.get_or_insert_with(|| {
            log.quiet = true;
            let r = load_palette(world, Some(&palette_name), game, log);
            log.quiet = false;
            r
        });
        let palette = match palette {
            Ok(pal) => pal.clone(),
            Err(e) => {
                let e = e.clone();
                self.log.summary(format!("door {label}[{}]: palette: {e}; not placed", p.name));
                return;
            }
        };
        let mut with_index = Vec::new();
        for (name, l) in movements {
            let key = format!("{}|{}", l.shape.to_ascii_lowercase(), l.sequence.to_ascii_lowercase());
            let index = match self.door_animation_index.get(&key) {
                Some(&i) => i,
                None => {
                    self.log.quiet = true;
                    let a = load_animation(game, world, &l.shape, &l.sequence, &palette, self.log);
                    self.log.quiet = false;
                    match a {
                        Ok(a) => {
                            self.door_animations.push(a);
                            self.door_animation_index.insert(key, self.door_animations.len() - 1);
                            self.door_animations.len() - 1
                        }
                        Err(e) => {
                            self.log.summary(format!("door {label}[{}]: movement {name}: {e}; door not placed", p.name));
                            return;
                        }
                    }
                }
            };
            for problem in l.cue_problems.iter().chain(&l.transition_problems) {
                self.log.detail(format!("door [{}]: {problem}", p.name));
            }
            with_index.push((name, l, index));
        }
        let actor_kind = match kind {
            Mover::Door => crate::actor_recipes::AnimatedActorKind::Door,
            Mover::Chest => crate::actor_recipes::AnimatedActorKind::Chest,
            Mover::Object => crate::actor_recipes::AnimatedActorKind::ScriptedObject,
        };
        let (door, problems) = crate::actor_recipes::animated_actor_fields(s, p, with_index, current, actor_kind);
        for problem in problems {
            if problem.starts_with("no invLoc") {
                self.log.summary(format!("chest [{}]: {problem}", door.placement.name));
            } else {
                self.log.summary(format!("door {label}[{}]: {problem}", door.placement.name));
            }
        }
        if let Some(v) = s.get("tooFar") {
            self.log.detail(format!("door [{}]: tooFar={v} not used (Q45 a)", door.placement.name));
        }
        let class = match kind {
            Mover::Door => "KQDoor (door, M3)",
            Mover::Chest => "KQChest (chest, M3)",
            Mover::Object => "KQAnimObject (scripted, clickable, M3 3e-5)",
        };
        *self.by_class.entry(class.into()).or_default() += 1;
        // So a later `move` reaches the door (F-1: newWorld.cs moves the
        // death halls' doors after loading them).
        if let Some(l) = self.located.get_mut(&door.placement.name.to_ascii_lowercase()) {
            l.drawn = Drawn::Door(self.doors.len());
        }
        self.doors.push(door);
    }

    /// An emitter (M3 step 3b-1; docs/behaviour/emitters.md): its keys and
    /// its particle model, loaded once like any object model.
    fn place_trap(&mut self, label: &str, s: &kq8_data::kq_text::Section, mut p: kq8_data::objects::Placement) {
        if p.position[2] == -1.0 {
            let [x, y, _] = p.position;
            match self.terrain.ground_at(kq8_data::terrain::Level::Floor, x, y) {
                Some(g) => {
                    self.log.detail(format!("trap [{}]: locZ -1 -> floor grid height {:.0}", p.name, g.height));
                    p.position[2] = g.height;
                }
                None => self.log.detail(format!("trap [{}]: locZ -1 outside the floor grid; kept as -1", p.name)),
            }
        }
        let (mask, problem) = collider_value(s, "colliderMask", 0);
        if let Some(problem) = problem {
            self.log.detail(format!("trap [{}]: {problem}", p.name));
        }
        let settings = crate::actor_recipes::trap_settings(s, &p, mask);
        let (trap_type, spirit) = (settings.trap_type, settings.spirit);
        self.log.detail(format!(
            "trap {label}[{}] at ({:.0}, {:.0}, {:.0}): box {:?}..{:?}, mask {mask:#x}, trapType {trap_type}, innerPercent {:?}, script {:?}, lookupCall {}",
            p.name, p.position[0], p.position[1], p.position[2], settings.min, settings.max, settings.inner_percent, settings.script, settings.lookup_call
        ));
        if let Some(spirit) = spirit {
            self.log.detail(format!("spirit trap {}: damage {}, spiritState {}, trapStatus {}; no drain during loading",p.name,spirit.damage,spirit.spirit_state,spirit.trap_status));
        }
        self.traps.push(settings);
        self.located.insert(p.name.to_ascii_lowercase(), Located { position: p.position, angles: p.angles, drawn: Drawn::Nothing });
        self.markers.push(Marker { name: p.name.clone(), class: if spirit.is_some() { kq8_core::spirit_trap::CLASS.into() } else { "KQTrap".into() }, position: p.position, anm: false });
        if let Some(l) = self.located.get_mut(&p.name.to_ascii_lowercase()) {
            l.drawn = Drawn::Marker(self.markers.len() - 1);
        }
        *self.by_class.entry(if spirit.is_some() { "KQSpiriTrap (spirit trap, M6)".into() } else { "KQTrap (trap, M3)".into() }).or_default() += 1;
    }

    /// A `KQAudibleObject` (M3 step 3h-3, sound.md rules 43-44): its sound
    /// keys, its position as written; `deltaX/Y/Z` are not used ("Do not
    /// reproduce" 7). A marker at its position (no model).
    fn place_audible(&mut self, label: &str, s: &kq8_data::kq_text::Section, p: kq8_data::objects::Placement) {
        let num = |key: &str| s.get(key).and_then(|v| v.split_whitespace().next()?.parse::<f32>().ok());
        let file = s.get("soundFileName").map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let Some(file) = file else {
            self.log.summary(format!("sound object {label}[{}]: no soundFileName; left out", p.name));
            return;
        };
        let placed = num("isSound3D").is_some_and(|v| v != 0.0);
        let (min, max) = (num("minDistance").unwrap_or(0.0), num("maxDistance").unwrap_or(0.0));
        self.log.summary(format!(
            "sound object {label}[{}] at ({:.0}, {:.0}, {:.0}): {file}, {}, min {min:.0} max {max:.0}",
            p.name,
            p.position[0],
            p.position[1],
            p.position[2],
            if placed { "placed (isSound3D=1)" } else { "plain (isSound3D=0)" }
        ));
        self.audibles.push(kq8_core::sound::Audible::new(&p.name, &file, placed, min, max, p.position));
        self.located.insert(p.name.to_ascii_lowercase(), Located { position: p.position, angles: [0.0; 3], drawn: Drawn::Nothing });
        self.markers.push(Marker { name: p.name.clone(), class: "KQAudibleObject".into(), position: p.position, anm: false });
        if let Some(l) = self.located.get_mut(&p.name.to_ascii_lowercase()) {
            l.drawn = Drawn::Marker(self.markers.len() - 1);
        }
        *self.by_class.entry("KQAudibleObject (sound object, M3 3h-3)".into()).or_default() += 1;
    }

    /// The music object (M3 step 3h-5, sound.md rule 57): `nMusic` tunes
    /// `music0` .. `music<n-1>`, bottom first. A marker at its position.
    fn place_music(&mut self, label: &str, s: &kq8_data::kq_text::Section, p: kq8_data::objects::Placement) {
        let n = s.get("nMusic").and_then(|v| v.split_whitespace().next()?.parse::<usize>().ok()).unwrap_or(0);
        let mut names = Vec::new();
        for i in 0..n {
            match s.get(&format!("music{i}")).map(str::trim).filter(|v| !v.is_empty()) {
                Some(v) => names.push(v.to_string()),
                None => self.log.summary(format!("music object {label}[{}]: no music{i}; left out", p.name)),
            }
        }
        self.log.summary(format!("music object {label}[{}]: nMusic={n}, tunes bottom first [{}]", p.name, names.join(", ")));
        if let Some(old) = &self.music {
            self.log.summary(format!("  NOTE a second music object; it replaces [{}]", old.object));
        }
        self.music = Some(kq8_core::music::Music::new(&p.name, &names));
        self.located.insert(p.name.to_ascii_lowercase(), Located { position: p.position, angles: [0.0; 3], drawn: Drawn::Nothing });
        self.markers.push(Marker { name: p.name.clone(), class: "KQMusic".into(), position: p.position, anm: false });
        if let Some(l) = self.located.get_mut(&p.name.to_ascii_lowercase()) {
            l.drawn = Drawn::Marker(self.markers.len() - 1);
        }
        *self.by_class.entry("KQMusic (music, M3 3h-5)".into()).or_default() += 1;
    }

    /// A `KQPointLight` (object-lighting.md rules 24, 25): kept by name with
    /// its light; a marker at the light's position (no model).
    fn place_point_light(&mut self, label: &str, s: &kq8_data::kq_text::Section, p: kq8_data::objects::Placement) {
        let mut lights = kq8_data::lights::Lights::default();
        lights.add_sections(label, std::slice::from_ref(s));
        for problem in &lights.problems {
            self.log.summary(format!("point light {label}[{}]: {problem}", p.name));
        }
        let Some(light) = lights.points.first().copied() else {
            self.log.summary(format!("point light {label}[{}]: not a point light (tsLightType not 2?); left out", p.name));
            return;
        };
        self.log.summary(format!(
            "point light {label}[{}] at ({:.0}, {:.0}, {:.0}), colour ({:.2}, {:.2}, {:.2}), Begin {:.0}, End {:.0}",
            p.name, light.position[0], light.position[1], light.position[2], light.colour[0], light.colour[1], light.colour[2], light.begin, light.end
        ));
        self.point_lights.push((p.name.clone(), light));
        self.located.insert(p.name.to_ascii_lowercase(), Located { position: light.position, angles: [0.0; 3], drawn: Drawn::Nothing });
        self.markers.push(Marker { name: p.name.clone(), class: "KQPointLight".into(), position: light.position, anm: false });
        if let Some(l) = self.located.get_mut(&p.name.to_ascii_lowercase()) {
            l.drawn = Drawn::Marker(self.markers.len() - 1);
        }
        *self.by_class.entry("KQPointLight (point light, M1 7c)".into()).or_default() += 1;
    }

    fn place_emitter(
        &mut self,
        label: &str,
        s: &kq8_data::kq_text::Section,
        p: &kq8_data::objects::Placement,
        load: &kq8_data::world_script::LoadKq,
    ) {
        let settings = kq8_data::effects::EmitterSettings::from_section(s);
        for problem in &settings.problems {
            self.log.summary(format!("emitter {label}[{}]: {problem}", p.name));
        }
        let written = kq8_data::objects::Placement::from_load(s, load).position;
        let shape = settings.shape.clone().and_then(|shape| {
            let key = shape.to_ascii_lowercase();
            match self.index_of.get(&key) {
                Some(slot) => *slot,
                None => {
                    let slot = self.load_shape(&shape, None, None, None);
                    self.index_of.insert(key, slot);
                    if slot.is_none() {
                        self.log.summary(format!("emitter {label}[{}]: particle model {shape} could not be loaded", p.name));
                    }
                    slot
                }
            }
        });
        self.emitters.push(EmitterAssets {
            name: p.name.clone(),
            file: load.file.clone(),
            start_on_attack: false,
            start_on_projectile: false,
            start_on_load: false,
            written,
            position: p.position,
            angles: p.angles,
            settings,
            translucency: p.translucency,
            haze: (p.haze_solid, p.haze_multiplier),
            too_far: p.too_far,
            groups: [p.groups_always, p.groups_near, p.groups_far],
            shape,
            ground: [kq8_data::terrain::Level::Floor, kq8_data::terrain::Level::Surface]
                .map(|level| self.terrain.ground_at(level, p.position[0], p.position[1]).map(|g| g.height)),
        });
    }

    /// A movement's frames, loaded once per (model, loop, skin): its index
    /// in `object_animations`, `None` if it can't be loaded.
    fn movement_animation(&mut self, label: &str, name: &str, l: &kq8_data::objects::CurrentLoop, skin: Option<&(String, String)>) -> Option<usize> {
        self.shape_animation(label, name, &l.shape, &l.sequence, skin)
    }

    fn shape_animation(&mut self, label: &str, name: &str, shape: &str, sequence: &str, skin: Option<&(String, String)>) -> Option<usize> {
        let mut key = format!("{}|{}", shape.to_ascii_lowercase(), sequence.to_ascii_lowercase());
        if let Some((a, b)) = skin {
            key = format!("{key}|{}>{}", a.to_ascii_lowercase(), b.to_ascii_lowercase());
        }
        if let Some(i) = self.object_animation_index.get(&key) {
            return *i;
        }
        let loaded = self.object_palette().and_then(|palette| {
            self.log.quiet = true;
            let a = load_animation_skinned(self.game, self.world, shape, sequence, &palette, skin, self.log);
            self.log.quiet = false;
            a
        });
        let i = match loaded {
            Ok(a) => {
                self.object_animations.push(a);
                Some(self.object_animations.len() - 1)
            }
            Err(e) => {
                self.log.summary(format!("animated {label}: movement {name}: {shape} {sequence}: {e}; drawn still"));
                None
            }
        };
        self.object_animation_index.insert(key, i);
        i
    }

    /// The object palette, loaded once.
    /// Batch 2 D-6 (`characters.md` rule 4a): the `newBmp` of every
    /// `KQObject::changeBmp <obj> <old> <new>` line in the world's scripts,
    /// read now so the swap can be drawn while playing.
    fn swap_looks(&mut self) -> Vec<(String, Look)> {
        let mut names: std::collections::BTreeSet<String> = self
            .all_scripts
            .iter()
            .flat_map(|(_, t)| t.lines())
            .filter_map(|l| {
                let w: Vec<&str> = l.split('#').next().unwrap_or("").split_whitespace().collect();
                (w.len() == 4 && w[0] == "kqobject::changebmp").then(|| w[3].to_string())
            })
            .collect();
        names.extend(self.animated.iter().filter_map(|a| a.character.as_ref()?.skin.as_ref()).flat_map(|(from, to)| [from.to_ascii_lowercase(), to.to_ascii_lowercase()]));
        names.extend(self.saved_corpse_skins.iter().flat_map(|(from, to)| [from.to_ascii_lowercase(), to.to_ascii_lowercase()]));
        if !self.swamp_tiles.is_empty() {names.extend(kq8_core::tile_objects::REVEAL_BITMAPS.map(|s|s.to_ascii_lowercase()));}
        if !self.lava_tiles.is_empty() {names.extend(kq8_core::secondary_tiles::LAVA_BITMAPS.map(str::to_string));}
        let Ok(palette) = self.object_palette() else { return Vec::new() };
        self.log.quiet = true;
        let looks: Vec<(String, Look)> = names.iter().map(|n| (n.clone(), load_texture(self.world, self.game, n, &palette, self.log))).collect();
        self.log.quiet = false;
        let read = looks.iter().filter(|(_, l)| matches!(l, Look::Texture { .. })).count();
        self.log.summary(format!("bitmap replacements: {} script, class or authored skin picture(s), {read} read: {:?} (characters.md rules 4, 4a)", names.len(), names));
        looks
    }

    fn object_palette(&mut self) -> Result<PaletteColors, String> {
        let (game, world) = (self.game, self.world);
        let palette_name = self.palette_name.clone();
        let log = &mut *self.log;
        let palette = self.object_palette.get_or_insert_with(|| {
            log.quiet = true;
            let r = load_palette(world, Some(&palette_name), game, log);
            log.quiet = false;
            r
        });
        palette.clone()
    }

    /// The object just placed plays its movement (M3 step 3c): its loop's
    /// frames, loaded once per (model, loop).
    /// An animated object for `anim_view` and the script rules (3c, 3i-4):
    /// every movement's frames. If one can't be loaded the object is drawn
    /// still (as before for its current movement).
    fn place_animated(
        &mut self,
        source_file: &str,
        label: &str,
        file: &[kq8_data::kq_text::Section],
        c: &kq8_data::objects::CurrentLoop,
        flags: Option<&str>,
        character: Option<CharacterAssets>,
    ) {
        let s = &file[0];
        // The Hall of Order boxes share one shape, but each .kq file
        // assigns its own Mask fragment through originalBmp/alternateBmp.
        // Give those movements separate cached frames, like character skins.
        let skin = character.as_ref().and_then(|c| c.skin.clone()).or_else(|| {
            s.get("classType")
                .filter(|class| class.trim().eq_ignore_ascii_case("KQPushTile"))?;
            let picture = |key| s.get(key)
                .and_then(|value| value.split_whitespace().next())
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            picture("originalBmp").zip(picture("alternateBmp"))
        });
        if let Some((from, to)) = &skin {
            if character.is_none() {
                self.log.summary(format!("animated {label}: authored picture {from} -> {to}"));
            }
        }
        // Its mouth textures (rule 25).
        let mut lip_looks = Vec::new();
        if let Some(lips) = character.as_ref().and_then(|c| c.lips.clone()) {
            if let Ok(palette) = self.object_palette() {
                self.log.quiet = true;
                lip_looks = lips.shapes.iter().map(|n| n.as_ref().map(|n| load_texture(self.world, self.game, n, &palette, self.log))).collect();
                self.log.quiet = false;
            }
        }
        let listed = match kq8_data::objects::movement_loops(file, s) {
            Ok(Some(m)) => m,
            Ok(None) => return,
            Err(e) => {
                self.log.summary(format!("animated {label}: movements could not be read: {e}; drawn still"));
                return;
            }
        };
        let mut movements = Vec::with_capacity(listed.len());
        for (name, l) in listed {
            let Some(index) = self.movement_animation(label, &name, &l, skin.as_ref()) else { return };
            for problem in l.cue_problems.iter().chain(&l.transition_problems) {
                self.log.detail(format!("animated {label}: {problem}"));
            }
            if !l.transitions.is_empty() {
                // anim-scripts.md rule 4.2: no placed object has any (data);
                // characters play them (characters.md rule 20, M4 4d-11).
                let who = if character.is_some() { "a character's: played (characters.md rule 20)" } else { "on an object: played as for characters (anim-scripts.md rule 4.2 says none exist)" };
                self.log.summary(format!("animated {label}: movement {name} has transitions, {who}: {:?}", l.transitions.iter().map(|t| format!("{} -> {} via {} from {}", name, t.to, t.via, t.from)).collect::<Vec<_>>()));
            }
            movements.push((name, l, index));
        }
        // character-movement.md rules 15, 18 (M5 5a-6): the idle list's
        // fidgets, as `idle:<name>` after its own movements.
        if let Some(idle) = character.as_ref().and_then(|c| c.keys.idle_anim_file.clone()) {
            match self.read_anm(&idle) {
                Ok(list) => {
                    let file = kq8_data::kq_text::parse(&list.bytes);
                    let head = kq8_data::kq_text::Section { name: "idle".into(), entries: vec![("animLoops".to_string(), list.list.name.clone())] };
                    match kq8_data::objects::movement_loops(&file, &head) {
                        Ok(Some(listed)) => {
                            let mut names = Vec::new();
                            for (name, l) in listed {
                                if let Some(index) = self.movement_animation(label, &name, &l, skin.as_ref()) {
                                    names.push(name.clone());
                                    movements.push((format!("{}{name}", kq8_core::character_ai::IDLE_PREFIX), l, index));
                                }
                            }
                            self.character_lines.push(format!("{label}: idleAnimFile {idle}: fidgets {names:?} (character-movement.md rule 15)"));
                        }
                        Ok(None) => self.character_lines.push(format!("{label}: idleAnimFile {idle}: no movements")),
                        Err(e) => self.character_lines.push(format!("{label}: idleAnimFile {idle}: {e}")),
                    }
                }
                Err(e) => self.character_lines.push(format!("{label}: idleAnimFile {idle}: {e}; no fidgets")),
            }
        }
        // `flags` bit 8 (objects.md rule 4); a value that is not a whole
        // number counts as no flags.
        let flag_bits = flags.and_then(|f| f.trim().parse::<i64>().ok()).unwrap_or(0) as u32;
        let text = |k: &str| s.get(k).map(|v| v.split(|c: char| c.is_whitespace() || c == '#').next().unwrap_or("").to_string()).filter(|v| !v.is_empty());
        let name_key = |k: &str| s.get(k).map(|v| v.trim().to_string());
        let mut alternate_lists = BTreeMap::new();
        if let Some(ch) = &character {
            let actor = &self.placed.last().unwrap().0.name;
            let own_script = text("script");
            let files: std::collections::BTreeSet<_> = self.change_lists.iter()
                .filter(|(script, who, _)| who.eq_ignore_ascii_case(actor) || (who == "$1" && own_script.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(script))))
                .map(|(_, _, file)| file.clone()).collect();
            for file in files {
                if ch.keys.anim_file.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(&file)) { continue; }
                let list = self.read_anm(&file).map(|anm| anm.list.movements);
                match list {
                    Ok(list) => {
                        let clips: Option<Vec<_>> = list.into_iter().map(|(name, l)| {
                            let index = self.movement_animation(label, &name, &l, skin.as_ref())?;
                            Some((name, l, index))
                        }).collect();
                        if let Some(clips) = clips.filter(|v| !v.is_empty()) { alternate_lists.insert(file, clips); }
                    }
                    Err(e) => self.log.summary(format!("{label}: changeAnmFile {file}: {e}")),
                }
            }
        }
        self.animated.push(AnimatedAssets {
            source_file: source_file.to_ascii_lowercase(),
            placed: self.placed.len() - 1,
            movements,
            alternate_lists,
            current: c.movement,
            anim_names: (name_key("currAnimName"), name_key("nextAnimName")),
            anim_pos: s.number("animPos").and_then(Result::ok).map(|v| v as f32),
            random: flag_bits & kq8_core::anim::RANDOM_START != 0,
            script: text("script"),
            once: s.get("classType").is_some_and(|c| c.trim().eq_ignore_ascii_case("KQAnimOnce")),
            lip_looks,
            character,
        });
    }

    /// A character's `.anm` list (characters.md rule 6): the world's
    /// archives, else `GAME/Kq` (the search order 3i-7 uses for
    /// `AnimList=` files).
    fn read_anm(&mut self, name: &str) -> Result<LoadedAnm, String> {
        let bytes = match self.world.load(name) {
            Some(r) => r.map(|(_, b)| b)?,
            None => {
                let path = self.game.find(&format!("GAME/Kq/{name}")).ok_or("not found in the world or GAME/Kq")?;
                std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?
            }
        };
        let list = kq8_data::characters::AnimList::parse(&bytes)?;
        Ok(LoadedAnm { list, bytes })
    }

    /// `loadKQ monsters.kq` (characters.md rules 3, 4): each line's type
    /// (`GAME/Kq/Monstats.mtl`) names a file of the world, read as if
    /// loaded by `loadKQ`, then renamed and placed by the line. An unknown
    /// type makes nothing.
    fn place_monster_list(&mut self, label: &str, file: &[kq8_data::kq_text::Section], load: &kq8_data::world_script::LoadKq, vars: &kq8_data::world_script::Vars) {
        use kq8_data::characters::{MonsterList, MonsterTypes};
        let (list, problems) = MonsterList::from_section(&file[0]);
        for p in &problems {
            self.log.summary(format!("characters: {label}: {p}"));
        }
        if self.monster_types.is_none() {
            let types = match self.game.find("GAME/Kq/Monstats.mtl").map(std::fs::read) {
                Some(Ok(bytes)) => {
                    let (t, problems) = MonsterTypes::parse(&bytes);
                    for p in &problems {
                        self.log.summary(format!("characters: Monstats.mtl: {p}"));
                    }
                    t
                }
                _ => {
                    self.log.summary("characters: GAME/Kq/Monstats.mtl could not be read: no monster-list character is made");
                    MonsterTypes::default()
                }
            };
            self.monster_types = Some(types);
        }
        let mut made = 0;
        for line in list.lines {
            let found = self.monster_types.as_ref().and_then(|t| t.find(&line.type_name)).map(|(t, folded)| (t.clone(), folded));
            let Some((kind, folded)) = found else {
                self.character_lines.push(format!("{label} {} {}: KQMonster::add - Monster type undefined ('{}'): nothing made", line.key, line.name, line.type_name));
                continue;
            };
            let bytes = match self.world.load(&kind.file) {
                Some(Ok(x)) => x,
                _ => {
                    self.character_lines.push(format!("{label} {} {}: type {} file {} not in the world: nothing made", line.key, line.name, kind.name, kind.file));
                    continue;
                }
            };
            self.list_files.insert(kind.file.to_ascii_lowercase());
            // The same type can be named by a later KQMonster::add command.
            // Its placed instance already supplies the model and movement
            // recipe, even when no authored script mentions that type.
            self.monster_add_targets.insert(kind.file.to_ascii_lowercase());
            let from = format!("{label} {} (type {}{}, file {})", line.key, kind.name, if folded { ", matched ignoring capitals" } else { "" }, kind.file);
            let sub = kq8_data::world_script::LoadKq {
                file: kind.file.clone(),
                name: kq8_data::world_script::LoadName::Keep,
                position: None,
                angles: None,
                ignored_numbers: 0,
                from: from.clone(),
                line: load.line,
                inside_if: load.inside_if,
            };
            self.pending_line = Some(PendingLine {
                wander: line.movement.or(kind.movement.clone()),
                birth_delay: line.birth_delay.or(kind.birth_delay),
                type_name: kind.name.clone(),
                kind: kind.clone(),
                line,
                from,
            });
            self.place(&sub, Some(bytes), false, vars);
            self.pending_line = None;
            made += 1;
        }
        self.log.summary(format!("characters: {label}: {made} of {:?} monster-list lines placed (characters.md rule 4)", list.declared));
    }

    fn skipped_map(&mut self, unused: bool) -> &mut BTreeMap<String, usize> {
        if unused { &mut self.unused_skipped } else { &mut self.skipped }
    }

    /// Loads a model or building once; `None` if it fails.
    fn load_shape(&mut self, shape: &str, material_list: Option<&str>, start: StartAt, alternate: Option<&str>) -> Option<usize> {
        // Per-model lines go to the file only.
        self.log.quiet = true;
        let r = if shape.to_ascii_lowercase().ends_with(".dig") {
            let (world, game) = (self.world, self.game);
            let log = &mut *self.log;
            let palette = self.interior_palette.get_or_insert_with(|| {
                let name = world_palette_name(world, "interiorPalette").unwrap_or_else(|| format!("{}.ppl", world.name));
                log.summary(format!("buildings: palette {name} (KQWorld::interiorPalette)"));
                load_palette(world, Some(&name), game, log)
            });
            match palette {
                Ok(pal) => load_building(game, world, shape, material_list.unwrap_or_default(), pal, log, alternate),
                Err(e) => Err(e.clone()),
            }
        } else {
            load_model(self.game, self.world, shape, Some(&self.palette_name), start, self.log)
        };
        self.log.quiet = false;
        match r {
            Ok(m) => {
                self.shapes.push((shape.to_string(), m));
                Some(self.shapes.len() - 1)
            }
            Err(e) => {
                self.log.detail(format!("model {shape} failed: {e}"));
                None
            }
        }
    }

    /// Summary lines, then the result.
    /// Loads the model of every item type that can appear in this world:
    /// those the start-up scripts made, those the world's scripts make or
    /// throw (`KQMonster::inventory`, `give`, `KQObject::tossItems`) and
    /// those its chests hold (`invItemTypeName`). Returns `IDName` ->
    /// model, and the lines for `items.log`.
    fn item_models(&mut self, script: &kq8_data::world_script::ScriptRun) -> (BTreeMap<String, usize>, Vec<String>) {
        let mut named: Vec<String> = self.items.objects.iter().map(|o| o.kind.clone()).collect();
        // fighting.md rule 31 (M5 5c-8): what the fighters drop.
        named.extend(self.drop_kinds.iter().cloned());
        for (_, text) in &self.all_scripts {
            for line in text.lines() {
                let w: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
                // anim-scripts.md rule 16 (Q167; C-3): `Inv <item>` in a
                // Special list (`...,hdthree,inv,smcrossbow'`).
                let words: Vec<&str> = line.split('#').next().unwrap_or("").split([',', ' ', '\t', '\'', '"']).filter(|x| !x.is_empty()).collect();
                if w.first().is_some_and(|c| *c == "kqmonster::setstate") {
                    named.extend(words.windows(2).filter(|p| p[0] == "inv").map(|p| p[1].to_string()));
                }
                match w.first().copied() {
                    Some("kqmonster::inventory") => named.extend(w.get(2).map(|s| s.to_string())),
                    Some("give") => named.extend(w.get(1).map(|s| s.to_string())),
                    Some("kqobject::tossitems") => named.extend(w.get(3).into_iter().flat_map(|v| v.split(',')).map(str::to_string)),
                    _ => {}
                }
            }
        }
        for (_, _, bytes) in self.world.entries_ending(".kq") {
            let Ok(bytes) = bytes else { continue };
            for s in kq8_data::kq_text::parse(&bytes) {
                named.extend(s.get("invItemTypeName").map(str::to_string));
            }
        }
        // ranged-weapons.md rule 21 (M5 5f-4): the bolt files of the ranged
        // weapons that can appear here, and their shapes; also those of
        // every other ranged weapon whose file this world has, for a
        // console `give` (azriel-hammer.md rule 10: Daventry's
        // `prhammer.kq`; M6 6b-3).
        let mut ranged: Vec<(String, String)> = named
            .iter()
            .filter_map(|n| self.items.kind(n.strip_prefix("invitem_").unwrap_or(n)))
            .filter(|t| matches!(t.category.as_str(), "LongWeapon" | "Rock"))
            .filter_map(|t| Some((t.name.clone(), t.extra.clone()?)))
            .collect();
        for t in self.items.types.types.iter().filter(|t| matches!(t.category.as_str(), "LongWeapon" | "Rock")) {
            if let Some(file) = t.extra.clone().filter(|f| !ranged.iter().any(|(_, r)| r.eq_ignore_ascii_case(f)) && matches!(self.world.load(f), Some(Ok(_)))) {
                ranged.push((t.name.clone(), file));
            }
        }
        for (kind, file) in ranged {
            if let Some(shape) = self.load_projectile(&file, &format!("Connor's {kind}")) {
                self.load_corpse_shape(&shape, &kind);
            }
        }
        // potions.md rule 20 (M5 5g-4): the shield's orbits. The game tries
        // `orbit1.kq`, `orbit2.kq` and `orbit3.kq`; all three are in
        // `GAME/Kq` (the note said only the first exists: Q145), the same
        // shield 2.09 rad apart.
        for n in 1..=3 {
            let file = format!("orbit{n}.kq");
            let bytes = match self.world.load(&file) {
                Some(Ok((_, b))) => Some(b),
                _ => self.game.find(&format!("GAME/Kq/{file}")).and_then(|p| std::fs::read(p).ok()),
            };
            match bytes.and_then(|b| kq8_data::kq_text::parse(&b).first().and_then(kq8_data::characters::OrbitKeys::from_section)) {
                Some(k) => {
                    let slot = k.shape.clone().and_then(|s| {
                        self.load_corpse_shape(&s, &format!("orbit{n}"));
                        self.corpse_shapes.get(&s.to_ascii_lowercase()).copied()
                    });
                    self.item_lines.push(format!("{file}: shape {:?} (model slot {slot:?}), radius {}, start {:?}, step {:?} rad per update, z offset {}, translucency {} (potions.md rule 20)", k.shape, k.radius, k.start_angle, k.step_angle, k.z_offset, k.translucency));
                    self.orbit.push((k, slot));
                }
                None => self.item_lines.push(format!("{file} not found or not a KQOrbitObj: no orbit from it (potions.md rule 20)")),
            }
        }
        let mut shapes = BTreeMap::new();
        let mut failed = Vec::new();
        let mut unknown = std::collections::BTreeSet::new();
        for name in named {
            // The scripts' text was lower-cased (`all_scripts`), so the
            // exact `INVITEM_` of rule 2 is gone: strip it to look up.
            let name = name.strip_prefix("invitem_").map_or(name.clone(), str::to_string);
            let Some(t) = self.items.kind(&name).cloned() else {
                if !name.starts_with('$') {
                    unknown.insert(name);
                }
                continue;
            };
            let failure = format!("{} ({})", t.name, t.shape);
            if shapes.contains_key(&t.name) || failed.contains(&failure) {
                continue;
            }
            let key = t.shape.to_ascii_lowercase();
            let slot = match self.index_of.get(&key) {
                Some(slot) => *slot,
                None => {
                    let slot = self.load_shape(&t.shape, None, None, None);
                    self.index_of.insert(key, slot);
                    slot
                }
            };
            match slot {
                Some(i) => {
                    shapes.insert(t.name.clone(), i);
                }
                // Models are looked up in this world and `GAME/Common`
                // only (as objects').
                None => failed.push(failure),
            }
        }
        // fighting.md rule 31a, anim-scripts.md rule 16 (C-1): each item
        // model's part `body` in the frame it is drawn with, for laying
        // the item on a model part.
        let mut bodies = Vec::new();
        let mut no_body = Vec::new();
        for kind in shapes.keys() {
            let Some(t) = self.items.kind(kind) else { continue };
            let found = model_shape(self.game, self.world, &t.shape).ok().and_then(|(_, shape, _)| shape.part_transforms(shape.rest_sequence()).into_iter().find(|(n, _)| n.eq_ignore_ascii_case("body")));
            match found {
                Some((_, b)) => bodies.push((t.shape.clone(), b)),
                None => no_body.push(t.shape.clone()),
            }
        }
        bodies.sort_by(|a, b| a.0.cmp(&b.0));
        bodies.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
        no_body.sort();
        no_body.dedup();
        self.item_lines.push(format!("item models: part body read for {} shapes; none in {no_body:?} (their own origin is laid instead; fighting.md rule 31a, anim-scripts.md rule 16)", bodies.len()));
        self.items.set_bodies(bodies);
        let it = &self.items.objects;
        let mut lines = std::mem::take(&mut self.item_lines);
        let summary = format!(
            "items: start-up scripts: {} item lines ({} inside if-blocks, run anyway); {} items made: {} in the world ({} hidden), {} carried; models for {} types; failed {failed:?}; names not in the type list: {unknown:?}",
            script.item_commands,
            script.item_commands_inside_if,
            it.len(),
            it.iter().filter(|o| o.in_world()).count(),
            it.iter().filter(|o| o.hidden).count(),
            it.iter().filter(|o| !o.in_world()).count(),
            shapes.len()
        );
        self.log.summary(&summary);
        lines.insert(0, summary);
        lines.push(format!("item types with a model here: {:?}", shapes.keys().collect::<Vec<_>>()));
        (shapes, lines)
    }

    fn finish(mut self) -> Objects {
        let mut files: std::collections::BTreeSet<String> = self.all_scripts.iter().flat_map(|(_, text)| text.lines()).filter_map(|line| {
            let mut words = line.split('#').next()?.split_whitespace();
            if words.next()? != "loadanim" { return None; }
            let file = words.nth(1)?;
            file.ends_with(".kqs").then(|| file.to_string())
        }).collect();
        if !self.swamp_tiles.is_empty() {files.insert(kq8_core::tile_objects::GAS_SHAPE.into());}
        let mut script_shapes = BTreeMap::new();
        for file in files {
            let sequence = file.trim_end_matches(".kqs");
            if let Some(index) = self.shape_animation("loadAnim", &file, &file, sequence, None) {
                let model = &self.object_animations[index];
                script_shapes.insert(file.clone(), (index, kq8_core::door::DoorMovement {
                    name: file, start: 0., speed: 1., repeat: false, cut_short: false, play_time: model.duration,
                    frame_steps: model.frame_transforms.clone(), first_in_file: model.first_in_file, frame_parts: vec![],
                    cues: vec![], transitions: vec![],
                }));
            }
        }
        let swap_looks = self.swap_looks();
        let log = self.log;
        // Check from the numbers: lowest point of each placed model vs ground.
        let mut gaps = Vec::new();
        for (p, i, _) in self.placed.iter().filter(|x| !x.2) {
            let t = p.transform();
            let lowest = self.shapes[*i]
                .1
                .groups
                .iter()
                .flat_map(|g| g.triangles.iter().flat_map(|tri| tri.positions))
                .map(|v| t.apply(v)[2])
                .fold(f32::INFINITY, f32::min);
            let ground = self.terrain.floor_at(p.position[0], p.position[1]).map(|g| g.height);
            let gap = ground.map(|h| lowest - h);
            log.detail(format!(
                "object [{}] class={} shape={} at ({:.0}, {:.0}, {:.0}) angles=({:.2}, {:.2}, {:.2}) lowest_point={lowest:.0} ground={} gap={}",
                p.name,
                p.class.as_deref().unwrap_or("?"),
                self.shapes[*i].0,
                p.position[0],
                p.position[1],
                p.position[2],
                p.angles[0],
                p.angles[1],
                p.angles[2],
                ground.map_or("none".into(), |h| format!("{h:.0}")),
                gap.map_or("-".into(), |g| format!("{g:.0}"))
            ));
            if let Some(g) = gap {
                gaps.push(g);
            }
        }
        let count = |f: &dyn Fn(f32) -> bool| gaps.iter().filter(|g| f(**g)).count();
        log.summary(format!(
            "objects: {} loaded objects, {} placed using {} different models; skipped: {:?}",
            self.sections,
            self.placed.len() - self.unused_placed,
            self.shapes.len(),
            self.skipped
        ));
        log.summary(format!(
            "  unused objects (in .kq files no start-up script loads; shown with key H): {} placed; skipped: {:?}",
            self.unused_placed, self.unused_skipped
        ));
        log.summary(format!("  placed per class: {:?}", self.by_class));
        let hidden: Vec<&str> =
            self.placed.iter().filter(|(p, _, unused)| !unused && !p.drawn()).map(|(p, _, _)| p.name.as_str()).collect();
        log.summary(format!(
            "  hidden (Q18): {:?}; placed but hidden at the start (shown with key H): {} {hidden:?}",
            self.hidden_values,
            hidden.len()
        ));
        log.summary(format!("  loaded objects with position keys missing (taken as 0, Q19): {:?}", self.missing_loc_counts));
        log.summary(format!(
            "  .kq values that are $variables: {:?}; loadKQ lines with extra numbers ignored (Q20 e): {}; move lines: {:?}",
            self.kq_variables, self.ignored_numbers, self.move_notes
        ));
        log.summary(format!("  files where several sections have a position (first used): {}", self.several_positions));
        log.summary(format!(
            "  put on the ground by a loadKQ z of -1/-2: {}; raised onto the ground (keepOnGround): {}; animated objects without a usable currAnimName (movement 0 used): {}; 'flags' values: {:?}",
            self.on_ground_marker, self.raised, self.fell_back, self.flag_values
        ));
        log.summary(format!(
            "  lowest point minus ground: within 50 units={} 50..500 above={} more than 500 above={} 50..500 below={} more than 500 below={}",
            count(&|g| g.abs() <= 50.0),
            count(&|g| g > 50.0 && g <= 500.0),
            count(&|g| g > 500.0),
            count(&|g| (-500.0..-50.0).contains(&g)),
            count(&|g| g < -500.0)
        ));
        log.summary(format!(
            "  invisible objects (markers, key H): {} with no model, {} characters in .anm files",
            self.markers.iter().filter(|m| !m.anm).count(),
            self.markers.iter().filter(|m| m.anm).count()
        ));
        for m in &self.markers {
            log.detail(format!(
                "marker [{}] class={} at ({:.0}, {:.0}, {:.0}){}",
                m.name, m.class, m.position[0], m.position[1], m.position[2], if m.anm { " (.anm character)" } else { "" }
            ));
        }
        // The camera object the world script loads (`cam3rd.kq`, named
        // KQCamera): where the following camera starts (Q27 d).
        let camera_start = self.located.get("kqcamera").map(|l| l.position);
        // Building colliders, placed exactly as drawn (connor-physics.md
        // "Against a building").
        let mut buildings = Vec::new();
        let mut building_types = Vec::new();
        let mut building_clicks = Vec::new();
        let mut waiting_collision: BTreeMap<String, WaitingCollision> = self.dormant.iter()
            .map(|(_, name, _)| (name.to_ascii_lowercase(), WaitingCollision::default())).collect();
        let mut footsounds = BTreeMap::new();
        let mut digs: BTreeMap<String, Option<kq8_data::building::Building>> = BTreeMap::new();
        for (k, (p, i, unused)) in self.placed.iter().enumerate() {
            let shape = &self.shapes[*i].0;
            if !shape.to_ascii_lowercase().ends_with(".dig")
                || (*unused && !waiting_collision.contains_key(&p.name.to_ascii_lowercase())) {
                continue;
            }
            let dig = digs.entry(shape.to_ascii_lowercase()).or_insert_with(|| {
                let bytes = self.world.load(shape)?.ok()?;
                kq8_data::building::Building::parse(&bytes.1).ok()
            });
            let Some(dig) = dig else {
                log.summary(format!("collision: [{}] {shape} could not be read; no collider", p.name));
                continue;
            };
            let placement = kq8_core::collide::Placement { rotation: kq8_data::objects::rotation(p.angles), position: p.position };
            let c = kq8_core::collide::BuildingCollider::new(&p.name, dig, placement);
            log.detail(format!(
                "collision: building [{}] {shape}: {} nodes, {} leaves, world box ({:.0}, {:.0}, {:.0})..({:.0}, {:.0}, {:.0})",
                p.name,
                dig.nodes.len(),
                dig.leaf_flags.len(),
                c.world_min[0],
                c.world_min[1],
                c.world_min[2],
                c.world_max[0],
                c.world_max[1],
                c.world_max[2]
            ));
            let info = &self.collision[k];
            let click = kq8_core::active::ActiveBuilding {
                name: p.name.clone(),
                collision_type: info.collider_type,
                script: info.script.clone(),
                accepts_inventory: info.accepts_inventory.clone(),
                accept_all_items: info.accept_all_items,
                too_far_away_action: info.too_far_away_action,
                do_not_point_at: info.do_not_point_at,
                bounds: c.bounds,
                placement: c.placement,
            };
            footsounds.insert(p.name.to_ascii_lowercase(), info.footsound_type);
            if let Some(n) = info.footsound_type {
                log.summary(format!("footsteps: building [{}] footsoundType={n} (sound.md rule 39)", p.name));
            }
            if *unused {
                waiting_collision.get_mut(&p.name.to_ascii_lowercase()).unwrap().interior = Some((c, click));
                continue;
            }
            building_clicks.push(click);
            buildings.push(c);
            building_types.push(info.collider_type);
        }
        log.summary(format!("collision: {} building colliders", buildings.len()));
        let (objects, mut clickables, view_boxes) = object_colliders(self.game, &self.shapes, &self.placed, &self.collision, &self.markers, (&self.dormant_monsters, &self.dormant), &mut waiting_collision, log);
        clickables.extend(self.river_controls);
        // M5 5d-3: the templates, with their boxes from BOUNDS.KQ.
        let table = self.game.find("GAME/patch/BOUNDS.KQ").and_then(|p| std::fs::read(p).ok()).map(|b| kq8_data::bounds::BoundingBoxes::parse(&b).0);
        let templates: Vec<TemplateAssets> = self
            .template_files
            .iter()
            .map(|(file, k)| {
                let (p, _, _) = &self.placed[*k];
                let info = &self.collision[*k];
                let bounds = table.as_ref().and_then(|t| t.lookup(&info.shape.to_ascii_lowercase()).or_else(|| t.lookup(&p.name))).map(|e| (e.min, e.max));
                let animated = self.animated.iter().any(|a| a.placed == *k);
                log.summary(format!(
                    "template {file}: [{}] {}, script {:?}, box {bounds:?}, type 0x{:X} mask 0x{:X}",
                    p.name,
                    if animated { "animated" } else { "still" },
                    info.script,
                    info.collider_type,
                    info.collider_mask
                ));
                TemplateAssets { file: file.clone(), placed: *k, name: p.name.clone(), script: info.script.clone(), bounds, collider_type: info.collider_type, collider_mask: info.collider_mask, animated }
            })
            .collect();
        let not_blocking: Vec<String> = buildings
            .iter()
            .zip(&building_types)
            .filter(|(_, t)| *t & VIEW_BLOCKING == 0)
            .map(|(b, t): (&kq8_core::collide::BuildingCollider, &u32)| format!("{} ({t:#x})", b.name))
            .collect();
        log.summary(format!(
            "camera view blockers: {} of {} buildings (not: {not_blocking:?}), {} object boxes (bit 0x8 or 0x1000) {:?}, plus doors as they stand",
            buildings.len() - not_blocking.len(),
            buildings.len(),
            view_boxes.len(),
            view_boxes.iter().map(|b| b.name.as_str()).collect::<Vec<_>>()
        ));
        let mut doors = self.doors;
        door_bounds(self.game, &mut doors, log);
        // Emitters follow any `move` of their object.
        let mut emitters = self.emitters;
        for e in &mut emitters {
            if let Some(l) = self.located.get(&e.name.to_ascii_lowercase()) {
                e.position = l.position;
            }
        }
        let mut traps = self.traps;
        for t in &mut traps {
            if let Some(l) = self.located.get(&t.name.to_ascii_lowercase()) {
                t.position = l.position;
            }
        }
        let traps = traps.into_iter().map(|settings| {
            let dormant = self.dormant_traps.contains(&settings.name.to_ascii_lowercase());
            kq8_core::trap::Trap { gone: dormant, ..kq8_core::trap::Trap::new(settings) }
        }).collect();
        // Monsters where the start-up scripts' `move` left them.
        let mut monsters = self.monsters;
        for m in &mut monsters {
            if let Some(l) = self.located.get(&m.name.to_ascii_lowercase()) {
                m.position = l.position;
            }
        }
        let mut known: Vec<String> = self.located.keys().cloned().collect();
        known.extend(self.markers.iter().map(|m| m.name.to_ascii_lowercase()));
        let shadow_world_mask = self.shadow_world_mask.unwrap_or_else(|| {
            kq8_data::characters::shadow_mask_setting(&crate::option_settings::effective_script(self.game)).unwrap_or(kq8_data::characters::BUILT_IN_SHADOW_MASK)
        });
        Objects {
            realm: self.world.name.clone(),
            monster_types: self.monster_types,
            monster_add_targets: self.monster_add_targets,
            terrain_changes: Default::default(),
            contact_scripts: self.placed.iter().zip(&self.collision)
                .filter(|((_, _, unused), info)| !*unused && info.calls_on_connor_contact && info.collider_mask & kq8_core::collide::CONNOR_TYPE != 0)
                .filter_map(|((placed, _, _), info)| Some((placed.name.clone(), info.script.clone()?)))
                .chain(doors.iter()
                    .filter(|d| d.calls_on_connor_contact && d.collider_mask & kq8_core::collide::CONNOR_TYPE != 0)
                    .filter_map(|d| Some((d.placement.name.clone(), d.script.clone()?))))
                .collect(),
            arriving_flags: None,
            arriving_help: None,
            kept_interactions: Default::default(),
            object_copies: self.saved_copies.into_iter().filter(|(name, _)| self.restored_copies.contains(name)).map(|(_, copy)| copy).collect(),
            prop_placements: self.prop_placements,
            map: self.map,
            shadow_world_mask,
            shadows_allowed: self.shadows_allowed,
            shapes: self.shapes,
            placed: self.placed,
            markers: self.markers,
            connor: self.connor,
            camera_start,
            buildings,
            building_types,
            building_clicks,
            waiting_collision,
            view_boxes,
            objects,
            doors,
            door_animations: self.door_animations,
            clickables,
            known,
            vars: Default::default(),
            scripts: Vec::new(),
            attack_dist: self.attack_dist,
            connor_stats: self.connor_stats,
            connor_fight: self.connor_fight,
            connor_inventory: self.connor_inventory,
            connor_start: self.connor_start,
            object_stats: self.object_stats,
            object_stat_defaults: self.object_stat_defaults,
            persistent_stat_objects: self.persistent_stat_objects,
            interior_lighting: self.interior_lighting,
            swamp_tiles: self.swamp_tiles,
            lava_tiles: self.lava_tiles,
            object_projectiles: self.object_projectiles,
            monsters,
            dormant_monsters: self.dormant_monsters,
            talk: None,
            game_bounds: match self.game.find("GAME/patch/BOUNDS.KQ").map(std::fs::read) {
                Some(Ok(bytes)) => Some(kq8_data::bounds::BoundingBoxes::parse(&bytes).0),
                _ => None,
            },
            emitters,
            catchers: self.catchers,
            traps,
            conv_infos: self.conv_infos,
            audibles: self.audibles,
            dormant: self.dormant,
            templates,
            music: self.music,
            footsounds,
            point_lights: self.point_lights,
            animators: self.animators,
            animated: self.animated,
            object_animations: self.object_animations,
            script_shapes,
            pack: None,
            items: Default::default(),
            saved_trap_item_registration: false,
            item_shapes: BTreeMap::new(),
            corpse_shapes: self.corpse_shapes,
            projectiles: self.projectiles,
            orbit: self.orbit,
            reveal_objects: self.reveal_objects,
            swap_looks,
            portals: self.portals,
            portal_files: self.portal_files,
            item_lines: Vec::new(),
            character_lines: self.character_lines,
            ground: None,
            max_monsters: None,
        }
    }
}

/// The object colliders (M2 step 2d-5; connor-physics.md "Collision
/// shape", "Which pairs collide", "When an object takes part"): every
/// object the start-up scripts load and we place, apart from buildings,
/// with its place after `move`, hidden ones too. The box comes from
/// `BOUNDS.KQ`, first by the shape's name, then by the object's own name;
/// none: never collides. Names are compared with case (Q34 a), but the
/// shape's name is lower-cased first: our stand-in until Q39 (every shape
/// entry in the table is lower case; 25 Daventry objects write theirs
/// with capitals). Type 0 and mask 0: never collides. Only pairs
/// with Connor are kept (nothing else moves yet). `KQMonster`s are ball
/// stacks (Connor against them is not traced; none are placed in M2).
fn object_colliders(
    game: &GameDir,
    shapes: &[(String, Model)],
    placed: &[(kq8_data::objects::Placement, usize, bool)],
    collision: &[CollisionInfo],
    markers: &[Marker],
    (dormant_monsters, dormant): (&[kq8_core::active::Monster], &[(String, String, Option<String>)]),
    waiting_collision: &mut BTreeMap<String, WaitingCollision>,
    log: &mut Log,
) -> (Vec<kq8_core::collide::BoxCollider>, Vec<kq8_core::active::Clickable>, Vec<kq8_core::collide::BoxCollider>) {
    use kq8_core::collide::{pair_collides, BoxCollider, ColliderKind, Placement, CONNOR_MASK, CONNOR_TYPE};
    // Its collision settings (3j).
    let kind = |info: &CollisionInfo, p: &kq8_data::objects::Placement| ColliderKind {
        collision_type: info.collider_type,
        collision_mask: info.collider_mask,
        ball_stack: info.ball_stack,
        keep_on_ground: p.keep_on_ground.level().is_some(),
    };
    let table = match game.find("GAME/patch/BOUNDS.KQ").map(std::fs::read) {
        Some(Ok(bytes)) => kq8_data::bounds::BoundingBoxes::parse(&bytes).0,
        _ => {
            log.summary("collision: GAME/patch/BOUNDS.KQ could not be read: no object colliders");
            return (Vec::new(), Vec::new(), Vec::new());
        }
    };
    let mut objects = Vec::new();
    let mut clickables = Vec::new();
    let mut view_boxes = Vec::new();
    let mut clickable_without_box = 0;
    let mut by_class: BTreeMap<String, usize> = BTreeMap::new();
    let mut left_out: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_name = 0;
    let mut case_only = Vec::new();
    let mut lowered = 0;
    let mut fixed = Vec::new();
    for ((p, i, unused), info) in placed.iter().zip(collision) {
        // An object prepared for a script's `loadKQ` (Daventry's raven
        // `Ravens`, loaded by `stngrl.cs`; Castle Daventry's key
        // `keepkeys`, loaded by `kingart.cs`): its click box is made now
        // but switched off until the load brings it in (as its trap box for
        // a trap, objects.md "Where a world's objects come from" rule 6:
        // the same steps as at the start).
        let waiting = *unused
            && if info.character_box.is_some() {
                dormant_monsters.iter().any(|m| m.name.eq_ignore_ascii_case(&p.name))
            } else {
                dormant.iter().any(|(_, n, _)| n.eq_ignore_ascii_case(&p.name))
            };
        if (*unused && !waiting) || shapes[*i].0.to_ascii_lowercase().ends_with(".dig") {
            continue;
        }
        let class = p.class.as_deref().unwrap_or("?");
        let what = format!("[{}] class={class} shape={}", p.name, info.shape);
        if let Some(box_type) = &info.character_box {
            // A character (M4 4d-2): its box by type, else by name
            // (characters.md rule 9). Clickable with it (doors.md rule
            // 10); never solid for Connor yet (a ball stack, M5).
            *left_out.entry("character (not solid for Connor yet)").or_default() += 1;
            let found = box_type.as_deref().and_then(|t| table.lookup(t).map(|e| (e, "type"))).or_else(|| table.lookup(&p.name).map(|e| (e, "name")));
            let Some((entry, from)) = found else {
                log.detail(format!("collision: {what}: character with no box (type {box_type:?}, name): can't be clicked"));
                clickable_without_box += usize::from(info.collider_type & kq8_core::click::CLICKABLE != 0);
                continue;
            };
            if info.collider_type & kq8_core::click::CLICKABLE != 0 {
                let mut c = kq8_core::active::Clickable::plain(
                    &p.name,
                    class,
                    entry.min,
                    entry.max,
                    Placement { rotation: kq8_data::objects::rotation(p.angles), position: p.position },
                    info.collider_type,
                );
                c.script = info.script.clone();
                c.accepts_inventory = info.accepts_inventory.clone();
                c.accept_all_items = info.accept_all_items;
                c.too_far_away_action = info.too_far_away_action;
                c.do_not_point_at = info.do_not_point_at;
                c.gone = waiting;
                log.detail(format!("collision: {what}: character, clickable, box {} by {from}{}", entry.name, if waiting { "; off until a script's loadKQ brings it in" } else { "" }));
                clickables.push(c);
            }
            continue;
        }
        // clicking.md rule 21: every object with a script gets its calls
        // (`Init`, `Cue`), whatever it collides with. One that has no box
        // to use (Dead City's `ShadBat`, the Shadow fight on arrival) is
        // kept for its script only: an empty box, so it is never clicked,
        // hit or picked as a target.
        let script_only = |c: &mut Vec<kq8_core::active::Clickable>| {
            let mut k = kq8_core::active::Clickable::plain(
                &p.name,
                class,
                [0.0; 3],
                [0.0; 3],
                Placement { rotation: kq8_data::objects::rotation(p.angles), position: p.position },
                info.collider_type,
            );
            k.script = info.script.clone();
            k.gone = waiting;
            c.push(k);
        };
        if info.collider_type == 0 && info.collider_mask == 0 {
            *left_out.entry("type 0 and mask 0").or_default() += 1;
            if info.script.is_some() {
                log.detail(format!("collision: {what}: type 0 and mask 0: never collides; kept for its script {:?} (clicking.md rule 21)", info.script));
                script_only(&mut clickables);
            } else {
                log.detail(format!("collision: {what}: type 0 and mask 0: never collides"));
            }
            continue;
        }
        let shape_lc = info.shape.to_ascii_lowercase();
        let found = table.lookup(&shape_lc).map(|e| (e, "shape")).or_else(|| table.lookup(&p.name).map(|e| (e, "name")));
        if found.as_ref().is_some_and(|(_, from)| *from == "shape") && shape_lc != info.shape && table.lookup(&info.shape).is_none() {
            lowered += 1;
            log.detail(format!("collision: {what}: found only with the shape name lower-cased (Q39 stand-in)"));
        }
        let Some((entry, from)) = found else {
            let other_case = table.find_all(&p.name).next();
            if let Some(e) = other_case {
                case_only.push(format!("{} ({})", p.name, e.name));
                *left_out.entry("not in BOUNDS.KQ (only with other case)").or_default() += 1;
            } else {
                *left_out.entry("not in BOUNDS.KQ").or_default() += 1;
            }
            if info.script.is_some() {
                log.detail(format!("collision: {what}: no box in BOUNDS.KQ: never collides; kept for its script {:?} (clicking.md rule 21)", info.script));
                script_only(&mut clickables);
            } else {
                log.detail(format!("collision: {what}: no box in BOUNDS.KQ: never collides"));
            }
            clickable_without_box += usize::from(info.collider_type & kq8_core::click::CLICKABLE != 0);
            continue;
        };
        // Clickable (doors.md rule 10): picked by its box, whatever it
        // collides with.
        // Blocks the camera's view (camera.md "Obstacles"), whatever it
        // collides with. A waiting object's box enters at its load event.
        if info.collider_type & VIEW_BLOCKING != 0 {
            let b = BoxCollider {
                name: p.name.clone(),
                min: entry.min,
                max: entry.max,
                placement: Placement { rotation: kq8_data::objects::rotation(p.angles), position: p.position },
                kind: kind(info, p),
            };
            if waiting {
                waiting_collision.entry(p.name.to_ascii_lowercase()).or_default().camera_box = Some(b);
            } else {
                view_boxes.push(b);
            }
        }
        // Not clickable but with a script (the barrels, type 0x141): kept
        // too, for its script (`clicking.md` rule 21: every object with a
        // script gets `Init`) and Connor's hits (M5 5c fix 5); the click
        // pick tests the clickable bit itself.
        if info.collider_type & kq8_core::click::CLICKABLE != 0 || info.script.is_some() {
            let mut c = kq8_core::active::Clickable::plain(
                &p.name,
                class,
                entry.min,
                entry.max,
                Placement { rotation: kq8_data::objects::rotation(p.angles), position: p.position },
                info.collider_type,
            );
            // 3f: its script and click keys.
            c.script = info.script.clone();
            c.accepts_inventory = info.accepts_inventory.clone();
            c.accept_all_items = info.accept_all_items;
            c.too_far_away_action = info.too_far_away_action;
            c.do_not_point_at = info.do_not_point_at;
            c.gone = waiting;
            if waiting {
                log.detail(format!("collision: {what}: clickable, box {} by {from}; off until a script's loadKQ brings it in (not solid yet)", entry.name));
            }
            clickables.push(c);
        }
        if !pair_collides(CONNOR_TYPE, CONNOR_MASK, info.collider_type, info.collider_mask) {
            *left_out.entry("type and mask: not tested against Connor").or_default() += 1;
            log.detail(format!(
                "collision: {what}: type {:#x} mask {:#x}: not tested against Connor (type 4, mask 0x281b)",
                info.collider_type, info.collider_mask
            ));
            continue;
        }
        by_name += usize::from(from == "name");
        let written = table.entries.iter().find(|e| e.item == entry.item);
        if written.is_some_and(|w| w.min != entry.min) {
            fixed.push(format!("{} ({})", p.name, entry.name));
        }
        let placement = Placement { rotation: kq8_data::objects::rotation(p.angles), position: p.position };
        log.detail(format!(
            "collision: {what}: box item{}={} by its {from} ({:.0}, {:.0}, {:.0})..({:.0}, {:.0}, {:.0}), type {:#x} mask {:#x}, at ({:.0}, {:.0}, {:.0}) angles ({:.2}, {:.2}, {:.2}){}",
            entry.item,
            entry.name,
            entry.min[0],
            entry.min[1],
            entry.min[2],
            entry.max[0],
            entry.max[1],
            entry.max[2],
            info.collider_type,
            info.collider_mask,
            p.position[0],
            p.position[1],
            p.position[2],
            p.angles[0],
            p.angles[1],
            p.angles[2],
            if p.drawn() { "" } else { " (hidden: still collides)" }
        ));
        *by_class.entry(class.to_string()).or_default() += 1;
        let solid = BoxCollider { name: p.name.clone(), min: entry.min, max: entry.max, placement, kind: kind(info, p) };
        if waiting {
            waiting_collision.entry(p.name.to_ascii_lowercase()).or_default().object = Some(solid);
        } else {
            objects.push(solid);
        }
    }
    log.summary(format!(
        "collision: {} object colliders (per class {by_class:?}; {by_name} found by the object's own name, the rest by shape; {lowered} only with the shape name lower-cased, Q39); left out: {left_out:?}",
        objects.len()
    ));
    if !case_only.is_empty() {
        log.summary(format!("collision: in BOUNDS.KQ only with other case (left out, Q34 a): {case_only:?}"));
    }
    if !fixed.is_empty() {
        log.summary(format!("collision: inside-out boxes fixed (Q34 c): {fixed:?}"));
    }
    log.summary(format!(
        "collision: no collider (no model of ours): {} markers, {} of them .anm characters",
        markers.len(),
        markers.iter().filter(|m| m.anm).count()
    ));
    log.summary(format!(
        "click: {} clickable objects other than doors (collision type bit 0x20, with a box); {clickable_without_box} clickable without a box (can't be picked)",
        clickables.len()
    ));
    for c in &clickables {
        log.detail(format!("click: clickable [{}] class {} type {:#x}", c.name, c.class, c.collision_type));
    }
    (objects, clickables, view_boxes)
}

/// Each door's box from `BOUNDS.KQ`, by the same rule as other objects
/// (shape name lower-cased first, then the object's own name).
fn door_bounds(game: &GameDir, doors: &mut [DoorAssets], log: &mut Log) {
    let Some(Ok(bytes)) = game.find("GAME/patch/BOUNDS.KQ").map(std::fs::read) else {
        log.summary("doors: GAME/patch/BOUNDS.KQ could not be read: doors have no box");
        return;
    };
    let table = kq8_data::bounds::BoundingBoxes::parse(&bytes).0;
    for d in doors {
        let found = table.lookup(&d.shape.to_ascii_lowercase()).or_else(|| table.lookup(&d.placement.name));
        d.bounds = found.as_ref().map(|e| (e.min, e.max));
        match found {
            Some(e) => log.detail(format!("doors: [{}] box item{}={} ({:?}..{:?})", d.placement.name, e.item, e.name, e.min, e.max)),
            None => log.summary(format!("doors: [{}] {} has no box in BOUNDS.KQ: can't be clicked, doesn't collide", d.placement.name, d.shape)),
        }
    }
}

/// A building (`.dig`) as a `Model`, so it is placed and drawn like any
/// object, with its authored `.dil` lighting (buildings.md; object-lighting.md
/// rules 12–16). The original visibility tables are not used.
pub fn load_building(
    game: &GameDir,
    world: &World,
    dig: &str,
    material_list: &str,
    palette: &PaletteColors,
    log: &mut Log,
    alternate: Option<&str>,
) -> Result<Model, String> {
    use kq8_data::building::Building;
    let (label, bytes) = world.load(dig).ok_or(format!("building '{dig}' not found in {}", world.name))??;
    let b = Building::parse(&bytes).map_err(|e| format!("{label}: {e}"))?;
    let (list_at, list_bytes) = world.load(material_list).ok_or(format!("material list '{material_list}' not found"))??;
    let list = kq8_data::MaterialList::parse(&list_bytes).map_err(|e| format!("{list_at}: {e}"))?;
    let (tris, bad) = b.triangles();
    log.summary(format!(
        "building: {label} v{} surfaces={} triangles={} bad_surfaces={bad} materials from {list_at} ({})",
        b.version,
        b.surfaces.len(),
        tris.len(),
        list.materials.len()
    ));
    // Its light maps (M1 5c, object-lighting.md rules 12-16).
    let light = building_light_maps(world, dig, &b, log);
    let alternate = match alternate {
        Some(name) => {
            let alt = read_building_light(world, name, &b, log).ok_or_else(|| format!("alternate lighting {name}: unavailable or invalid"))?;
            if !light.as_ref().is_some_and(|base| crate::alternate_lighting::same_layout(base, &alt)) {
                return Err(format!("alternate lighting {name}: incompatible surface layout; not drawn with incorrect UVs"));
            }
            Some((name.to_string(), alt))
        }
        None => None,
    };
    let atlas = match &light {
        Some(l) => crate::building_light::LightAtlas::build(l),
        None => crate::building_light::LightAtlas::white(b.surfaces.len()),
    };
    // Surfaces with no light map and material 255 (Castle D's 96, which
    // have no material either) are not drawn (Q67 c).
    let no_map = |i: usize| light.as_ref().and_then(|l| l.surfaces.get(i)).is_some_and(|s| !s.has_map());
    let mut skipped_surfaces = std::collections::BTreeSet::new();
    let mut by_material: BTreeMap<u8, Vec<kq8_data::building::BuildingTriangle>> = BTreeMap::new();
    for t in tris {
        if t.material == 255 && no_map(t.surface) {
            skipped_surfaces.insert(t.surface);
            continue;
        }
        by_material.entry(t.material).or_default().push(t);
    }
    let lit = (0..b.surfaces.len()).filter(|&i| atlas.places.get(i).is_some_and(|p| p.is_some())).count();
    let without = (0..b.surfaces.len()).filter(|&i| no_map(i) && !skipped_surfaces.contains(&i)).count();
    log.summary(format!(
        "  light: {lit} of {} surfaces lit by their map; {without} without a map (full bright); {} not drawn (no map, material 255); light picture {}x{}",
        b.surfaces.len(),
        skipped_surfaces.len(),
        atlas.width,
        atlas.height
    ));
    let mut groups = Vec::new();
    let mut not_drawn = 0;
    for (index, tris) in by_material {
        let m = list.materials.get(index as usize);
        let look = match m {
            None => Look::Missing(format!("material index {index} not in list of {}", list.materials.len())),
            Some(m) if m.kind() == MaterialKind::Texture && !m.texture.is_empty() => {
                load_texture(world, game, &m.texture, palette, log)
            }
            Some(m) if m.kind() == MaterialKind::Rgb => Look::Color(m.rgb),
            Some(m) => {
                // Kind 0 = nothing to draw (models-and-textures.md
                // "Material flags"): leave these surfaces out.
                log.summary(format!("  material {index}: kind {:?} flags 0x{:X}: {} triangles not drawn", m.kind(), m.flags, tris.len()));
                not_drawn += tris.len();
                continue;
            }
        };
        // Texels -> 0..1 by the texture's size; the texture repeats
        // (buildings.md rule 3, "likely").
        let size = match &look {
            Look::Texture { width, height, .. } => [*width as f32, *height as f32],
            _ => [1.0, 1.0],
        };
        // Each corner's place in the light picture (rule 13).
        let light_uvs: Vec<[[f32; 2]; 3]> = tris
            .iter()
            .map(|t| match (&light, b.surfaces.get(t.surface)) {
                (Some(l), Some(s)) => t.texels.map(|texel| atlas.light_uv(l, t.surface, s, texel)),
                _ => [atlas.white_uv(); 3],
            })
            .collect();
        let triangles: Vec<Triangle> = tris
            .iter()
            .map(|t| {
                // Front faces are clockwise, as for models: measured on the
                // outer sides of every building's box (99.7% of ~23,000
                // surfaces) and seen by eye. This overrides buildings.md
                // rule 2 (anticlockwise); see QUESTIONS.md Q15.
                let order = [0, 1, 2];
                Triangle {
                    positions: order.map(|k| t.positions[k]),
                    uvs: order.map(|k| [t.texels[k][0] / size[0], t.texels[k][1] / size[1]]),
                    material: index as i32,
                    node: t.surface,
                    face: 0,
                    normals: [kq8_data::shape::front_normal(&t.positions); 3],
                    // Walls get point lights by their own rule (rule 16).
                    part_ball: [0.0; 4],
                }
            })
            .collect();
        let what = match &look {
            Look::Texture { name, width, height, .. } => format!("texture {name} {width}x{height}"),
            Look::Color(c) => format!("colour {c:?}"),
            Look::Missing(why) => format!("MISSING ({why}), drawn magenta"),
        };
        log.summary(format!(
            "  material {index}: flags={} triangles={} -> {what}",
            m.map_or("-".into(), |m| format!("0x{:X}", m.flags)),
            triangles.len()
        ));
        // Lit by the building's light maps, not by the sun (M1 5c).
        groups.push(Group { material: index as i32, triangles, look, shading: Shading::PLAIN, light_uvs });
    }
    if not_drawn > 0 {
        log.summary(format!("  {not_drawn} triangles with kind-0 materials not drawn"));
    }
    // Point lights on its surfaces (M1 7d, rule 16).
    let wall_light = light.map(|l| {
        let (data, agree) = crate::wall_lights::WallData::new(l, &b);
        log.summary(format!(
            "  point lights (rule 16): {} of {} surfaces can be lit (a map and a P0/U/V rectangle); facing by bit 0x80 agrees with the corner order on {agree}",
            data.lightable.len(),
            b.surfaces.len()
        ));
        std::sync::Arc::new(data)
    });
    let alternate_light = alternate.map(|(file, light)| {
        let atlas = std::sync::Arc::new(crate::building_light::LightAtlas::build(&light));
        let (data, _) = crate::wall_lights::WallData::new(light, &b);
        log.summary(format!("alternate interior lighting prepared: {dig} -> {file}, {} surfaces, atlas {}x{} (same authored UV layout)", b.surfaces.len(), atlas.width, atlas.height));
        let normal_file = format!("{}.dil", dig.rsplit_once('.').map_or(dig, |(stem, _)| stem));
        std::sync::Arc::new(crate::alternate_lighting::LightChoice { file, normal_file, atlas, data: std::sync::Arc::new(data) })
    });
    Ok(Model {
        label,
        groups,
        min: b.bounds_min,
        max: b.bounds_max,
        frame_note: "building".into(),
        light_atlas: Some(atlas),
        surfaces: (0..b.surfaces.len()).map(|i| b.surface_corners(i).map(|c| c.into_iter().map(|(p, _)| p).collect()).unwrap_or_default()).collect(),
        lights: Vec::new(),
        wall_light,
        alternate_light,
        ball: None,
    })
}

/// A building's light maps: `<shape>.dil` from the world's archives
/// (object-lighting.md rule 12; no world switches the alternate maps on
/// at the start). `None`, logged, if it is missing, unreadable, or does not
/// match the `.dig` (build id, surface count): the building is then drawn
/// full bright (note: edge cases).
fn building_light_maps(
    world: &World,
    dig: &str,
    b: &kq8_data::building::Building,
    log: &mut Log,
) -> Option<kq8_data::dil::BuildingLight> {
    let base = dig.rsplit(['/', '\\']).next().unwrap_or(dig);
    let name = format!("{}.dil", base.rsplit_once('.').map_or(base, |(stem, _)| stem));
    read_building_light(world, &name, b, log)
}

fn read_building_light(world: &World, name: &str, b: &kq8_data::building::Building, log: &mut Log) -> Option<kq8_data::dil::BuildingLight> {
    use kq8_data::lightmap::Channels;
    let (label, bytes) = match world.load(name) {
        None => {
            log.summary(format!("  light: {name} not in {}; drawn full bright", world.name));
            return None;
        }
        Some(Err(e)) => {
            log.summary(format!("  light: {name}: {e}; drawn full bright"));
            return None;
        }
        Some(Ok(x)) => x,
    };
    let l = match kq8_data::dil::BuildingLight::parse(&bytes) {
        Ok(l) => l,
        Err(e) => {
            log.summary(format!("  light: {label}: {e}; drawn full bright"));
            return None;
        }
    };
    if l.build_id != b.build_id || l.surfaces.len() != b.surfaces.len() {
        log.summary(format!(
            "  light: {label} doesn't match the .dig (build id {} vs {}, surfaces {} vs {}); drawn full bright",
            l.build_id,
            b.build_id,
            l.surfaces.len(),
            b.surfaces.len()
        ));
        return None;
    }
    let mut red = [0usize; 16];
    l.values().for_each(|v| red[Channels::of(v).red as usize] += 1);
    let mut order: Vec<usize> = (0..16).collect();
    order.sort_by_key(|&v| std::cmp::Reverse(red[v]));
    let top: Vec<String> = order.iter().take(3).map(|&v| format!("{v} x{}", red[v])).collect();
    let misses = (0..l.surfaces.len()).filter(|&i| !l.fits(i, &b.surfaces[i])).count();
    log.summary(format!(
        "  light: {label}, {} texels, red most common {}; surfaces failing the size rule: {misses}",
        red.iter().sum::<usize>(),
        top.join(", ")
    ));
    Some(l)
}

#[cfg(test)]
mod campaign_tests {
    use super::*;

    fn game_install() -> GameDir {
        GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap()
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_symbol_buttons_load_as_animated_doors() {
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-symbol-door-load").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for name in ["mim", "triangle", "circle", "square"] {
            let door = objects.doors.iter().find(|door| door.placement.name.eq_ignore_ascii_case(name))
                .unwrap_or_else(|| panic!("{name} should be an animated KQDoor"));
            assert!(door.movements.iter().any(|(movement, _, _)| movement == "open"),
                "{name} must have its authored open movement");
            assert!(!objects.clickables.iter().any(|object| object.name.eq_ignore_ascii_case(name)),
                "{name} must not also be a plain clickable");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn daventry_chests_keep_their_authored_gameplay_fields() {
        let game = game_install();
        let world = World::open(&game, "Daventry").unwrap();
        let mut log = Log::create("daventry-shared-chest-fields").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let find = |name: &str| objects.doors.iter()
            .find(|door| door.placement.name.eq_ignore_ascii_case(name))
            .unwrap_or_else(|| panic!("missing installed chest {name}"));
        let pub_chest = find("smlchst3");
        let settings = pub_chest.chest.as_ref().expect("pub chest gameplay fields");
        assert_eq!(settings.item.as_deref().map(str::to_ascii_lowercase), Some("invitem_crystal".into()));
        assert_eq!(settings.quantity, 3);
        assert!(settings.empty.is_some());
        assert!(pub_chest.bounds.is_some() && !pub_chest.movements.is_empty());
        let wizard_chest = find("wizchest1");
        assert!(wizard_chest.chest.is_some());
        assert_eq!(wizard_chest.collider_type, 1, "authored override replaces the chest default");
    }

    fn gnome_segment_hit(
        buildings: &[kq8_core::collide::BuildingCollider],
        balls: &kq8_core::collide::BallStack,
        from: [f32; 3],
        to: [f32; 3],
    ) -> Option<(String, [f32; 3])> {
        let length = ((0..3).map(|axis| (to[axis] - from[axis]).powi(2)).sum::<f32>()).sqrt();
        let steps = (length / 50.0).ceil().max(1.0) as usize;
        for index in 0..steps {
            let point = |fraction: f32| std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * fraction);
            let a = point(index as f32 / steps as f32);
            let b = point((index + 1) as f32 / steps as f32);
            let (low, high) = balls.reach(a, b);
            if let Some((name, at)) = buildings.iter().filter(|building| building.overlaps(low, high))
                .find_map(|building| building.sweep(balls, a, b)
                    .map(|hit| (building.name.clone(), hit.position))) {
                return Some((name, at));
            }
        }
        None
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_iron_lock_live_stop_collision_directions() {
        use kq8_core::{collide::BallStack, connor_mover::CONNOR_BOX};
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-iron-lock-local-collision").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let balls = BallStack::from_box(CONNOR_BOX.0, CONNOR_BOX.1);
        let stop = [80141.8, 91340.1, 17475.0];
        let goal = [78152.0, 96074.0];
        println!("live stop to old next waypoint: {:?}",
            gnome_segment_hit(&objects.buildings, &balls, stop, [80402.3, 92073.8, 17475.0]));
        for dx in [-1500.0, -1000.0, -750.0, -500.0, -250.0, 0.0, 250.0, 500.0, 750.0, 1000.0, 1500.0] {
            let side = [stop[0] + dx, stop[1], stop[2]];
            let north = [side[0], side[1] + 1000.0, side[2]];
            println!("from stop dx {dx:+.0}: lateral {:?}; north {:?}",
                gnome_segment_hit(&objects.buildings, &balls, stop, side),
                gnome_segment_hit(&objects.buildings, &balls, side, north));
        }
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, stop, [goal[0], goal[1]]);
        println!("live stop to iron lock south: expanded {expanded}; building-only route {route:?}");

        let door_start = [78333.36, 97712.84, 17475.0];
        for dx in [-1750.0, -1250.0, -750.0, -250.0, 0.0, 250.0, 750.0, 1250.0, 1750.0] {
            let lane = [door_start[0] + dx, door_start[1], door_start[2]];
            let across = [lane[0], 100600.0, lane[2]];
            println!("door four dx {dx:+.0}: lateral {:?}; north {:?}",
                gnome_segment_hit(&objects.buildings, &balls, door_start, lane),
                gnome_segment_hit(&objects.buildings, &balls, lane, across));
        }
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, door_start, [78241.0, 100600.0]);
        println!("door four saved position to north side: expanded {expanded}; building-only route {route:?}");
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
            door_start, [78241.0, 100600.0], 17500.0, 300.0);
        println!("door four Connor-mover route: expanded {expanded}; route {route:?}");
        let crossed_door = [78291.38, 100354.86, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls,
            crossed_door, [40000.0, 101535.0]);
        println!("crossed door four to Sage-room door: expanded {expanded}; building-only route {route:?}");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_rolling_rock_cycle_positions() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-rolling-rock-cycle").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let rock = objects.animated.iter().find(|actor|
            objects.placed[actor.placed].0.name.eq_ignore_ascii_case("rrock1")).unwrap();
        let start = &objects.placed[rock.placed].0;
        let animation = &objects.object_animations[rock.movements[rock.current].2];
        println!("rock start {:?} angles {:?} frames {}", start.position, start.angles,
            animation.frame_transforms.len());
        for frame in 0..animation.frame_transforms.len() {
            let pose = kq8_core::anim::pose_at_frame(&animation.frame_transforms, frame);
            println!("rock frame {frame}: relative {:?}, world y {:.1}", pose.p,
                start.position[1] + pose.p[1]);
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_sage_to_lodestone_height_route() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-sage-lodestone-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let start = [33151.0, 101665.0, 17475.0];
        let target = [81791.0, 145754.0];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
            start, target, 15150.0, 500.0);
        println!("Sage to authored Lodestone: expanded {expanded} states; route length {:?}; sampled {:?}",
            route.as_ref().map(Vec::len), route.as_ref().map(|path| path.iter().step_by(15).copied().collect::<Vec<_>>()));
        let balls = kq8_core::collide::BallStack::from_box(
            kq8_core::connor_mover::CONNOR_BOX.0, kq8_core::connor_mover::CONNOR_BOX.1);
        let south = [81901.0, 131842.0, 15427.0];
        println!("south ledge direct hit: {:?}", gnome_segment_hit(&objects.buildings, &balls,
            south, [target[0], target[1], south[2]]));
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, south, target);
        println!("south ledge to Lodestone building-only: expanded {expanded}; route {route:?}");
        for (name, start, goal, height) in [
            ("Sage to upper boulder", [33151.0, 101665.0, 17475.0], [103894.0, 90758.0], 22000.0),
            ("Sage to brick wall south", [33151.0, 101665.0, 17475.0], [101000.0, 109050.0], 19000.0),
            ("Sage to rope", [33151.0, 101665.0, 17475.0], [61153.0, 145462.0], 19000.0),
            ("rope bottom to Lodestone", [61153.0, 145462.0, 13525.0], target, 15150.0),
            ("rope top to Lodestone", [61153.0, 145462.0, 18525.0], target, 15150.0),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, goal, height, 500.0);
            println!("{name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(20).copied().collect::<Vec<_>>()));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_boulder_rope_approach_route() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-boulder-rope-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for (name, start, goal, height) in [
            ("entry to rope 2 bottom", [105233.555, 36429.613, 17475.0], [119669.0, 95692.0], 19000.0),
            ("rope 2 top to boulder", [119669.0, 95692.0, 22475.0], [103894.0, 90758.0], 23500.0),
            ("rope 3 top to boulder", [117247.0, 107784.0, 22475.0], [103894.0, 90758.0], 23500.0),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, goal, height, 600.0);
            println!("{name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(15).copied().collect::<Vec<_>>()));
            if name == "rope 3 top to boulder" {
                println!("rope 3 upper first cells: {:?}", route.as_ref().map(|path| path.iter().take(70).copied().collect::<Vec<_>>()));
                println!("rope 3 upper last cells: {:?}", route.as_ref().map(|path| path.iter().skip(65).copied().collect::<Vec<_>>()));
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_sage_reverse_corridor_collision() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-sage-reverse-corridor").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let balls = kq8_core::collide::BallStack::from_box(
            kq8_core::connor_mover::CONNOR_BOX.0, kq8_core::connor_mover::CONNOR_BOX.1);
        let from = [40196.9, 104127.0, 17475.0];
        let target = [40041.0, 106800.0];
        for x in [39000.0, 39250.0, 39500.0, 39750.0, 40000.0, 40250.0, 40500.0] {
            println!("reverse corridor x{x:.0}: {:?}", gnome_segment_hit(&objects.buildings,
                &balls, [x, 103900.0, 17475.0], [x, 105000.0, 17475.0]));
        }
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, from, target);
        println!("reverse corridor from live stop: expanded {expanded}; route {route:?}");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_bridge_south_to_rope2_route() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-bridge-south-rope2-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let start = [83731.41, 67517.2, 17500.0];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
            start, [119669.0, 95692.0], 19000.0, 600.0);
        println!("bridge south to rope 2 bottom: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
            route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
            route.as_ref().map(|path| path.iter().step_by(12).copied().collect::<Vec<_>>()));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_post_rocks_quest_branch_routes() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-post-rocks-quest-branches").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for (name, start, goal, radius) in [
            ("post-rocks to rope 3 bottom", [60412.0, 106756.0, 17475.0], [117247.0, 107784.0], 600.0),
            ("post-rocks to brick wall approach", [60412.0, 106756.0, 17475.0], [100000.0, 118000.0], 1000.0),
            ("post-rocks to rope 2 bottom", [60412.0, 106756.0, 17475.0], [119669.0, 95692.0], 600.0),
            ("bridge south to rope 3 bottom", [83731.0, 67517.0, 17500.0], [117247.0, 107784.0], 600.0),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, goal, 19000.0, radius);
            println!("{name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(20).copied().collect::<Vec<_>>()));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_south_quest_branch_local_opening() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-south-quest-branch-opening").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let balls = kq8_core::collide::BallStack::from_box(
            kq8_core::connor_mover::CONNOR_BOX.0, kq8_core::connor_mover::CONNOR_BOX.1);
        for x in [79000.0, 79250.0, 79500.0, 79750.0, 80000.0, 80250.0, 80500.0, 80750.0, 81000.0] {
            println!("south branch x{x:.0}: {:?}", gnome_segment_hit(&objects.buildings,
                &balls, [x, 103700.0, 17475.0], [x, 108300.0, 17475.0]));
        }
        let start = [80624.66, 103650.74, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls,
            start, [80347.0, 108256.0]);
        println!("south branch local route: expanded {expanded}; route {route:?}");
        let second = [80466.54, 109503.39, 17475.0];
        for x in [79500.0, 79750.0, 80000.0, 80250.0, 80500.0, 80750.0] {
            println!("south branch second x{x:.0}: {:?}", gnome_segment_hit(&objects.buildings,
                &balls, [x, 109300.0, 17475.0], [x, 111500.0, 17475.0]));
        }
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls,
            second, [80097.0, 111006.0]);
        println!("south branch second local route: expanded {expanded}; route {route:?}");
        let third = [82504.586, 116415.11, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls,
            third, [83597.0, 117506.0]);
        println!("south branch third local route: expanded {expanded}; route {route:?}");
        let fourth = [88783.82, 119496.74, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls,
            fourth, [90597.0, 120506.0]);
        println!("south branch fourth local route: expanded {expanded}; route {route:?}");
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
            fourth, [90597.0, 120506.0], 18000.0, 600.0);
        println!("south branch fourth height route: expanded {expanded}; path {route:?}");
        let wall_front = [97993.28, 120406.01, 14982.216];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
            wall_front, [99097.0, 119006.0], 16000.0, 600.0);
        println!("brick wall front local height route: expanded {expanded}; path {route:?}");
        for x in [100500.0, 100750.0, 100900.0, 101000.0, 101100.0] {
            println!("boulder ramp north at x{x:.0}: {:?}", gnome_segment_hit(&objects.buildings,
                &balls, [x, 119100.0, 14915.0], [x, 120600.0, 14915.0]));
        }
        let ramp_stop = [101094.62, 119487.01, 14984.847];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
            ramp_stop, [100750.0, 120603.0], 16000.0, 300.0);
        println!("boulder ramp stop to north turn: expanded {expanded}; path {route:?}");
        let east_stop = [115135.0, 120386.88, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls,
            east_stop, [116222.0, 120436.0]);
        println!("boulder ramp east wall local route: expanded {expanded}; route {route:?}");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_wall_front_to_boulder_approaches() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-wall-front-boulder-approaches").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let start = [98971.6, 119102.97, 15091.533];
        for (name, target, height) in [
            ("wall front to rope 3 bottom", [117247.0, 107784.0], 19000.0),
            ("wall front to rope 2 bottom", [119669.0, 95692.0], 19000.0),
            ("wall front to boulder top", [103894.0, 90758.0], 23500.0),
            ("wall front to boulder drop area", [101000.0, 109050.0], 19000.0),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, target, height, 600.0);
            println!("{name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(15).copied().collect::<Vec<_>>()));
            if name == "wall front to rope 3 bottom" {
                println!("wall front rope 3 first steps: {:?}",
                    route.as_ref().map(|path| path.iter().take(35).copied().collect::<Vec<_>>()));
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_dropped_boulder_north_approach_route() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-dropped-boulder-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let start = [99528.94, 91012.6, 17475.0];
        for (name, target) in [
            ("north of boulder", [102200.0, 90000.0]),
            ("west north lane", [100100.0, 90000.0]),
            ("northwest edge", [100500.0, 90500.0]),
            ("east of boulder", [103700.0, 91915.0]),
            ("far east lane", [104500.0, 91000.0]),
            ("southwest detour", [98500.0, 94500.0]),
            ("southern east lane", [103700.0, 93700.0]),
            ("south of boulder", [102200.0, 93700.0]),
            ("second trap", [100100.0, 109250.0]),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, target, 19000.0, 550.0);
            println!("{name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(12).copied().collect::<Vec<_>>()));
        }
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
            [101950.0, 91915.0, 17470.0], [100100.0, 109250.0], 19000.0, 550.0);
        println!("boulder to second trap: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
            route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
            route.as_ref().map(|path| path.iter().step_by(10).copied().collect::<Vec<_>>()));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_open_wall_dragon_approach_route() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-open-wall-dragon-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let start = [99676.125, 109332.945, 17475.0];
        for (name, target, height) in [
            ("north opening", [100000.0, 115000.0], 19000.0),
            ("chamber approach", [100000.0, 130000.0], 19000.0),
            ("dragon", [100117.0, 138250.0], 20000.0),
            ("lodestone", [81791.0, 145754.0], 20000.0),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, target, height, 800.0);
            println!("{name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(15).copied().collect::<Vec<_>>()));
            if name == "dragon" {
                println!("dragon bend cells: {:?}", route.as_ref().map(|path| path.iter().skip(72).take(65).copied().collect::<Vec<_>>()));
                println!("dragon final cells: {:?}", route.as_ref().map(|path| path.iter().skip(130).copied().collect::<Vec<_>>()));
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_dragon_to_lodestone_route_after_young_man() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-dragon-lodestone-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let start = [97152.0, 144399.0, 14915.0];
        for (name, target) in [
            ("crystal altar", [99844.0, 152716.0]),
            ("Lodestone", [81791.0, 145754.0]),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, target, 20000.0, 800.0);
            println!("post-Young-Man to {name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().copied().collect::<Vec<_>>()));
            if name == "crystal altar" { assert!(route.is_some()); }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_lodestone_return_from_lower_boulder_route() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-lodestone-return-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let start = [106214.0, 93927.0, 17475.0];
        for (name, target) in [
            ("rope 3 bottom", [117247.0, 107784.0]),
            ("turned bridge south bank", [83731.0, 67517.0]),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, target, 19000.0, 650.0);
            println!("Lodestone return to {name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(15).copied().collect::<Vec<_>>()));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_open_wall_to_teleport_pad_route() {
        use kq8_core::{collide::BallStack, connor_mover::CONNOR_BOX};
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-open-wall-teleport-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let balls = BallStack::from_box(CONNOR_BOX.0, CONNOR_BOX.1);
        let start = [99749.75, 109403.58, 17475.0];
        let pad = [127324.0, 108705.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, start, pad);
        println!("Gnome open wall to pad: expanded {expanded} cells; turns {route:?}");
        for (name, from) in [
            ("arrival", [105233.555, 36429.613, 17475.0]),
            ("conversation hall", [113217.7, 62000.4, 17475.0]),
        ] {
            let (expanded, route) = gnome_building_route(&objects.buildings, &balls, from, pad);
            println!("Gnome {name} to pad: expanded {expanded} cells; turns {route:?}");
        }
        let floor = ground.terrain.floor_at(pad[0], pad[1]).map(|sample| sample.height);
        println!("Gnome pad terrain floor: {floor:?}; trap starts at z17600");
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
            start, pad, 18000.0, 600.0);
        println!("Gnome open wall to pad with floor changes: expanded {expanded} states; path length {:?}; sampled {:?}",
            route.as_ref().map(Vec::len),
            route.as_ref().map(|path| path.iter().step_by(8).copied().collect::<Vec<_>>()));
        let third_rock_floor = [137311.0, 70325.0, 12355.0];
        for (name, target, upper_height) in [
            ("ShardFuse gem", [139835.0, 106405.0], 13000.0),
            ("teleport pad", pad, 18000.0),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                third_rock_floor, target, upper_height, 700.0);
            println!("Gnome third Rock to {name}: expanded {expanded} states; path length {:?}; sampled {:?}",
                route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(8).copied().collect::<Vec<_>>()));
            if name == "teleport pad" {
                let path = route.as_ref().expect("installed floor route to Gnome pad");
                let end = path.last().unwrap();
                assert!((end[0] - pad[0]).hypot(end[1] - pad[1]) <= 700.0);
                assert!(end[2] >= 17000.0, "pad approach should regain the upper floor: {end:?}");
                let mut sampled: Vec<_> = path.iter().step_by(4).copied().collect();
                if sampled.last() != Some(end) { sampled.push(*end); }
                let landmarks: Vec<_> = sampled.iter().enumerate().map(|(i, point)| serde_json::json!({
                    "name": format!("pad route {i}"), "xy": [point[0], point[1]],
                    "radius": 120, "run": true,
                })).collect();
                println!("GNOME_PAD_ROUTE_JSON={}", serde_json::json!({"start": 5, "landmarks": landmarks}));
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_shard_fuse_script_sources() {
        let game = game_install();
        let archive = kq8_data::VolArchive::open(&game.volume_path("Gnome", "kq").unwrap()).unwrap();
        for entry in archive.entries() {
            if !entry.name.to_ascii_lowercase().ends_with(".cs") { continue; }
            let bytes = archive.unpack(entry).unwrap().data;
            let contents = String::from_utf8_lossy(&bytes);
            let lower = contents.to_ascii_lowercase();
            if lower.contains("shardfuse") || lower.contains("gem.kq") || lower.contains("gempiece") {
                println!("ShardFuse/gem source: {}", entry.name);
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_dragon_spawn_support_geometry() {
        use kq8_core::collide::{BallStack, ObjectHit};
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-dragon-spawn-support").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let from = [100117.0, 138250.0, 15200.0];
        let to = [100117.0, 138250.0, 14000.0];
        let ball = BallStack::from_box([-100.0, -100.0, 0.0], [100.0, 100.0, 500.0]);
        let mut support = Vec::new();
        for b in &objects.buildings {
            if let Some(hit) = b.sweep(&ball, from, to) {
                if hit.normal[2] > 0.7 {
                    println!("building support {}: {:?}; origin {:?}; bounds {:?}..{:?}", b.name, hit.touch, b.placement.position, b.world_min, b.world_max);
                    support.push((b.name.as_str(), hit.touch[2]));
                }
            }
        }
        for o in &objects.objects {
            if let Some(ObjectHit::Contact(hit)) = o.sweep(&ball, from, to) {
                if hit.normal[2] > 0.7 { println!("object support {}: {:?}", o.name, hit.touch); }
            }
        }
        assert!(support.iter().any(|(name, height)| name.eq_ignore_ascii_case("gnome14") && (*height - 14890.0).abs() < 1.0));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_dragon_to_fuse_source_route() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-dragon-fuse-source-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for (name, start) in [
            ("from Dragon west turn", [105087.83, 133646.52, 14915.0]),
            ("from open wall", [99676.125, 109332.945, 17475.0]),
            ("from original entry", [88624.0, 62661.0, 17475.0]),
            ("from lower Rock room", [137129.0, 70102.0, 12355.0]),
            ("from lower east turn", [122272.0, 49116.0, 12355.0]),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, [139835.0, 106405.0], 19000.0, 800.0);
            println!("fuse source {name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(20).copied().collect::<Vec<_>>()));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_fuse_room_exits() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-fuse-room-exits").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let start = [139835.0, 106405.0, 12354.0];
        for (name, target) in [
            ("old guy", [141166.0, 106787.0]),
            ("lower Rock room", [137129.0, 70102.0]),
            ("south passage", [140000.0, 100000.0]),
            ("north passage", [140000.0, 115000.0]),
        ] {
            let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
                start, target, 19000.0, 800.0);
            println!("fuse room {name}: expanded {expanded}; last {:?}; path len {:?}; sampled {:?}",
                route.as_ref().and_then(|path| path.last()), route.as_ref().map(Vec::len),
                route.as_ref().map(|path| path.iter().step_by(15).copied().collect::<Vec<_>>()));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn gnome_fuse_room_west_gap_geometry() {
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-fuse-west-gap").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for building in &objects.buildings {
            if building.world_min[0] <= 141000.0 && building.world_max[0] >= 132000.0
                && building.world_min[1] <= 112000.0 && building.world_max[1] >= 99000.0 {
                println!("gap building {} {:?}..{:?}", building.name, building.world_min, building.world_max);
            }
        }
        for y in [101500.0, 102500.0, 103500.0, 104500.0, 105500.0, 106500.0, 107500.0, 108500.0, 109500.0] {
            let samples: Vec<_> = (133000..=140000).step_by(500).map(|x| {
                let x = x as f32;
                let height = ground.terrain.floor_at(x, y).map(|g| g.height.round() as i32);
                format!("{x:.0}:{height:?}")
            }).collect();
            println!("gap terrain y{y:.0}: {}", samples.join(" "));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_tradepost_east_to_weirdling_collision_route() {
        use kq8_core::{collide::BallStack, connor_mover::CONNOR_BOX};
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-tradepost-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let tradepost = objects.buildings.iter()
            .find(|building| building.name.eq_ignore_ascii_case("tradpost")).unwrap();
        println!("tradpost world bounds {:?}..{:?}", tradepost.world_min, tradepost.world_max);
        let balls = BallStack::from_box(CONNOR_BOX.0, CONNOR_BOX.1);
        let start = [147438.0, 131239.0, 1742.0];
        let target = [144476.0, 131239.0];
        println!("direct eastern approach: {:?}",
            gnome_segment_hit(&objects.buildings, &balls, start, [target[0], target[1], start[2]]));
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, start, target);
        println!("tradepost building-only route: expanded {expanded}; {route:?}");
        let diamond_save = [142464.98, 131366.3, 1745.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls,
            diamond_save, [142974.0, 125386.0]);
        println!("diamond-save tradepost exit: expanded {expanded}; {route:?}");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_stone_order_script_writers() {
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut hits = 0;
        for (name, _, bytes) in world.entries_ending(".cs").into_iter()
            .chain(world.entries_ending(".kq")) {
            let Ok(bytes) = bytes else { continue };
            for (index, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                let lower = line.to_ascii_lowercase();
                if ["stone::returned", "stoneorder", "metalshaft"].iter()
                    .any(|needle| lower.contains(needle)) {
                    println!("Barren {name}:{}: {}", index + 1, line.trim());
                    hits += 1;
                }
            }
        }
        assert!(hits > 0, "the installed Barren archive had no Stone of Order references");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_return_transport_script_scan() {
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut hits = 0;
        for (name, _, bytes) in world.entries_ending(".cs") {
            let Ok(bytes) = bytes else { continue };
            for (index, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                let lower = line.to_ascii_lowercase();
                if lower.contains("setrope") || lower.contains("teleport")
                    || lower.contains("move connor") || lower.contains("kqconner::walkto") {
                    println!("Barren {name}:{}: {}", index + 1, line.trim());
                    hits += 1;
                }
            }
        }
        assert!(hits > 0, "the installed Barren archive had no transport references");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_tradepost_clock_line_scan() {
        use kq8_core::collide::{BoxCollider, ColliderKind};
        use kq8_core::connor_mover::{Mover, Scene};
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        for (name, _, bytes) in world.entries_ending(".cs") {
            let Ok(bytes) = bytes else { continue };
            for (line_no, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                if line.to_ascii_lowercase().contains("tradclck") {
                    println!("tradepost clock script {name}:{}: {}", line_no + 1, line.trim());
                }
            }
        }
        let mut log = Log::create("barren-tradepost-clock-scan").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let clock = objects.clickables.iter().find(|item| item.name.eq_ignore_ascii_case("tradclck"))
            .expect("installed tradepost clock click box");
        println!("clock placements {:?}", objects.placed.iter()
            .filter(|(placed, _, _)| placed.name.eq_ignore_ascii_case("tradclck"))
            .map(|(placed, _, unused)| (&placed.name, placed.position, *unused)).collect::<Vec<_>>());
        let box_hit = BoxCollider { name: clock.name.clone(), min: clock.min, max: clock.max,
            placement: clock.placement, kind: ColliderKind::default() };
        println!("tradepost clock position {:?} bounds {:?}..{:?} rotation {:?}",
            clock.placement.position, clock.min, clock.max, clock.placement.rotation);
        let target = [144476.0, 131239.0, 2500.0];
        let offset = [-1745.0, 1576.0, 1400.0];
        for y in (128000..=136000).step_by(500) {
            let row: String = (139000..=146000).step_by(500).map(|x| {
                let x = x as f32;
                let y = y as f32;
                let eye = [x + offset[0], y + offset[1], 1745.0 + offset[2]];
                if box_hit.line_hit(eye, target).is_some() { 'X' } else { '.' }
            }).collect();
            println!("tradepost clock ray y={y}: {row}");
        }
        println!("clock in Connor collision: {}", objects.objects.iter()
            .any(|item| item.name.eq_ignore_ascii_case("tradclck")));
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        let mut mover = Mover::new([142093.0, 131353.0, 1745.0], true);
        for index in 0..40 {
            let before = mover.position;
            let report = mover.update([100.0, 0.0, 0.0], &scene);
            if index % 5 == 0 || mover.position[0] - before[0] < 90.0 {
                println!("tradepost east step {index}: {:?}, check {}, hits {:?}", mover.position,
                    report.check, report.hits.iter().map(|hit| (&hit.hit.what, hit.result)).collect::<Vec<_>>());
            }
            if mover.position[0] - before[0] < 90.0 { break; }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_seven_stones_numeric_heightmap() {
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-seven-stones-heightmap").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let bridge = objects.buildings.iter()
            .find(|building| building.name.eq_ignore_ascii_case("7stone8")).unwrap();
        for i in (0..=26).rev() {
            let y = 207500 + i * 1000;
            let mut row = Vec::new();
            for x in (169500..=201500).step_by(1000) {
                let hit = bridge.line_hit([x as f32, y as f32, 10000.0],
                    [x as f32, y as f32, -1000.0]);
                row.push(hit.map(|p| format!("{:02}", (p[2] / 100.0).round() as i32))
                    .unwrap_or_else(|| "..".to_owned()));
            }
            println!("7stone8 y={y}: {}", row.join(" "));
        }
        for x in [170250.0, 171000.0, 171500.0, 172000.0, 172500.0] {
            let samples: Vec<_> = (201000..=219000).step_by(500).map(|y| {
                let y = y as f32;
                let floor = ground.terrain.floor_at(x, y).map(|g| g.height.round() as i32);
                let flags = ground.terrain.flags_at(x, y);
                let bridge_z = bridge.line_hit([x, y, 10000.0], [x, y, -1000.0])
                    .map(|p| p[2].round() as i32);
                format!("{}:{floor:?}/{flags:#x}/{bridge_z:?}", y as i32)
            }).collect();
            println!("7stone8 crossing x={x:.0} floor/flags/bridge: {}", samples.join(" "));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_sanctuary_numeric_heightmap() {
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-sanctuary-heightmap").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let structures: Vec<_> = ["lookout", "lookout2"].iter().map(|name| objects.buildings.iter()
            .find(|building| building.name.eq_ignore_ascii_case(name)).unwrap()).collect();
        println!("sanctuary heightmap x=62000..84000 step 2000; A=lookout, B=lookout2; height hundreds");
        for y in (0..=25).rev().map(|i| 86000 + i * 2000) {
            let row: Vec<_> = (62000..=84000).step_by(2000).map(|x| {
                structures.iter().enumerate().filter_map(|(i, structure)| {
                    structure.line_hit([x as f32, y as f32, 30000.0],
                        [x as f32, y as f32, -1000.0]).map(|p| (i, p[2]))
                }).max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, z)| format!("{}{:03}", if i == 0 {'A'} else {'B'}, (z / 100.0).round() as i32))
                .unwrap_or_else(|| "....".to_owned())
            }).collect();
            println!("sanctuary y={y}: {}", row.join(" "));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_tradepost_to_tile_south_mover_route() {
        use kq8_core::connor_mover::{Mover, Scene, State};
        use kq8_data::envinfo::FAST_POISON;
        use std::{cmp::Reverse, collections::{BinaryHeap, HashMap, HashSet}};
        type Cell = (i32, i32, i32);
        const STEP: f32 = 1000.0;
        const LIMIT: usize = 60000;
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-gong-mover-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        // Earned outdoor save after the west-plain and southeast bends.
        let start = [106867.87, 140844.42, 931.73];
        // Inside the authored Tile3 south entry trap.
        let target = [93000.0, 148000.0];
        let terrain = &ground.terrain;
        let scene = Scene::new(terrain, &objects.buildings, &[]);
        for x in [91868.0, 92868.0, 93868.0, 94868.0] {
            for y in [145844.0, 146844.0, 147344.0, 147844.0, 148344.0, 148844.0] {
                let floor = terrain.floor_at(x, y);
                println!("tile entry ({x:.0},{y:.0}): floor {floor:?}, flags {:#x}", terrain.flags_at(x, y));
            }
        }
        let mut probe = Mover::new([92867.87, 146844.42, 191.11], true);
        for index in 0..5 {
            let report = probe.update([0.0, 200.0, 0.0], &scene);
            println!("tile entry north probe {index}: {:?}, check {}, hits {:?}",
                probe.position, report.check, report.hits.iter().map(|hit| (&hit.hit.what, hit.result)).collect::<Vec<_>>());
        }
        let spot = |i: i32, j: i32| [start[0] + i as f32 * STEP, start[1] + j as f32 * STEP];
        let key = |i: i32, j: i32, z: f32| (i, j, (z / 500.0).round() as i32);
        let priority = |i: i32, j: i32, cost: i32| {
            let [x, y] = spot(i, j);
            cost + ((x - target[0]).hypot(y - target[1]) / STEP * 1000.0) as i32
        };
        let first = key(0, 0, start[2]);
        let mut pending = BinaryHeap::from([Reverse((priority(0, 0, 0), 0, first))]);
        let mut movers = HashMap::from([(first, Mover::new(start, true))]);
        let mut parents = HashMap::<Cell, Cell>::new();
        let mut closed = HashSet::new();
        let mut goal = None;
        while let Some(Reverse((_, cost, current))) = pending.pop() {
            if !closed.insert(current) { continue; }
            let mover = movers[&current].clone();
            let at = mover.position;
            if (at[0] - target[0]).hypot(at[1] - target[1]) <= 800.0 && mover.on_ground {
                goal = Some(current);
                break;
            }
            if closed.len() >= LIMIT { break; }
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (i, j) = (current.0 + di, current.1 + dj);
                let [x, y] = spot(i, j);
                let authored_south_bridge = (90000.0..=95000.0).contains(&x)
                    && (147000.0..=150500.0).contains(&y);
                if !(0.0..=250000.0).contains(&x) || !(0.0..=280000.0).contains(&y)
                    || terrain.flags_at(x, y) & FAST_POISON != 0 && !authored_south_bridge { continue; }
                let mut next = mover.clone();
                for _ in 0..5 {
                    next.update([di as f32 * STEP / 5.0, dj as f32 * STEP / 5.0, 0.0], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead { continue; }
                for _ in 0..30 {
                    if next.on_ground { break; }
                    next.update([0.0; 3], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead || !next.on_ground
                    || (next.position[0] - x).hypot(next.position[1] - y) > STEP * 0.25 { continue; }
                let neighbor = key(i, j, next.position[2]);
                if closed.contains(&neighbor) || movers.contains_key(&neighbor) { continue; }
                movers.insert(neighbor, next);
                parents.insert(neighbor, current);
                pending.push(Reverse((priority(i, j, cost + 1000), cost + 1000, neighbor)));
            }
        }
        let nearest = closed.iter().min_by(|a, b| {
            let distance = |cell: &Cell| {
                let at = movers[cell].position;
                (at[0] - target[0]).hypot(at[1] - target[1])
            };
            distance(a).total_cmp(&distance(b))
        }).map(|cell| movers[cell].position);
        println!("Barren tile south search expanded {} states; nearest {nearest:?}", closed.len());
        let (low, high) = closed.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]),
            |(mut low, mut high), cell| {
                let at = movers[cell].position;
                for axis in 0..3 { low[axis] = low[axis].min(at[axis]); high[axis] = high[axis].max(at[axis]); }
                (low, high)
            });
        println!("Barren tile south searched bounds {low:?}..{high:?}");
        let mut close: Vec<_> = closed.iter().map(|cell| movers[cell].position).collect();
        close.sort_by(|a, b| (a[0] - target[0]).hypot(a[1] - target[1])
            .total_cmp(&(b[0] - target[0]).hypot(b[1] - target[1])));
        println!("Barren tile south nearest states {:?}", close.iter().take(12).collect::<Vec<_>>());
        for y in (125000..=245000).step_by(10000) {
            let samples: Vec<_> = (125000..=215000).step_by(10000).map(|x| {
                let at = terrain.floor_at(x as f32, y as f32).map(|g| g.height.round() as i32);
                let flag = if terrain.flags_at(x as f32, y as f32) & FAST_POISON != 0 { "L" } else { " " };
                format!("{x}:{at:?}{flag}")
            }).collect();
            println!("Barren floor y={y}: {}", samples.join(" "));
        }
        if let Some(mut cell) = goal {
            let mut path = vec![movers[&cell].position];
            while let Some(&previous) = parents.get(&cell) {
                cell = previous;
                path.push(movers[&cell].position);
            }
            path.reverse();
            println!("Barren tile south route length {}", path.len());
            for (index, point) in path.iter().enumerate() {
                if index % 5 == 0 || index + 1 == path.len() {
                    println!("Barren tile south point {index}: ({:.0}, {:.0}, {:.0})", point[0], point[1], point[2]);
                }
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_tile_north_to_first_gong_direct_probe() {
        use kq8_core::connor_mover::{Mover, Scene, State};
        use kq8_data::envinfo::FAST_POISON;
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-gong-north-direct-probe").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &[]);
        let start: [f32; 3] = [92596.9, 166830.25, 0.0];
        let target: [f32; 2] = [185090.0, 238000.0];
        let distance = (target[0] - start[0]).hypot(target[1] - start[1]);
        let steps = (distance / 200.0).ceil() as usize;
        let step = [(target[0] - start[0]) / steps as f32, (target[1] - start[1]) / steps as f32, 0.0];
        let mut mover = Mover::new(start, true);
        for n in 1..=steps {
            let before = mover.position;
            let report = mover.update(step, &scene);
            let at = mover.position;
            let expected = [start[0] + n as f32 * step[0], start[1] + n as f32 * step[1]];
            let error = (at[0] - expected[0]).hypot(at[1] - expected[1]);
            let flags = ground.terrain.flags_at(at[0], at[1]);
            if n % 25 == 0 || error > 250.0 || flags & FAST_POISON != 0 || mover.state == State::Dead {
                println!("north-to-gong step {n}/{steps}: at ({:.0},{:.0},{:.0}), wanted ({:.0},{:.0}), error {:.0}, flags {flags:#x}, ground {}, hits {:?}",
                    at[0], at[1], at[2], expected[0], expected[1], error, report.check,
                    report.hits.iter().map(|hit| (&hit.hit.what, hit.result)).collect::<Vec<_>>());
            }
            if error > 250.0 || flags & FAST_POISON != 0 || mover.state == State::Dead { break; }
            if (at[0] - before[0]).hypot(at[1] - before[1]) < 20.0 {
                println!("north-to-gong stopped at step {n}: no forward progress");
                break;
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_tile_north_to_gong_rope_mover_route() {
        use kq8_core::connor_mover::{Mover, Scene, State};
        use kq8_core::terrain_hazards::ONTOP;
        use kq8_data::envinfo::{FAST_POISON, LIQUID};
        use std::{cmp::Reverse, collections::{BinaryHeap, HashMap, HashSet}};
        type Cell = (i32, i32, i32);
        const LIMIT: usize = 80000;
        let return_to_gate = std::env::var_os("KQ8_BARREN_RETURN_TO_GATE").is_some();
        let bridge1_south = std::env::var_os("KQ8_BARREN_BRIDGE1_SOUTH").is_some();
        let cap1_north = std::env::var_os("KQ8_BARREN_BRIDGE_TO_CAP1").is_some();
        let cap2_north = std::env::var_os("KQ8_BARREN_CAP1_TO_CAP2").is_some();
        let caps_to_vent = std::env::var_os("KQ8_BARREN_CAPS_TO_VENT").is_some();
        let vent_wall_detour = std::env::var_os("KQ8_BARREN_VENT_WALL_DETOUR").is_some();
        let vent_upper = std::env::var_os("KQ8_BARREN_VENT_UPPER").is_some();
        let caps_return_bridge = std::env::var_os("KQ8_BARREN_CAPS_RETURN_BRIDGE").is_some();
        let caps_bridge3_plate = std::env::var_os("KQ8_BARREN_CAPS_BRIDGE3_PLATE").is_some();
        let lift_to_bridge3 = std::env::var_os("KQ8_BARREN_LIFT_TO_BRIDGE3").is_some();
        let bridge3_south_to_corridor = std::env::var_os("KQ8_BARREN_BRIDGE3_SOUTH_TO_CORRIDOR").is_some();
        let west_slope_bypass = std::env::var_os("KQ8_BARREN_WEST_SLOPE_BYPASS").is_some();
        let tile_to_fire_gem = std::env::var_os("KQ8_BARREN_TILE_TO_FIRE_GEM").is_some();
        let fire_gem_final = std::env::var_os("KQ8_BARREN_FIRE_GEM_FINAL").is_some();
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-gong-north-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let route_objects: &[_] = if return_to_gate || bridge1_south || cap1_north || cap2_north || caps_to_vent || vent_wall_detour || vent_upper || caps_return_bridge || caps_bridge3_plate || lift_to_bridge3 || bridge3_south_to_corridor || west_slope_bypass || tile_to_fire_gem || fire_gem_final { &objects.objects } else { &[] };
        let scene = Scene::new(&ground.terrain, &objects.buildings, route_objects);
        if fire_gem_final {
            let mut probe = Mover::new([133596.9, 227330.25, 14760.627], true);
            for step in 0..35 {
                let report = probe.update([0.0, 25.0, 0.0], &scene);
                let roof = objects.buildings.iter().filter(|b| b.name == "rpyramid")
                    .filter_map(|b| b.line_hit([probe.position[0], probe.position[1], 17000.0],
                        [probe.position[0], probe.position[1], 9000.0]).map(|p| p[2]))
                    .max_by(|a, b| a.total_cmp(b));
                println!("Fire Gem final probe {step}: {:?}, roof {roof:?}, check {}, hits {:?}",
                    probe.position, report.check,
                    report.hits.iter().map(|h| (h.pass, h.hit.what.as_str(), h.result,
                        h.hit.position, h.hit.normal)).collect::<Vec<_>>());
            }
        }
        if caps_bridge3_plate {
            for y in (44500..=47500).step_by(250) {
                let mut mover = Mover::new([26367.0, y as f32, 2590.0], true);
                for _ in 0..40 { mover.update([-25.0, 0.0, 0.0], &scene); }
                println!("Barren bridge3 south mover west y={y}: end {:?}", mover.position);
            }
            for x in (21250..=23500).step_by(250).chain(std::iter::once(31167)) {
                let from = [x as f32, 37000.0, 3500.0];
                let to = [x as f32, 35000.0, 3500.0];
                let first = objects.buildings.iter().filter_map(|b|
                    b.line_hit(from, to).map(|p| (b.name.as_str(), p[1])))
                    .max_by(|a, b| a.1.total_cmp(&b.1));
                let mut mover = Mover::new([x as f32, 37000.0, 2821.0], true);
                for _ in 0..80 { mover.update([0.0, -25.0, 0.0], &scene); }
                println!("Barren bridge north lip x={x}: line {first:?}; mover {:?}", mover.position);
            }
            for step in [25.0, 82.7] {
                let mut mover = Mover::new([22334.068, 37152.47, 2821.2053], true);
                let mut contact = None;
                let mut lip = None;
                for tick in 0..100 {
                    let report = mover.update([0.0, -step, 0.0], &scene);
                    if lip.is_none() && mover.position[1] <= 36300.0 {
                        lip = Some((tick, mover.position, report.across,
                            report.hits.iter().map(|h| (h.pass, h.hit.what.clone(), h.result)).collect::<Vec<_>>()));
                    }
                    if contact.is_none() {
                        contact = report.hits.iter().find(|h| h.hit.what == "sublayer")
                            .map(|h| (tick, mover.position, h.pass, h.result));
                    }
                    if mover.position[1] < 35000.0 { break; }
                }
                println!("Barren bridge lip from saved slope, step {step}: lip {lip:?}, end {:?}, first sublayer {contact:?}", mover.position);
            }
            for start in [[22313.0, 36374.0, 3038.0], [22313.0, 36291.0, 3038.0],
                [22334.0, 36302.0, 3038.0], [22334.0, 36277.0, 3038.0]] {
                let mut mover = Mover::new(start, true);
                let report = mover.update([0.0, -82.7, 0.0], &scene);
                println!("Barren bridge lip exact {start:?}: end {:?}, across {}, hits {:?}",
                    mover.position, report.across,
                    report.hits.iter().map(|h| (h.pass, h.hit.what.as_str(), h.result, h.hit.position, h.hit.normal)).collect::<Vec<_>>());
            }
        }
        if vent_upper {
            for y in (24000..=39000).step_by(1000) {
                for z in [3500.0, 4200.0] {
                    let from = [23500.0, y as f32, z];
                    let to = [21500.0, y as f32, z];
                    let first = objects.buildings.iter().filter_map(|b|
                        b.line_hit(from, to).map(|p| (b.name.as_str(), p[0])))
                        .max_by(|a, b| a.1.total_cmp(&b.1));
                    println!("Barren vent west wall y={y} z={z:.0}: {first:?}");
                }
            }
        }
        if cap2_north {
            let buttons: Vec<_> = objects.doors.iter().filter(|door|
                ["safedoor", "mimb", "trianglb", "circleb", "squareb"]
                    .iter().any(|name| door.placement.name.eq_ignore_ascii_case(name))).collect();
            for door in &buttons {
                println!("Barren safe door {} {:?} box {:?}", door.placement.name,
                    door.placement.position, door.bounds);
            }
            for from in [[24932.0, 22655.0, 4206.0], [27000.0, 22000.0, 4206.0],
                [27000.0, 20500.0, 4206.0], [27000.0, 19000.0, 4206.0],
                [29500.0, 22000.0, 4206.0], [25000.0, 22000.0, 4206.0],
                [30432.0, 21155.0, 4206.0], [30432.0, 20155.0, 4206.0],
                [29932.0, 19655.0, 4206.0], [29432.0, 19155.0, 4206.0],
                [28932.0, 19155.0, 4206.0]] {
                for door in buttons.iter().filter(|door| !door.placement.name.eq_ignore_ascii_case("safedoor")) {
                    let target = door.placement.position;
                    let first = objects.buildings.iter().filter_map(|building|
                        building.line_hit(from, target).map(|point| {
                            let distance = (point[0] - from[0]).hypot(point[1] - from[1]).hypot(point[2] - from[2]);
                            (building.name.as_str(), distance)
                        })).min_by(|a, b| a.1.total_cmp(&b.1));
                    println!("Barren safe line {:?} to {} {:?}: first building {:?}",
                        from, door.placement.name, target, first);
                }
            }
            for building in objects.buildings.iter().filter(|b|
                b.name.eq_ignore_ascii_case("sublayer")
                    && b.world_min[0] <= 31000.0 && b.world_max[0] >= 24000.0
                    && b.world_min[1] <= 24000.0 && b.world_max[1] >= 16000.0) {
                println!("Barren safe sublayer {:?}..{:?}", building.world_min, building.world_max);
            }
            for y in (17000..=23000).step_by(1000) {
                let row: Vec<_> = (24000..=30000).step_by(1000).map(|x| {
                    let floor = ground.terrain.floor_at(x as f32, y as f32)
                        .map(|sample| sample.height.round() as i32);
                    format!("{x}:{floor:?}")
                }).collect();
                println!("Barren safe floor y={y}: {}", row.join(" "));
            }
        }
        if bridge1_south {
            for [x, y] in [[36240.0, 45086.0], [36233.0, 44323.0],
                [43002.0, 43654.0], [31167.0, 48700.0]] {
                println!("Barren bridge terrain ({x:.0}, {y:.0}): flags={:#x}, floor={:?}",
                    ground.terrain.flags_at(x, y), ground.terrain.floor_at(x, y));
            }
        }
        if return_to_gate {
            for building in objects.buildings.iter().filter(|building|
                building.name.eq_ignore_ascii_case("entdwarf2")) {
                println!("Barren gate building {} {:?}..{:?}", building.name,
                    building.world_min, building.world_max);
            }
            for object in objects.objects.iter().filter(|object|
                object.name.eq_ignore_ascii_case("entdwarf2")) {
                println!("Barren gate object {} {:?}..{:?} at {:?}", object.name,
                    object.min, object.max, object.placement);
            }
            for object in objects.objects.iter().filter(|object| object.name == "rock") {
                println!("Barren return object {} {:?}..{:?} at {:?}", object.name,
                    object.min, object.max, object.placement);
            }
            for x in (116000..=135000).step_by(500) {
                let hits: Vec<_> = objects.buildings.iter().filter_map(|building| {
                    building.line_hit([x as f32, 66692.0, 500.0],
                        [x as f32, 67692.0, 500.0])
                        .map(|point| format!("{}@{:.0}", building.name, point[1]))
                }).collect();
                println!("Barren return south crossing x={x}: {}",
                    if hits.is_empty() { "open".into() } else { hits.join(",") });
            }
        }
        for (placed, _, unused) in objects.placed.iter().filter(|(p, _, _)| {
            let name = p.name.to_ascii_lowercase();
            name.contains("bas") || name.contains("rock") || name.contains("stone")
        }) {
            println!("Barren Basilisk-area placed {} {:?} unused {}", placed.name, placed.position, unused);
        }
        for trap in objects.traps.iter().filter(|trap| {
            ["basrope1", "basrope2", "bastrap1", "bastrap3"]
                .iter().any(|name| trap.settings.name.eq_ignore_ascii_case(name))
        }) {
            println!("Barren connector trap {} box {:?}", trap.settings.name, trap.full_box());
        }
        for building in objects.buildings.iter().filter(|building|
            building.name.eq_ignore_ascii_case("basrocks")) {
            println!("Barren connector building {} box {:?}..{:?}",
                building.name, building.world_min, building.world_max);
            for (name, from, to) in [
                ("south-low", [115994.0, 74557.0, 140.0], [116480.0, 68500.0, 1000.0]),
                ("southeast-low", [119842.0, 73425.0, 0.0], [116800.0, 68500.0, 1000.0]),
                ("east-low", [119859.0, 67350.0, 0.0], [116800.0, 67350.0, 1000.0]),
                ("south-high", [116859.0, 82350.0, 5735.0], [117000.0, 67350.0, 5700.0]),
            ] {
                println!("Barren connector ray {name}: {:?}", building.line_hit(from, to));
            }
            for z in [500.0, 1500.0, 3000.0, 5500.0] {
                let south: Vec<_> = (112000..=133000).step_by(500)
                    .filter(|&x| building.line_hit([x as f32, 75000.0, z], [x as f32, 73000.0, z]).is_none())
                    .collect();
                let north: Vec<_> = (112000..=133000).step_by(500)
                    .filter(|&x| building.line_hit([x as f32, 57500.0, z], [x as f32, 59500.0, z]).is_none())
                    .collect();
                let east: Vec<_> = (58500..=74000).step_by(500)
                    .filter(|&y| building.line_hit([134000.0, y as f32, z], [132000.0, y as f32, z]).is_none())
                    .collect();
                let west: Vec<_> = (58500..=74000).step_by(500)
                    .filter(|&y| building.line_hit([111000.0, y as f32, z], [113000.0, y as f32, z]).is_none())
                    .collect();
                println!("Barren basrocks open perimeter z={z}: south {south:?}, north {north:?}, east {east:?}, west {west:?}");
            }
        }
        for building in objects.buildings.iter().filter(|b|
            b.world_min[0] <= 140000.0 && b.world_max[0] >= 90000.0
                && b.world_min[1] <= 120000.0 && b.world_max[1] >= 70000.0) {
            println!("Barren Basilisk corridor building {} {:?}..{:?}",
                building.name, building.world_min, building.world_max);
        }
        if let Some(blocks) = objects.buildings.iter().find(|b|
            b.name.eq_ignore_ascii_case("basrock3")) {
            for y in (64000..=70000).step_by(500) {
                let row: Vec<_> = (98000..=111000).step_by(500).map(|x| {
                    let top = blocks.line_hit([x as f32, y as f32, 3000.0],
                        [x as f32, y as f32, -500.0])
                        .map(|p| p[2].round() as i32);
                    format!("{x}:{}", top.map(|h| h.to_string()).unwrap_or(".".into()))
                }).collect();
                println!("Barren basrock3 fine top y={y}: {}", row.join(" "));
            }
            for y in (60000..=73000).step_by(1000) {
                let row: Vec<_> = (98000..=113000).step_by(1000).map(|x| {
                    let top = blocks.line_hit([x as f32, y as f32, 3000.0],
                        [x as f32, y as f32, -500.0])
                        .map(|p| p[2].round() as i32);
                    let lava = ground.terrain.flags_at(x as f32, y as f32) & FAST_POISON != 0;
                    format!("{x}:{}{}", top.map(|h| h.to_string()).unwrap_or(".".into()),
                        if lava { "L" } else { "" })
                }).collect();
                println!("Barren basrock3 top y={y}: {}", row.join(" "));
            }
        }
        for y in (73000..=82000).step_by(1000) {
            let row: Vec<_> = (115000..=122000).step_by(1000).map(|x| {
                let floor = ground.terrain.floor_at(x as f32, y as f32)
                    .map(|f| f.height.round() as i32);
                format!("{x}:{floor:?}")
            }).collect();
            println!("Barren basrocks south terrain y={y}: {}", row.join(" "));
        }
        for y in (65000..=120000).step_by(5000) {
            let row: Vec<_> = (100000..=145000).step_by(5000).map(|x| {
                let floor = ground.terrain.floor_at(x as f32, y as f32)
                    .map(|f| f.height.round() as i32);
                let lava = ground.terrain.flags_at(x as f32, y as f32) & FAST_POISON != 0;
                format!("{x}:{floor:?}{}", if lava { "L" } else { "" })
            }).collect();
            println!("Barren Basilisk slope terrain y={y}: {}", row.join(" "));
        }
        for y in (86000..=108000).step_by(2000) {
            let shore: Vec<_> = (100000..=140000).step_by(2000).filter_map(|x| {
                let flags = ground.terrain.flags_at(x as f32, y as f32);
                if flags & FAST_POISON != 0 { return None; }
                let lava_neighbor = [(x - 2000, y), (x + 2000, y), (x, y - 2000), (x, y + 2000)]
                    .iter().any(|&(nx, ny)| ground.terrain.flags_at(nx as f32, ny as f32) & FAST_POISON != 0);
                lava_neighbor.then(|| (x, ground.terrain.floor_at(x as f32, y as f32).map(|f| f.height.round() as i32)))
            }).collect();
            println!("Barren Basilisk lava-shore y={y}: {shore:?}");
        }
        for y in (55000..=80000).step_by(2000) {
            let row: Vec<_> = (95000..=125000).step_by(2000).map(|x| {
                let floor = ground.terrain.floor_at(x as f32, y as f32)
                    .map(|f| (f.height / 1000.0).round() as i32);
                let lava = ground.terrain.flags_at(x as f32, y as f32) & FAST_POISON != 0;
                format!("{x}:{}{}", floor.map(|h| h.to_string()).unwrap_or("?".into()),
                    if lava { "L" } else { "." })
            }).collect();
            println!("Barren Basilisk west-lava terrain y={y}: {}", row.join(" "));
        }
        let return_detour = std::env::var_os("KQ8_BARREN_RETURN_DETOUR").is_some();
        let return_top = std::env::var_os("KQ8_BARREN_RETURN_TOP").is_some();
        let return_altar = std::env::var_os("KQ8_BARREN_RETURN_ALTAR").is_some();
        let return_hill = std::env::var_os("KQ8_BARREN_RETURN_HILL").is_some();
        let return_corridor = std::env::var_os("KQ8_BARREN_RETURN_CORRIDOR").is_some();
        let corridor_to_altar = std::env::var_os("KQ8_BARREN_CORRIDOR_TO_ALTAR").is_some();
        let altar_to_shaft = std::env::var_os("KQ8_BARREN_ALTAR_TO_SHAFT").is_some();
        let shaft_to_tradepost = std::env::var_os("KQ8_BARREN_SHAFT_TO_TRADEPOST").is_some();
        let pike_to_basilisk = std::env::var_os("KQ8_BARREN_PIKE_TO_BASILISK").is_some();
        let met_to_basrope = std::env::var_os("KQ8_BARREN_MET_TO_BASROPE").is_some();
        let met_to_basrope_takeoff = std::env::var_os("KQ8_BARREN_MET_TO_BASROPE_TAKEOFF").is_some();
        let basrocks_landing_to_rope = std::env::var_os("KQ8_BARREN_BASROCKS_LANDING_TO_ROPE").is_some();
        let met_to_lava_slope = std::env::var_os("KQ8_BARREN_MET_TO_LAVA_SLOPE").is_some();
        let shelf_to_lava_blocks = std::env::var_os("KQ8_BARREN_SHELF_TO_LAVA_BLOCKS").is_some();
        let met_to_bastrap_high = std::env::var_os("KQ8_BARREN_MET_TO_BASTRAP_HIGH").is_some();
        let met_to_pipe_cap = std::env::var_os("KQ8_BARREN_MET_TO_PIPE_CAP").is_some();
        let met_to_dwarf_bridge = std::env::var_os("KQ8_BARREN_MET_TO_DWARF_BRIDGE").is_some();
        let met_to_dead_dwarf = std::env::var_os("KQ8_BARREN_MET_TO_DEAD_DWARF").is_some();
        let tongue_to_dead_dwarf = std::env::var_os("KQ8_BARREN_TONGUE_TO_DEAD_DWARF").is_some();
        let tongue_to_crypt_rope = std::env::var_os("KQ8_BARREN_TONGUE_TO_CRYPT_ROPE").is_some();
        let crypt_roof_to_hole = std::env::var_os("KQ8_BARREN_CRYPT_ROOF_TO_HOLE").is_some();
        let crypt_inside_to_symbols = std::env::var_os("KQ8_BARREN_CRYPT_INSIDE_TO_SYMBOLS").is_some();
        let met_to_tomb_mim = std::env::var_os("KQ8_BARREN_MET_TO_TOMB_MIM").is_some();
        let west_dwarf_route = met_to_pipe_cap || met_to_dwarf_bridge;
        let tomb_route = met_to_dead_dwarf || tongue_to_dead_dwarf || tongue_to_crypt_rope || crypt_roof_to_hole || crypt_inside_to_symbols || met_to_tomb_mim || return_to_gate;
        let lower_rope_route = met_to_basrope || met_to_basrope_takeoff || basrocks_landing_to_rope;
        let step: f32 = if basrocks_landing_to_rope || crypt_roof_to_hole || crypt_inside_to_symbols || bridge3_south_to_corridor || fire_gem_final { 250.0 }
            else if tongue_to_dead_dwarf || tongue_to_crypt_rope || met_to_lava_slope || shelf_to_lava_blocks || return_detour || return_top || corridor_to_altar || altar_to_shaft || return_to_gate || bridge1_south || cap1_north || cap2_north || caps_to_vent || vent_wall_detour || vent_upper || caps_return_bridge || caps_bridge3_plate || lift_to_bridge3 || west_slope_bypass { 500.0 }
            else { 1000.0 };
        let start: [f32; 3] = if fire_gem_final {
            // Final reachable point in the earned-save route search.
            [133596.9, 226830.25, 14537.007]
        } else if basrocks_landing_to_rope {
            // Live normal-jump landing after the basrocks south opening.
            [119812.0, 72741.0, 0.0]
        } else if lift_to_bridge3 {
            // Grounded LiftNorthExit save after walking off the lift pad.
            [12839.117, 33299.484, 3038.0]
        } else if bridge3_south_to_corridor {
            // Earned Bridge3EastBank save, before the one-way steep lip.
            [31278.824, 44735.96, 2590.0]
        } else if west_slope_bypass {
            // Fresh-saveable WestReturn21 checkpoint before the uphill line.
            [118918.09, 90376.3, 486.67813]
        } else if shelf_to_lava_blocks {
            // Fresh-loaded in-game WestShelf slot, with the Pike carried.
            [104976.0, 81956.0, 5833.0]
        } else if return_to_gate {
            // Fresh-loaded earned BasiliskReturn slot 32 after exiting the crypt.
            [125015.0, 66692.0, 0.0]
        } else if bridge1_south {
            // Fresh-loaded BridgeApproach slot 43, after walkdwarf1 was defeated.
            [43002.0, 43654.0, 2590.0]
        } else if cap1_north {
            // Fresh-loaded BridgeNorthBank slot 49 after opening and crossing dwarf bridge 1.
            [31150.0, 30168.0, 3006.0]
        } else if cap2_north {
            // Fresh-loaded earned FirstPipeCap slot 52, carrying the first cap.
            [24932.281, 22654.934, 3006.0]
        } else if caps_to_vent {
            // Fresh-loaded earned TwoPipeCaps slot 57 after the safe puzzle.
            [30402.852, 20311.105, 3006.0]
        } else if vent_wall_detour {
            // Measured live stop against sublayer after vent waypoint 13.
            [27281.9, 26749.7, 3006.0]
        } else if vent_upper {
            // Fresh-loaded earned VentWestBank slot 58, carrying both caps.
            [25403.426, 28249.11, 3006.0]
        } else if caps_return_bridge {
            // Fresh-loaded TwoPipeCaps slot 57, before the prison detour.
            [30402.852, 20311.105, 3006.0]
        } else if caps_bridge3_plate {
            // Fresh-loaded BridgeSouthTwoCaps slot 59 after returning over bridge 1.
            [31182.59, 44897.625, 2590.0]
        } else if tongue_to_dead_dwarf || tongue_to_crypt_rope {
            // Fresh-loaded post-Basilisk tongue checkpoint; the choice traps are gone.
            [126009.0, 67830.0, 0.0]
        } else if crypt_roof_to_hole {
            // Fresh-loaded earned CryptRoof slot 20 after the rope dismount.
            [125690.0, 40667.0, 6525.0]
        } else if crypt_inside_to_symbols {
            // Fresh-loaded earned RockKeyCarried slot 23 on the crypt floor.
            [132670.0, 37067.0, 1821.0]
        } else if lower_rope_route || met_to_bastrap_high || west_dwarf_route || tomb_route || met_to_lava_slope {
            // In-game MetBasilisk save after the first authored encounter.
            [127859.0, 74350.0, 63.0]
        } else if pike_to_basilisk {
            // Earned in-game BoughtPike checkpoint inside the tradepost.
            [142750.0, 131200.0, 1745.0]
        } else if shaft_to_tradepost {
            // In-game MetalShaft checkpoint after the blacksmith conversation.
            [75942.0, 93273.0, 11745.0]
        } else if altar_to_shaft {
            // In-game save after the original altar and hill-man sequence.
            [65590.0, 96226.0, 11937.0]
        } else if corridor_to_altar {
            // Normal-movement endpoint reached from the saved Tile3 south exit.
            [74699.0, 126960.0, 11745.0]
        } else if return_altar || return_hill || return_corridor {
            // Fresh-loadable south-exit checkpoint, carrying the earned Stone.
            [92683.0, 145120.0, 0.0]
        } else if return_top {
            // From the earned reward, the upper rope still has normal
            // walking access. Check for a route that does not descend it.
            [185044.0, 234086.0, 5649.0]
        } else if return_detour {
            // The outbound route drops off 7stone8 near here. Find a
            // walkable return without climbing that one-way ledge.
            [171761.0, 217735.0, 0.0]
        } else {
            [92596.9, 166830.25, 0.0]
        };
        let target: [f32; 2] = if met_to_lava_slope {
            [105000.0, 82000.0]
        } else if lift_to_bridge3 {
            // North lip of the previously opened third dwarf bridge.
            [22315.0, 36291.0]
        } else if bridge3_south_to_corridor {
            [43002.0, 43654.0]
        } else if west_slope_bypass {
            // Open plain east of the blocked reverse slope, toward tradepost.
            [135000.0, 115000.0]
        } else if tile_to_fire_gem || fire_gem_final {
            // The original firegem.kq places the item on the raised rpyramid.
            [133578.0, 229616.0]
        } else if return_to_gate {
            [127859.0, 74350.0]
        } else if bridge1_south {
            [31167.0, 48700.0]
        } else if cap1_north {
            [24600.0, 22900.0]
        } else if cap2_north {
            [26600.0, 19289.0]
        } else if caps_to_vent || vent_upper {
            [15171.0, 31725.0]
        } else if vent_wall_detour {
            [24903.0, 27811.0]
        } else if caps_return_bridge {
            [31150.0, 30168.0]
        } else if caps_bridge3_plate {
            [22352.0, 48700.0]
        } else if shelf_to_lava_blocks {
            [105000.0, 70000.0]
        } else if basrocks_landing_to_rope {
            [116480.0, 67144.0]
        } else if met_to_basrope_takeoff {
            // BSP scan found the building's lower south-side opening.
            [120000.0, 76000.0]
        } else if met_to_tomb_mim {
            // The first authored button's Connor approach in SYMBOL.CS.
            [129980.0, 41695.0]
        } else if tongue_to_crypt_rope {
            // btrope1.kq covers the exterior wall foot below the roof.
            [124800.0, 40667.0]
        } else if crypt_roof_to_hole {
            // btrope4.kq is the roof-hole top trigger.
            [132227.0, 34962.0]
        } else if crypt_inside_to_symbols {
            // Approach mim first from the south, per SYMBOL.CS.
            [129980.0, 41695.0]
        } else if met_to_dead_dwarf || tongue_to_dead_dwarf {
            // Original deaddwrf.cs creates the required Rock Key here.
            [131218.0, 36950.0]
        } else if met_to_dwarf_bridge {
            // The authored second dwarf bridge's southern approach plate.
            [26907.0, 48700.0]
        } else if met_to_pipe_cap {
            // First Pipe Cap in the original Barren world inventory.
            [24600.0, 22900.0]
        } else if met_to_bastrap_high {
            [119327.0, 67372.0]
        } else if met_to_basrope {
            [116480.0, 67144.0]
        } else if pike_to_basilisk {
            // The installed bastrap.cs entry starts the authored choice.
            [127500.0, 72400.0]
        } else if shaft_to_tradepost {
            [142300.0, 131300.0]
        } else if altar_to_shaft {
            // The blacksmith is beyond the south wall; his conversation
            // marker is at y=93273 on the reachable side of that wall.
            [76090.0, 93326.0]
        } else if return_corridor {
            [74690.0, 126297.0]
        } else if return_hill {
            [78690.0, 125297.0]
        } else if return_altar || corridor_to_altar {
            [64100.0, 95935.0]
        } else if return_detour || return_top {
            [170597.0, 207830.0]
        } else {
            // The installed 7stone8 interior precedes the lower rope trap.
            [185355.0, 231000.0]
        };
        let spot = |i: i32, j: i32| [start[0] + i as f32 * step, start[1] + j as f32 * step];
        let key = |i: i32, j: i32, z: f32| (i, j, (z / 500.0).round() as i32);
        let priority = |i: i32, j: i32, cost: i32| {
            let [x, y] = spot(i, j);
            cost + ((x - target[0]).hypot(y - target[1]) / step * 1000.0) as i32
        };
        let first = key(0, 0, start[2]);
        let mut pending = BinaryHeap::from([Reverse((priority(0, 0, 0), 0, first))]);
        let mut movers = HashMap::from([(first, Mover::new(start, true))]);
        let mut parents = HashMap::<Cell, Cell>::new();
        let mut closed = HashSet::new();
        let mut goal = None;
        while let Some(Reverse((_, cost, current))) = pending.pop() {
            if !closed.insert(current) { continue; }
            let mover = movers[&current].clone();
            let at = mover.position;
            if (at[0] - target[0]).hypot(at[1] - target[1]) <= if fire_gem_final { 350.0 } else { 900.0 } && mover.on_ground
                && (!(tile_to_fire_gem || fire_gem_final) || at[2] >= 14000.0)
                && (!met_to_bastrap_high || at[2] >= 4800.0)
                && (!met_to_lava_slope || at[2] >= 5000.0)
                && (!cap2_north || at[2] >= 3800.0) {
                goal = Some(current);
                break;
            }
            if closed.len() >= LIMIT { break; }
            let directions: &[(i32, i32)] = if return_detour || return_top || corridor_to_altar || altar_to_shaft || pike_to_basilisk || lower_rope_route || met_to_bastrap_high || west_dwarf_route || tomb_route || met_to_lava_slope || shelf_to_lava_blocks || bridge1_south || cap1_north || cap2_north || caps_to_vent || vent_wall_detour || vent_upper || caps_return_bridge || caps_bridge3_plate || lift_to_bridge3 || bridge3_south_to_corridor || west_slope_bypass || tile_to_fire_gem || fire_gem_final {
                &[(-1, 0), (1, 0), (0, -1), (0, 1),
                    (-1, -1), (-1, 1), (1, -1), (1, 1)]
            } else {
                &[(-1, 0), (1, 0), (0, -1), (0, 1)]
            };
            for &(di, dj) in directions {
                let (i, j) = (current.0 + di, current.1 + dj);
                let [x, y] = spot(i, j);
                let in_bounds = if fire_gem_final {
                    (125000.0..=142000.0).contains(&x) && (215000.0..=240000.0).contains(&y)
                } else if tile_to_fire_gem {
                    (75000.0..=160000.0).contains(&x) && (160000.0..=250000.0).contains(&y)
                } else if west_slope_bypass {
                    (115000.0..=145000.0).contains(&x) && (85000.0..=125000.0).contains(&y)
                } else if bridge3_south_to_corridor {
                    (28000.0..=47000.0).contains(&x) && (39000.0..=50000.0).contains(&y)
                } else if lift_to_bridge3 {
                    (7000.0..=35000.0).contains(&x) && (20000.0..=55000.0).contains(&y)
                } else if caps_bridge3_plate {
                    (18000.0..=35000.0).contains(&x) && (38000.0..=55000.0).contains(&y)
                } else if caps_return_bridge {
                    (24000.0..=36000.0).contains(&x) && (18000.0..=35000.0).contains(&y)
                } else if caps_to_vent || vent_wall_detour || vent_upper {
                    (5000.0..=36000.0).contains(&x) && (15000.0..=42000.0).contains(&y)
                } else if cap1_north || cap2_north {
                    (15000.0..=40000.0).contains(&x) && (15000.0..=35000.0).contains(&y)
                } else if bridge1_south {
                    (28000.0..=46000.0).contains(&x) && (38000.0..=55000.0).contains(&y)
                } else if return_to_gate {
                    (115000.0..=140000.0).contains(&x) && (59000.0..=85000.0).contains(&y)
                } else if shelf_to_lava_blocks {
                    (90000.0..=125000.0).contains(&x) && (55000.0..=90000.0).contains(&y)
                } else if met_to_lava_slope {
                    (90000.0..=135000.0).contains(&x) && (65000.0..=100000.0).contains(&y)
                } else if basrocks_landing_to_rope {
                    (110000.0..=124000.0).contains(&x) && (60000.0..=77000.0).contains(&y)
                } else if tomb_route {
                    (105000.0..=160000.0).contains(&x) && (25000.0..=95000.0).contains(&y)
                } else if west_dwarf_route {
                    // The earned altar approach runs south through y=126000;
                    // the direct northern rectangle cuts that passage off.
                    (0.0..=155000.0).contains(&x) && (0.0..=170000.0).contains(&y)
                } else if lower_rope_route || met_to_bastrap_high {
                    (105000.0..=135000.0).contains(&x) && (58000.0..=85000.0).contains(&y)
                } else if pike_to_basilisk {
                    (110000.0..=155000.0).contains(&x) && (60000.0..=140000.0).contains(&y)
                } else if return_altar || return_hill || return_corridor || corridor_to_altar || altar_to_shaft || shaft_to_tradepost {
                    (50000.0..=180000.0).contains(&x) && (60000.0..=170000.0).contains(&y)
                } else if return_detour || return_top {
                    (140000.0..=230000.0).contains(&x) && (180000.0..=300000.0).contains(&y)
                } else {
                    (80000.0..=205000.0).contains(&x) && (160000.0..=260000.0).contains(&y)
                };
                if !in_bounds { continue; }
                let mut next = mover.clone();
                let mut hazardous = false;
                let mut lift_first_contact = String::new();
                let slices = if basrocks_landing_to_rope || met_to_lava_slope || shelf_to_lava_blocks { 10 }
                    else if corridor_to_altar || altar_to_shaft || shaft_to_tradepost || pike_to_basilisk || lower_rope_route || met_to_bastrap_high || west_dwarf_route || tomb_route || bridge1_south || cap1_north || cap2_north || caps_to_vent || vent_wall_detour || vent_upper || caps_return_bridge || caps_bridge3_plate || lift_to_bridge3 || west_slope_bypass || tile_to_fire_gem || fire_gem_final { 20 }
                    else if bridge3_south_to_corridor { 10 }
                    else { 5 };
                for _ in 0..slices {
                    let report = next.update([di as f32 * step / slices as f32,
                        dj as f32 * step / slices as f32, 0.0], &scene);
                    if lift_to_bridge3 && current == first && lift_first_contact.is_empty() {
                        lift_first_contact = format!("at {:?}, check {}, hits {:?}",
                            next.position, report.check,
                            report.hits.iter().map(|h| (h.hit.what.as_str(), h.result)).collect::<Vec<_>>());
                    }
                    let flags = ground.terrain.flags_at(next.position[0], next.position[1]);
                    // A bridge can carry Connor over lava, but the authored
                    // ONTOP lava surface hurts when his feet are within 100
                    // units above it. Other liquid needs 250 units depth.
                    hazardous |= flags & FAST_POISON != 0 && ground.terrain
                        .floor_at(next.position[0], next.position[1])
                        .is_some_and(|floor| if flags & ONTOP != 0 {
                            floor.height - next.position[2] >= -100.0
                        } else {
                            flags & LIQUID != 0 && floor.height - next.position[2] >= 250.0
                        });
                    hazardous |= vent_upper && next.position[2] < 2800.0;
                    // The live replay showed this original Basilisk choice
                    // trap taking Connor away from the tomb approach.
                    hazardous |= ((tomb_route && !tongue_to_dead_dwarf && !tongue_to_crypt_rope && !return_to_gate) || lower_rope_route || met_to_bastrap_high || met_to_lava_slope) && next.position[2] <= 400.0
                        && (124000.0..=131000.0).contains(&next.position[0])
                        && (65500.0..=74000.0).contains(&next.position[1]);
                    // `deadbasl` is loaded by the defeated Basilisk script, so
                    // the installed initial scene above does not contain it.
                    // Its original box, placement and the live contacts bound
                    // this conservative occupied region (including Connor's
                    // 200-unit collision balls).
                    hazardous |= return_to_gate && next.position[2] < 1200.0
                        && (121050.0..=125700.0).contains(&next.position[0])
                        && (67100.0..=68350.0).contains(&next.position[1]);
                    // The first live crypt route physically pushed triangle
                    // before mim. Exclude the other three button approaches
                    // during the mim-first search.
                    hazardous |= crypt_inside_to_symbols && next.position[2] < 2500.0
                        && [[129980.0_f32, 38710.0_f32], [129449.0, 39898.0], [130459.0, 39898.0]]
                            .iter().any(|button| (next.position[0] - button[0])
                                .hypot(next.position[1] - button[1]) < 850.0);
                    if next.state == State::Dead || hazardous { break; }
                }
                if lift_to_bridge3 && current == first {
                    println!("Barren lift direction ({di},{dj}) first {lift_first_contact}, end {:?}, state {:?}, hazardous {hazardous}, grounded {}",
                        next.position, next.state, next.on_ground);
                }
                if next.state == State::Dead || hazardous { continue; }
                for _ in 0..30 {
                    if next.on_ground { break; }
                    next.update([0.0; 3], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead || !next.on_ground
                    || (next.position[0] - x).hypot(next.position[1] - y) > step * 0.25 { continue; }
                let neighbor = key(i, j, next.position[2]);
                if closed.contains(&neighbor) || movers.contains_key(&neighbor) { continue; }
                movers.insert(neighbor, next);
                parents.insert(neighbor, current);
                pending.push(Reverse((priority(i, j, cost + 1000), cost + 1000, neighbor)));
            }
        }
        let nearest_cell = closed.iter().min_by(|a, b| {
            let distance = |cell: &Cell| {
                let p = movers[cell].position;
                (p[0] - target[0]).hypot(p[1] - target[1])
            };
            distance(a).total_cmp(&distance(b))
        }).copied();
        let nearest = nearest_cell.map(|cell| movers[&cell].position);
        println!("Barren gong route expanded {} states; nearest {nearest:?}", closed.len());
        let (low, high) = closed.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]),
            |(mut low, mut high), cell| {
                let p = movers[cell].position;
                for axis in 0..3 { low[axis] = low[axis].min(p[axis]); high[axis] = high[axis].max(p[axis]); }
                (low, high)
            });
        println!("Barren gong reachable bounds {low:?}..{high:?}");
        if met_to_basrope || met_to_bastrap_high {
            let mut nearby: Vec<_> = closed.iter().map(|cell| movers[cell].position).collect();
            nearby.sort_by(|a, b| (a[0] - target[0]).hypot(a[1] - target[1])
                .total_cmp(&(b[0] - target[0]).hypot(b[1] - target[1])));
            println!("Barren Basilisk nearest ground points {:?}", nearby.iter().take(20).collect::<Vec<_>>());
            println!("Barren Basilisk nearest high points {:?}", nearby.iter().filter(|p| p[2] > 4500.).take(20).collect::<Vec<_>>());
            println!("Barren Basilisk target floor {:?}", ground.terrain.floor_at(target[0], target[1]));
        }
        if return_detour || return_top || return_altar || return_hill || return_corridor || corridor_to_altar || altar_to_shaft || shaft_to_tradepost || pike_to_basilisk {
            let mut raised: Vec<_> = closed.iter().map(|cell| movers[cell].position).collect();
            raised.sort_by(|a, b| b[2].total_cmp(&a[2]));
            println!("Barren return highest reachable points {:?}", raised.iter().take(20).collect::<Vec<_>>());
            if return_altar || corridor_to_altar || altar_to_shaft {
                raised.sort_by(|a, b| (a[0] - target[0]).hypot(a[1] - target[1])
                    .total_cmp(&(b[0] - target[0]).hypot(b[1] - target[1])));
                println!("Barren altar nearest reachable points {:?}", raised.iter().take(20).collect::<Vec<_>>());
                println!("Barren altar nearest high points {:?}", raised.iter()
                    .filter(|p| p[2] > 5000.0).take(20).collect::<Vec<_>>());
            }
        }
        for (min_x, max_x) in [(140000.0, 160000.0), (160000.0, 180000.0), (180000.0, 205000.0)] {
            let edge = closed.iter().filter_map(|cell| {
                let p = movers[cell].position;
                (min_x..max_x).contains(&p[0]).then_some(p)
            }).max_by(|a, b| a[1].total_cmp(&b[1]));
            println!("Barren gong frontier x={min_x:.0}..{max_x:.0}: {edge:?}");
        }
        for y in (180000..=250000).step_by(10000) {
            let row: Vec<_> = (140000..=195000).step_by(5000).map(|x| {
                let floor = ground.terrain.floor_at(x as f32, y as f32).map(|g|g.height.round() as i32);
                let lava = ground.terrain.flags_at(x as f32,y as f32) & FAST_POISON != 0;
                format!("{x}:{floor:?}{}",if lava {"L"} else {""})
            }).collect();
            println!("Barren gong terrain y={y}: {}",row.join(" "));
        }
        if let Some(mut cell) = goal.or_else(|| (west_dwarf_route || tomb_route || lower_rope_route || met_to_lava_slope || shelf_to_lava_blocks || bridge1_south || cap1_north || cap2_north || caps_to_vent || vent_wall_detour || vent_upper || caps_return_bridge || caps_bridge3_plate || lift_to_bridge3 || bridge3_south_to_corridor || west_slope_bypass || tile_to_fire_gem || fire_gem_final).then_some(nearest_cell).flatten()) {
            if goal.is_none() { println!("Barren gong route endpoint is nearest reachable point, not target"); }
            let mut path = vec![movers[&cell].position];
            while let Some(&previous) = parents.get(&cell) {
                cell = previous;
                path.push(movers[&cell].position);
            }
            path.reverse();
            println!("Barren gong route length {}", path.len());
            for (index, point) in path.iter().enumerate() {
                println!("Barren gong point {index}: ({:.0}, {:.0}, {:.0})", point[0], point[1], point[2]);
            }
            let flagged: Vec<_> = path.iter().enumerate().filter_map(|(index, point)| {
                let flags = ground.terrain.flags_at(point[0], point[1]);
                (flags & FAST_POISON != 0).then_some((index, *point, flags))
            }).collect();
            println!("Barren gong route lava-flagged points {flagged:?}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_bridge_one_westbound_floor_boundary() {
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-bridge-one-westbound-floor").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for x in [42500, 42000, 41500, 41250, 41000, 40750, 40500, 40000,
            39000, 37500, 37000, 36500, 36000, 35500] {
            for y in [42900, 43000, 43050, 43100, 43125, 43150, 43175,
                43200, 43250, 43300, 43400, 43500, 43600, 43800, 44000,
                44500, 45000, 45500, 46000] {
                let terrain = ground.terrain.floor_at(x as f32, y as f32)
                    .map(|f| f.height.round() as i32);
                let flags = ground.terrain.flags_at(x as f32, y as f32);
                let floor = objects.buildings.iter().filter_map(|b| {
                    b.line_hit([x as f32, y as f32, 4000.0],
                        [x as f32, y as f32, -500.0])
                        .map(|at| (b.name.as_str(), at[2].round() as i32))
                }).max_by_key(|(_, z)| *z);
                println!("bridge floor x={x} y={y}: top={floor:?} terrain={terrain:?} flags={flags:#x}");
            }
        }
        use kq8_core::connor_mover::{Mover, Scene, State};
        use kq8_core::terrain_hazards::ONTOP;
        use kq8_data::envinfo::{FAST_POISON, LIQUID};
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        let mut mover = Mover::new([42927.582, 44226.434, 2590.0], true);
        for target in [[43000.0, 43650.0], [42700.0, 43100.0], [42500.0, 42950.0],
            [42000.0, 42950.0], [41000.0, 42950.0], [40000.0, 42950.0],
            [39000.0, 42950.0], [38000.0, 42950.0], [37000.0, 42950.0],
            [36500.0, 43650.0], [36000.0, 44150.0], [35500.0, 44650.0],
            [35000.0, 45150.0], [34500.0, 45650.0], [34000.0, 46150.0]] {
            let start = mover.position;
            let delta = [target[0] - start[0], target[1] - start[1]];
            let steps = (delta[0].hypot(delta[1]) / 25.0).ceil() as usize;
            let mut bad = None;
            for _ in 0..steps {
                mover.update([delta[0] / steps as f32, delta[1] / steps as f32, 0.0], &scene);
                let p = mover.position;
                let flags = ground.terrain.flags_at(p[0], p[1]);
                let fire = flags & FAST_POISON != 0 && ground.terrain.floor_at(p[0], p[1])
                    .is_some_and(|floor| if flags & ONTOP != 0 {
                        floor.height - p[2] >= -100.0
                    } else {
                        flags & LIQUID != 0 && floor.height - p[2] >= 250.0
                    });
                if fire || mover.state == State::Dead || !mover.on_ground {
                    bad = Some((p, flags, mover.state));
                    break;
                }
            }
            println!("bridge plateau target={target:?}: end={:?} bad={bad:?}", mover.position);
            if bad.is_some() { break; }
        }
    }

    #[test]
    #[ignore = "read-only installed Barren terrain diagnostic; requires KQ8_GAME_DIR"]
    fn barren_bridge_west_ridge_fire_grid() {
        use kq8_core::terrain_hazards::{ordinary, ontop, Settings};
        use kq8_core::connor_mover::{Mover, Scene, State};
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-bridge-west-ridge-grid").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        for y in (45700..=46400).step_by(50) {
            let row: String = (33000..=34500).step_by(50).map(|x| {
                let floor = ground.terrain.height_at(x as f32, y as f32);
                let flags = ground.terrain.flags_at(x as f32, y as f32);
                if ontop(floor.map(|f| (f.height, flags)), 2590.0,
                    kq8_core::terrain_hazards::CONNOR_IMMUNITY,
                    Settings { poison: 0.0, fast_poison: 0.0, swamp: 0.0 }, Some(27), 1.0, 4).is_some() {
                    'T'
                } else if ordinary(floor.map(|f| (f.height, flags)), 2590.0,
                    kq8_core::terrain_hazards::CONNOR_IMMUNITY,
                    Settings { poison: 0.0, fast_poison: 0.0, swamp: 0.0 }, Some(27), 1.0).is_some() {
                    'F'
                } else if floor.is_none() { '?' } else { '.' }
            }).collect();
            println!("ridge grid y={y}: {row}");
        }
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        for start in [[34064.0, 46111.0, 2590.0], [34013.0, 46111.0, 2590.0]] {
            let mut mover = Mover::new(start, true);
            let target = [33524.0, 46201.0];
            let count = 32;
            let delta = [(target[0]-start[0])/count as f32, (target[1]-start[1])/count as f32, 0.0];
            for step in 0..count {
                mover.update(delta, &scene);
                if step % 4 == 3 || mover.state == State::Dead || !mover.on_ground {
                    let p = mover.position;
                    println!("ridge mover start={start:?} step={step} p={p:?} state={:?} grounded={} flags={:#x}",
                        mover.state, mover.on_ground, ground.terrain.flags_at(p[0], p[1]));
                }
                if mover.state == State::Dead { break; }
            }
        }
        let mut mover = Mover::new([35065.0, 45102.0, 2590.0], true);
        let target = [31167.0, 46150.0];
        let count = 180;
        let delta = [(target[0]-mover.position[0])/count as f32,
            (target[1]-mover.position[1])/count as f32, 0.0];
        for step in 0..count {
            mover.update(delta, &scene);
            if step % 10 == 9 || mover.state == State::Dead || !mover.on_ground {
                println!("ridge diagonal step={step} p={:?} state={:?} grounded={}",
                    mover.position, mover.state, mover.on_ground);
            }
            if mover.state == State::Dead || !mover.on_ground { break; }
        }
    }

    #[test]
    #[ignore = "read-only installed IceWorld detour diagnostic; requires KQ8_GAME_DIR"]
    fn iceworld_snowmane_west_detour_collision() {
        use kq8_core::connor_mover::{Mover, Scene, State};
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-snowmane-west-detour").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        let home = [362147.0_f32, 489918.0_f32];
        let mut mover = Mover::new([348354.8, 478475.72, 26067.8], true);
        for target in [[370000.0, 478000.0], [370000.0, 498514.0],
            [361257.0, 498514.0]] {
            let from = mover.position;
            let count = ((target[0]-from[0]).hypot(target[1]-from[1])/40.0).ceil() as usize;
            let delta = [(target[0]-from[0])/count as f32,
                (target[1]-from[1])/count as f32, 0.0];
            let mut closest = f32::MAX;
            let mut lowest = from[2];
            let mut flagged = 0;
            for _ in 0..count {
                mover.update(delta, &scene);
                let p = mover.position;
                closest = closest.min((p[0]-home[0]).hypot(p[1]-home[1]));
                lowest = lowest.min(p[2]);
                if ground.terrain.flags_at(p[0], p[1]) & kq8_data::envinfo::LIQUID != 0 { flagged += 1; }
                if mover.state == State::Dead { break; }
            }
            println!("snowmane detour target={target:?} end={:?} closest={closest:.0} lowest={lowest:.0} liquid={flagged} state={:?} grounded={}",
                mover.position, mover.state, mover.on_ground);
            if mover.state == State::Dead { break; }
        }
    }

    #[test]
    #[ignore = "read-only IceWorld path search; requires KQ8_GAME_DIR"]
    fn iceworld_snowmane_safe_path_search() {
        use std::collections::{HashMap, VecDeque};
        use kq8_core::connor_mover::{Mover, Scene, State};
        let transit = std::env::var_os("KQ8_SNOWMANE_TRANSIT").is_some();
        let west = std::env::var_os("KQ8_SNOWMANE_WEST").is_some();
        let transit_min_radius = std::env::var("KQ8_SNOWMANE_MIN_RADIUS")
            .ok().and_then(|value| value.parse::<f32>().ok()).unwrap_or(0.0);
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-snowmane-safe-path").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        let start = if west { (709, 969) } else if transit { (697, 957) } else { (684, 989) };
        let home = [362147.0_f32, 489918.0_f32];
        let goal = if transit || west { [361257.0_f32, 498514.0_f32] }
            else { [348000.0_f32, 499000.0_f32] };
        let target = [362147.0_f32, 489918.0_f32, 27477.0_f32];
        let mut seen = HashMap::new();
        let origin = if west { [354255.34, 484691.88, 26859.91] }
            else if transit { [348354.8, 478475.72, 26067.8] }
            else { [342172.25, 494720.12, 26862.68] };
        seen.insert(start, (Mover::new(origin, true), None));
        let mut queue = VecDeque::from([start]);
        let mut found = None;
        let mut nearest = (f32::MAX, start);
        let mut best_shot = (f32::NEG_INFINITY, start);
        let mut clear_shot = None;
        while let Some(key) = queue.pop_front() {
            let mover: Mover = seen[&key].0.clone();
            let p = mover.position;
            let d = (p[0]-goal[0]).hypot(p[1]-goal[1]);
            if d < nearest.0 { nearest = (d, key); }
            if d < 500.0 && found.is_none() {
                found = Some(key);
                if transit || west { break; }
            }
            let shot_distance = (p[0]-target[0]).hypot(p[1]-target[1]);
            if !transit && !west && shot_distance < 24_000.0 && shot_distance > 8_500.0 {
                let start_z = p[2] + 1000.0;
                let steps = (shot_distance / 100.0).ceil() as usize;
                let mut clearance = f32::INFINITY;
                for step in 1..steps {
                    let t = step as f32 / steps as f32;
                    let x = p[0] + (target[0]-p[0])*t;
                    let y = p[1] + (target[1]-p[1])*t;
                    let z = start_z + (target[2]-start_z)*t;
                    if let Some(floor) = ground.terrain.floor_at(x,y) {
                        clearance = clearance.min(z-floor.height);
                    }
                }
                if clearance > best_shot.0 { best_shot = (clearance, key); }
                if clearance > 150.0 && clear_shot.is_none() { clear_shot = Some(key); }
            }
            if seen.len() > 15_000 { break; }
            for (dx,dy) in [(-1,-1),(-1,0),(-1,1),(0,-1),(0,1),(1,-1),(1,0),(1,1)] {
                let next = (key.0+dx,key.1+dy);
                if !(660..=780).contains(&next.0) || !(920..=1030).contains(&next.1)
                    || seen.contains_key(&next) { continue; }
                let target = [next.0 as f32 * 500.0, next.1 as f32 * 500.0];
                let count = ((target[0]-p[0]).hypot(target[1]-p[1])/40.0).ceil().max(1.0) as usize;
                let delta = [(target[0]-p[0])/count as f32,
                    (target[1]-p[1])/count as f32,0.0];
                let mut candidate = mover.clone();
                let mut bad = false;
                for _ in 0..count {
                    candidate.update(delta, &scene);
                    let at = candidate.position;
                    let distance_home = (at[0]-home[0]).hypot(at[1]-home[1]);
                    if candidate.state == State::Dead || at[2] < 23000.0
                        || ((transit || west) && distance_home < transit_min_radius)
                        || (!transit && !west && distance_home < 8300.0) {
                        bad = true; break;
                    }
                }
                if bad || !candidate.on_ground
                    || (candidate.position[0]-target[0]).hypot(candidate.position[1]-target[1]) > 160.0 { continue; }
                seen.insert(next, (candidate, Some(key)));
                queue.push_back(next);
            }
        }
        println!("snowmane safe search visited={} found={found:?} nearest={nearest:?}", seen.len());
        println!("snowmane shot search best={best_shot:?} clear={clear_shot:?}");
        if let Some(mut key) = found {
            let mut path = vec![key];
            while let Some(parent) = seen[&key].1 { path.push(parent); key = parent; }
            path.reverse();
            let closest = path.iter().map(|key| {
                let p = seen[key].0.position;
                (p[0]-home[0]).hypot(p[1]-home[1])
            }).fold(f32::INFINITY, f32::min);
            println!("snowmane found path closest to home={closest:.0}");
            for (i,key) in path.into_iter().enumerate() {
                let p = seen[&key].0.position;
                let kind = if transit { "transit" } else { "safe" };
                println!("snowmane {kind} path {i}: ({:.0},{:.0},{:.0})",p[0],p[1],p[2]);
            }
        }
        if let Some(mut key) = clear_shot {
            let mut path = vec![key];
            while let Some(parent) = seen[&key].1 { path.push(parent); key = parent; }
            path.reverse();
            for (i,key) in path.into_iter().enumerate() {
                let p = seen[&key].0.position;
                println!("snowmane shot path {i}: ({:.0},{:.0},{:.0})",p[0],p[1],p[2]);
            }
        }
    }

    #[test]
    #[ignore = "read-only original IceWorld script; requires KQ8_GAME_DIR"]
    fn iceworld_snowmane_original_script() {
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let (source, bytes) = world.load("snowmane.cs").unwrap().unwrap();
        println!("snowmane original script source={source}\n{}", String::from_utf8_lossy(&bytes));
    }

    #[test]
    #[ignore = "read-only original IceWorld pickup inventory; requires KQ8_GAME_DIR"]
    fn iceworld_snowmane_available_supplies() {
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-snowmane-supplies").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for item in &objects.items.objects {
            if item.kind.to_ascii_lowercase().contains("water")
                || item.kind.to_ascii_lowercase().contains("crystal")
                || item.kind.to_ascii_lowercase().contains("strength")
                || item.kind.to_ascii_lowercase().contains("invulnerable")
                || item.kind.to_ascii_lowercase().contains("clarity") {
                println!("iceworld supply {} {} qty={} place={:?}",
                    item.name, item.kind, item.quantity, item.place);
            }
        }
        for door in &objects.doors {
            if door.chest.is_some() {
                println!("iceworld chest {} at {:?} contents={:?}",
                    door.placement.name, door.placement.position, door.chest);
            }
        }
        for actor in &objects.animated {
            let placed = &objects.placed[actor.placed].0;
            if actor.source_file.to_ascii_lowercase().contains("icebrl")
                || placed.name.to_ascii_lowercase().contains("icebarel") {
                println!("iceworld barrel {} at {:?} source={} script={:?}",
                    placed.name, placed.position, actor.source_file, actor.script);
            }
        }
        for (placed, _, _) in &objects.placed {
            if placed.name.to_ascii_lowercase().contains("bar")
                || placed.name.to_ascii_lowercase().contains("brl") {
                println!("iceworld placed barrel {} at {:?}", placed.name, placed.position);
            }
        }
        for clickable in &objects.clickables {
            if clickable.name.to_ascii_lowercase().contains("icebarel") {
                println!("iceworld clickable barrel {} at {:?} script={:?}",
                    clickable.name, clickable.placement.position, clickable.script);
            }
        }
    }

    #[test]
    #[ignore = "read-only original tower collision; requires KQ8_GAME_DIR"]
    fn iceworld_tower_supply_barrel_path() {
        use std::collections::{HashMap, VecDeque};
        use kq8_core::connor_mover::{Mover, Scene, State};
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-tower-supply-path").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        let origin = [317618.53_f32, 439578.1_f32, 29608.0_f32];
        let target = [318480.0_f32, 436641.0_f32];
        let mut seen = HashMap::new();
        seen.insert((0_i32,0_i32), (Mover::new(origin,true), None));
        let mut queue = VecDeque::from([(0_i32,0_i32)]);
        let mut found = None;
        let mut nearest = (f32::INFINITY, (0,0));
        while let Some(key) = queue.pop_front() {
            let mover: Mover = seen[&key].0.clone();
            let p = mover.position;
            let d = (p[0]-target[0]).hypot(p[1]-target[1]);
            if d < nearest.0 { nearest=(d,key); }
            if d < 350.0 { found=Some(key); break; }
            if seen.len()>3000 { break; }
            for (dx,dy) in [(-1,-1),(-1,0),(-1,1),(0,-1),(0,1),(1,-1),(1,0),(1,1)] {
                let next=(key.0+dx,key.1+dy);
                if !(-18..=12).contains(&next.0) || !(-18..=20).contains(&next.1)
                    || seen.contains_key(&next) { continue; }
                let at=[origin[0]+next.0 as f32*250.0,origin[1]+next.1 as f32*250.0];
                let steps=((at[0]-p[0]).hypot(at[1]-p[1])/35.0).ceil().max(1.0) as usize;
                let delta=[(at[0]-p[0])/steps as f32,(at[1]-p[1])/steps as f32,0.0];
                let mut candidate=mover.clone();
                let mut bad=false;
                for _ in 0..steps {
                    candidate.update(delta,&scene);
                    if candidate.state==State::Dead || candidate.position[2]<28500.0 {
                        bad=true;break;
                    }
                }
                if bad || !candidate.on_ground
                    || (candidate.position[0]-at[0]).hypot(candidate.position[1]-at[1])>100.0 { continue; }
                seen.insert(next,(candidate,Some(key)));
                queue.push_back(next);
            }
        }
        if found.is_none() && nearest.0 < 1000.0 { found = Some(nearest.1); }
        println!("tower barrel path visited={} found={found:?} nearest={nearest:?}",seen.len());
        if let Some(mut key)=found {
            let mut path=vec![key];
            while let Some(parent)=seen[&key].1 {path.push(parent);key=parent;}
            path.reverse();
            for (i,key) in path.into_iter().enumerate() {
                println!("tower barrel path {i}: {:?}",seen[&key].0.position);
            }
        }
    }

    #[test]
    #[ignore = "read-only far pond terrain probe; requires KQ8_GAME_DIR"]
    fn iceworld_far_pond_north_escape() {
        use kq8_core::connor_mover::{Mover, Scene, State};
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-far-pond-north-escape").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        for delta in [[0.0,100.0,0.0],[-50.0,87.0,0.0],[50.0,87.0,0.0]] {
            let mut mover = Mover::new([361301.28,498510.1,26025.0],true);
            for step in 1..=160 {
                mover.update(delta,&scene);
                if step%20==0 || mover.state==State::Dead {
                    println!("pond escape delta={delta:?} step={step} pos={:?} state={:?} grounded={}",
                        mover.position,mover.state,mover.on_ground);
                }
                if mover.state==State::Dead {break;}
            }
        }
        for pivot in [60,80,100,120] {
            let mut mover = Mover::new([361301.28,498510.1,26025.0],true);
            for _ in 0..pivot { mover.update([-50.0,87.0,0.0],&scene); }
            println!("pond west pivot={pivot} at={:?}",mover.position);
            for step in 1..=120 {
                mover.update([-100.0,0.0,0.0],&scene);
                if step%20==0 || mover.state==State::Dead {
                    let p=mover.position;
                    let distance=(p[0]-362147.0).hypot(p[1]-489918.0);
                    println!("pond west pivot={pivot} step={step} pos={p:?} home={distance:.0} state={:?}",mover.state);
                }
                if mover.state==State::Dead {break;}
            }
        }
    }

    #[test]
    #[ignore = "read-only IceWorld tower-to-castle path; requires KQ8_GAME_DIR"]
    fn iceworld_tower_to_castle_west_path() {
        use std::cmp::Reverse;
        use std::collections::{BinaryHeap, HashMap, HashSet};
        use kq8_core::connor_mover::{Mover, Scene, State};
        type Cell = (i32,i32,i32);
        let game = game_install();
        let world = World::open(&game,"IceWorld").unwrap();
        let mut log = Log::create("iceworld-tower-castle-west").unwrap();
        let ground = load_ground(&game,&world,&mut log).unwrap();
        let objects = load_objects(&game,&world,&ground.terrain,&mut log,None,None);
        let scene = Scene::new(&ground.terrain,&objects.buildings,&objects.objects);
        for y in (445100..=445800).step_by(100) {
            let row = (315000..=316500).step_by(100).map(|x| {
                ground.terrain.floor_at(x as f32,y as f32)
                    .map(|floor| format!("{:.0}/{:.2}",floor.height,floor.normal[2]))
                    .unwrap_or_else(|| "none".into())
            }).collect::<Vec<_>>();
            println!("castle west cliff y={y} x315000..316500: {}",row.join(" "));
        }
        let landing = std::env::var_os("KQ8_CASTLE_LANDING").is_some();
        let origin = if std::env::var_os("KQ8_CASTLE_WEST_APPROACH").is_some() {
            [308456.88_f32,450009.1_f32,22680.01_f32]
        } else if landing {
            [311653.5_f32,451701.84_f32,23720.545_f32]
        } else {
            [322395.12_f32,437718.88_f32,29096.0_f32]
        };
        let goal = if std::env::var_os("KQ8_CASTLE_WEST_APPROACH").is_some() {
            [286391.0_f32,438828.0_f32,17774.0_f32]
        } else {
            [308395.0_f32,450219.0_f32,22500.0_f32]
        };
        let at = |x:i32,y:i32| [origin[0]+x as f32*500.0,origin[1]+y as f32*500.0];
        let h = |x:i32,y:i32| {
            let p=at(x,y);
            (p[0]-goal[0]).hypot(p[1]-goal[1]).round() as i64
        };
        let start=(0,0,(origin[2]/500.0).round() as i32);
        let mut known=HashMap::<Cell,(Mover,Option<Cell>,i64)>::new();
        known.insert(start,(Mover::new(origin,true),None,0));
        let mut pending=BinaryHeap::from([Reverse((h(0,0),0,start))]);
        let mut closed=HashSet::new();
        let mut found=None;
        let mut nearest=(f32::INFINITY,start);
        while let Some(Reverse((_,g,key)))=pending.pop() {
            if !closed.insert(key) {continue;}
            let mover: Mover=known[&key].0.clone();
            let p=mover.position;
            let d=(p[0]-goal[0]).hypot(p[1]-goal[1]);
            if d<nearest.0 {nearest=(d,key);}
            if d<750.0 && (p[2]-goal[2]).abs()<1500.0 {found=Some(key);break;}
            if closed.len()>30000 {break;}
            for (dx,dy) in [(-1,-1),(-1,0),(-1,1),(0,-1),(0,1),(1,-1),(1,0),(1,1)] {
                let (nx,ny)=(key.0+dx,key.1+dy);
                let target=at(nx,ny);
                if !(275000.0..=340000.0).contains(&target[0])
                    || !(415000.0..=470000.0).contains(&target[1]) {continue;}
                let steps=((target[0]-p[0]).hypot(target[1]-p[1])/40.0).ceil().max(1.0) as usize;
                let delta=[(target[0]-p[0])/steps as f32,(target[1]-p[1])/steps as f32,0.0];
                let mut candidate=mover.clone();
                let mut bad=false;
                for _ in 0..steps {
                    candidate.update(delta,&scene);
                    if candidate.state==State::Dead || candidate.position[2]<15000.0
                        || (!landing && (444800.0..=450000.0).contains(&candidate.position[1])
                            && candidate.position[0]<315700.0) {
                        bad=true;break;
                    }
                }
                if bad || !candidate.on_ground
                    || (candidate.position[0]-target[0]).hypot(candidate.position[1]-target[1])>180.0 {continue;}
                let next=(nx,ny,(candidate.position[2]/500.0).round() as i32);
                let next_g=g+((dx*dx+dy*dy) as f32).sqrt().mul_add(500.0,0.0) as i64;
                if known.get(&next).is_some_and(|(_,_,old)| *old<=next_g) {continue;}
                known.insert(next,(candidate,Some(key),next_g));
                pending.push(Reverse((next_g+h(nx,ny),next_g,next)));
            }
        }
        println!("tower castle west search expanded={} stored={} found={found:?} nearest={nearest:?}",closed.len(),known.len());
        if let Some(mut key)=found {
            let mut path=vec![key];
            while let Some(parent)=known[&key].1 {path.push(parent);key=parent;}
            path.reverse();
            for (i,key) in path.into_iter().enumerate() {
                println!("tower castle west path {i}: {:?}",known[&key].0.position);
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn barren_fire_gem_west_lava_boundary() {
        use kq8_core::connor_mover::{Mover, Scene, State};
        use kq8_core::terrain_hazards::ONTOP;
        use kq8_data::envinfo::{FAST_POISON, LIQUID};
        let game = game_install();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-fire-gem-west-lava").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        for y in (97000..=100000).step_by(200) {
            let row: Vec<_> = (39000..=50000).step_by(500).map(|x| {
                let flags = ground.terrain.flags_at(x as f32, y as f32);
                let z = ground.terrain.floor_at(x as f32, y as f32)
                    .map(|floor| floor.height.round() as i32);
                format!("{x}:{flags:#x}/{z:?}")
            }).collect();
            println!("Barren Fire Gem west-lava y={y}: {}", row.join(" "));
        }
        let scene = Scene::new(&ground.terrain, &[], &[]);
        for (name, path) in [
            ("north-700", vec![[48831.0, 98700.0], [47831.0, 98700.0], [46831.0, 98700.0]]),
            ("north-800", vec![[48831.0, 98800.0], [47831.0, 98800.0], [46831.0, 98800.0]]),
            ("north-900", vec![[48831.0, 98900.0], [47831.0, 98900.0], [46831.0, 98900.0]]),
            ("full-north-return", vec![[49000.0, 99000.0], [48000.0, 98900.0],
                [47000.0, 98900.0], [46000.0, 98900.0], [45000.0, 98900.0],
                [44000.0, 98900.0], [43000.0, 98900.0], [42000.0, 98900.0],
                [40831.0, 98900.0], [39831.0, 97398.0]]),
        ] {
            let mut mover = Mover::new(if name == "full-north-return" {
                [49687.0, 99244.0, 214.0]
            } else {
                [49022.0, 98557.0, 129.0]
            }, true);
            let mut bad = None;
            for target in path {
                let start = mover.position;
                let dx = target[0] - start[0];
                let dy = target[1] - start[1];
                let n = (dx.hypot(dy) / 25.0).ceil() as usize;
                for _ in 0..n {
                    mover.update([dx / n as f32, dy / n as f32, 0.0], &scene);
                    let at = mover.position;
                    let flags = ground.terrain.flags_at(at[0], at[1]);
                    let fire = flags & FAST_POISON != 0 && ground.terrain.floor_at(at[0], at[1])
                        .is_some_and(|floor| if flags & ONTOP != 0 {
                            floor.height - at[2] >= -100.0
                        } else {
                            flags & LIQUID != 0 && floor.height - at[2] >= 250.0
                        });
                    if fire || mover.state == State::Dead {
                        bad = Some((at, flags));
                        break;
                    }
                }
                if bad.is_some() { break; }
            }
            println!("Barren Fire Gem west-lava candidate {name}: end {:?}, bad {bad:?}", mover.position);
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_arrival_to_griffin_trap_mover_route() {
        use kq8_core::connor_mover::{Mover, Scene, State};
        use std::{cmp::Reverse, collections::{BinaryHeap, HashMap, HashSet}};
        type Cell = (i32, i32, i32);
        const STEP: f32 = 500.0;
        // Earned IceFirstSlope slot 73, beyond the lift's live collider.
        const START: [f32; 3] = [304892.53, 302904.84, 16065.0];
        const TARGET: [f32; 2] = [295000.0, 294000.0];
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-griffin-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        let at = |i: i32, j: i32| [START[0] + i as f32 * STEP, START[1] + j as f32 * STEP];
        let key = |i: i32, j: i32, z: f32| (i, j, (z / 500.0).round() as i32);
        let heuristic = |i: i32, j: i32| {
            let p = at(i, j);
            (p[0] - TARGET[0]).hypot(p[1] - TARGET[1]) as i32 * 2
        };
        let first = key(0, 0, START[2]);
        let mut pending = BinaryHeap::from([Reverse((heuristic(0, 0), 0, first))]);
        let mut movers = HashMap::from([(first, Mover::new(START, true))]);
        let mut parents = HashMap::<Cell, Cell>::new();
        let mut closed = HashSet::new();
        let mut goal = None;
        while let Some(Reverse((_, cost, current))) = pending.pop() {
            if !closed.insert(current) { continue; }
            let mover = movers[&current].clone();
            if (mover.position[0] - TARGET[0]).hypot(mover.position[1] - TARGET[1]) < 750.0
                && mover.on_ground {
                goal = Some(current);
                break;
            }
            if closed.len() >= 30000 { break; }
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1),
                (-1, -1), (-1, 1), (1, -1), (1, 1)] {
                let (i, j) = (current.0 + di, current.1 + dj);
                let [x, y] = at(i, j);
                if !(280000.0..=315000.0).contains(&x)
                    || !(275000.0..=310000.0).contains(&y) { continue; }
                let mut next = mover.clone();
                for _ in 0..20 {
                    next.update([di as f32 * STEP / 20.0,
                        dj as f32 * STEP / 20.0, 0.0], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead { continue; }
                for _ in 0..30 {
                    if next.on_ground { break; }
                    next.update([0.0; 3], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead || !next.on_ground
                    || (next.position[0] - x).hypot(next.position[1] - y) > STEP * 0.25 { continue; }
                let neighbor = key(i, j, next.position[2]);
                if closed.contains(&neighbor) || movers.contains_key(&neighbor) { continue; }
                movers.insert(neighbor, next);
                parents.insert(neighbor, current);
                let new_cost = cost + 1000;
                pending.push(Reverse((new_cost + heuristic(i, j), new_cost, neighbor)));
            }
        }
        let nearest = closed.iter().min_by(|a, b| {
            let dist = |cell: &Cell| {
                let p = movers[cell].position;
                (p[0] - TARGET[0]).hypot(p[1] - TARGET[1])
            };
            dist(a).total_cmp(&dist(b))
        }).copied();
        println!("Ice World Griffin route: expanded {}, goal {}, nearest {:?}",
            closed.len(), goal.is_some(), nearest.map(|c| movers[&c].position));
        if let Some(mut cell) = goal.or(nearest) {
            let mut path = vec![movers[&cell].position];
            while let Some(&previous) = parents.get(&cell) {
                cell = previous;
                path.push(movers[&cell].position);
            }
            path.reverse();
            for (index, point) in path.iter().enumerate() {
                println!("Ice World Griffin point {index}: ({:.0}, {:.0}, {:.0})",
                    point[0], point[1], point[2]);
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_griffin_to_nymph_queen_ground_route() {
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-queen-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        // Earned GriffinNymph slot 74, after the one-shot scene returned control.
        let start = [295437.28, 293830.9, 12593.105];
        let target = [317657.0, 270468.0];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings,
            start, target, 19000.0, 1800.0);
        println!("Ice World Nymph Queen route: expanded {expanded}, goal {}, points {}",
            route.is_some(), route.as_ref().map_or(0, Vec::len));
        if let Some(path) = route {
            for (index, point) in path.iter().enumerate().step_by(4) {
                println!("Ice World Nymph Queen point {index}: ({:.0}, {:.0}, {:.0})",
                    point[0], point[1], point[2]);
            }
            println!("Ice World Nymph Queen last: {:?}", path.last());
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_queen_building_west_edge_collision_scan() {
        use kq8_core::{collide::BallStack, connor_mover::CONNOR_BOX};
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-queen-west-edge").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let queen = objects.buildings.iter().find(|b| b.name.eq_ignore_ascii_case("queen")).unwrap();
        println!("Queen building world box {:?}..{:?}", queen.world_min, queen.world_max);
        let balls = BallStack::from_box(CONNOR_BOX.0, CONNOR_BOX.1);
        for y in (268000..=291000).step_by(500) {
            let y = y as f32;
            let from = [314000.0, y, 17125.0];
            let to = [316000.0, y, 17125.0];
            let hit = gnome_segment_hit(&objects.buildings, &balls, from, to);
            let floor = ground.terrain.floor_at(315000.0, y).map(|sample| sample.height);
            println!("Queen west edge y {y:.0}: hit {hit:?}, terrain {floor:?}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_crystal_dragon_south_edge_collision_scan() {
        use kq8_core::{collide::BallStack, connor_mover::CONNOR_BOX};
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-crystal-dragon-entrance").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let dragon = objects.buildings.iter().find(|b| b.name.eq_ignore_ascii_case("Cdragon")).unwrap();
        let balls = BallStack::from_box(CONNOR_BOX.0, CONNOR_BOX.1);
        println!("Cdragon world box {:?}..{:?}", dragon.world_min, dragon.world_max);
        for x in (325000..=342000).step_by(500) {
            let x = x as f32;
            let from = [x, 317000.0, 22997.0];
            let to = [x, 323000.0, 22997.0];
            let hit = gnome_segment_hit(&objects.buildings, &balls, from, to);
            let south = ground.terrain.floor_at(x, 317000.0).map(|f| f.height);
            let north = ground.terrain.floor_at(x, 323000.0).map(|f| f.height);
            println!("Cdragon south edge x {x:.0}: hit {hit:?}; terrain {south:?} -> {north:?}");
        }
        for y in (316000..=341000).step_by(1000) {
            let y = y as f32;
            for z in [22997.0, 26500.0] {
                let west = gnome_segment_hit(&objects.buildings, &balls,
                    [324500.0, y, z], [330500.0, y, z]);
                let east = gnome_segment_hit(&objects.buildings, &balls,
                    [343500.0, y, z], [337500.0, y, z]);
                let west_floor = ground.terrain.floor_at(324500.0, y).map(|f| f.height);
                let east_floor = ground.terrain.floor_at(343500.0, y).map(|f| f.height);
                println!("Cdragon sides y {y:.0} z {z:.0}: west {west:?} (floor {west_floor:?}), east {east:?} (floor {east_floor:?})");
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_crystal_lock_elevated_surfaces() {
        use kq8_core::connor_mover::{MoverWorld, Scene};
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-crystal-lock-elevation").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        let lock = [337244.0_f32, 322225.0, 26337.0];
        for object in objects.objects.iter().filter(|object|
            (object.placement.position[0] - lock[0]).hypot(object.placement.position[1] - lock[1]) < 5000.0)
        {
            println!("cryslock nearby object {} at {:?} top {:.0} type {:#X}", object.name,
                object.placement.position, object.placement.position[2] + object.max[2],
                object.kind.collision_type);
        }
        let mut reachable = Vec::new();
        let mut closest = (f32::INFINITY, [0.0; 3], String::new());
        for x in (334000..=340000).step_by(250) {
            for y in (319000..=328000).step_by(250) {
                let (x, y) = (x as f32, y as f32);
                if (x - lock[0]).hypot(y - lock[1]) > 3000.0 { continue; }
                for top in [33000.0, 30000.0, 28000.0, 26000.0] {
                    if let Some((hit, name)) = scene.line_hit([x, y, top], [x, y, 22000.0], 0x8, "") {
                        let distance = ((x - lock[0]).powi(2) + (y - lock[1]).powi(2)
                            + (hit[2] - lock[2]).powi(2)).sqrt();
                        if distance < closest.0 { closest = (distance, hit, name.clone()); }
                        if distance <= 2000.0 && !reachable.iter().any(|(at, _, _): &([f32; 3], f32, String)| *at == hit) {
                            reachable.push((hit, distance, name));
                        }
                    }
                }
            }
        }
        reachable.sort_by(|a, b| a.1.total_cmp(&b.1));
        println!("cryslock nearest collision surface: {:?}", closest);
        println!("cryslock surfaces within script distance: {}", reachable.len());
        for (at, distance, name) in reachable.iter().take(60) {
            println!("cryslock surface ({:.0}, {:.0}, {:.0}) distance {:.0} on {}",
                at[0], at[1], at[2], distance, name);
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_north_quest_scripts() {
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        for region in ["IceWorld", "Snowexit", "Barren"] {
            let region_world = World::open(&game, region).unwrap();
            for (file, _, result) in region_world.entries_ending(".cs") {
                let Ok(bytes) = result else { continue };
                for (line_no, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                    if ["GryphKing::Free", "King::Rescued", "FireGem", "firegem::full", "MaskDoor::Open", "IceShard", "IceCrossbow", "IceLever", "FlameSword", "FlameBow", "GrateFall", "stateChangeNotify grate", "grateice", "LakeShore"]
                        .iter().any(|needle| line.to_ascii_lowercase().contains(&needle.to_ascii_lowercase())) {
                        println!("quest dependency {region}/{file}:{}: {line}", line_no + 1);
                    }
                }
            }
        }
        let mut log = Log::create("iceworld-north-animation-cues").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for actor in &objects.animated {
            if objects.placed[actor.placed].0.name.eq_ignore_ascii_case("Icelord") {
                println!("north Icelord current movement {}", actor.current);
                for (name, loop_data, _) in &actor.movements {
                    if !loop_data.cues.is_empty() {
                        println!("north Icelord movement {name}: cues {:?}", loop_data.cues);
                    }
                }
            }
        }
        for (name, script) in &objects.scripts {
            for line in String::from_utf8_lossy(script).lines() {
                if line.contains("KQCueEvent 201") || line.contains("KQCueEvent 202") {
                    println!("north explicit cue in {name}: {line}");
                }
            }
        }
        for name in ["Conner.anm", "ilo_ustp.kqs", "ilo_stop.kqs", "c_kneel.kqs", "c_knlstp.kqs"] {
            if let Some(Ok((source, bytes))) = world.load(name) {
                println!("north animation {name} from {source}: {} bytes", bytes.len());
                let text = String::from_utf8_lossy(&bytes);
                for line in text.lines().filter(|line| line.to_ascii_lowercase().contains("kneel") || line.contains("201")) {
                    println!("north animation {name}: {line}");
                }
            }
        }
        for name in ["icelord.cs", "iceLucTp.cs", "lucreto.cs", "sentry.cs", "ildorlok.cs", "lrdjail1.cs", "jaillock.cs", "jail.cs", "killOrc.cs", "control.cs", "icewater.cs", "grifking.cs", "snowQ.cs", "conStart.cs", "ILMSKDOR.cs", "pond.cs", "grate.cs", "orcjump.cs", "choice.cs", "icesword.cs", "DragQeen.cs",
            "ilmskdr.cs", "trapdor.cs", "trapd.cs", "trapdor2.cs", "trapd2.cs",
            "towrope1.cs", "towrope2.cs", "towrope3.cs", "towrope4.cs",
            "ropeice1.cs", "ropeice2.cs", "ropetrp1.cs", "ropetrp2.cs",
            "portaltp.cs", "telepad.cs",
            "icelook1.cs", "tower3.cs", "portal2.cs", "snowexit.cs"]
        {
            match world.load(name) {
                Some(Ok((source, bytes))) => {
                    println!("north script {name} from {source}:");
                    println!("{}", String::from_utf8_lossy(&bytes));
                }
                Some(Err(error)) => println!("north script {name}: {error}"),
                None => println!("north script {name}: not in IceWorld"),
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_north_entrance_inventory() {
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-north-entrance-inventory").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let nearby = |p: [f32; 3]| (235000.0..=330000.0).contains(&p[0])
            && (375000.0..=535000.0).contains(&p[1]);
        for (p, _, unused) in &objects.placed {
            if nearby(p.position) {
                println!("north placed {} {:?} class {:?} shape {:?} unused {}",
                    p.name, p.position, p.class, p.shape, unused);
            }
        }
        for door in &objects.doors {
            if nearby(door.placement.position) {
                println!("north door {} {:?} script {:?} shape {}",
                    door.placement.name, door.placement.position, door.script, door.shape);
            }
        }
        for trap in &objects.traps {
            if nearby(trap.settings.position) {
                println!("north trap {} {:?} script {:?} box {:?}",
                    trap.settings.name, trap.settings.position, trap.settings.script, trap.full_box());
            }
            println!("Ice World trap {} {:?} script {:?}",
                trap.settings.name, trap.settings.position, trap.settings.script);
        }
        for (p, _, unused) in &objects.placed {
            if !unused && (p.class.as_deref() == Some("KQPortal")
                || p.name.to_ascii_lowercase().contains("rope")) {
                println!("Ice World connector {} {:?} class {:?}", p.name, p.position, p.class);
            }
        }
        for building in &objects.buildings {
            if nearby(building.world_min) || nearby(building.world_max) {
                println!("north building {} {:?}..{:?}",
                    building.name, building.world_min, building.world_max);
            }
            if (200000.0..=240000.0).contains(&building.world_min[0])
                && (400000.0..=450000.0).contains(&building.world_min[1]) {
                println!("west rope building {} {:?}..{:?}",
                    building.name, building.world_min, building.world_max);
            }
        }
        use kq8_core::connor_mover::{MoverWorld, Scene};
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        for y in [430000.0, 434000.0, 438000.0, 440000.0, 442000.0, 446000.0, 450000.0] {
            for x in [302000.0, 306000.0, 310000.0, 314000.0, 316000.0, 318000.0, 320000.0, 322000.0, 326000.0] {
                let floor = ground.terrain.floor_at(x, y).map(|sample| sample.height);
                let support = scene.line_hit([x, y, 45000.0], [x, y, 0.0], 0x8, "");
                println!("north tower grid ({x:.0},{y:.0}) terrain {floor:?} first support {support:?}");
            }
        }
        for y in [414000.0, 418000.0, 420000.0, 422000.0, 426000.0, 430000.0] {
            for x in [212000.0, 216000.0, 218000.0, 220000.0, 222000.0, 224000.0, 228000.0, 232000.0] {
                let floor = ground.terrain.floor_at(x, y).map(|sample| sample.height);
                let support = scene.line_hit([x, y, 45000.0], [x, y, 0.0], 0x8, "");
                println!("west rope grid ({x:.0},{y:.0}) terrain {floor:?} first support {support:?}");
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_pond_script_study() {
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        for name in ["pond.cs", "pondtrap.cs", "portal6.cs", "icewater.cs", "icesword.cs"] {
            if let Some(result) = world.load(name) {
                let (source, bytes) = result.unwrap();
                println!("{name} from {source}:\n{}", String::from_utf8_lossy(&bytes));
            } else {
                println!("{name}: absent");
            }
        }
        for name in ["newWorld.cs", "worldinv.cs"] {
            if let Some(result) = world.load(name) {
                let (source, bytes) = result.unwrap();
                println!("{name} from {source}:");
                for (line, text) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                    if ["pond", "rock", "firegem", "icesord", "flame"]
                        .iter().any(|needle| text.to_ascii_lowercase().contains(needle)) {
                        println!("{}: {text}", line + 1);
                    }
                }
            } else {
                println!("{name}: absent");
            }
        }
        let mut log = Log::create("iceworld-pond-placement-study").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let relevant = |name: &str| ["pond", "ice", "rock", "sord", "flame"]
            .iter().any(|needle| name.to_ascii_lowercase().contains(needle));
        for (placed, _, unused) in &objects.placed {
            if relevant(&placed.name) || placed.name.eq_ignore_ascii_case("teleport") {
                println!("placed {} at {:?} class {:?} unused {unused}",
                    placed.name, placed.position, placed.class);
            }
        }
        for trap in &objects.traps {
            if relevant(&trap.settings.name) {
                println!("trap {} at {:?} script {:?}",
                    trap.settings.name, trap.settings.position, trap.settings.script);
            }
        }
        for object in &objects.objects {
            if relevant(&object.name) {
                println!("solid {} at {:?} type {:#x}",
                    object.name, object.placement.position, object.kind.collision_type);
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn find_original_fire_gem_and_ice_sword_scripts() {
        let game = game_install();
        for name in kq8_data::game_dir::WORLDS {
            let world = World::open(&game, name).unwrap();
            for (file, source, result) in world.entries_ending(".cs") {
                let bytes = result.unwrap();
                for (number, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                    let lower = line.to_ascii_lowercase();
                    if ["firegem", "icesword", "icesord"]
                        .iter().any(|needle| lower.contains(needle)) {
                        println!("{name}/{file} {source}:{}: {line}", number + 1);
                    }
                }
            }
        }
        let world = World::open(&game, "Barren").unwrap();
        if let Some(result) = world.load("firegem.cs") {
            let (source, bytes) = result.unwrap();
            println!("Barren firegem.cs from {source}:\n{}", String::from_utf8_lossy(&bytes));
        }
        let mut log = Log::create("barren-fire-gem-placement-study").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for (placed, _, unused) in &objects.placed {
            if placed.name.to_ascii_lowercase().contains("firegem") {
                println!("Barren placed {} at {:?} class {:?} unused {unused}",
                    placed.name, placed.position, placed.class);
            }
        }
        if std::env::var_os("KQ8_BARREN_FIRE_GEM_HEIGHT_SCAN").is_some() {
            use kq8_core::connor_mover::GroundLookup;
            let target = [133578.0_f32, 229616.0_f32];
            println!("Barren Fire Gem terrain {:?}, flags {:#x}",
                ground.terrain.floor_at(target[0], target[1]),
                ground.terrain.flags_at(target[0], target[1]));
            for building in &objects.buildings {
                if building.world_min[0] <= target[0] + 20000.0
                    && building.world_max[0] >= target[0] - 20000.0
                    && building.world_min[1] <= target[1] + 20000.0
                    && building.world_max[1] >= target[1] - 20000.0 {
                    println!("Barren Fire Gem nearby building {} {:?}..{:?}",
                        building.name, building.world_min, building.world_max);
                }
            }
            for trap in &objects.traps {
                let b = trap.full_box();
                if b.0[0] <= target[0] + 20000.0 && b.1[0] >= target[0] - 20000.0
                    && b.0[1] <= target[1] + 20000.0 && b.1[1] >= target[1] - 20000.0 {
                    println!("Barren Fire Gem nearby trap {} {:?}", trap.settings.name, b);
                }
            }
            for (placed, _, _) in &objects.placed {
                if (placed.position[0] - target[0]).abs() <= 10000.0
                    && (placed.position[1] - target[1]).abs() <= 10000.0 {
                    println!("Barren Fire Gem nearby object {} {:?}", placed.name, placed.position);
                }
            }
            for y in (210000..=245000).step_by(2500) {
                let row: Vec<_> = (115000..=150000).step_by(2500).map(|x| {
                    let at = [x as f32, y as f32];
                    let terrain = ground.terrain.floor_at(at[0], at[1])
                        .map(|floor| floor.height.round() as i32);
                    let building = objects.buildings.iter().filter_map(|building| {
                        building.line_hit([at[0], at[1], 30000.0],
                            [at[0], at[1], -1000.0]).map(|point| point[2].round() as i32)
                    }).max();
                    format!("{x}:{terrain:?}/{building:?}")
                }).collect();
                println!("Barren Fire Gem heights y={y}: {}", row.join(" "));
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_return_icy_liquid_scan() {
        use kq8_core::connor_mover::{GroundLookup, Mover, Scene};
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-return-icy-liquid-scan").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        let settings = kq8_core::terrain_hazards::Settings::from_vars(&objects.vars);
        println!("ice scan map x=254000..259500 step=100; '.' dry, '_' depth<150, '~' depth<250, 'X' lethal");
        for y in (466_000..=471_500).step_by(100) {
            let mut row = String::new();
            for x in (254_000..=259_500).step_by(100) {
                let mut mover = Mover::new([x as f32, y as f32, 29_070.0], true);
                for _ in 0..20 { mover.update([0.0; 3], &scene); }
                let mark = match GroundLookup::water(&ground.terrain, x as f32, y as f32) {
                    Some((surface, flags)) if settings.source(flags).is_some() => {
                        let depth = surface - mover.position[2];
                        if depth >= kq8_core::terrain_hazards::DAMAGE_DEPTH { 'X' }
                        else if depth >= 150.0 { '~' } else { '_' }
                    }
                    _ => '.',
                };
                row.push(mark);
            }
            println!("ice scan y={y} {row}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_open_grate_floor_scan() {
        use kq8_core::connor_mover::{Mover, Scene, State};
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-open-grate-floor-scan").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        for (placed, _, _) in &objects.placed {
            if matches!(placed.name.to_ascii_lowercase().as_str(), "grate" | "grateice") {
                println!("placed {} at {:?}", placed.name, placed.position);
            }
        }
        let remaining: Vec<_> = objects.objects.iter()
            .filter(|o| !matches!(o.name.to_ascii_lowercase().as_str(), "grate" | "grateice"))
            .cloned().collect();
        let scene = Scene::new(&ground.terrain, &objects.buildings, &remaining);
        for x in (268_500..=273_500).step_by(250) {
            for y in (495_000..=499_000).step_by(250) {
                let mut mover = Mover::new([x as f32, y as f32, 36_904.0], true);
                for _ in 0..30 {
                    mover.update([0.0; 3], &scene);
                    if mover.state == State::Dead { break; }
                }
                if mover.on_ground && mover.position[2] > 35_000.0 {
                    println!("upper floor x={x} y={y} z={:.0}", mover.position[2]);
                }
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_crystal_lock_height_route() {
        use kq8_core::connor_mover::{GroundLookup, Mover, Scene, State};
        use std::{cmp::Reverse, collections::{BinaryHeap, HashMap, HashSet}};
        // Collision response depends on the direction used to enter a cell.
        type Cell = (i32, i32, i32, u8);
        const LIMIT: usize = 30000;
        let mode = std::env::var("KQ8_ICE_ROUTE").unwrap_or_default();
        let limit = if matches!(mode.as_str(), "pond_to_castle_back" | "castle_back_dry" | "frosty_bend_to_dragon" | "dragon_north_return" | "dragon_south_to_trap" | "dragon_trap_to_south" | "guard_floor_to_jail" | "guard_floor_to_rope" | "grate_floor_to_rope") { 120000 } else { LIMIT };
        let north = matches!(mode.as_str(), "north" | "north_gate" | "north_rope" | "north_west_rope" | "north_top_gate" | "north_castle_back" | "east_ramp_to_tower" | "east_tower_to_pond" | "east_tower_to_switch" | "east_lower_to_switch2" | "east_lower_to_exterior" | "east_exterior_to_pond" | "pond_to_castle_back" | "pond_bend_detour" | "castle_back_dry" | "frosty_bend_to_dragon" | "dragon_north_return" | "castle_top_to_jail" | "castle_top_to_jail_door" | "guard_floor_to_jail" | "guard_floor_to_rope" | "grate_floor_to_rope" | "rock_to_lever" | "chest_to_lever");
        let (start, target, step, bounds, goal_radius, label) = if mode == "east_lower_to_exterior" {
            ([320743.2, 438091.75, 29608.0], [322472.0, 437715.0], 250.0,
                [318000.0, 326000.0, 433000.0, 443000.0], 500.0, "east tower lower exit")
        } else if mode == "east_exterior_to_pond" {
            ([322419.4, 437698.84, 29096.0], [361091.0, 499737.0], 1000.0,
                [300000.0, 390000.0, 425000.0, 530000.0], 1800.0, "east tower exterior to frozen pond")
        } else if mode == "pond_bend_detour" {
            ([258291.81, 421648.9, 16453.57], [257371.0, 430397.0], 500.0,
                [248000.0, 265000.0, 418000.0, 437000.0], 650.0, "south lake bend around Frosty")
        } else if mode == "castle_back_dry" {
            ([257333.28, 451071.8, 26443.547], [270872.0, 504422.0], 1000.0,
                [225000.0, 310000.0, 430000.0, 540000.0], 1500.0, "castle rear rope without liquid hazard")
        } else if mode == "frosty_bend_to_dragon" {
            ([252775.3, 425816.94, 17245.943], [270400.6, 409583.4], 500.0,
                [245000.0, 275000.0, 400000.0, 430000.0], 800.0, "Frosty bend to crystal dragon")
        } else if mode == "dragon_north_return" {
            ([270447.72, 409281.1, 11414.427], [286776.0, 391658.0], 500.0,
                [265000.0, 295000.0, 380000.0, 415000.0], 1000.0, "Dragon north shore return")
        } else if mode == "dragon_south_to_trap" {
            ([331782.0, 339774.0, 23253.0], [333722.0, 301324.0], 1000.0,
                [320000.0, 345000.0, 295000.0, 345000.0], 1200.0, "Dragon south shore to old trap")
        } else if mode == "dragon_trap_to_south" {
            ([333298.62, 301123.88, 19134.35], [331782.0, 339774.0], 500.0,
                [320000.0, 345000.0, 295000.0, 345000.0], 1000.0, "Dragon trap back to south shore")
        } else if mode == "castle_top_to_jail" {
            ([270924.7, 503393.34, 36776.0], [270927.0, 488965.0], 500.0,
                [265000.0, 276000.0, 484000.0, 507000.0], 800.0, "castle upper corridor to jail trap")
        } else if mode == "castle_top_to_jail_door" {
            ([270928.7, 488710.7, 36776.0], [274095.0, 488150.0], 250.0,
                [267000.0, 278000.0, 484000.0, 493000.0], 600.0, "upper corridor to Gryphking jail lock")
        } else if mode == "guard_floor_to_jail" {
            ([268329.0, 480983.34, 31365.0], [274390.0, 489404.0], 500.0,
                [255000.0, 285000.0, 465000.0, 515000.0], 900.0, "guard floor to Gryphking jail door")
        } else if mode == "guard_floor_to_rope" {
            ([268329.0, 480983.34, 31365.0], [270872.0, 504422.0], 500.0,
                [255000.0, 285000.0, 465000.0, 515000.0], 900.0, "guard floor to castle rear rope")
        } else if mode == "grate_floor_to_rope" {
            ([271811.2, 497842.5, 31656.0], [270872.0, 504422.0], 500.0,
                [255000.0, 285000.0, 465000.0, 515000.0], 900.0, "grate floor to castle rear rope")
        } else if mode == "rock_to_lever" {
            ([274006.0, 491110.0, 31656.0], [275407.0, 496714.0], 250.0,
                [267000.0, 281000.0, 485000.0, 501000.0], 500.0, "castle Rock to Ice Lever box")
        } else if mode == "chest_to_lever" {
            ([280131.0, 499232.0, 31656.0], [275006.0, 496610.0], 250.0,
                [273000.0, 283000.0, 493000.0, 503000.0], 450.0, "Lord's Chest to open Lever passage")
        } else if mode == "pond_to_castle_back" {
            ([361243.72, 498657.34, 26025.0], [270872.0, 504422.0], 1000.0,
                [180000.0, 390000.0, 400000.0, 540000.0], 1700.0, "frozen pond to castle rear rope")
        } else if mode == "east_lower_to_switch2" {
            ([318467.7, 436633.7, 29608.0], [321100.0, 438081.0], 250.0,
                [316000.0, 324000.0, 433000.0, 442000.0], 400.0, "east tower lower switch")
        } else if mode == "east_tower_to_switch" {
            ([318472.0, 439715.0, 33960.0], [319642.0, 434086.0], 250.0,
                [315000.0, 323000.0, 430000.0, 442000.0], 500.0, "east watchtower trapdoor switch")
        } else if mode == "east_tower_to_pond" {
            ([318472.0, 439715.0, 33960.0], [361091.0, 499737.0], 1000.0,
                [300000.0, 390000.0, 425000.0, 530000.0], 1800.0, "east watchtower to frozen pond")
        } else if mode == "east_ramp_to_tower" {
            ([307664.53, 461763.56, 25177.488], [318472.0, 440120.0], 500.0,
                [290000.0, 340000.0, 425000.0, 480000.0], 1000.0, "east ramp to watchtower")
        } else if mode == "north_castle_back" {
            ([270400.6, 409583.4, 11481.8], [270872.0, 504422.0], 1000.0,
                [180000.0, 360000.0, 400000.0, 540000.0], 1500.0, "north castle back rope")
        } else if mode == "north_top_gate" {
            ([219252.84, 420632.7, 30900.0], [270785.0, 484800.0], 1000.0,
                [180000.0, 320000.0, 400000.0, 510000.0], 3000.0, "north upper castle gate")
        } else if mode == "north_west_rope" {
            ([270400.6, 409583.4, 11481.8], [219828.0, 420633.0], 1000.0,
                [180000.0, 310000.0, 390000.0, 470000.0], 1500.0, "north western rope")
        } else if mode == "north_rope" {
            ([270400.6, 409583.4, 11481.8], [318472.0, 440120.0], 1000.0,
                [240000.0, 340000.0, 400000.0, 530000.0], 1500.0, "north tower rope")
        } else if mode == "north_gate" {
            ([299592.66, 484641.25, 26446.992], [270785.0, 484800.0], 1000.0,
                [180000.0, 340000.0, 470000.0, 530000.0], 3000.0, "north castle gate")
        } else if north {
            ([270400.6, 409583.4, 11481.8], [270785.0, 484800.0], 1000.0,
                [240000.0, 340000.0, 400000.0, 500000.0], 3000.0, "north castle")
        } else {
            ([337731.8, 318497.8, 22997.0], [337244.0, 322225.0], 500.0,
                [322000.0, 347000.0, 300000.0, 350000.0], 1750.0, "crystal lock")
        };
        // The exit's original walking animation moves about 72 units per
        // update. Tiny synthetic steps can slip through a BSP corner that
        // ordinary bound movement cannot traverse.
        let segment_steps = if mode == "east_lower_to_exterior" { 5 }
            else if north || matches!(mode.as_str(), "dragon_south_to_trap" | "dragon_trap_to_south") { 20 } else { 10 };
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-crystal-lock-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        // This saved lower-floor route begins beside the live switch. Its
        // opened state still collides; the adjacent opened door does not.
        let switch_boxes: Vec<kq8_core::collide::BoxCollider> = if mode == "east_lower_to_exterior" {
            objects.doors.iter().filter(|door| door.placement.name.eq_ignore_ascii_case("trapswt2"))
                .filter_map(|door| door.bounds.map(|(min, max)| kq8_core::collide::BoxCollider {
                    name: door.placement.name.clone(), min, max,
                    placement: kq8_core::collide::Placement {
                        rotation: kq8_data::objects::rotation(door.placement.angles),
                        position: door.placement.position,
                    },
                    kind: kq8_core::collide::ColliderKind {
                        collision_type: door.collider_type, collision_mask: door.collider_mask,
                        ball_stack: false, keep_on_ground: false,
                    },
                })).collect()
        } else { Vec::new() };
        if mode == "east_lower_to_exterior" { assert_eq!(switch_boxes.len(), 1); }
        // The return flight creates these five colliders at runtime. They are
        // absent from a fresh World::open, but present in earned slot 155.
        let south_dragon_boxes = if matches!(mode.as_str(), "dragon_south_to_trap" | "dragon_trap_to_south") {
            let mut boxes = objects.objects.clone();
            for (name, position, heading) in [
                ("Box1", [334057.0, 341600.0, 23252.0], -2.4),
                ("Box2", [334057.0, 341600.0, 24252.0], -2.4),
                ("Box3", [333307.0, 343350.0, 24252.0], -2.4),
                ("Box4", [333105.0, 339247.0, 23252.0], 1.27),
                ("Box5", [336150.0, 339557.0, 23252.0], -2.4),
            ] {
                boxes.push(kq8_core::collide::BoxCollider {
                    name: name.into(), min: [-1000.0, -1010.0, 0.0],
                    max: [990.0, 1010.0, 1660.0],
                    placement: kq8_core::collide::Placement {
                        position, rotation: kq8_data::objects::rotation([0.0, 0.0, heading]),
                    },
                    kind: kq8_core::collide::ColliderKind {
                        collision_type: 0xD021, collision_mask: 0,
                        ball_stack: false, keep_on_ground: false,
                    },
                });
            }
            boxes
        } else { Vec::new() };
        let chest_boxes = if mode == "chest_to_lever" {
            let mut boxes = objects.objects.clone();
            boxes.push(kq8_core::collide::BoxCollider {
                name: "Clicker15b".into(), min: [-250.0, -250.0, -10.0],
                max: [250.0, 250.0, 2000.0],
                placement: kq8_core::collide::Placement {
                    position: [276718.0, 497557.0, 31655.0],
                    rotation: kq8_data::objects::rotation([0.0, 0.0, 0.0]),
                },
                kind: kq8_core::collide::ColliderKind {
                    collision_type: 0x1, collision_mask: 0,
                    ball_stack: false, keep_on_ground: false,
                },
            });
            boxes
        } else { Vec::new() };
        let route_objects = if matches!(mode.as_str(), "dragon_south_to_trap" | "dragon_trap_to_south") { &south_dragon_boxes }
            else if mode == "chest_to_lever" { &chest_boxes }
            else if matches!(mode.as_str(), "east_exterior_to_pond" | "pond_to_castle_back" | "pond_bend_detour" | "castle_back_dry" | "frosty_bend_to_dragon" | "dragon_north_return" | "castle_top_to_jail" | "castle_top_to_jail_door" | "guard_floor_to_jail" | "guard_floor_to_rope" | "grate_floor_to_rope" | "rock_to_lever" | "chest_to_lever") { &objects.objects }
            else { &switch_boxes };
        let live_characters = if mode == "chest_to_lever" {
            vec![kq8_core::collide::CylinderCollider {
                name: "Henchman".into(), position: [277434.0, 498923.0, 31665.0],
                box_shape: None,
                collision_type: 0x4042, collision_mask: 0x807, radius: 850.0,
                height: 2000.0,
            }]
        } else if mode == "pond_bend_detour" {
            vec![kq8_core::collide::CylinderCollider {
                name: "fsboys3".into(), position: [254630.0, 426214.0, 17649.785],
                box_shape: None,
                collision_type: 0x42, collision_mask: 0x281f, radius: 600.0, height: 1830.0,
            }]
        } else { Vec::new() };
        let mut scene = Scene::new(&ground.terrain, &objects.buildings, route_objects);
        scene.characters = &live_characters;
        if mode == "grate_floor_to_rope" {
            for x in (269000..=270000).step_by(100) {
                let mut probe = Mover::new([x as f32, 485890.0, 31656.0], true);
                let mut wall = None;
                for _ in 0..60 {
                    let report = probe.update([0.0, -25.0, 0.0], &scene);
                    if let Some(hit) = report.hits.iter().find(|hit| hit.hit.what == "Cstlkeep" && hit.hit.normal[2].abs() < 0.5) {
                        wall = Some((probe.position[1], hit.hit.normal));
                        break;
                    }
                }
                println!("grate wall scan x={x}: final {:?}, first keep contact {:?}", probe.position, wall);
            }
        }
        let hazard_settings = kq8_core::terrain_hazards::Settings::from_vars(&objects.vars);
        let has_liquid_hazard = |point: [f32; 3]| {
            let Some((surface, flags)) = GroundLookup::water(&ground.terrain, point[0], point[1]) else { return false };
            let depth = if flags & kq8_core::terrain_hazards::ONTOP != 0 {
                surface - point[2] >= -100.0
            } else {
                flags & kq8_data::envinfo::LIQUID != 0
                    && surface >= point[2] + kq8_core::terrain_hazards::DAMAGE_DEPTH
            };
            depth && flags as u16 & !kq8_core::terrain_hazards::CONNOR_IMMUNITY != 0
                && hazard_settings.source(flags).is_some()
        };
        let at = |i: i32, j: i32| [start[0] + i as f32 * step, start[1] + j as f32 * step];
        let key = |i: i32, j: i32, z: f32, direction: u8| (i, j, (z / 500.0).round() as i32, direction);
        let heuristic = |i: i32, j: i32| {
            let [x, y] = at(i, j);
            ((x - target[0]).hypot(y - target[1]) / step * 1000.0) as i32
        };
        let first = key(0, 0, start[2], 8);
        let mut pending = BinaryHeap::from([Reverse((heuristic(0, 0), 0, first))]);
        let mut movers = HashMap::from([(first, Mover::new(start, true))]);
        let mut costs = HashMap::from([(first, 0)]);
        let mut parents = HashMap::<Cell, Cell>::new();
        let mut closed = HashSet::new();
        let mut goal = None;
        while let Some(Reverse((_, cost, current))) = pending.pop() {
            if costs.get(&current) != Some(&cost) { continue; }
            if !closed.insert(current) { continue; }
            let mover = movers[&current].clone();
            let target_height = match mode.as_str() {
                "north_rope" => Some(28975.0_f32),
                "east_ramp_to_tower" => Some(28975.0_f32),
                "east_tower_to_pond" => Some(26010.0_f32),
                "east_exterior_to_pond" => Some(26010.0_f32),
                "pond_to_castle_back" => Some(31365.0_f32),
                "castle_back_dry" => Some(31365.0_f32),
                "frosty_bend_to_dragon" => Some(11482.0_f32),
                "dragon_north_return" => Some(7395.0_f32),
                "dragon_south_to_trap" => Some(19200.0_f32),
                "dragon_trap_to_south" => Some(23253.0_f32),
                "castle_top_to_jail" => Some(36775.0_f32),
                "castle_top_to_jail_door" => Some(36775.0_f32),
                "guard_floor_to_jail" => Some(36775.0_f32),
                "guard_floor_to_rope" => Some(31365.0_f32),
                "grate_floor_to_rope" => Some(31365.0_f32),
                "rock_to_lever" => Some(31656.0_f32),
                "chest_to_lever" => Some(31656.0_f32),
                "pond_bend_detour" => Some(19330.0_f32),
                "east_tower_to_switch" => Some(33771.0_f32),
                "east_lower_to_switch2" => Some(29422.0_f32),
                "east_lower_to_exterior" => Some(29096.0_f32),
                "north_west_rope" => Some(25910.0_f32),
                "north_top_gate" => Some(31641.0_f32),
                "north_castle_back" => Some(31786.0_f32),
                _ => None,
            };
            if mover.on_ground && (mover.position[0] - target[0]).hypot(mover.position[1] - target[1]) < goal_radius
                && target_height.is_none_or(|z| (mover.position[2] - z).abs() < 1500.0) {
                goal = Some(current);
                break;
            }
            if closed.len() >= limit { break; }
            if mode == "pond_to_castle_back" && closed.len() % 20000 == 0 {
                println!("Ice World {label} search: {} states, at {:?}", closed.len(), mover.position);
            }
            for (direction, (di, dj)) in [(-1, 0), (1, 0), (0, -1), (0, 1),
                (-1, -1), (-1, 1), (1, -1), (1, 1)].into_iter().enumerate() {
                let (i, j) = (current.0 + di, current.1 + dj);
                let [x, y] = at(i, j);
                if !(bounds[0]..=bounds[1]).contains(&x) || !(bounds[2]..=bounds[3]).contains(&y) { continue; }
                let mut next = mover.clone();
                let mut building_wall = false;
                let mut liquid_hazard = false;
                for _ in 0..segment_steps {
                    let report = next.update([di as f32 * step / segment_steps as f32,
                        dj as f32 * step / segment_steps as f32, 0.0], &scene);
                    if matches!(mode.as_str(), "castle_back_dry" | "frosty_bend_to_dragon" | "dragon_north_return" | "dragon_south_to_trap" | "dragon_trap_to_south") && has_liquid_hazard(next.position) {
                        liquid_hazard = true;
                        break;
                    }
                    building_wall |= report.hits.iter().any(|hit| {
                        let selected = mode == "east_lower_to_exterior" && hit.hit.what.eq_ignore_ascii_case("tower3")
                            || matches!(mode.as_str(), "pond_to_castle_back" | "pond_bend_detour" | "castle_back_dry" | "frosty_bend_to_dragon" | "dragon_north_return" | "dragon_south_to_trap" | "dragon_trap_to_south" | "castle_top_to_jail" | "grate_floor_to_rope" | "rock_to_lever" | "chest_to_lever")
                                && objects.buildings.iter().any(|b| b.name == hit.hit.what);
                        selected && hit.hit.normal[2].abs() < 0.5
                    });
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead || building_wall || liquid_hazard { continue; }
                for _ in 0..20 {
                    if next.on_ground { break; }
                    next.update([0.0; 3], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead || !next.on_ground
                    || (next.position[0] - x).hypot(next.position[1] - y) > step * 0.35 { continue; }
                let neighbor = key(i, j, next.position[2], direction as u8);
                let new_cost = cost + if di == 0 || dj == 0 { 1000 } else { 1414 };
                if closed.contains(&neighbor)
                    || new_cost >= *costs.get(&neighbor).unwrap_or(&i32::MAX) { continue; }
                movers.insert(neighbor, next);
                parents.insert(neighbor, current);
                costs.insert(neighbor, new_cost);
                pending.push(Reverse((new_cost + heuristic(i, j), new_cost, neighbor)));
            }
        }
        let nearest = closed.iter().min_by(|a, b| {
            let distance = |cell: &Cell| {
                let p = movers[cell].position;
                (p[0] - target[0]).hypot(p[1] - target[1])
            };
            distance(a).total_cmp(&distance(b))
        }).copied();
        if mode == "pond_to_castle_back" {
            let at_rope_height = closed.iter().filter(|cell| {
                (movers[cell].position[2] - 31365.0).abs() < 1500.0
            }).min_by(|a, b| {
                let distance = |cell: &Cell| {
                    let p = movers[cell].position;
                    (p[0] - target[0]).hypot(p[1] - target[1])
                };
                distance(a).total_cmp(&distance(b))
            });
            let extent = closed.iter().fold([f32::INFINITY, f32::NEG_INFINITY,
                f32::INFINITY, f32::NEG_INFINITY], |mut range, cell| {
                let p = movers[cell].position;
                range[0] = range[0].min(p[0]);
                range[1] = range[1].max(p[0]);
                range[2] = range[2].min(p[1]);
                range[3] = range[3].max(p[1]);
                range
            });
            println!("Ice World {label} reachable extent {extent:?}; nearest rope-height {:?}",
                at_rope_height.map(|cell| movers[cell].position));
        }
        println!("Ice World {label} route: expanded {}, limit reached {}, goal {}, nearest {:?}",
            closed.len(), closed.len() >= limit, goal.is_some(), nearest.map(|c| movers[&c].position));
        if let Some(mut cell) = goal.or(nearest) {
            let mut cells = vec![cell];
            while let Some(&previous) = parents.get(&cell) {
                cell = previous;
                cells.push(cell);
            }
            cells.reverse();
            for (index, cell) in cells.iter().enumerate() {
                let point = movers[cell].position;
                println!("Ice World {label} point {index}: ({:.0}, {:.0}, {:.0})",
                    point[0], point[1], point[2]);
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn iceworld_castle_lake_corner_collision() {
        use kq8_core::connor_mover::{Mover, Scene};
        let game = game_install();
        let world = World::open(&game, "IceWorld").unwrap();
        let mut log = Log::create("iceworld-castle-lake-corner").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &objects.objects);
        for (placed, _, unused) in &objects.placed {
            if placed.name.eq_ignore_ascii_case("fsboys3") {
                println!("castle lake fsboys3 placed at {:?}, unused {unused}", placed.position);
            }
        }
        for actor in &objects.animated {
            if objects.placed[actor.placed].0.name.eq_ignore_ascii_case("fsboys3") {
                println!("castle lake fsboys3 actor: source {}, fight {:?}, ai {:?}",
                    actor.source_file, actor.character.as_ref().and_then(|c| c.fight.as_ref()),
                    actor.character.as_ref().map(|c| &c.ai));
            }
        }
        for line in &objects.character_lines {
            if line.to_ascii_lowercase().contains("fsboys3") {
                println!("castle lake fsboys3 character line: {line}");
            }
        }
        for (name, bytes) in &objects.scripts {
            let script = String::from_utf8_lossy(bytes);
            for line in script.lines().filter(|line| line.to_ascii_lowercase().contains("fsboys3")) {
                println!("castle lake fsboys3 script {name}: {line}");
            }
        }
        let target = [254371.0_f32, 426397.0_f32];
        for (name, start) in [
            ("live accepted point 125", [253580.0, 425602.0, 17270.0]),
            ("live blocked point 126", [253832.0, 425975.0, 17331.0]),
            ("search exact point 125", [253391.0, 425828.0, 17286.0]),
        ] {
            let mut mover = Mover::new(start, true);
            let direction = [target[0] - start[0], target[1] - start[1]];
            let length = direction[0].hypot(direction[1]);
            println!("castle lake corner {name}: start {start:?}, target {target:?}");
            for update in 1..=24 {
                let previous = mover.position;
                let report = mover.update([72.0 * direction[0] / length,
                    72.0 * direction[1] / length, 0.0], &scene);
                println!("castle lake corner {name} update {update}: {:?} on_ground {} state {:?} check {:?} hits {:?}",
                    mover.position, mover.on_ground, mover.state, report.check,
                    report.hits.iter().map(|hit| (hit.pass, hit.hit.what.as_str(), hit.result,
                        hit.hit.position, hit.hit.normal)).collect::<Vec<_>>());
                if (mover.position[0] - previous[0]).hypot(mover.position[1] - previous[1]) < 1.0 {
                    break;
                }
            }
        }
    }

    /// Diagnostic only: find possible turns through the installed interior
    /// collision data. The live route still has to walk and encounter objects.
    fn gnome_building_route(
        buildings: &[kq8_core::collide::BuildingCollider],
        balls: &kq8_core::collide::BallStack,
        start: [f32; 3],
        target: [f32; 2],
    ) -> (usize, Option<Vec<[f32; 3]>>) {
        use std::{cmp::Reverse, collections::{BinaryHeap, HashMap, HashSet}};
        const STEP: f32 = 250.0;
        let spot = |i: i32, j: i32| [start[0] + i as f32 * STEP, start[1] + j as f32 * STEP, start[2]];
        let goal = (((target[0] - start[0]) / STEP).round() as i32,
            ((target[1] - start[1]) / STEP).round() as i32);
        let x_range = (goal.0.min(0) - 40)..=(goal.0.max(0) + 40);
        let y_range = (goal.1.min(0) - 40)..=(goal.1.max(0) + 40);
        let clear = |from: [f32; 3], to: [f32; 3]| gnome_segment_hit(buildings, balls, from, to).is_none();
        let estimate = |i: i32, j: i32| {
            (((goal.0 - i).pow(2) + (goal.1 - j).pow(2)) as f32).sqrt().mul_add(1000.0, 0.0) as i32
        };
        let mut pending = BinaryHeap::from([Reverse((estimate(0, 0), 0, 0))]);
        let mut cost = HashMap::from([((0, 0), 0_i32)]);
        let mut parent = HashMap::new();
        let mut closed = HashSet::new();
        while let Some(Reverse((_, i, j))) = pending.pop() {
            if !closed.insert((i, j)) { continue; }
            if (i, j) == goal {
                let mut cells = vec![(i, j)];
                while let Some(&previous) = parent.get(cells.last().unwrap()) { cells.push(previous); }
                cells.reverse();
                let path: Vec<_> = cells.into_iter().map(|(x, y)| spot(x, y)).collect();
                let mut turns = vec![start];
                let mut at = 0;
                while at + 1 < path.len() {
                    let next = ((at + 1)..path.len()).rev().find(|&n| clear(path[at], path[n])).unwrap();
                    turns.push(path[next]);
                    at = next;
                }
                return (closed.len(), Some(turns));
            }
            for (di, dj) in [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)] {
                let (ni, nj) = (i + di, j + dj);
                if !x_range.contains(&ni) || !y_range.contains(&nj) || closed.contains(&(ni, nj)) { continue; }
                let proposed = cost[&(i, j)] + if di == 0 || dj == 0 { 1000 } else { 1414 };
                if proposed >= *cost.get(&(ni, nj)).unwrap_or(&i32::MAX) { continue; }
                if !clear(spot(i, j), spot(ni, nj)) { continue; }
                cost.insert((ni, nj), proposed);
                parent.insert((ni, nj), (i, j));
                pending.push(Reverse((proposed + estimate(ni, nj), ni, nj)));
            }
        }
        if let Some(&(closest_i, closest_j)) = closed.iter().min_by_key(|&&(i, j)|
            (goal.0 - i).pow(2) + (goal.1 - j).pow(2)) {
            let (min_i, max_i) = closed.iter().map(|&(i, _)| i).fold((i32::MAX, i32::MIN), |(lo, hi), value| (lo.min(value), hi.max(value)));
            let (min_j, max_j) = closed.iter().map(|&(_, j)| j).fold((i32::MAX, i32::MIN), |(lo, hi), value| (lo.min(value), hi.max(value)));
            println!("Gnome blocked building search from {start:?} toward {target:?}: reachable XY [{:?}]..[{:?}], nearest {:?}",
                spot(min_i, min_j), spot(max_i, max_j), spot(closest_i, closest_j));
        }
        (closed.len(), None)
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_temple_tablet_to_sword_collision_route() {
        use kq8_core::{collide::BallStack, connor_mover::CONNOR_BOX};
        let game = game_install();
        let world = World::open(&game, "temple1").unwrap();
        let mut log = Log::create("temple-tablet-to-sword-collision-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let balls = BallStack::from_box(CONNOR_BOX.0, CONNOR_BOX.1);
        let start = [70226.0, 59792.0, 6106.0];
        // The sword itself is not a walkable point; stop within click range.
        let target = [108976.0, 76292.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, start, target);
        println!("Temple tablet to sword: expanded {expanded} cells; turns {route:?}");
        assert!(route.is_some(), "no same-height building-only route; inspect reachable extent before testing another lane");
        let near = [105251.0, 76280.0, 5927.0];
        let (local_expanded, local_route) = gnome_building_route(
            &objects.buildings, &balls, near, [109001.0, 76280.0]
        );
        println!("Temple sword local approach: expanded {local_expanded} cells; turns {local_route:?}");
        let sword_save = [105834.0, 76295.0, 6050.0];
        for (label, target) in [
            ("Truth Door", [100000.0, 99808.0]),
            ("Temple 1 exit", [63128.0, 114512.0]),
        ] {
            let (expanded, route) = gnome_building_route(&objects.buildings, &balls, sword_save, target);
            println!("Temple Sword to {label}: expanded {expanded} cells; turns {route:?}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_temple2_script_sources() {
        let game = game_install();
        let needle = std::env::var("KQ8_TEMPLE_SCRIPT_NEEDLE").unwrap_or_else(|_| "LightKey".into());
        let needle = needle.to_ascii_lowercase();
        let path = game.volume_path("temple2", "kq").unwrap();
        let archive = kq8_data::VolArchive::open(&path).unwrap();
        for entry in archive.entries().iter().filter(|entry| {
            entry.name.to_ascii_lowercase().ends_with(".cs")
        }) {
            let data = archive.unpack(entry).unwrap();
            let script = String::from_utf8_lossy(&data.data);
            for (line_no, line) in script.lines().enumerate() {
                if line.to_ascii_lowercase().contains(&needle) {
                    println!("{}:{}: {}", entry.name, line_no + 1, line.trim());
                }
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_temple_sword_height_route() {
        use kq8_core::connor_mover::{Mover, Scene, State};
        use std::{cmp::Reverse, collections::{BinaryHeap, HashMap, HashSet}};
        type Cell = (i32, i32, i32);
        const STEP: f32 = 250.0;
        const LIMIT: usize = 30000;
        let game = game_install();
        let scenario = std::env::var("KQ8_TEMPLE_ROUTE").unwrap_or_default();
        let world_name = match scenario.split('_').next() {
            Some("temple2") => "temple2",
            Some("temple3") => "temple3",
            Some("temple4") => "temple4",
            _ => "temple1",
        };
        let world = World::open(&game, world_name).unwrap();
        let mut log = Log::create("temple-sword-height-route").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let scene = Scene::new(&ground.terrain, &objects.buildings, &[]);
        let mut height_range = 5000.0..=9000.0;
        let mut target_z = None;
        let (start, target, x_bounds, y_bounds, radius) = match scenario.as_str() {
            "temple2_leg" | "temple3_leg" | "temple4_leg" => {
                let spec = std::env::var("KQ8_TEMPLE_LEG").expect("start X Y Z, goal X Y Z, radius");
                let coords: Vec<f32> = spec.split_whitespace().map(|v| v.parse().unwrap()).collect();
                let [x,y,z,tx,ty,tz,r] = coords[..] else { panic!("expected seven numbers") };
                assert!(coords.iter().all(|c| c.is_finite()) && r > 0.0);
                // Reject the unrelated terrain below a raised interior floor.
                height_range = z.min(tz) - 1750.0..=z.max(tz) + 1750.0;
                target_z = Some(tz);
                ([x,y,z], [tx,ty], [x.min(tx)-30000.,x.max(tx)+30000.],
                    [y.min(ty)-30000.,y.max(ty)+30000.], r)
            }
            "temple2_to_armor" => ([102494.0, 80849.0, 6050.0], [99925.0, 103331.0],
                [75000.0, 120000.0], [70000.0, 119000.0], 1000.0),
            "temple2_to_elixir" => ([102494.0, 80849.0, 6050.0], [81101.0, 102042.0],
                [70000.0, 120000.0], [70000.0, 119000.0], 1000.0),
            "temple2_to_elixir_guard_avoid" => ([102494.0, 80849.0, 6050.0], [81101.0, 102042.0],
                [70000.0, 120000.0], [70000.0, 119000.0], 1000.0),
            "temple1_sword_to_elixir_north" => ([105833.0, 76295.0, 6050.0], [100000.0, 89563.0],
                [85000.0, 120000.0], [65000.0, 110000.0], 1000.0),
            "temple1_sword_to_elixir_far" => ([105833.0, 76295.0, 6050.0], [100000.0, 94330.0],
                [85000.0, 120000.0], [65000.0, 110000.0], 1000.0),
            "temple1_first_elixir_to_far" => ([100635.0, 88642.0, 6050.0], [100000.0, 94330.0],
                [85000.0, 115000.0], [82000.0, 105000.0], 1800.0),
            "temple1_two_elixirs_to_spearchucker5" | "temple1_two_elixirs_to_spearchucker5_guard_avoid" =>
                ([101483.0, 95434.0, 6050.0], [89269.0, 99817.0],
                [80000.0, 110000.0], [85000.0, 110000.0], 2500.0),
            "temple2_ramp_recover" => ([99226.0, 96245.0, 6481.0], [99925.0, 103331.0],
                [95000.0, 104000.0], [94000.0, 106000.0], 1000.0),
            "temple2_to_book" => ([102494.0, 80849.0, 6050.0], [122730.0, 70510.0],
                [95000.0, 130000.0], [63000.0, 90000.0], 800.0),
            "temple2_to_archon" => ([102494.0, 80849.0, 6050.0], [123145.0, 79200.0],
                [65000.0, 160000.0], [50000.0, 145000.0], 3000.0),
            "temple2_to_archon_safe" => ([102494.0, 80849.0, 6050.0], [123145.0, 79200.0],
                [65000.0, 160000.0], [50000.0, 145000.0], 3000.0),
            "west_to_north" => ([74043.0, 79088.0, 6050.0], [78201.0, 94446.0],
                [60000.0, 92000.0], [73000.0, 107000.0], 500.0),
            "north_to_exit" => ([77873.0, 94540.0, 6050.0], [64500.0, 112000.0],
                [55000.0, 92000.0], [87000.0, 125000.0], 1000.0),
            "exit_to_portal" => ([62290.0, 113100.0, 5538.0], [63009.0, 118364.0],
                [56000.0, 70000.0], [109000.0, 122000.0], 500.0),
            _ => ([105251.0, 76280.0, 5927.0], [106251.0, 76280.0],
                [95000.0, 114000.0], [68000.0, 84000.0], 200.0),
        };
        let spot = |i: i32, j: i32| [start[0] + i as f32 * STEP, start[1] + j as f32 * STEP];
        let key = |i: i32, j: i32, z: f32| (i, j, (z / 125.0).round() as i32);
        let priority = |i: i32, j: i32, cost: i32| {
            let [x, y] = spot(i, j);
            cost + (((x - target[0]).hypot(y - target[1]) / STEP) * 1000.0) as i32
        };
        let first = key(0, 0, start[2]);
        let mut pending = BinaryHeap::from([Reverse((priority(0, 0, 0), 0, first))]);
        let mut movers = HashMap::from([(first, Mover::new(start, true))]);
        let mut parents = HashMap::<Cell, Cell>::new();
        let mut closed = HashSet::new();
        let mut goal = None;
        while let Some(Reverse((_, cost, current))) = pending.pop() {
            if !closed.insert(current) { continue; }
            let mover = movers[&current].clone();
            let at = mover.position;
            if (at[0] - target[0]).hypot(at[1] - target[1]) <= radius && mover.on_ground
                && target_z.is_none_or(|z| (at[2] - z).abs() <= 750.) {
                goal = Some(current);
                break;
            }
            if closed.len() >= LIMIT { break; }
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (i, j) = (current.0 + di, current.1 + dj);
                let [x, y] = spot(i, j);
                if !(x_bounds[0]..=x_bounds[1]).contains(&x) || !(y_bounds[0]..=y_bounds[1]).contains(&y) { continue; }
                if scenario == "temple2_to_archon_safe"
                    && ((x - 96355.0).hypot(y - 92153.0) < 9000.0
                        || (x - 108611.0).hypot(y - 90738.0) < 3000.0)
                { continue; }
                // The terrain-only route tried to pass through the placed
                // Roomhench1's solid cylinder near the western supplies.
                if scenario == "temple2_to_elixir_guard_avoid"
                    && (x - 78844.0).hypot(y - 99146.0) < 1100.0
                { continue; }
                if scenario == "temple1_two_elixirs_to_spearchucker5_guard_avoid"
                    && [(92019.0, 92666.0), (91902.0, 91159.0)]
                        .iter().any(|&(gx, gy)| (x - gx).hypot(y - gy) < 1900.0)
                { continue; }
                let mut next = mover.clone();
                for _ in 0..3 {
                    next.update([di as f32 * STEP / 3.0, dj as f32 * STEP / 3.0, 0.0], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead { continue; }
                for _ in 0..20 {
                    if next.on_ground { break; }
                    next.update([0.0; 3], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead || !next.on_ground || !height_range.contains(&next.position[2])
                    || (next.position[0] - x).hypot(next.position[1] - y) > STEP * 0.4 { continue; }
                let neighbor = key(i, j, next.position[2]);
                if closed.contains(&neighbor) || movers.contains_key(&neighbor) { continue; }
                movers.insert(neighbor, next);
                parents.insert(neighbor, current);
                pending.push(Reverse((priority(i, j, cost + 1000), cost + 1000, neighbor)));
            }
        }
        let nearest = closed.iter().min_by(|&&a, &&b| {
            let distance = |cell: Cell| {
                let point = movers[&cell].position;
                (point[0] - target[0]).hypot(point[1] - target[1])
            };
            distance(a).total_cmp(&distance(b))
        }).map(|cell| movers[cell].position);
        println!("Temple height search ({target:?}): expanded {}, goal {}, nearest {nearest:?}", closed.len(), goal.is_some());
        if let Some(mut cell) = goal {
            let mut route = vec![movers[&cell].position];
            while let Some(&parent) = parents.get(&cell) {
                cell = parent;
                route.push(movers[&cell].position);
            }
            route.reverse();
            println!("Temple height route: {route:?}");
        }
    }

    /// Diagnostic only: use Connor's existing mover to include floor changes
    /// while searching. The result still needs an ordinary viewer replay.
    fn gnome_height_route(
        ground: &kq8_data::Terrain,
        buildings: &[kq8_core::collide::BuildingCollider],
        start: [f32; 3],
        target: [f32; 2],
        goal_height: f32,
        goal_radius: f32,
    ) -> (usize, Option<Vec<[f32; 3]>>) {
        use kq8_core::connor_mover::{Mover, Scene, State};
        use std::{cmp::Reverse, collections::{BinaryHeap, HashMap, HashSet}};
        type Cell = (i32, i32, i32);
        const STEP: f32 = 250.0;
        const LIMIT: usize = 30000;
        let spot = |i: i32, j: i32| [start[0] + i as f32 * STEP, start[1] + j as f32 * STEP];
        let x_bounds = (60000.0_f32.min(start[0].min(target[0]) - 10000.0),
            155000.0_f32.max(start[0].max(target[0]) + 10000.0));
        let y_bounds = (25000.0_f32.min(start[1].min(target[1]) - 10000.0),
            120000.0_f32.max(start[1].max(target[1]) + 10000.0));
        let key = |i: i32, j: i32, z: f32| (i, j, (z / STEP).round() as i32);
        let priority = |i: i32, j: i32, cost: i32| {
            let [x, y] = spot(i, j);
            cost + (((x - target[0]).hypot(y - target[1]) / STEP) * 1000.0) as i32
        };
        let scene = Scene::new(ground, buildings, &[]);
        let initial = Mover::new(start, true);
        let first = key(0, 0, start[2]);
        let mut pending = BinaryHeap::from([Reverse((priority(0, 0, 0), 0, first))]);
        let mut movers = HashMap::from([(first, initial)]);
        let mut parents = HashMap::<Cell, Cell>::new();
        let mut closed = HashSet::new();
        while let Some(Reverse((_, cost, current))) = pending.pop() {
            if !closed.insert(current) { continue; }
            let mover = movers[&current].clone();
            let at = mover.position;
            if (12000.0..=goal_height).contains(&at[2]) && at[1] >= 45000.0 && mover.on_ground
                && (at[0] - target[0]).hypot(at[1] - target[1]) <= goal_radius {
                let mut cells = vec![current];
                while let Some(&previous) = parents.get(cells.last().unwrap()) { cells.push(previous); }
                cells.reverse();
                return (closed.len(), Some(cells.into_iter().map(|cell| movers[&cell].position).collect()));
            }
            if closed.len() >= LIMIT { break; }
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (i, j) = (current.0 + di, current.1 + dj);
                let [x, y] = spot(i, j);
                if !(x_bounds.0..=x_bounds.1).contains(&x) || !(y_bounds.0..=y_bounds.1).contains(&y) { continue; }
                let mut next = mover.clone();
                for _ in 0..3 {
                    next.update([di as f32 * STEP / 3.0, dj as f32 * STEP / 3.0, 0.0], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead { continue; }
                for _ in 0..20 {
                    if next.on_ground { break; }
                    next.update([0.0; 3], &scene);
                    if next.state == State::Dead { break; }
                }
                if next.state == State::Dead || !next.on_ground || next.position[2] < 11500.0
                    || (next.position[0] - x).hypot(next.position[1] - y) > STEP * 0.4 { continue; }
                let neighbor = key(i, j, next.position[2]);
                if closed.contains(&neighbor) || movers.contains_key(&neighbor) { continue; }
                movers.insert(neighbor, next);
                parents.insert(neighbor, current);
                pending.push(Reverse((priority(i, j, cost + 1000), cost + 1000, neighbor)));
            }
        }
        let min_z = closed.iter().map(|cell| movers[cell].position[2]).fold(f32::INFINITY, f32::min);
        let mut nearest: Vec<_> = closed.iter().map(|cell| movers[cell].position).collect();
        nearest.sort_by(|a, b| (a[0] - target[0]).hypot(a[1] - target[1])
            .total_cmp(&(b[0] - target[0]).hypot(b[1] - target[1])));
        println!("Gnome height route closest to {target:?}: {:?}", nearest.iter().take(8).collect::<Vec<_>>());
        let mut north: Vec<_> = nearest.iter().copied().filter(|at| at[1] >= target[1] - 1000.0).collect();
        north.sort_by(|a, b| (a[0] - target[0]).abs().total_cmp(&(b[0] - target[0]).abs()));
        println!("Gnome height route north side closest in x to {target:?}: {:?}", north.iter().take(8).collect::<Vec<_>>());
        let (low, high) = closed.iter().fold(([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]), |(mut low, mut high), cell| {
            let at = movers[cell].position;
            for axis in 0..2 { low[axis] = low[axis].min(at[axis]); high[axis] = high[axis].max(at[axis]); }
            (low, high)
        });
        println!("Gnome height route bound: searched {} states, XY {low:?}..{high:?}, lowest supported z {min_z:.0}", closed.len());
        (closed.len(), None)
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_gnome_start_room_collision_directions() {
        use kq8_core::{collide::BallStack, connor_mover::CONNOR_BOX};
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-start-collision-directions").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let interior = objects.buildings.iter().find(|b| b.name.eq_ignore_ascii_case("gnome05")).unwrap();
        let balls = BallStack::from_box(CONNOR_BOX.0, CONNOR_BOX.1);
        let directions = [("N", 0.0, 1.0), ("NE", 0.7071, 0.7071), ("E", 1.0, 0.0),
            ("SE", 0.7071, -0.7071), ("S", 0.0, -1.0), ("SW", -0.7071, -0.7071),
            ("W", -1.0, 0.0), ("NW", -0.7071, 0.7071)];
        for (label, from) in [
            ("rock approach", [105425.3, 37580.1, 17475.0]),
            ("north doorway", [103272.0, 44365.0, 17475.0]),
            ("west wall", [102516.9, 47444.1, 17475.0]),
            ("north wall", [103692.6, 52671.0, 17475.0]),
        ] {
            let probes: Vec<_> = directions.iter().map(|(name, dx, dy)| {
                let to = [from[0] + 900.0 * dx, from[1] + 900.0 * dy, from[2]];
                match interior.sweep(&balls, from, to) {
                    Some(hit) => format!("{name}: hit at ({:.0},{:.0}) normal ({:.2},{:.2},{:.2})",
                        hit.position[0], hit.position[1], hit.normal[0], hit.normal[1], hit.normal[2]),
                    None => format!("{name}: clear"),
                }
            }).collect();
            println!("{label} ({:.0},{:.0}): {}", from[0], from[1], probes.join("; "));
        }
        let start = [105233.555, 36429.613, 17475.0];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings, start, [103355.0, 51576.0], 14000.0, f32::INFINITY);
        println!("Gnome arrival height-changing route: expanded {expanded} states; route length {:?}; sampled points {:?}",
            route.as_ref().map(Vec::len), route.as_ref().map(|path| path.iter().step_by(5).copied().collect::<Vec<_>>()));
        for (name, target) in [("first Rock", [108476.0, 38521.0]), ("first plate", [100768.0, 54307.0])] {
            let (expanded, route) = gnome_building_route(&objects.buildings, &balls, start, target);
            println!("{name}: expanded {expanded} cells; building-only floor-height route: {route:?}");
        }
        let hall = [100809.0, 61730.0, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, hall, [113327.0, 60324.0]);
        println!("first hallway Gnome: expanded {expanded} cells; building-only floor-height route: {route:?}");
        assert!(route.is_some(), "the installed building search lost its hallway path");
        let live_stop = [108485.4, 65473.6, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, live_stop, [112309.0, 65730.0]);
        println!("live hallway stop to north corridor: expanded {expanded} cells; building-only route: {route:?}");
        let npc_stop = [112804.4, 60750.9, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, npc_stop, [113327.0, 60324.0]);
        println!("live first Gnome stop to NPC: expanded {expanded} cells; building-only route: {route:?}");
        let talk_save = [113217.7, 62000.4, 17475.0];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings, talk_save, [103355.0, 51576.0], 14000.0, f32::INFINITY);
        println!("Gnome conversation height-changing route: expanded {expanded} states; route length {:?}; sampled points {:?}",
            route.as_ref().map(Vec::len), route.as_ref().map(|path| path.iter().step_by(5).copied().collect::<Vec<_>>()));
        let ramp_base = [93147.34, 49088.938, 14915.0];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings, ramp_base, [103355.0, 51576.0], 14000.0, f32::INFINITY);
        println!("Gnome ramp-base height-changing route: expanded {expanded} states; route length {:?}; sampled points {:?}",
            route.as_ref().map(Vec::len), route.as_ref().map(|path| path.iter().step_by(3).copied().collect::<Vec<_>>()));
        let lower_step = [97788.1, 49181.79, 13830.186];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings, lower_step, [103355.0, 51576.0], 12500.0, f32::INFINITY);
        println!("Gnome lower-step to lower floor route: expanded {expanded} states; route length {:?}; sampled points {:?}",
            route.as_ref().map(Vec::len), route.as_ref().map(|path| path.iter().step_by(3).copied().collect::<Vec<_>>()));
        let lower_floor = [103598.84, 48822.62, 12355.0];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings, lower_floor,
            [137311.0, 70325.0], 13000.0, 1800.0);
        println!("Gnome lower floor to third Rock route: expanded {expanded} states; route length {:?}; sampled points {:?}",
            route.as_ref().map(Vec::len), route.as_ref().map(|path| path.iter().step_by(5).copied().collect::<Vec<_>>()));
        let rock_approach = [141488.45, 66345.79, 12355.0];
        let (expanded, route) = gnome_height_route(&ground.terrain, &objects.buildings, rock_approach,
            [137311.0, 70325.0], 13000.0, 750.0);
        println!("Gnome final third Rock approach: expanded {expanded} states; route length {:?}; points {route:?}",
            route.as_ref().map(Vec::len));
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, talk_save, [114861.0, 60965.0]);
        println!("Gnome talk save to second Rock: expanded {expanded} cells; building-only route: {route:?}");
        for (name, [x, y, authored_z]) in [
            ("second Rock", [114861.0, 60965.0, 17460.0]),
            ("third Rock", [137311.0, 70325.0, 12350.0]),
            ("bridge east", [86402.0, 67074.0, 17475.0]),
            ("lower doorway", [85582.0, 83095.0, 13916.0]),
            ("iron lock", [78241.0, 99050.0, 17475.0]),
            ("bridge fall stop", [83775.0, 76479.0, 5187.0]),
        ] {
            let terrain = ground.terrain.floor_at(x, y).map(|sample| sample.height);
            println!("Gnome {name}: authored height {authored_z:.0}, terrain floor {terrain:?}, difference {:?}",
                terrain.map(|height| authored_z - height));
        }
        println!("Gnome talk to second Rock direct upper-height building hit: {:?}",
            gnome_segment_hit(&objects.buildings, &balls, talk_save, [114861.0, 60965.0, 17475.0]));
        for z in [12350.0, 5187.0] {
            let (expanded, route) = gnome_building_route(&objects.buildings, &balls,
                [talk_save[0], talk_save[1], z], [114861.0, 60965.0]);
            println!("Gnome hypothetical height {z:.0} from talk XY to second Rock XY: expanded {expanded} cells; building-only route: {route:?}");
        }
        for (name, target) in [
            ("third Rock west approach", [130000.0, 70000.0]),
            ("third Rock near approach", [135000.0, 70000.0]),
        ] {
            let (expanded, route) = gnome_building_route(&objects.buildings, &balls, talk_save, target);
            println!("Gnome talk to {name}: expanded {expanded} cells; upper-height building-only route: {route:?}");
        }
        for (name, from, target) in [
            ("arrival to east corridor", start, [125000.0, 45000.0]),
            ("arrival to door 7 west", start, [146000.0, 52754.0]),
            ("third Rock to door 7", [137311.0, 70325.0, 12375.0], [146000.0, 52754.0]),
            ("lower mushrooms 1 to 2", [103355.0, 51576.0, 12375.0], [121701.0, 55094.0]),
            ("lower mushrooms 2 to 3", [121701.0, 55094.0, 12375.0], [131562.0, 69088.0]),
            ("lower mushrooms 3 to Rock", [131562.0, 69088.0, 12375.0], [137311.0, 70325.0]),
        ] {
            let (expanded, route) = gnome_building_route(&objects.buildings, &balls, from, target);
            println!("Gnome {name} at height {:.0}: expanded {expanded} cells; building-only route: {route:?}", from[2]);
        }
        for (name, [x, y]) in [
            ("conversation east", [120000.0, 66000.0]),
            ("third Rock west", [125000.0, 70000.0]),
            ("third Rock midpoint", [130000.0, 70000.0]),
            ("third Rock near", [135000.0, 70000.0]),
            ("third Rock", [137311.0, 70325.0]),
            ("lower mushrooms 1", [103355.0, 51576.0]),
            ("lower mushrooms 2", [121701.0, 55094.0]),
            ("lower mushrooms 3", [131562.0, 69088.0]),
        ] {
            println!("Gnome {name} upper-floor vertical contact: {:?}",
                gnome_segment_hit(&objects.buildings, &balls, [x, y, 20000.0], [x, y, 0.0]));
            println!("Gnome {name} lower-floor vertical contact: {:?}",
                gnome_segment_hit(&objects.buildings, &balls, [x, y, 13500.0], [x, y, 0.0]));
        }
        for y in (42000..=62000).step_by(2000) {
            let row: Vec<_> = (100000..=112000).step_by(2000).map(|x| {
                let hit = gnome_segment_hit(&objects.buildings, &balls,
                    [x as f32, y as f32, 18000.0], [x as f32, y as f32, 0.0]);
                match hit {
                    Some((name, at)) => format!("{x}:{:.0}:{name}", at[2]),
                    None => format!("{x}:void"),
                }
            }).collect();
            println!("Gnome entry vertical section y={y}: {}", row.join(" "));
        }
        for y in (50000..=72000).step_by(2000) {
            let row: Vec<_> = (112000..=120000).step_by(2000).map(|x| {
                let hit = gnome_segment_hit(&objects.buildings, &balls,
                    [x as f32, y as f32, 18000.0], [x as f32, y as f32, 0.0]);
                match hit {
                    Some((name, at)) => format!("{x}:{:.0}:{name}", at[2]),
                    None => format!("{x}:void"),
                }
            }).collect();
            println!("Gnome east vertical section y={y}: {}", row.join(" "));
        }
        for y in (44000..=52000).step_by(2000) {
            let row: Vec<_> = (100000..=108000).step_by(2000).map(|x| {
                let hit = gnome_segment_hit(&objects.buildings, &balls,
                    [x as f32, y as f32, 13500.0], [x as f32, y as f32, 0.0]);
                match hit {
                    Some((name, at)) => format!("{x}:{:.0}:{name}", at[2]),
                    None => format!("{x}:void"),
                }
            }).collect();
            println!("Gnome entry lower section y={y}: {}", row.join(" "));
        }
        for y in [63000.0, 65000.0, 67440.0, 69000.0] {
            println!("Gnome east edge from live stop to x116000 y{y:.0}: {:?}",
                gnome_segment_hit(&objects.buildings, &balls,
                    [114893.0, 67440.0, 17475.0], [116000.0, y, 17475.0]));
        }
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, talk_save, [86303.0, 66502.0]);
        println!("Gnome talk save to bridge east plate: expanded {expanded} cells; building-only route: {route:?}");
        assert!(route.is_some(), "the installed building search lost the east-plate route");
        let bridge_east = [86402.3, 67073.8, 17475.0];
        for (name, target) in [("center plate", [83806.0, 64502.0]), ("west rotation plate", [81690.0, 66502.0])] {
            let (expanded, route) = gnome_building_route(&objects.buildings, &balls, bridge_east, target);
            println!("bridge east to {name}: expanded {expanded} cells; building-only route: {route:?}");
        }
        let center_plate_save = [84399.1, 64216.0, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, center_plate_save, [70000.0, 60556.0]);
        println!("center plate to door02 east approach: expanded {expanded} cells; building-only route: {route:?}");
        let door02_west = [64680.5, 60579.0, 17475.0];
        let (expanded, route) = gnome_building_route(&objects.buildings, &balls, door02_west, [40000.0, 101535.0]);
        println!("door02 west to Sage-room door approach: expanded {expanded} cells; building-only route: {route:?}");
        for (name, start) in [("bridge east", bridge_east), ("door02 west", door02_west)] {
            let (expanded, route) = gnome_building_route(&objects.buildings, &balls, start, [78241.0, 96000.0]);
            println!("{name} to ironlock south approach: expanded {expanded} cells; building-only route: {route:?}");
        }
        for (name, _, bytes) in world.entries_ending(".cs") {
            let Ok(bytes) = bytes else { continue };
            for (index, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                if line.to_ascii_lowercase().contains("gnome::lock::locked") {
                    println!("Gnome lock script {name}:{}: {}", index + 1, line.trim());
                }
            }
        }
        for (label, from, to) in [
            ("planned turn to next", [108559.0, 65480.0, 17475.0], [112309.0, 65730.0, 17475.0]),
            ("live early turn to next", [108485.4, 65473.6, 17475.0], [112309.0, 65730.0, 17475.0]),
            ("live early turn to planned turn", [108485.4, 65473.6, 17475.0], [108559.0, 65480.0, 17475.0]),
            ("last free step to planned turn", [108406.1, 65349.1, 17475.0], [108559.0, 65480.0, 17475.0]),
            ("north corridor turn to NPC", [112608.0, 65707.0, 17475.0], [113309.0, 60230.0, 17475.0]),
            ("live first Gnome stop to NPC", [112804.4, 60750.9, 17475.0], [113327.0, 60324.0, 17475.0]),
        ] {
            let (low, high) = balls.reach(from, to);
            let hits: Vec<_> = objects.buildings.iter().filter(|building| building.overlaps(low, high))
                .filter_map(|building| building.sweep(&balls, from, to)
                    .map(|hit| format!("{} at ({:.1},{:.1}) normal ({:.2},{:.2},{:.2})",
                        building.name, hit.position[0], hit.position[1],
                        hit.normal[0], hit.normal[1], hit.normal[2])))
                .collect();
            println!("{label}: {}", if hits.is_empty() { "clear".to_owned() } else { hits.join("; ") });
            println!("{label} sampled: {:?}", gnome_segment_hit(&objects.buildings, &balls, from, to));
        }
        for (label, from, to) in [
            ("ramp top direct", [93453.07, 58983.73, 17800.0], [93215.0, 58343.0, 17800.0]),
            ("ramp top west first", [93453.07, 58983.73, 17800.0], [93215.0, 58983.73, 17800.0]),
            ("ramp top south after west", [93215.0, 58983.73, 17800.0], [93215.0, 58343.0, 17800.0]),
            ("ramp blocked point west", [93385.0, 58888.0, 17836.0], [93215.0, 58888.0, 17836.0]),
            ("ramp base east", [93147.34, 49088.938, 15240.0], [93965.0, 49093.0, 15240.0]),
            ("ramp east blocked point", [93379.0, 49270.0, 15240.0], [93965.0, 49093.0, 15240.0]),
        ] {
            println!("Gnome {label}: {:?}", gnome_segment_hit(&objects.buildings, &balls, from, to));
        }
        for (name, [x, y]) in [
            ("ramp top", [93453.0, 58984.0]),
            ("ramp west turn", [93215.0, 58984.0]),
            ("ramp slope entry", [93215.0, 58343.0]),
            ("ramp blocked point", [93385.0, 58888.0]),
        ] {
            println!("Gnome {name} downward contact: {:?}",
                gnome_segment_hit(&objects.buildings, &balls, [x, y, 18000.0], [x, y, 14000.0]));
        }
        for x in [105250.0, 105350.0, 105450.0, 105550.0, 105650.0, 105712.0] {
            println!("Gnome lower corridor north at x{x:.0}: {:?}",
                gnome_segment_hit(&objects.buildings, &balls,
                    [x, 48805.0, 12680.0], [x, 53322.0, 12680.0]));
        }
        for (name, from, to) in [
            ("third corridor direct west", [122272.0, 49116.0, 12680.0], [121850.0, 49116.0, 12680.0]),
            ("third corridor direct north", [122272.0, 49116.0, 12680.0], [122272.0, 53322.0, 12680.0]),
            ("third corridor south setup", [122272.0, 49116.0, 12680.0], [122272.0, 48800.0, 12680.0]),
            ("third corridor west after south", [122272.0, 48800.0, 12680.0], [121850.0, 48800.0, 12680.0]),
            ("third corridor north at center", [122099.0, 49116.0, 12680.0], [122099.0, 53322.0, 12680.0]),
            ("third corridor north west", [121971.0, 49161.0, 12680.0], [121971.0, 53322.0, 12680.0]),
        ] {
            println!("Gnome {name}: {:?}", gnome_segment_hit(&objects.buildings, &balls, from, to));
        }
        for x in [135006.0, 135200.0, 135394.0, 135600.0] {
            println!("Gnome third Rock north at x{x:.0}: {:?}",
                gnome_segment_hit(&objects.buildings, &balls,
                    [x, 50953.0, 12680.0], [x, 60289.0, 12680.0]));
        }
        println!("Gnome third Rock west setup: {:?}", gnome_segment_hit(&objects.buildings, &balls,
            [135394.0, 50953.0, 12680.0], [135006.0, 50953.0, 12680.0]));
        for x in [141006.0, 141250.0, 141547.0, 141750.0] {
            println!("Gnome final north at x{x:.0}: {:?}",
                gnome_segment_hit(&objects.buildings, &balls,
                    [x, 60218.0, 12680.0], [x, 68039.0, 12680.0]));
        }
        println!("Gnome final west setup: {:?}", gnome_segment_hit(&objects.buildings, &balls,
            [141547.0, 60218.0, 12680.0], [141006.0, 60218.0, 12680.0]));
        println!("Gnome uphill mid-ramp west: {:?}", gnome_segment_hit(&objects.buildings, &balls,
            [93442.0, 53704.0, 16396.0], [93050.0, 53704.0, 16396.0]));
        for x in [93050.0, 93100.0, 93150.0, 93215.0, 93250.0, 93300.0, 93442.0] {
            println!("Gnome uphill mid-ramp north at x{x:.0}: {:?}",
                gnome_segment_hit(&objects.buildings, &balls,
                    [x, 53704.0, 16396.0], [x, 58343.0, 17800.0]));
        }
        assert!(gnome_segment_hit(&objects.buildings, &balls,
            [108485.4, 65473.6, 17475.0], [112309.0, 65730.0, 17475.0]).is_some(),
            "the early turn must show the live wall contact");
        assert!(gnome_segment_hit(&objects.buildings, &balls,
            [104809.0, 61480.0, 17475.0], [108559.0, 65730.0, 17475.0]).is_none(),
            "the sampled north-opening segment must stay clear");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_bossprig_corpse_uses_authored_skin_source() {
        let game = game_install();
        let world = World::open(&game, "Daventry").unwrap();
        let (_, shape, _) = model_shape(&game, &world, "spdeath.kqs").unwrap();
        let names: Vec<_> = shape.materials.as_ref().unwrap().materials.iter()
            .filter(|m| m.kind() == MaterialKind::Texture)
            .map(|m| m.texture.to_ascii_lowercase()).collect();
        assert!(names.iter().any(|name| name == "test2.bmp"), "spdeath.kqs texture names: {names:?}");
        assert!(world.load("test3.bmp").is_some(), "authored replacement is absent");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_elemental_projectiles_name_their_effect_files() {
        let game = game_install();
        let world = World::open(&game, "DeadCity").unwrap();
        for (file, expected) in [
            ("Prfarrow.kq", Some("firebits.kq")),
            ("PRicycle.kq", Some("icebits.kq")),
            ("Prscbolt.kq", None),
        ] {
            let (_, bytes) = world.load(file).and_then(Result::ok).unwrap();
            let keys = kq8_data::kq_text::parse(&bytes)
                .iter()
                .find_map(kq8_data::characters::ProjectileKeys::from_section)
                .unwrap();
            assert_eq!(keys.emitter.as_deref(), expected, "{file}");
        }
    }

    #[test]
    #[ignore = "requires the original GOG installation"]
    fn original_world_patches_override_archives() {
        let game = game_install();
        let mut checked = 0;
        let mut differences = Vec::new();
        let mut failures = Vec::new();
        for region in ["Barren", "DeadCity", "IceWorld", "temple4"] {
            let world = World::open(&game, region).unwrap();
            let folder = game.find(&format!("{region}/patch")).unwrap();
            let entries: Vec<_> = world.entries_ending(".cs").into_iter()
                .chain(world.entries_ending(".kq")).collect();
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if !path.is_file() { continue; }
                let name = path.file_name().unwrap().to_str().unwrap();
                let wanted = std::fs::read(&path).unwrap();
                checked += 1;
                let old = world.vols.iter().find_map(|(_, a)| a.find(name).map(|e| a.unpack(e).unwrap().data));
                if old.as_deref() != Some(wanted.as_slice()) {
                    differences.push(format!("{region}/{name}"));
                }
                match world.load(&name.to_ascii_lowercase()) {
                    Some(Ok((label, bytes))) if label.contains("/patch/") && bytes == wanted => {},
                    other => failures.push(format!("{region}/{name}: named lookup selected {}", other.as_ref().and_then(|r|r.as_ref().ok()).map_or("missing/error", |(label,_)|label.as_str()))),
                }
                let matches: Vec<_> = entries.iter().filter(|(n, _, _)| n.eq_ignore_ascii_case(name)).collect();
                if matches.len() != 1 || !matches[0].1.contains("/patch/")
                    || matches[0].2.as_ref().ok() != Some(&wanted) {
                    failures.push(format!("{region}/{name}: enumeration did not select the patch once"));
                }
            }
            assert!(world.load("newworld.cs").unwrap().unwrap().0.starts_with("vol:"), "archive fallback in {region}");
        }
        println!("checked {checked} installed patches; archive differences: {differences:?}");
        assert_eq!(checked, 22);
        assert!(failures.is_empty(), "{}", failures.join("\n"));

        // The installed return script rearms all four outward portals.
        let world = World::open(&game, "DeadCity").unwrap();
        let scripts = world.entries_ending(".cs").into_iter()
            .map(|(name, _, bytes)| (name, bytes.unwrap())).collect::<Vec<_>>();
        let mut vars = kq8_data::world_script::Vars::default();
        for name in ["TwoOn", "ThreeOn", "FourOn", "FiveOn"] {
            vars.set(&format!("DeadCity::Portal::{name}"), "false".into());
        }
        let mut active = kq8_core::active::Active::new(vars, vec![], vec![], ["Connor".into(), "portrap6".into()], scripts);
        assert!(active.run_script("portrap6.cs", &["portrap6".into(), "Cue".into(), "5".into(), "0".into()]));
        for name in ["TwoOn", "ThreeOn", "FourOn", "FiveOn"] {
            assert_eq!(active.scripts.vars.get(&format!("DeadCity::Portal::{name}")), Some("true"), "{name}");
        }
    }

    #[test]
    #[ignore = "requires the original GOG installation"]
    fn original_first_person_banks_load_authored_models_and_attacks() {
        let game = game_install();
        let world = World::open(&game, "Daventry").unwrap();
        let file = kq8_data::kq_text::parse(&std::fs::read(game.find("GAME/Kq/Connor.kq").unwrap()).unwrap());
        let view = kq8_data::characters::ConnorAnimLists::from_file(&file, &file[0], true);
        let mut log = Log::create("first-person-models").unwrap();
        let palette = load_palette(&world, Some("Daventry.ppl"), &game, &mut log).unwrap();
        let unarmed = view.stowed.as_deref().unwrap();
        let axe = kq8_data::characters::ConnorAnimLists::equipped(&view.hand, "SmallAx").unwrap();
        let bow = kq8_data::characters::ConnorAnimLists::equipped(&view.ranged, "SmCrossBow").unwrap();
        for name in [unarmed, axe, bow] {
            let sections = read_set(&game, &world, name);
            let mut movements = Vec::new();
            let mut animations = Vec::new();
            connor_set(&game, &world, &palette, &mut log, &sections, &sections[0].name,
                Some(name), true, &mut movements, &mut animations, &mut BTreeMap::new()).unwrap();
            assert_eq!(movements.len(), sections[0].number("nMovement").unwrap().unwrap() as usize);
            for action in ["stop", "attack"] {
                let qualified = kq8_core::connor::special_movement_name(name, action);
                let movement = movements.iter().find(|m| m.name.eq_ignore_ascii_case(&qualified)).unwrap();
                if name == bow && action == "attack" {
                    let cues: Vec<_> = movement.cues.iter().filter(|(_, cue)| cue.trim().eq_ignore_ascii_case("do")).collect();
                    assert_eq!(cues.len(), 1);
                    assert!((cues[0].0 - 0.272727).abs() < 0.00001);
                }
                assert!(animations[movement.animation].frame_count > 0);
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_dead_city_interior_bow_skeletons_keep_their_height() {
        let game = game_install();
        let world = World::open(&game, "DeadCity").unwrap();
        let mut log = Log::create("deadcity-startup-gravity-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let gravity = |name: &str| objects.animated.iter().find(|actor|
            objects.placed[actor.placed].0.name.eq_ignore_ascii_case(name))
            .and_then(|actor| actor.character.as_ref()).map(|character| character.keys.gravity);
        for name in ["BowGuys1", "BowGuys2", "BowGuys3"] {
            assert_eq!(gravity(name), Some(false), "{name} ignored newWorld.cs");
        }
        assert_eq!(gravity("BowGuys10"), Some(true), "unmodified bow skeleton lost its gravity");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_world_shadow_defaults_and_rope_script_switches() {
        let game = game_install();
        for (name, expected) in [("Daventry", true), ("CastleD", false), ("DeadCity", true),
            ("Swamp", true), ("Gnome", false), ("Barren", true), ("IceWorld", true),
            ("Snowexit", true), ("temple1", false), ("temple2", false), ("temple3", false), ("temple4", false)] {
            let world = World::open(&game, name).unwrap();
            assert_eq!(load_shadow_switch(&world, Default::default(), !expected), expected, "{name} Load branch");
        }
        for (name, allowed) in [("DeadCity", true), ("Gnome", false)] {
            let world = World::open(&game, name).unwrap();
            let mut log = Log::create("shadow-script-assets-test").unwrap();
            let ground = load_ground(&game, &world, &mut log).unwrap();
            let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
            assert_eq!(objects.shadows_allowed, allowed, "{name} ignored its startup shadow switch");
            if name == "DeadCity" {
                let mut active = kq8_core::active::Active::new(objects.vars.clone(), vec![], vec![], ["Connor".into()], objects.scripts.clone());
                for (file, expected) in [("ropetp1b.cs", false), ("ropetp1a.cs", true)] {
                    assert!(active.run_script(file, &["ropeTrap".into(), "On".into()]));
                    assert_eq!(active.world.shadows_allowed, expected, "{file}");
                }
            }
        }
    }

    fn world_player(actor: &mut AnimatedAssets, models: &[Animation], name: &str, at: kq8_core::collide::Placement) -> kq8_core::named_anim::NamedAnimPlayer {
        use crate::actor_recipes::{animated_player, movements, AnimationMotion};
        let ranges = actor.append_alternate_lists();
        let movements = movements(&actor.movements, |i| AnimationMotion {
            duration: models[i].duration, steps: &models[i].frame_transforms,
            first_in_file: models[i].first_in_file, parts: &models[i].frame_parts,
        });
        let mut rng = kq8_core::emitter::Rng::new(0x0A11_3C00_5EED_0001);
        animated_player(name, at, actor, movements, ranges, &mut rng).player
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_temple2_pushed_book_enters_its_trigger_and_starts_the_hall_sequence() {
        use kq8_core::{active::{Active, Request, Template, TemplateKind},
            collide::Placement, connor_mover::{MoverWorld, Scene}};
        let game = game_install();
        let world = World::open(&game, "Temple2").unwrap();
        let mut log = Log::create("temple2-book-trigger-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let mut objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let book = objects.objects.iter().find(|o| o.name.eq_ignore_ascii_case("pushbook")).unwrap().clone();
        let trap = objects.traps.iter().find(|t| t.settings.name.eq_ignore_ascii_case("booktrap")).unwrap().clone();
        assert!(book.kind.ball_stack && book.kind.collision_type & trap.settings.mask != 0);
        let t = objects.templates.iter().find(|t| t.file.eq_ignore_ascii_case("pushbk2.kq")).unwrap();
        let p = objects.placed[t.placed].0.clone();
        let actor = objects.animated.iter_mut().find(|a| a.placed == t.placed).unwrap();
        let placement = Placement { position: p.position, rotation: kq8_data::objects::rotation(p.angles) };
        let player = world_player(actor, &objects.object_animations, &t.name, placement);
        let template = Template { name: t.name.clone(), script: t.script.clone(), placement,
            kind: TemplateKind::Anim(Box::new(player), None), dithered: p.dithered,
            class: p.class.clone().unwrap() };
        let mut active = Active::new(objects.vars, vec![], vec![], objects.known, objects.scripts);
        active.world.set_templates([("pushbk2.kq".into(), template)]);
        active.world.clickables = objects.clickables;
        active.world.prop_placements = objects.prop_placements;
        active.world.script_shapes = objects.script_shapes.iter().map(|(n, (_, m))| (n.clone(), m.clone())).collect();
        let target = trap.settings.position;
        active.add_traps([trap]);
        // Focused collision/script integration, not a campaign route: use
        // the installed book/ground with other obstacles omitted and one
        // physical push to the trigger. No original file is changed.
        let delta = [target[0] - book.placement.position[0], target[1] - book.placement.position[1], 0.];
        let colliders = [book.clone()];
        let scene = Scene::new(&ground.terrain, &[], &colliders);
        let (accepted, why) = scene.push_object(&book.name, delta);
        assert_eq!(accepted, delta, "{why}");
        let moved = scene.moved.take();
        assert_eq!(moved.len(), 1);
        let calls = active.prop_moved(&book, &moved[0]);
        assert_eq!(calls, ["booktrap On pushbook"]);
        assert_eq!(active.world.traps[0].settings.mask, 0);
        assert!(active.world.is_deleted("pushbook"));
        assert!(active.world.requests.iter().any(|r| matches!(r, Request::HandsOff { on: true, .. })));
        assert!(active.world.requests.iter().any(|r| matches!(r, Request::CameraFollow { connor: false, .. })));
        assert!(active.world.requests.iter().any(|r| matches!(r, Request::Spawn { name, file, .. }
            if name.eq_ignore_ascii_case("pushbk2") && file.eq_ignore_ascii_case("pushbk2.kq"))));
        let connor = &objects.connor.as_ref().expect("Temple 2 Connor").1;
        for name in ["hallight.anm/one", "hallight.anm/stop", "hallight.anm/three"] {
            assert!(connor.movements.iter().any(|m| m.name.eq_ignore_ascii_case(name)), "missing {name}");
        }
        assert!(active.world.requests.iter().any(|r| matches!(r, Request::ConnorSpecial { items, .. }
            if items == "AnimList=hallight.anm,AnimListOn,one,stop")));
        assert!(active.world.anims.iter().any(|a| a.player.name.eq_ignore_ascii_case("pushbk2") && !a.gone));
        let trace = active.world.trap_log.join("\n");
        assert!(!trace.contains("can't find 'booktrap'") && !trace.contains("no template"), "{trace}");
        log.detail(trace);
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_gnome_boulder_script_leaves_its_disabled_trigger_before_returning() {
        use kq8_core::{active::{Active, Request}, connor_mover::{MoverWorld, Scene}};
        let game = game_install();
        let world = World::open(&game, "Gnome").unwrap();
        let mut log = Log::create("gnome-boulder-placement-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let boulder = objects.objects.iter().find(|o| o.name.eq_ignore_ascii_case("boulder")).unwrap().clone();
        let trap = objects.traps.iter().find(|t| t.settings.name.eq_ignore_ascii_case("bouldtrp")).unwrap().clone();
        println!("Gnome boulder first trap: position {:?}, bounds {:?}..{:?}; boulder {:?}, shape {:?}..{:?}",
            trap.settings.position, trap.settings.min, trap.settings.max, boulder.placement.position,
            boulder.min, boulder.max);
        let trap_name = trap.settings.name.clone();
        assert!(boulder.kind.ball_stack && boulder.kind.collision_type & trap.settings.mask != 0);
        let target = trap.settings.position;
        let mut active = Active::new(objects.vars, vec![], objects.clickables, objects.known, objects.scripts);
        active.world.prop_placements = objects.prop_placements;
        active.register_prop_colliders(objects.objects);
        active.add_traps([trap]);
        assert_eq!(active.scripts.vars.get("Gnome::Boulder::Dropped"), Some("0"));

        // Installed geometry and script, isolated from the rest of the level:
        // an accepted physical push enters the real trigger. The On script
        // clears its mask, then instantly moves the boulder out of its box.
        // No forced trap call, synthetic script or original-file edit is used.
        let delta = [target[0] - boulder.placement.position[0], target[1] - boulder.placement.position[1], 0.];
        let colliders = [boulder.clone()];
        let scene = Scene::new(&ground.terrain, &[], &colliders);
        let (accepted, why) = scene.push_object(&boulder.name, delta);
        assert_eq!(accepted, delta, "{why}");
        let moved = scene.moved.take();
        assert_eq!(moved.len(), 1);
        assert_eq!(active.prop_moved(&boulder, &moved[0]), [format!("{trap_name} On boulder")]);

        assert_eq!(active.world.updates, 0, "the move and departure finish in the originating update");
        assert_eq!(active.scripts.vars.get("Gnome::Boulder::Dropped"), Some("1"));
        assert_eq!(active.world.traps[0].settings.mask, 0);
        assert!(active.world.traps[0].inside.is_empty(), "disabled mask must not suppress the occupied trap's stay check");
        assert_eq!(active.world.place_of("boulder").unwrap().position, [104000., 93250., 20700.]);
        assert_eq!(active.world.prop_placements["boulder"].unwrap().position, [104000., 93250., 20700.]);
        assert!(active.world.requests.iter().any(|r| matches!(r, Request::HandsOff { on: true, .. })));
        assert!(active.world.requests.iter().any(|r| matches!(r, Request::CameraFollow { connor: false, .. })));
        let moves: Vec<_> = active.world.requests.iter().filter_map(|r| match r {
            Request::Move { who, position, .. } => Some((who.as_str(), *position)), _ => None,
        }).collect();
        assert_eq!(moves, [("boulder", [104000., 93250., 20700.]),
            ("KQCamera", [104250., 93620., 18750.]), ("Connor", [102850., 91750., 20700.])]);
        let mut queued = active.world.queue.clone();
        let first = queued.take_due(0.1).unwrap();
        let second = queued.take_due(3.).unwrap();
        assert_eq!((first.target.as_str(), first.kind.as_str(), first.data.as_slice()),
            (trap_name.as_str(), "KQCueEvent", ["1".to_string(), "0".to_string()].as_slice()));
        assert_eq!((second.target.as_str(), second.kind.as_str(), second.data.as_slice()),
            (trap_name.as_str(), "KQCueEvent", ["2".to_string(), "0".to_string()].as_slice()));
        assert!(queued.is_empty());
        let trace = active.world.trap_log.join("\n");
        let on = trace.find(&format!("trap {trap_name}: On boulder")).unwrap();
        let off = trace.find(&format!("trap {trap_name}: Off boulder")).unwrap();
        assert!(on < off && trace.contains("stay test right after a script's move"), "{trace}");
        log.detail(trace);

        // Use the same prop-position input as saved-world loading, including
        // serialization and a fresh original-data load. This checks the moved
        // boulder's model and collision position, not the later fall cutscene.
        let kept_props: BTreeMap<String, kq8_core::collide::Placement> = active.world.prop_placements.iter()
            .filter_map(|(name, place)| place.map(|p| (name.clone(), p))).collect();
        let bytes = serde_json::to_vec(&kept_props).unwrap();
        let saved_props = serde_json::from_slice(&bytes).unwrap();
        let arrival = Arrival { no_name_from: 0, items: None, third_person_lists: None, exit_movement: None,
            kept_vars: active.scripts.vars.iter().filter(|(name, _)| name.starts_with("Gnome::"))
                .map(|(name, value)| (name.to_string(), value.to_string())).collect(),
            gone: Default::default(), corpse_shapes: vec![], corpse_skins: vec![], came_in: vec![], object_copies: vec![],
            states: Default::default(), prop_placements: saved_props, kept_maps: Default::default() };
        let restored = load_objects(&game, &world, &ground.terrain, &mut log, Some(arrival), None);
        let expected = active.world.place_of("boulder").unwrap();
        let restored_collider = restored.objects.iter().find(|o| o.name.eq_ignore_ascii_case("boulder")).unwrap();
        assert_eq!(restored_collider.placement, expected);
        assert_eq!((restored_collider.min, restored_collider.max), (boulder.min, boulder.max));
        assert_eq!(restored.prop_placements["boulder"], Some(expected));
        let restored_model = restored.placed.iter().find(|(p, _, unused)| !unused && p.name.eq_ignore_ascii_case("boulder")).unwrap();
        assert_eq!(restored_model.0.position, expected.position);
        // Preserve the installed object's clickability. This KQBoulder has
        // no click target; loading a saved position must not invent one.
        let restored_click = restored.clickables.iter().find(|c| c.name.eq_ignore_ascii_case("boulder"));
        let original_click = active.world.clickables.iter().find(|c| c.name.eq_ignore_ascii_case("boulder"));
        assert_eq!(restored_click.map(|c| c.placement), original_click.map(|c| c.placement));
        assert_eq!(restored.vars.get("Gnome::Boulder::Dropped"), Some("1"));
        log.detail(format!("serialized Gnome boulder restored in model and collider at {:?}; click target presence unchanged", expected.position));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn dead_city_scripted_monster_models_are_prepared_before_play() {
        let game = game_install();
        let world = World::open(&game, "DeadCity").unwrap();
        let mut log = Log::create("deadcity-add-assets-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let prepared: std::collections::BTreeSet<_> = objects.animated.iter()
            .filter(|a| a.character.is_some())
            .map(|a| objects.placed[a.placed].0.name.to_ascii_lowercase())
            .collect();
        // Five type files already have a live monster-list instance. Snake
        // has only a script-created instance, so its unplaced file must be
        // kept as the missing movement/model recipe.
        for name in ["rat1", "rat5", "snake", "spirit1", "skeleton4", "skeleton2"] {
            assert!(prepared.contains(name), "{name} not prepared: {prepared:?}");
        }
        let snake = objects.animated.iter().find(|a| objects.placed[a.placed].0.name.eq_ignore_ascii_case("Snake")).unwrap();
        assert!(objects.placed[snake.placed].2, "Snake must be an unplaced recipe before its add command");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_scales_cue_drains_only_the_five_blood_river_rectangles() {
        use kq8_core::active::Active;
        use kq8_data::terrain::Level;
        let game = game_install();
        let world = World::open(&game, "DeadCity").unwrap();
        let mut log = Log::create("scales-height-test").unwrap();
        let mut t = load_ground(&game, &world, &mut log).unwrap().terrain;
        let before = t.clone();
        let (_, script) = world.load("scale.cs").unwrap().unwrap();
        let mut active = Active::new(Default::default(), vec![], vec![], ["scale".into(), "Connor".into()], [("scale.cs".into(), script)]);
        assert!(active.run_script("scale.cs", &["scale".into(), "Cue".into(), "1".into(), "0".into()]));
        active.update();
        let matches = &active.world.terrain_changes.heights;
        assert_eq!(matches.len(), 5);
        assert!(matches.iter().all(|m| m.elapsed == 1 && m.frames == 1));
        assert!(t.apply_height_matches(matches));
        let mut changed = 0;
        let size = t.settings.square_size() as i32;
        for j in 0..t.heights.height {
            for i in 0..t.heights.width {
                let inside = matches.iter().any(|m| {
                    let [a,b,c,d] = m.rect.map(|v| v / size);
                    (a..c).contains(&(i as i32)) && (b..d).contains(&(j as i32))
                });
                let expected = before.point_height_on(if inside { Level::Floor } else { Level::Surface }, i, j);
                assert_eq!(t.point_height(i, j), expected, "grid vertex {i},{j}");
                changed += usize::from(t.point_height(i, j) != before.point_height(i, j));
            }
        }
        assert!(changed > 0);
        let mut restored = before;
        let record = serde_json::to_vec(&active.world.terrain_changes).unwrap();
        let kept: kq8_core::ground_anim::GroundChanges = serde_json::from_slice(&record).unwrap();
        assert!(restored.apply_height_matches(&kept.heights));
        for j in 0..t.heights.height {
            for i in 0..t.heights.width { assert_eq!(t.point_height(i,j), restored.point_height(i,j)); }
        }
        println!("Dead City: {changed} original surface vertices reached their floor");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn dead_city_tower_melee_stagger_falls_and_releases_the_chain_mail() {
        use kq8_core::{
            active::{Active, AnimObject}, collide::{BallStack, Placement}, stats::{ConnorStats, Stats},
        };
        let game = game_install();
        let world = World::open(&game, "DeadCity").unwrap();
        let mut log = Log::create("deadcity-tower-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let mut objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let actor = objects.animated.iter_mut().find(|a| objects.placed[a.placed].0.name == "Skeltowr").expect("animated tower actor");
        let (p, _, unused) = &objects.placed[actor.placed];
        assert!(!unused);
        let keys = actor.character.as_ref().unwrap().keys.tower.unwrap();
        assert_eq!((keys.real_alarm, keys.stun_pause, keys.react_pause), (5000., 1.5, 1.2));
        assert_eq!(actor.movements.len(), 11);
        let origin = Placement { position: p.position, rotation: kq8_data::objects::rotation(p.angles) };
        let mut player = world_player(actor, &objects.object_animations, &p.name, origin);
        let assets = actor.character.as_ref().unwrap();
        let bounds = crate::draw_distance::ShapeBalls::new(objects.game_bounds.clone(), std::iter::empty());
        let mut character = crate::actor_recipes::character(p, assets, &player, bounds.character_box(&p.name, assets.box_type.as_deref()));
        character.set_state(&mut player, "Wait", &[], 0.);
        player.start("stop");
        let tower = objects.buildings.iter().find(|b| b.name.eq_ignore_ascii_case("Tower2")).unwrap();
        let point = BallStack { radius: 0., heights: vec![0.] };
        let supported = |s: [f32; 3]| tower.sweep(&point, s, [s[0], s[1], s[2] - 1000.]).is_some();
        // Find the actual platform edge along the placed actor's backwards
        // direction. Connor's normal combat cue lands while its feet still
        // have support and the 400-unit reactback probe has none.
        let edge = (0..100).map(|step| Placement { position: origin.to_world([0., step as f32 * 50., 0.]), ..origin })
            .find(|p| supported(p.position) && !supported(p.to_world([0., 400., 0.]))).expect("back edge on Tower2's real collider");
        player.base = edge;
        // The production recipe includes the physical mover; move the test
        // placement and mover together when arranging the platform-edge case.
        if let Some(mover) = character.mover.as_mut() { mover.position = edge.position; }
        let mut active = Active::new(objects.vars, vec![], vec![], objects.known, objects.scripts);
        active.world.talk = crate::talk_view::load_talk(&game, "DeadCity", &mut log).0;
        active.world.items = objects.items;
        let items_before = active.world.items.objects.len();
        active.set_connor_stats(ConnorStats { level: 1, stats: Stats([10, 1, 0, 0, 0]) });
        active.add_anims([AnimObject { player, character: Some(character), script: None, gone: false, translucency: None }]);
        active.world.characters_in_range.insert("skeltowr".into());
        let from = edge.to_world([0., -500., 0.]);
        active.world.connor_at = Some(from);
        let heading = kq8_core::connor_auto::heading_towards(from, [edge.position[0], edge.position[1]]);
        let ai = active.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap();
        assert_eq!(ai.settings.alarm_radius, 0.);
        active.world.connor_state = Some(kq8_core::character::state_number::ROPE);
        active.update();
        active.scripts.call("TowSklTp.cs", &["TowSklTp".into(), "On".into()], &mut active.world);
        active.world.connor_state = Some(kq8_core::character::state_number::WAIT);
        for _ in 0..240 {
            active.update();
            if active.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().settings.alarm_radius > 0. { break; }
        }
        assert_eq!(active.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().settings.alarm_radius, 5000.);
        assert!(active.world.music.iter().any(|m| matches!(m, kq8_core::music::MusicRequest::Push(name) if name == "mtower.aud")));
        active.world.connor_state = Some(kq8_core::character::state_number::WAIT);
        active.world.connor_do(from, heading, 1200., Some("Skeltowr"), false, "swing");
        active.world.characters_ai(&ground.terrain, &objects.buildings, &[]);
        let mut seen = Vec::new();
        let mut drop_update = None;
        for _ in 0..360 {
            let p = &active.world.anims[0].player;
            if seen.last().is_none_or(|old: &String| old != p.movement_name()) { seen.push(p.movement_name().to_string()); }
            if drop_update.is_none() && active.world.items.objects[items_before..].iter().any(|o| o.kind.eq_ignore_ascii_case("INVITEM_ChainMailShirt") && o.placement().is_some()) {
                drop_update = Some((active.world.updates, p.movement_name().to_string()));
            }
            if active.world.anims[0].gone { break; }
            active.update();
            active.world.characters_ai(&ground.terrain, &objects.buildings, &[]);
            active.flights_step(&ground.terrain, &objects.buildings, &[]);
        }
        assert_eq!(seen, ["teeter", "die", "die2", "fallend"], "{}", active.world.fight_log.join("\n"));
        assert_eq!(drop_update.unwrap().1, "fallend");
        let mail = active.world.items.objects[items_before..].iter().find(|o| o.script.as_deref() == Some("chainmal.cs")).unwrap();
        assert_eq!(mail.kind, "INVITEM_ChainMailShirt");
        assert!(active.world.anims[0].gone && active.world.connor_stats.unwrap().stats.0[4] > 0);
        assert!(active.world.anims[0].player.base.position[2] < edge.position[2] - 1000.);
        let (name, at) = (mail.name.clone(), mail.placement().unwrap().position);
        active.click(&name, at, 1200., None);
        let item = active.world.items.objects.iter().find(|o| o.name == name).unwrap();
        assert!(item.carried_by("Connor") && item.script.is_none(), "chainmal.cs runs on the collected mail");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn crossing_dead_city_bridge_trap_delivers_its_lethal_hit() {
        use kq8_core::{
            active::Active,
            collide::{BallStack, CONNOR_TYPE},
            connor_mover::CONNOR_BOX,
            stats::{ConnorStats, Stats},
            trap::{Trap, Visitor},
        };
        let game = game_install();
        let world = World::open(&game, "DeadCity").unwrap();
        let mut log = Log::create("deadcity-bridge-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let trap = objects.traps.into_iter().map(|t| t.settings).find(|t| t.name == "bbdgtrap").unwrap();
        let [x, y, z] = trap.position;
        let mut active = Active::new(objects.vars, vec![], vec![], objects.known, objects.scripts);
        active.add_traps([Trap::new(trap)]);
        active.set_connor_stats(ConnorStats { level: 1, stats: Stats([10, 0, 0, 0, 0]) });
        let (min, max) = CONNOR_BOX;
        let balls = BallStack::from_box(min, max);
        let from = [x - 3000.0, y, z];
        let mut visitor = Visitor { name: "Connor", collision_type: CONNOR_TYPE, from, position: from, min, max, shape: kq8_core::trap::VisitorShape::Balls(&balls) };
        assert!(active.connor_moved(&visitor).is_empty());
        visitor.position = [x, y, z];
        assert_eq!(active.connor_moved(&visitor), ["bbdgtrap On Connor"]);
        active.update();
        assert_eq!(active.world.connor_stats.unwrap().stats.0[0], 0);
        assert!(active.world.connor_dying && active.world.connor_death_entered);
        assert!(active.world.requests.iter().any(|request| matches!(
            request,
            kq8_core::active::Request::ConnorDies { .. }
        )));
    }

    /// The scales script changes all five river animators to material 161.
    /// The same baked geometry must be available to the renderer as for the
    /// initial material, with the square's original orientation.
    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn deadcity_loads_the_drained_river_material() {
        let game = game_install();
        let world = World::open(&game, "DeadCity").unwrap();
        let mut log = Log::create("deadcity-river-test").unwrap();
        let mut ground = load_ground(&game, &world, &mut log).unwrap();
        let animators = (1..=5).map(|i| {
            let (_, bytes) = world.load(&format!("blood{i}.kq")).unwrap().unwrap();
            let sections = kq8_data::kq_text::parse(&bytes);
            let s = &sections[0];
            (s.name.clone(), kq8_data::effects::AnimatorSettings::from_section(s))
        }).collect();
        let mut assets = prepare_ground_animation(&game, &world, &mut ground, animators, &mut log);
        let mut changed = 0;
        for a in &mut assets.animators {
            a.switch_cycle(None);
            let step = a.update(a.due, &mut assets.materials).expect("the river animator is running");
            assert_eq!(step.material, 161, "{}", a.name);
            for sq in &a.squares {
                assert_eq!(assets.materials.get(sq.0, sq.1), Some(161));
                assert!(assets.triangles.get(&(*sq, 161)).is_some_and(|t| !t.is_empty()));
                changed += 1;
            }
        }
        assert!(changed > 0, "expected a change on the actual river grid");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn deadcity_loads_four_river_controls_and_shield_animation() {
        let game = game_install();
        let world = World::open(&game, "DeadCity").unwrap();
        let mut log = Log::create("deadcity-river-control-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let controls: Vec<_> = objects.clickables.iter().filter(|c| c.class == "RiverControl").collect();
        assert_eq!(controls.len(), 4);
        assert!(controls.iter().all(|c| c.collision_type & kq8_core::click::CLICKABLE != 0));
        assert!(controls.iter().all(|c| c.accepts_inventory.as_deref() == Some("INVITEM_BrokenShield,INVITEM_IronLock")));
        let connor = objects.connor.as_ref().expect("Dead City Connor");
        assert!(connor.1.movements.iter().any(|m| m.name.eq_ignore_ascii_case("river.anm/dipShield")));
    }

    /// Uses the same world scripts, monster list and model loader as a new
    /// Temple 4 visit. The GOG install supplies all test assets.
    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn temple4_prepares_lucretos_script_loaded_fire() {
        let game = game_install();
        let world = World::open(&game, "temple4").unwrap();
        let mut log = Log::create("temple4-lucfire-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let fire = objects.emitters.iter().find(|e| e.file.eq_ignore_ascii_case("lucfire.kq"))
            .expect("altar.cs loads lucfire.kq while the world runs");
        assert!(fire.start_on_load);
        assert!(!fire.start_on_attack);
        assert_eq!(fire.settings.follow.as_deref(), Some("Lucreto"));
        assert_eq!(fire.settings.follow_part.as_deref(), Some("Box01"));
        assert_eq!(fire.settings.max_particles, 125);
        assert!(fire.shape.is_some(), "the original flame.kqs must be prepared");
        assert!(!objects.templates.iter().any(|t| t.file.eq_ignore_ascii_case("lucfire.kq")),
            "an invisible emitter must use its no-model template path");
        assert!(objects.animated.iter().any(|a| objects.placed[a.placed].0.name.eq_ignore_ascii_case("Lucreto")));

        use kq8_core::{collide::Placement, object_checkpoint::ObjectCopy};
        let saved = ObjectCopy { file: "lucfire.kq".into(), name: "lucfire".into(),
            placement: Placement::at([0.0; 3]) };
        let arrival = Arrival { no_name_from: 0, items: None, third_person_lists: None,
            exit_movement: None, kept_vars: vec![], gone: Default::default(), corpse_shapes: vec![], corpse_skins: vec![],
            came_in: vec![], object_copies: vec![saved.clone()], states: Default::default(),
            prop_placements: Default::default(), kept_maps: Default::default() };
        let restored = load_objects(&game, &world, &ground.terrain, &mut log, Some(arrival), None);
        assert_eq!(restored.object_copies, vec![saved]);
        let fire = restored.emitters.iter().find(|e| e.file.eq_ignore_ascii_case("lucfire.kq"))
            .expect("saved altar effect must rebuild from the installed file");
        assert!(fire.start_on_load, "saved effect must follow the animated part after restoration");
        assert!(fire.shape.is_some());
    }

    /// Uses the same world scripts, monster list and model loader as a new
    /// Temple 4 visit. The GOG install supplies all test assets.
    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn temple4_loads_both_final_encounter_actors() {
        let game = game_install();
        let world = World::open(&game, "temple4").unwrap();
        let mut log = Log::create("temple4-actors-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);

        for (name, ranged) in [("LucEnd", false), ("LucEndFar", true)] {
            let actor = objects.animated.iter().find(|a| objects.placed[a.placed].0.name == name)
                .unwrap_or_else(|| panic!("{name} missing from animated world objects"));
            let (placement, _, unused) = &objects.placed[actor.placed];
            assert!(placement.hidden && !unused, "{name} should be placed, initially concealed by the altar scene");
            let character = actor.character.as_ref().expect("expected a character with loaded ANM");
            assert_eq!(character.keys.class, kq8_data::characters::Class::Lucreto);
            assert!(character.lips.is_some());
            let fight = character.fight.as_ref().expect("monster list supplies the encounter stats");
            assert_eq!(fight.ranged_weapon.is_some(), ranged, "{name} has the wrong combat role");
            assert_eq!(actor.movements.len(), 12, "{name} needs its complete initial movement list");
            for name in ["stop", "attack", "reactback", "vortexbye"] {
                let (_, _, index) = actor.movements.iter().find(|(m, _, _)| m.eq_ignore_ascii_case(name))
                    .unwrap_or_else(|| panic!("missing movement {name}"));
                assert!(objects.object_animations[*index].frame_count > 1, "{name} needs a loaded model sequence");
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn temple4_melee_stagger_enters_the_vortex_and_starts_the_finale() {
        use kq8_core::{
            active::{Active, AnimObject, Request}, character::Character, character_ai::Ai,
            collide::Placement, connor_mover::Mover,
            fight::Fight, stats::{ConnorStats, Stats}, trap::Trap,
        };
        let game = game_install();
        let world = World::open(&game, "temple4").unwrap();
        let mut log = Log::create("temple4-vortex-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let mut objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let trap = objects.traps.iter().map(|t| &t.settings).find(|t| t.script.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("vortrap.cs"))).unwrap();
        let bounds = crate::draw_distance::ShapeBalls::new(objects.game_bounds.clone(), std::iter::empty());
        assert_eq!(trap.mask, 6);
        let who = "LucEnd";
        let mut active = Active::new(objects.vars.clone(), vec![], vec![], objects.known.clone(), objects.scripts.clone());
        active.add_traps([Trap { gone: true, ..Trap::new(trap.clone()) }]);
        active.set_dormant(objects.dormant.clone());
        for name in ["LucEnd", "LucEndFar"] {
            let a = objects.animated.iter_mut().find(|a| objects.placed[a.placed].0.name == name).unwrap();
            let p = &objects.placed[a.placed].0;
            let c = a.character.as_ref().unwrap();
            let k = &c.keys;
            let (min, max) = bounds.character_box(name, c.box_type.as_deref()).unwrap();
            let keep = match p.keep_on_ground {
                kq8_data::objects::KeepOnGround::Floor => -1, kq8_data::objects::KeepOnGround::Surface => 1, kq8_data::objects::KeepOnGround::Off => 0,
            };
            let mover = Mover::character(p.position, k.gravity, min, max, (k.collider_type, k.collider_mask),
                (k.step_up.unwrap_or(kq8_core::connor_mover::STEP), k.step_down.unwrap_or(kq8_core::connor_mover::STEP)), keep);
            let at = Placement { position: mover.position, rotation: kq8_data::objects::rotation(p.angles) };
            let mut player = world_player(a, &objects.object_animations, name, at);
            let c = a.character.as_ref().unwrap();
            let k = &c.keys;
            let mut character = Character::new(false, k.flags, c.birth_delay, false, k.no_turn, k.gravity, Character::seed_for(name));
            character.lucreto_react_pause = k.react_pause;
            character.lucreto_change_dist = k.lucreto_change_dist;
            character.ai = Some(Ai::new(c.ai.clone(), at.position, max[2], false));
            character.fight = Some(Fight::new(c.fight.clone().unwrap()));
            character.bounds = Some((min, max));
            character.collision_type = k.collider_type;
            character.collision_mask = k.collider_mask;
            character.hits_buildings = k.collider_mask & 8 != 0;
            character.mover = Some(Box::new(mover));
            character.set_state(&mut player, "Wait", &[], 0.);
            active.add_anims([AnimObject { player, character: Some(Box::new(character)), script: None, gone: false, translucency: None }]);
        }
        // The actual altar handoff from the last cutscene enables the
        // dormant vortex trap and places the close-combat actor.
        assert!(active.run_script("altar.cs", &["altar".into(), "Cue".into(), "6".into(), "7".into()]));
        assert!(!active.world.traps[0].gone);
        assert_eq!(active.world.place_of("LucEnd").unwrap().position, [101180., 94750., 5938.]);
        active.world.characters_in_range.insert(who.to_ascii_lowercase());
        active.set_connor_stats(ConnorStats { level: 1, stats: Stats([100, 25, 0, 0, 0]) });
        let start = active.world.place_of(who).unwrap();
        active.world.connor_at = Some([start.position[0], start.position[1] + 850., start.position[2]]);
        active.world.characters_ai(&ground.terrain, &objects.buildings, &[]);
        let mut staggered = false;
        for tick in 0..900 {
            if tick % 12 == 0 {
                let actor = active.world.place_of(who).unwrap();
                let from = [actor.position[0], actor.position[1] + 850., actor.position[2]];
                active.world.connor_at = Some(from);
                active.world.connor_do(from, 0., 1200., Some(who), false, "swing");
            }
            active.update();
            let i = active.world.anims.iter().position(|a| a.player.name == who).unwrap();
            let staggering = active.world.anims[i].player.movement_name().eq_ignore_ascii_case("reactback");
            staggered |= staggering;
            active.world.characters_ai(&ground.terrain, &objects.buildings, &[]);
            active.characters_gravity(&ground.terrain, &objects.buildings, &[]);
            if active.world.sounds.iter().any(|s| s.name.starts_with("finale")) {
                assert!(staggering, "{who} must enter the vortex during a backwards hit reaction");
                assert_eq!(active.world.anims[i].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0], 2500);
                break;
            }
        }
        assert!(staggered, "{}", active.world.fight_log.join("\n"));
        let log = active.take_trap_log().join("\n");
        assert!(log.to_ascii_lowercase().contains(&format!("on {who}").to_ascii_lowercase()), "{log}; {:?} from {:?}; {}", active.world.place_of(who), start, active.world.fight_log.iter().take(35).cloned().collect::<Vec<_>>().join("\n"));
        assert!(log.to_ascii_lowercase().contains(&format!("off {who}").to_ascii_lowercase()), "{log}");
        assert!(active.world.traps[0].inside.is_empty());
        assert!(active.world.sounds.iter().any(|s| s.name == "finale"), "{log}");
        assert_eq!(active.world.place_of("LucEnd").unwrap().position, active.world.place_of("LucEndFar").unwrap().position);
        assert!(active.world.place_of(who).unwrap().position[1] > 107000.);
        assert!(active.world.requests.iter().any(|r| matches!(r, Request::HandsOff { on: true, .. })));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_vortex_script_chains_each_cutscene_from_its_model_end() {
        use kq8_core::{active::{Active, AnimObject}, collide::Placement, named_anim::NamedAnimPlayer, trap::Trap, weapons::WeaponMode};
        let game = game_install();
        let menu_art = kq8_core::main_menu::Art::open(game.root()).unwrap();
        let world = World::open(&game, "temple4").unwrap();
        let mut log = Log::create("temple4-cutscenes-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let assets = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let trap = assets.traps.iter().map(|t| &t.settings).find(|t| t.script.as_deref() == Some("vortrap.cs")).unwrap();
        let vortex = &assets.placed.iter().find(|(o, _, _)| o.name.eq_ignore_ascii_case("vortex")).unwrap().0;
        for (visitor, mode, sequences) in [
            ("LucEnd", WeaponMode::Hand, vec!["lu_suck1.kqs", "lu_suck2.kqs", "vrtexbye.kqs", "c_imdone.kqs"]),
            ("LucEndFar", WeaponMode::Ranged, vec!["lu_suck1.kqs", "lu_suck2.kqs", "vrtexbye.kqs", "c_imdone.kqs"]),
            ("Connor", WeaponMode::Hand, vec!["c_suck1.kqs", "c_suck2.kqs"]),
            ("Connor", WeaponMode::Ranged, vec!["ci_suck1.kqs", "ci_suck2.kqs"]),
            ("Connor", WeaponMode::None, vec!["cg_suck1.kqs", "cg_suck2.kqs"]),
        ] {
            let mut active = Active::new(assets.vars.clone(), vec![], vec![], assets.known.clone(), assets.scripts.clone());
            active.add_traps([Trap::new(trap.clone())]);
            let at = Placement { position: vortex.position, rotation: kq8_data::objects::rotation(vortex.angles) };
            active.add_anims([AnimObject { player: NamedAnimPlayer::new(&vortex.name, vec![], 0, at), character: None, script: None, gone: false, translucency: None }]);
            active.world.script_shapes = assets.script_shapes.iter().map(|(name, (_, model))| (name.clone(), model.clone())).collect();
            active.world.set_weapon(mode, (mode != WeaponMode::None).then(|| "equipped".to_owned()));
            assert!(active.call_named(&trap.name, &["On", visitor]));
            for _ in 0..500 {
                active.update();
                if active.world.anims.last().is_some_and(|a| a.player.movement_name() == *sequences.last().unwrap() && a.gone) { break; }
            }
            let spawned = &active.world.anims[1..];
            let names = spawned.iter().map(|a| a.player.movement_name().to_ascii_lowercase()).collect::<Vec<_>>();
            assert_eq!(names, sequences, "{}", active.world.trap_log.join("\n"));
            assert!(spawned.iter().all(|a| a.player.once && a.gone && a.player.has_ended()));
            for (a, file) in spawned.iter().zip(sequences) {
                let (index, _) = &assets.script_shapes[file];
                let model = &assets.object_animations[*index];
                assert!(model.source.is_some() && model.frame_count > 1);
                assert_eq!(a.player.movements[0].play_time, model.duration);
            }
            if visitor != "Connor" {
                assert_eq!(spawned[2].player.base.position, at.position);
                assert!(active.world.sounds.iter().any(|s| s.name == "sheath.aud"));
            } else {
                use kq8_core::{active::Request, connor::{Mode, Walker}, connor_mover::Mover, stats::{ConnorStats, Stats}};
                assert_eq!(active.scripts.vars.get("KQConner::reincarnate"), Some("0"));
                let requests = std::mem::take(&mut active.world.requests);
                assert!(requests.iter().any(|r| matches!(r, Request::ActiveCamera { camera: true, .. })));
                assert!(requests.iter().any(|r| matches!(r, Request::CameraFollow { connor: false, .. })));
                let shots: Vec<_> = requests.iter().filter_map(|r| match r {
                    Request::Move { who, position, turn, .. } if who.eq_ignore_ascii_case("KQCamera") => Some((*position, *turn)),
                    _ => None,
                }).collect();
                assert_eq!(shots.last(), Some(&([99990.679688, 94458.148438, 7234.895508], [0., 0., 3.14])));
                assert!(matches!(requests.last(), Some(Request::ConnorDieNow { .. })));
                let mut walker = Walker::new(0.);
                let mut mover = Mover::new([0.; 3], true);
                active.set_connor_stats(ConnorStats { level: 2, stats: Stats([20, 10, 0, 0, 0]) });
                let (pose, entry) = (walker.movement, active.world.updates);
                active.enter_scripted_death(&mut walker, &mut mover, &|_| None);
                assert_eq!((walker.mode, walker.movement, active.world.connor_collision()), (Mode::ScriptedDie, pose, (0, 0)));
                assert!(!mover.use_gravity && !mover.keep_on_ground && active.world.connor_dying);
                assert_eq!(active.world.connor_stats.unwrap().stats.0[0], 0);
                assert!(active.world.connor_stats_events > 0);
                assert_eq!(active.world.scripted_death, kq8_core::connor::ScriptedDeath::HoldUntil(entry + 45));
                for elapsed in 0..45 {
                    assert_eq!(active.world.updates, entry + elapsed);
                    assert!(!active.finish_scripted_death(&mut walker));
                    active.update();
                }
                assert!(active.finish_scripted_death(&mut walker));
                assert_eq!((walker.mode, walker.movement), (Mode::ScriptedDie, pose));
                assert_eq!(active.world.connor_collision(), (0, 0));
                assert!(active.world.presentations.is_empty());
                assert!(!active.world.requests.iter().any(|r| matches!(r, Request::Move { who, .. } if who.eq_ignore_ascii_case("KQCamera"))));
                use kq8_core::main_menu::{Action, Choice, Key};
                let mut menu = Choice::default();
                menu.set_saves(true);
                let click_row = |i: usize| { let [l, t, r, b] = menu_art.rows[i]; Key::Click((l + r) / 2, (t + b) / 2) };
                assert_eq!(menu.input(Key::Escape, &menu_art.rows), Action::Stay);
                for row in [2, 6] { assert_eq!(menu.input(click_row(row), &menu_art.rows), Action::Stay); }
                assert_eq!(menu.input(click_row(1), &menu_art.rows), Action::Load);
                assert_eq!(menu.input(click_row(0), &menu_art.rows), Action::Stay);
                menu.input(Key::Enter, &menu_art.rows);
                assert!(matches!(menu.input(Key::Release, &menu_art.rows), Action::Start(_)));
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn temple4_altar_changes_lucretos_movement_list_and_plays_the_new_clips() {
        use kq8_core::{active::{Active, AnimObject}, character::Character, collide::Placement};
        let game = game_install();
        let world = World::open(&game, "temple4").unwrap();
        let mut log = Log::create("temple4-lists-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let mut assets = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let mut active = Active::new(assets.vars, vec![], assets.clickables, assets.known, assets.scripts);
        let mut expected_sources = std::collections::BTreeMap::new();
        for name in ["Lucreto", "LucEndFar"] {
            let a = assets.animated.iter_mut().find(|a| assets.placed[a.placed].0.name == name).unwrap();
            let p = &assets.placed[a.placed].0;
            let at = Placement { position: p.position, rotation: kq8_data::objects::rotation(p.angles) };
            let file = if name == "Lucreto" { "piece1.anm" } else { "lucendfr.anm" };
            let clips = &a.alternate_lists[file];
            let movement = if name == "Lucreto" { "z2a" } else { "attack" };
            let (_, clip, i) = clips.iter().find(|(n, _, _)| n == movement).unwrap();
            expected_sources.insert(name, (clip.shape.clone(), *i));
            let mut player = world_player(a, &assets.object_animations, name, at);
            let k = &a.character.as_ref().unwrap().keys;
            let mut c = Character::new(false, k.flags, 0., false, k.no_turn, k.gravity, Character::seed_for(name));
            c.set_state(&mut player, "Wait", &[], 0.);
            active.world.characters_in_range.insert(name.to_ascii_lowercase());
            active.add_anims([AnimObject { player, character: Some(Box::new(c)), script: None, gone: false, translucency: None }]);
        }
        assert!(active.call_named("altar", &["Cue", "2", "1"]));
        assert!(active.world.anims[0].player.available().iter().all(|m| m.name != "z2a"));
        let mut clips_seen = Vec::new();
        for _ in 0..420 {
            active.update();
            let p = &active.world.anims[0].player;
            if clips_seen.last().is_none_or(|previous| previous != p.movement_name()) {
                clips_seen.push(p.movement_name().to_owned());
            }
            if p.movement_name().eq_ignore_ascii_case("z2a") {
                let a = assets.animated.iter().find(|a| assets.placed[a.placed].0.name == "Lucreto").unwrap();
                let (file, model) = &expected_sources["Lucreto"];
                assert_eq!(&a.movements[p.current].1.shape, file);
                assert_eq!(&a.movements[p.current].2, model);
            }
            if clips_seen.iter().any(|n| n.eq_ignore_ascii_case("z2b")) { break; }
        }
        assert!(["z2a", "z2b"].iter().all(|wanted| clips_seen.iter().any(|n| n.eq_ignore_ascii_case(wanted))), "{clips_seen:?}");
        assert!(active.call_named("altar", &["Cue", "6", "7"]));
        for _ in 0..120 {
            active.update();
            if active.world.anims[1].player.available().len() == 5 { break; }
        }
        let p = &mut active.world.anims[1].player;
        assert_eq!(p.available().len(), 5);
        assert!(p.available().iter().all(|m| m.name != "reactback"));
        assert!(!p.start("attack").unknown);
        let a = assets.animated.iter().find(|a| assets.placed[a.placed].0.name == "LucEndFar").unwrap();
        let (file, model) = &expected_sources["LucEndFar"];
        assert_eq!(file.to_ascii_lowercase(), "lu_fire4.kqs");
        assert_eq!(&a.movements[p.current].2, model);
    }

    /// Exercise each placement's attack through sight, alarm, movement cues
    /// and collision. The scripts establish the two roles, but do not
    /// describe the engine's transition from one placement to the other.
    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn temple4_close_and_ranged_attacks_reach_connor_from_their_authored_cues() {
        use kq8_core::{
            active::{Active, AnimObject}, character::Character, character_ai::Ai,
            collide::Placement, fight::Fight, stats::{ConnorStats, Stats},
        };
        let game = game_install();
        let world = World::open(&game, "temple4").unwrap();
        let mut log = Log::create("temple4-attacks-test").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let mut assets = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        // Keep the class-specific distance distinct from either attack's
        // reach and from the range of the projectile.
        let (_, bytes) = world.load("lucend.kq").unwrap().unwrap();
        let definition = kq8_data::kq_text::parse(&bytes);
        assert_eq!(definition[0].number("changeDist").unwrap().unwrap(), 2000.);
        for (name, distance, model, cue) in [
            ("LucEnd", 900., "lu_atak4.kqs", 0.636364),
            ("LucEndFar", 3500., "lu_fire4.kqs", 0.416667),
        ] {
            let far = name == "LucEndFar";
            let a = assets.animated.iter_mut().find(|a| assets.placed[a.placed].0.name == name).unwrap();
            let p = &assets.placed[a.placed].0;
            let at = Placement { position: p.position, rotation: kq8_data::objects::rotation(p.angles) };
            let mut player = world_player(a, &assets.object_animations, name, at);
            let c = a.character.as_ref().unwrap();
            let k = &c.keys;
            let mut character = Character::new(false, k.flags, c.birth_delay, false, k.no_turn, k.gravity, Character::seed_for(name));
            character.ai = Some(Ai::new(c.ai.clone(), at.position, 1000., false));
            let fight = c.fight.clone().unwrap();
            assert_eq!(fight.attack_delay, 1.);
            assert_eq!(c.ai.attack_dist, if far { 80000. } else { 2500. });
            assert_eq!(fight.ranged_weapon.is_some(), far);
            character.fight = Some(Fight::new(fight));
            character.set_state(&mut player, "Wait", &[], 0.);
            let mut active = Active::new(assets.vars.clone(), vec![], vec![], assets.known.clone(), assets.scripts.clone());
            active.add_anims([AnimObject { player, character: Some(Box::new(character)), script: None, gone: false, translucency: None }]);
            active.world.projectiles = assets.projectiles.clone();
            active.set_connor_stats(ConnorStats { level: 100, stats: Stats([1000, 0, 0, 0, 0]) });
            assert!(active.run_script("altar.cs", &["altar".into(), "Cue".into(), "6".into(), "7".into()]));
            // Selecting the ranged placement here isolates its attack. No
            // assumptions about where the original transfers either form.
            if far {
                active.test_command("move LucEndFar 0 101180 94750 5938 0 0 3.14", "isolated ranged form");
                active.test_command("KQObject::setHidden LucEndFar 0", "isolated ranged form");
            }
            assert!(!active.world.hidden_now(name, p.hidden));
            active.world.characters_in_range.insert(name.to_ascii_lowercase());
            let start = active.world.place_of(name).unwrap().position;
            active.world.connor_at = Some([start[0], start[1] + distance, start[2]]);
            let mut attacked = false;
            let mut saw_bolt = false;
            for _ in 0..180 {
                active.update();
                let player = &active.world.anims[0].player;
                if player.movement_name().eq_ignore_ascii_case("attack") {
                    assert_eq!(a.movements[player.current].1.shape.to_ascii_lowercase(), model);
                    assert!(player.movement().unwrap().cues.iter().any(|c|
                        c.action.trim().eq_ignore_ascii_case("do") && (c.phase - cue).abs() < 0.00001
                    ));
                    attacked = true;
                }
                for bolt in &active.world.bolts {
                    assert!(far && bolt.shooter == name);
                    assert_eq!((bolt.speed, bolt.max, bolt.damage, bolt.kind), (6000., 12000., 800, kq8_core::fight::HitKind::Projectile));
                    let fighter = active.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap();
                    assert!(fighter.shoot_offset.is_some(), "shot should originate at lu_fire4.kqs's moving bullet mesh");
                    saw_bolt = true;
                }
                active.world.characters_ai(&ground.terrain, &assets.buildings, &[]);
                if active.world.connor_stats.unwrap().stats.0[0] < 1000 { break; }
            }
            let evidence = active.world.fight_log.join("\n");
            assert!(evidence.contains("attack (rule 7, standing)"), "{name}: {evidence}");
            assert!(attacked && saw_bolt == far, "{name}: {evidence}");
            assert!(active.world.connor_stats.unwrap().stats.0[0] < 1000, "{name}: {evidence}");
            assert!(evidence.contains(if far { "touches Connor" } else { "hits Connor:" }), "{name}: {evidence}");
            assert!(evidence.contains(if far { "Projectile" } else { "hand damage 800, Normal" }));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn temple4_lucreto_switches_at_three_dimensional_distance_then_attacks() {
        use kq8_core::{
            active::{Active, AnimObject}, character::Character, character_ai::Ai, collide::Placement,
            fight::Fight, stats::{ConnorStats, Stats},
        };
        let game = game_install();
        let world = World::open(&game, "temple4").unwrap();
        let mut log = Log::create("temple4-form-handoff").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let mut assets = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let mut active = Active::new(assets.vars.clone(), vec![], vec![], assets.known.clone(), assets.scripts.clone());
        for name in ["LucEnd", "LucEndFar"] {
            let a = assets.animated.iter_mut().find(|a| assets.placed[a.placed].0.name == name).unwrap();
            let p = &assets.placed[a.placed].0;
            let mut player = world_player(a, &assets.object_animations, name, Placement { position: p.position, rotation: kq8_data::objects::rotation(p.angles) });
            let c = a.character.as_ref().unwrap();
            let k = &c.keys;
            let mut actor = Character::new(false, k.flags, c.birth_delay, false, k.no_turn, k.gravity, Character::seed_for(name));
            actor.ai = Some(Ai::new(c.ai.clone(), p.position, 1000., false));
            actor.fight = Some(Fight::new(c.fight.clone().unwrap()));
            actor.lucreto_change_dist = k.lucreto_change_dist;
            actor.lucreto_react_pause = k.react_pause;
            assert_eq!(actor.lucreto_change_dist, Some(2000.));
            actor.set_state(&mut player, "Wait", &[], 0.);
            active.add_anims([AnimObject { player, character: Some(Box::new(actor)), script: None, gone: false, translucency: None }]);
        }
        active.world.projectiles = assets.projectiles.clone();
        active.set_connor_stats(ConnorStats { level: 1000, stats: Stats([10000, 0, 0, 0, 0]) });
        assert!(active.run_script("altar.cs", &["altar".into(), "Cue".into(), "6".into(), "7".into()]));
        let altar = active.world.place_of("LucEnd").unwrap();
        let home = |a: &Active, i: usize| a.world.anims[i].character.as_ref().unwrap().ai.as_ref().unwrap().home;
        assert_eq!(home(&active, 0), altar.position);
        assert_eq!(home(&active, 1), altar.position);
        let visible = |a: &Active| [!a.world.hidden_now("LucEnd", true), !a.world.hidden_now("LucEndFar", true)];
        // Feed only the visible actor to the simulation, as draw_distance
        // does. The fixture never shows or hides either actor itself.
        let decide = |a: &mut Active, at| {
            a.world.connor_at = Some(at);
            a.world.characters_in_range.clear();
            for (name, shown) in ["lucend", "lucendfar"].into_iter().zip(visible(a)) {
                if shown { a.world.characters_in_range.insert(name.into()); }
            }
            a.world.characters_ai(&ground.terrain, &assets.buildings, &[]);
        };
        // A position distinct from both original homes, with all three
        // angles nonzero, tests the entire placement in both directions.
        active.test_command("move LucEnd 0 101190 94760 5940 0.11 -0.05 3.12", "handoff fixture");
        let place = active.world.place_of("LucEnd").unwrap();
        let [x, y, z] = place.position;
        active.world.anims[0].character.as_mut().unwrap().fight.as_mut().unwrap().stats.0[0] = 2100;
        decide(&mut active, [x, y + 2000., z]);
        assert_eq!(visible(&active), [true, false]);
        decide(&mut active, [x, y + 2001., z]);
        assert_eq!(visible(&active), [false, true]);
        assert_eq!(active.world.place_of("LucEndFar"), Some(place));
        assert_eq!(home(&active, 1), place.position);
        let gravity = |a: &Active| [0, 1].map(|i| a.world.anims[i].character.as_ref().unwrap().gravity);
        assert_eq!(gravity(&active), [false, true]);
        assert_eq!(active.world.anims[1].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0], 2500);
        assert!(!active.world.anims[1].character.as_ref().unwrap().ai.as_ref().unwrap().alarmed);
        decide(&mut active, [x, y + 2000., z]);
        assert_eq!(visible(&active), [false, true]);
        decide(&mut active, [x, y + 1999., z]);
        assert_eq!(visible(&active), [true, false]);
        assert_eq!(active.world.place_of("LucEnd"), Some(place));
        assert_eq!(home(&active, 0), altar.position);
        assert_eq!(gravity(&active), [true, false]);
        assert_eq!(active.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0], 2100);

        let boundary = [x, y + 1600., z + 1200.];
        for _ in 0..30 {
            decide(&mut active, boundary);
            if active.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().active {
                break;
            }
            active.update();
        }
        assert_eq!(visible(&active), [true, false]);
        let c = &mut active.world.anims[0];
        assert!(c.character.as_ref().unwrap().ai.as_ref().unwrap().active);
        c.character.as_mut().unwrap().enter_move(&mut c.player, 0., false, "test moving form");
        assert_eq!(c.character.as_ref().unwrap().state, kq8_core::character::State::Move);
        decide(&mut active, [x, y + 1600., z + 1201.]);
        assert_eq!(visible(&active), [false, true]);
        for (i, separation, evidence) in [(1, 3500., "touches Connor"), (0, 900., "hand damage 800, Normal")] {
            let target = [x, y + separation, z];
            let before = active.world.connor_stats.unwrap().stats.0[0];
            let log_from = active.world.fight_log.len();
            for _ in 0..150 {
                decide(&mut active, target);
                active.update();
                if active.world.connor_stats.unwrap().stats.0[0] < before { break; }
            }
            assert_eq!(visible(&active), [i == 0, i == 1]);
            let actual = active.world.fight_log[log_from..].join("\n");
            assert!(actual.contains(evidence), "form {i}: {actual}; character history: {}", active.world.character_log.join("\n"));
            if i == 1 { assert!(actual.contains("its part 'bullet'"), "{actual}"); }
            assert!(active.world.connor_stats.unwrap().stats.0[0] < before);
        }
        // End the original close form's stagger. Keep the new separation
        // across its whole recovery interval, including the first eligible tick.
        assert!(!active.world.anims[0].player.start("reactback").unknown);
        let log_from = active.world.fight_log.len();
        let mut end = None;
        for _ in 0..45 {
            active.update();
            if active.world.fight_log[log_from..].iter().any(|l| l.contains("reactback ended: stands until")) {
                end = Some(active.world.now());
                break;
            }
        }
        let end = end.expect("original reactback must reach its movement end");
        let mut switched = None;
        for _ in 0..33 {
            decide(&mut active, [x, y + 3500., z]);
            if visible(&active) == [false, true] {
                switched = Some(active.world.now() - end);
                break;
            }
            active.update();
        }
        let seconds = switched.expect("the held separation must switch forms after recovery");
        assert!((1. - 1e-6..=2. + 1. / kq8_core::UPDATES_PER_SECOND).contains(&seconds), "{seconds}");
    }
}

#[cfg(test)]
mod brightness_checks {
    use super::*;

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn gog_palette_brightness_reaches_texture_upload_and_keeps_haze_index() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let mut log = Log::create("palette-brightness-data").unwrap();
        let menu = kq8_core::main_menu::Art::open(game.root()).unwrap().render(&Default::default());
        for value in [0, 50, 100] {
            let adjusted = kq8_core::main_menu::Art::open(game.root()).unwrap().with_brightness(value).render(&Default::default());
            assert_eq!((adjusted.width, adjusted.height), (menu.width, menu.height));
            if value == 50 { assert_eq!(adjusted.rgba, menu.rgba); }
            else { assert_ne!(adjusted.rgba, menu.rgba); }
        }
        let mut menu_art = kq8_core::main_menu::Art::open(game.root()).unwrap();
        menu_art.set_palette(0,kq8_data::palette::Output::Direct3D);
        let dark_menu = menu_art.render(&Default::default()).rgba;
        menu_art.set_palette(100,kq8_data::palette::Output::Direct3D);
        assert_ne!(menu_art.render(&Default::default()).rgba,dark_menu);
        menu_art.set_palette(0,kq8_data::palette::Output::Direct3D);
        assert_eq!(menu_art.render(&Default::default()).rgba,dark_menu,"repeated menu changes use the stored palette");
        for name in ["Daventry", "DeadCity"] {
            let mut world = World::open(&game, name).unwrap();
            world.palette_output = kq8_data::palette::Output::Direct3D;
            let spec = world_palette_name(&world, "connorPalette").unwrap_or_else(|| format!("{name}.ppl"));
            let original = stored_palette(&world, Some(&spec), &game, &mut log).unwrap();
            let (_, bytes) = world.load("con0.bmp").unwrap_or_else(|| World::open(&game, "Daventry").unwrap().load("con0.bmp").unwrap()).unwrap();
            let bitmap = Bitmap::parse(&bytes).unwrap();
            assert_eq!(bitmap.bit_count, 8);
            let (_, script) = world.load("world.cs").unwrap().unwrap();
            let want = kq8_data::haze::reset_haze_color(&script).unwrap();
            let loading = world_palette_name(&world, "loadingPalette").unwrap_or_else(|| format!("{name}.ppl"));
            let haze_palette = stored_palette(&world, Some(&loading), &game, &mut log).unwrap();
            let index = kq8_data::haze::palette_haze_colour(&haze_palette, want);
            let background = kq8_data::haze::new_sky(&script).map_or([0;3],|i| haze_palette[i]);
            for value in [0, 50, 100] {
                world.brightness = value;
                let palette = load_palette(&world, Some(&spec), &game, &mut log).unwrap();
                if value == 50 { assert_eq!(*palette, original); }
                else { assert_ne!(*palette, original); }
                let Look::Texture { width, height, rgba, indexed, .. } = load_texture(&world, &game, "con0.bmp", &palette, &mut log) else { panic!("Connor texture missing") };
                let source = indexed.as_ref().unwrap();
                assert_eq!(&*source.pixels,bitmap.pixels.as_slice());
                assert_eq!(*source.palette,original,"the rebuild recipe lost original palette bytes");
                assert_eq!((width, height), (bitmap.width, bitmap.height));
                for (pixel, &i) in rgba.chunks_exact(4).zip(&bitmap.pixels) {
                    // Independent floating reference for the documented rule;
                    // byte quantization is allowed at most one intensity step.
                    let raw = original[i as usize];
                    let factor = 0.3 + 1.4 * f64::from(value) / 100.0;
                    let scale = factor.min(255.0 / f64::from(*raw.iter().max().unwrap()));
                    for axis in 0..3 {
                        let expected = (f64::from(raw[axis]) * scale) as i16;
                        assert!((i16::from(pixel[axis]) - expected).abs() <= 1);
                    }
                    assert_eq!(pixel[3], 255);
                }
                let mut images = bevy::asset::Assets::<bevy::image::Image>::default();
                let registry = crate::live_palette::WorldPalette::new(world.palette_values(),haze_palette[index]);
                let image = registry.add(&mut images,width,height,rgba.clone(),indexed,bevy::image::ImageAddressMode::Repeat);
                assert_eq!(images.get(&image).unwrap().data.as_deref(), Some(rgba.as_slice()), "upload recipe changed decoded palette colours");
                let (haze,source) = load_haze_with_source(&game, &world, None, &mut log);
                assert_eq!(source,haze_palette[index]);
                let expected = kq8_data::palette::brightness_color(haze_palette[index], value).map(|v| f32::from(v) / 255.0);
                assert_eq!(haze.colour, expected, "brightness changed the nearest stored haze index");
                assert_eq!(haze.background,background.map(|v| f32::from(v)/255.0),"Direct3D background must keep source RGB");
                world.palette_output = kq8_data::palette::Output::Glide;
                let (glide,source) = load_haze_with_source(&game,&world,None,&mut log);
                assert_eq!(source,haze_palette[index]);
                assert_eq!(glide.colour,haze_palette[index].map(|v| f32::from(v)/255.0));
                assert_eq!(glide.background,haze.background);
                world.palette_output = kq8_data::palette::Output::Direct3D;
                log.summary(format!("brightness check: {name} {value}, {} texture pixels, unchanged dimensions {width}x{height}, haze index {index}", rgba.len() / 4));
            }
            // True-colour texture data has no palette stage.
            let mut true_colour = bitmap.clone();
            true_colour.width = 1; true_colour.height = 1; true_colour.bit_count = 24;
            true_colour.pixels = vec![40, 120, 220];
            for value in [0, 50, 100] {
                let palette = kq8_data::palette::with_brightness(original, value);
                assert_eq!(to_rgba(&true_colour, &palette), [40, 120, 220, 255]);
            }
        }
    }
}

#[cfg(test)]
mod scripted_footstep_checks {
    use super::*;

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn original_temple1_slosh_script_switches_water_and_dirt_steps() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let world = World::open(&game, "temple1").unwrap();
        let (_, script) = world.load("sloshtrp.cs").unwrap().unwrap();
        let mut a = kq8_core::active::Active::new(Default::default(), vec![], vec![], ["temple_e".into()], [("sloshtrp.cs".into(), script)]);
        for (event, expected, set) in [("On", 3, "water"), ("Off", 0, "dirt")] {
            assert!(a.run_script("sloshtrp.cs", &["sloshtrp".into(), event.into()]));
            assert_eq!(a.world.footstep_types.get("temple_e"), Some(&expected));
            assert_eq!(kq8_core::sound::footstep_set(kq8_core::sound::building_floor_flags(Some(expected))), Some(set));
        }
    }
}

#[cfg(test)]
mod trap_lookup_checks {
    use super::*;

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn original_deadcity_plate_lookup_flags_activate_their_twelve_objects() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let world = World::open(&game, "DeadCity").unwrap();
        let mut log = Log::create("trap-lookup-data").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let sylph = objects.animated.iter().find(|a| objects.placed[a.placed].0.name.eq_ignore_ascii_case("Sylph"))
            .expect("the shapeName key must not exclude Sylph's animFile character");
        assert_eq!(sylph.source_file, "sylf22.kq");
        assert!(sylph.character.is_some());
        assert_eq!(sylph.movements.len(), 17);
        assert!(!objects.placed[sylph.placed].2);
        let mut flagged: Vec<_> = objects.traps.iter().map(|t| &t.settings).filter(|t| t.lookup_call).map(|t| t.name.to_ascii_lowercase()).collect();
        flagged.sort();
        assert_eq!(flagged, ["trptrp12", "trptrp13", "trptrp14", "trptrp15"]);
        assert!(objects.traps.iter().any(|t| !t.settings.lookup_call));
        let mut a = kq8_core::active::Active::new(objects.vars.clone(), vec![], vec![], objects.known.clone(), objects.scripts.clone());
        a.add_traps(objects.traps.iter().filter(|t| t.settings.lookup_call).cloned());
        a.start();
        assert_eq!(a.world.queue.len(), 4);
        assert!(a.world.requests.is_empty(), "Lookup ran synchronously during Init");
        a.update();
        let mut activated: Vec<_> = a.world.requests.iter().filter_map(|r| match r {
            kq8_core::active::Request::MakeActive { name, on: true, .. } => Some(name.to_ascii_lowercase()), _ => None }).collect();
        activated.sort();
        let mut expected: Vec<_> = (12..=15).flat_map(|i| [format!("trptrp{i}"), format!("block{i}"), format!("trip{i}")]).collect();
        expected.sort();
        assert_eq!(activated, expected);
        let events = serde_json::to_value(a.world.saved_events()).unwrap();
        let waiting = events["waiting"].as_array().unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0]["target"], "trptrp12");
        assert_eq!(waiting[0]["kind"], "KQCueEvent");
        // The callback ran at time zero. The save records the absolute
        // deadline, which must still be after the current world clock.
        let deadline: f64 = waiting[0]["deadline"].as_str().unwrap().parse().unwrap();
        assert!(deadline > a.world.now() && (deadline - 0.1).abs() < 1e-6);
    }
}

#[cfg(test)]
mod runtime_stat_default_checks {
    use super::*;
    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn original_bell_and_default_object_stats_are_retained_for_runtime_loading() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let world = World::open(&game, "Daventry").unwrap();
        let mut log = Log::create("copy-stats-original-data").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        assert_eq!(objects.object_stat_defaults["bell.kq"], kq8_core::stats::Stats([1, 0, 0, 0, 0]));
        assert_eq!(objects.object_stat_defaults["condoor.kq"].0[0], kq8_core::stats::DOOR_HEALTH);
        assert_eq!(objects.object_stat_defaults["belstnd1.kq"], kq8_core::stats::Stats::default());
        assert!(objects.dormant.iter().any(|(file, name, _)| file == "bell.kq" && name.eq_ignore_ascii_case("bell")));
        assert!(objects.templates.iter().any(|t| t.file == "bell.kq"));
        assert!(!objects.object_stats.iter().any(|(name, _)| name.eq_ignore_ascii_case("bell")), "the unused bell must not start as a live object");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn original_named_effect_copies_and_a_replaced_startup_name_rebuild_separately() {
        use kq8_core::{collide::Placement, object_checkpoint::ObjectCopy};
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let world = World::open(&game, "Daventry").unwrap();
        let mut log = Log::create("ordinary-copy-original-data").unwrap();
        let (_, bytes) = world.load("boardpx.kq").unwrap().unwrap();
        let file = kq8_data::kq_text::parse(&bytes);
        assert_eq!(file[0].get("classType"), Some("KQAnimOnce"));
        let (_, script) = world.load("boardpx.cs").unwrap().unwrap();
        log.detail(String::from_utf8_lossy(&script));
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let copies = vec![
            ObjectCopy { file: "boardpx.kq".into(), name: "ZedProbe".into(), placement: Placement::at([100., 200., 300.]) },
            ObjectCopy { file: "boardpx.kq".into(), name: "AlphaProbe".into(), placement: Placement::at([400., 500., 600.]) },
            ObjectCopy { file: "drborded.kq".into(), name: "belstnd1".into(), placement: Placement::at([700., 800., 900.]) },
        ];
        let arrival = Arrival { no_name_from: 12, items: None, third_person_lists: None, exit_movement: None, kept_vars: vec![],
            gone: ["zedprobe".into(), "belstnd1".into()].into_iter().collect(),
            corpse_shapes: vec![], corpse_skins: vec![],
            came_in: vec!["boardpx.kq".into()], object_copies: copies.clone(), states: Default::default(),
            prop_placements: Default::default(), kept_maps: Default::default() };
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, Some(arrival), None);
        assert_eq!(objects.object_copies, copies, "creation order and aliases must survive");
        for copy in &copies {
            let placed: Vec<_> = objects.placed.iter().filter(|(p, _, unused)| !unused && p.name.eq_ignore_ascii_case(&copy.name)).collect();
            assert_eq!(placed.len(), 1, "copy {} must be present once", copy.name);
            assert_eq!(placed[0].0.position, copy.placement.position);
            assert!(objects.persistent_stat_objects.contains(&copy.name.to_ascii_lowercase()));
            assert_eq!(objects.known.iter().filter(|name| name.eq_ignore_ascii_case(&copy.name)).count(), 1);
        }
        assert!(objects.placed.iter().any(|(p, _, unused)| !unused && p.name.eq_ignore_ascii_case("boxsmx")), "legacy filename-only activation still loads its original name");
        assert!(objects.templates.iter().any(|t| t.file == "boardpx.kq"));
    }
}

#[cfg(test)]
mod regional_item_checks {
    use super::*;
    use kq8_core::item::{Place, RegionItems};

    fn arrival(no_name_from: usize, items: Option<ItemLoad>) -> Arrival {
        Arrival { no_name_from, items, third_person_lists: None, exit_movement: None, kept_vars: vec![],
            gone: Default::default(), corpse_shapes: vec![], corpse_skins: vec![], came_in: vec![], object_copies: vec![],
            states: Default::default(), prop_placements: Default::default(), kept_maps: Default::default() }
    }

    #[test]
    #[ignore = "reads the installed Swamp world"]
    fn saved_open_keepgate_remains_a_scripted_object_with_zero_collision() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
        let world = World::open(&game, "Swamp").unwrap();
        let mut log = Log::create("swamp-kept-gate-collision").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let mut saved = arrival(0, None);
        saved.states.insert("keepgate".into(), kq8_core::active::KeptState {
            name: "keepgate".into(), movement: "open".into(), phase: 1.0,
            waiting: None,
            placement: kq8_core::collide::Placement::at([159632.0, 24700.0, 6380.0]),
            collision_type: Some(0),
        });
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, Some(saved), None);
        let gate = objects.doors.iter().find(|door| door.placement.name.eq_ignore_ascii_case("keepgate"))
            .expect("saved keepgate must remain a scripted object");
        assert!(gate.object);
        assert_eq!(gate.collider_type, 0);
    }

    #[test]
    #[ignore = "reads the installed Swamp world"]
    fn older_open_keepgate_save_recovers_its_missing_collider() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
        let world = World::open(&game, "Swamp").unwrap();
        let mut log = Log::create("swamp-legacy-gate-collision").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let mut saved = arrival(0, None);
        saved.kept_vars.push(("Swamp::Tower::gateOpen".into(), "1".into()));
        saved.states.insert("keepgate".into(), kq8_core::active::KeptState {
            name: "keepgate".into(), movement: "open".into(), phase: 1.0,
            waiting: None,
            placement: kq8_core::collide::Placement::at([159632.0, 24700.0, 6380.0]),
            collision_type: None,
        });
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, Some(saved), None);
        let gate = objects.doors.iter().find(|door| door.placement.name.eq_ignore_ascii_case("keepgate"))
            .expect("open keepgate must recover its scripted role");
        assert!(gate.object);
        assert_eq!(gate.collider_type, 0);
    }

    #[test]
    fn legacy_gate_migration_requires_matching_world_flag_and_animation() {
        let mut saved = arrival(0, None);
        saved.kept_vars.push(("Swamp::Tower::gateOpen".into(), "1".into()));
        saved.states.insert("keepgate".into(), kq8_core::active::KeptState {
            name: "keepgate".into(), movement: "open".into(), phase: 1.0,
            waiting: None, placement: kq8_core::collide::Placement::at([0.0; 3]),
            collision_type: None,
        });
        let mut arrival = Some(saved);
        assert!(!super::restore_legacy_swamp_keepgate("Daventry", &mut arrival));
        assert_eq!(arrival.as_ref().unwrap().states["keepgate"].collision_type, None);
        arrival.as_mut().unwrap().states.get_mut("keepgate").unwrap().movement = "closed".into();
        assert!(!super::restore_legacy_swamp_keepgate("Swamp", &mut arrival));
        arrival.as_mut().unwrap().states.get_mut("keepgate").unwrap().movement = "open".into();
        assert!(super::restore_legacy_swamp_keepgate("Swamp", &mut arrival));
        assert_eq!(arrival.as_ref().unwrap().states["keepgate"].collision_type, Some(0));
        assert!(!super::restore_legacy_swamp_keepgate("Swamp", &mut arrival));
    }

    #[test]
    #[ignore = "reads the installed Daventry collision geometry"]
    fn fallen_tree_and_dock_use_the_same_surfaces_on_script_load_and_revisit() {
        use kq8_core::collide::{BallStack, ObjectHit};
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
        let world = World::open(&game, "Daventry").unwrap();
        let mut log = Log::create("mill-collision-comparison").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let original = load_objects(&game, &world, &ground.terrain, &mut log, Some(arrival(0, None)), None);
        let mut after_tree = arrival(0, None);
        after_tree.gone.insert("milltree".into());
        after_tree.came_in = ["milltre2.kq", "milltre3.kq", "dock3.kq"].into_iter().map(str::to_owned).collect();
        let restored = load_objects(&game, &world, &ground.terrain, &mut log, Some(after_tree), None);
        let (min, max) = kq8_core::connor_mover::CONNOR_BOX;
        let body = BallStack::from_box(min, max);
        for name in ["milltre2", "milltre3"] {
            let pending = original.waiting_collision[name].object.as_ref().unwrap();
            assert!(!original.objects.iter().any(|b| b.name.eq_ignore_ascii_case(name)));
            let live = restored.objects.iter().find(|b| b.name.eq_ignore_ascii_case(name)).unwrap();
            let top = pending.placement.to_world([
                (pending.min[0] + pending.max[0]) * 0.5, (pending.min[1] + pending.max[1]) * 0.5, pending.max[2],
            ]);
            let from = [top[0], top[1], top[2] + 600.];
            let to = [top[0], top[1], top[2] - 300.];
            let hit = |b: &kq8_core::collide::BoxCollider| match b.sweep(&body, from, to) {
                Some(ObjectHit::Contact(hit)) => hit,
                _ => panic!("Connor missed {name} at {top:?}"),
            };
            let prepared_hit = hit(pending);
            assert!(prepared_hit.normal[2] > 0.9);
            assert_eq!(prepared_hit.touch, hit(live).touch);
            println!("{name}: matching support at {:?}", prepared_hit.touch);
        }
        let (dock, _) = original.waiting_collision["dock3"].interior.as_ref().unwrap();
        assert!(!original.buildings.iter().any(|b| b.name.eq_ignore_ascii_case("dock3")));
        let restored_dock = restored.buildings.iter().find(|b| b.name.eq_ignore_ascii_case("dock3")).unwrap();
        let mut faces = 0;
        for x in (183000..190500).step_by(400) {
            for y in (214000..236200).step_by(400) {
                let from = [x as f32, y as f32, dock.world_max[2] + 1000.];
                let to = [from[0], from[1], dock.world_min[2] - 500.];
                let hits = [dock, restored_dock].map(|b| b.sweep(&body, from, to).map(|h| (h.touch, h.normal)));
                assert_eq!(hits[0], hits[1], "dock sweep from {from:?}");
                if hits[0].is_some_and(|(_, n)| n[2] > 0.8) { faces += 1; }
            }
        }
        assert!(faces > 0, "no floor on the original dock");
        println!("Dock3: {faces} matching walkable sweep contacts");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn daventry_region_restores_item_names_models_and_global_counter_before_init() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
        let world = World::open(&game, "Daventry").unwrap();
        let mut log = Log::create("regional-item-data").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let mut first = load_objects(&game, &world, &ground.terrain, &mut log, Some(arrival(0, None)), None);
        let ring = first.items.index("NoName3").unwrap();
        assert_eq!(first.items.objects[ring].script.as_deref(), Some("ring.cs"));
        first.items.objects[ring].hidden = true;
        let coins = first.items.index("NoName4").unwrap();
        assert_eq!(first.items.objects[coins].quantity, 6);
        first.items.objects[coins].place = Place::Carried("Connor".into());
        let place = Place::World { position: [158281.,305600.,9742.], angles: [0.,0.,1.5] };
        let created = first.items.make("SilverCoins", 7, place.clone()).unwrap().name.clone();
        let saved = RegionItems::capture(&first.items, &Default::default());
        assert!(saved.valid(first.items.no_name_counter()));
        drop(first);
        let returned = load_objects(&game, &world, &ground.terrain, &mut log,
            Some(arrival(1200, Some(ItemLoad::Region(saved)))), None);
        let ring = returned.items.get("NoName3").unwrap();
        assert!(ring.hidden && ring.script.as_deref() == Some("ring.cs"));
        assert!(returned.items.get("NoName4").is_none());
        let coins = returned.items.get(&created).unwrap();
        assert_eq!((coins.quantity, &coins.place), (7, &place));
        assert!(returned.item_shapes.keys().any(|k| k.eq_ignore_ascii_case(&coins.kind)));
        assert!(returned.items.click_box(coins).is_some());
        assert_eq!(returned.items.no_name_counter(), 1200, "reloading stored objects allocates no names");
    }
}

#[cfg(test)]
mod native_pickup_help_checks {
    use super::*;
    use kq8_core::connor_start::{self, StartLine};

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn installed_developer_scripts_consume_tutorial_bits_before_granting_items() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
        let mut log = Log::create("developer-item-help").unwrap();
        for name in ["DeadCity", "temple1"] {
            let world = World::open(&game, name).unwrap();
            let terrain = load_ground(&game, &world, &mut log).unwrap();
            let objects = load_objects(&game, &world, &terrain.terrain, &mut log, None, None);
            let stop = objects
                .connor_start
                .iter()
                .position(|line| {
                    matches!(line,
                StartLine::Command { words, .. } if words[0].eq_ignore_ascii_case("stopHelp"))
                })
                .unwrap();
            let first_grant = objects
                .connor_start
                .iter()
                .position(|line| {
                    matches!(line,
                StartLine::Item { at, .. } if at.to_ascii_lowercase().contains("constart.cs"))
                })
                .unwrap();
            assert!(
                stop < first_grant,
                "{name}: stopHelp must precede the seed inventory"
            );
            let mut sim = kq8_core::active::Active::new(
                objects.vars,
                vec![],
                vec![],
                objects.known,
                objects.scripts,
            );
            sim.world.items = objects.items;
            connor_start::run(&mut sim.world, &objects.connor_start);
            assert_eq!(sim.world.help_prompts.history(0).start_help, 127);
            sim.test_command("give Mushroom 1", "later receipt");
            assert!(
                sim.world
                    .help_prompts
                    .due(100, true, false, false)
                    .is_none(),
                "{name}: the consumed flag also suppresses a later ordinary pickup"
            );
        }
    }
}

#[cfg(test)]
mod spirit_trap_checks {
    use super::*;

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn original_deadcity_spirit_boxes_and_both_cue_lists_are_loaded() {
        let game=GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let world=World::open(&game,"DeadCity").unwrap();
        let mut log=Log::create("spirit-trap-data").unwrap();
        let ground=load_ground(&game,&world,&mut log).unwrap();
        let objects=load_objects(&game,&world,&ground.terrain,&mut log,None,None);
        let traps:Vec<_>=objects.traps.iter().map(|t| &t.settings).filter(|t| t.spirit.is_some()).collect();
        assert_eq!(traps.len(),4);
        for n in 1..=4 {
            let name=format!("spirtp{n}");
            let trap=traps.iter().find(|t| t.name.eq_ignore_ascii_case(&name)).unwrap();
            assert_eq!(trap.mask,4);
            assert_eq!(trap.spirit,Some(kq8_core::spirit_trap::SpiritTrap::default()));
            assert_eq!(trap.min,[-250.0,-400.0,0.0]); assert_eq!(trap.max,[250.0,400.0,3000.0]);
            assert!(objects.markers.iter().any(|m| m.name.eq_ignore_ascii_case(&name) && m.class==kq8_core::spirit_trap::CLASS));
        }
        for file in ["spiritst.kq","spirits2.kq"] {
            let (_,bytes)=world.load(file).unwrap().unwrap();
            let text=String::from_utf8_lossy(&bytes);
            let cues:Vec<_>=text.lines().filter_map(|line| line.split_once("KQCueEvent").map(|(_,tail)| tail.split_whitespace().next().unwrap())).collect();
            assert!(!cues.is_empty() && cues.contains(&"1") && cues.contains(&"2"));
            assert!(cues.iter().all(|cue| matches!(*cue,"1"|"2")),"{file}: no Cue 0 is authored");
        }
    }
}

#[cfg(test)]
#[path = "secondary_tile_data_tests.rs"]
mod secondary_tile_data_tests;

#[cfg(test)]
mod building_sightline_probes {
    use super::*;

    #[test]
    #[ignore = "read-only Barren geometry diagnostic; requires KQ8_GAME_DIR"]
    fn original_barbridg_ray_grid() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let world = World::open(&game, "Barren").unwrap();
        let mut log = Log::create("barren-pyrod5-sightline").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let bridge = objects.buildings.iter().find(|b| b.name.eq_ignore_ascii_case("barbridg"))
            .expect("installed barbridg collider");
        println!("barbridg bounds {:?}..{:?}", bridge.world_min, bridge.world_max);
        let target = [146906.53, 99937.81, 700.0];
        let raised_eye = [141226.0, 97624.0, 2193.0];
        assert!(bridge.line_hit(raised_eye, target).is_some());
        assert!(first_building(&objects.buildings, raised_eye,
            [target[0], target[1], 1300.0]).is_none());
        for (name, from) in [
            ("bypass50", [140041.0, 96398.0, 1921.0]),
            ("raised55", [141226.0, 97624.0, 2193.0]),
        ] {
            println!("observed {name} ray: barbridg={:?}; nearest={:?}",
                bridge.line_hit(from, target), first_building(&objects.buildings, from, target));
            for z in [700.0, 1000.0, 1300.0, 1600.0, 1900.0, 2200.0] {
                let aimed = [target[0], target[1], z];
                println!("observed {name} to target z={z:.0}: nearest={:?}",
                    first_building(&objects.buildings, from, aimed));
            }
        }
        for y in (96000..=108000).step_by(1000) {
            let row: Vec<_> = (138000..=150000).step_by(1000).map(|x| {
                let (x, y) = (x as f32, y as f32);
                let floor = ground.terrain.floor_at(x, y).map(|sample| sample.height).unwrap_or(0.0);
                let flags = ground.terrain.flags_at(x, y);
                let eye = [x - 1200.0, y - 2100.0, floor + 1400.0];
                let hit = first_building(&objects.buildings, eye, target);
                format!("{x:.0}:{floor:.0}/{flags:#x}/{}", hit.as_ref().map_or(".", |(n, _)| n.as_str()))
            }).collect();
            println!("y={y} {}", row.join(" "));
        }
    }

    #[test]
    #[ignore = "read-only Temple 2 sightline diagnostic; requires KQ8_GAME_DIR"]
    fn temple2_starthench1_pre_alert_sightlines() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let world = World::open(&game, "temple2").unwrap();
        let mut log = Log::create("temple2-starthench1-sightline").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let entry = [102494.0_f32, 80849.0];
        let star = [103958.0_f32, 92659.0];
        let entry_camera = [106239.0, 77538.0, 7450.0];
        assert!(first_building(&objects.buildings, entry_camera,
            [star[0], star[1], 7000.0]).is_some());
        let mut supported = 0;
        let mut in_range = 0;
        let mut candidates = Vec::new();
        for y in (76000..=99000).step_by(500) {
            for x in (92000..=113000).step_by(500) {
                let (x, y) = (x as f32, y as f32);
                let distance = ((x - star[0]).powi(2) + (y - star[1]).powi(2)).sqrt();
                if !(9300.0..=11700.0).contains(&distance) { continue; }
                let floor = objects.buildings.iter().filter_map(|b| {
                    b.line_hit([x, y, 8000.0], [x, y, 4500.0]).map(|p| p[2])
                }).max_by(f32::total_cmp);
                let Some(floor) = floor.filter(|z| (5900.0..=6200.0).contains(z)) else { continue; };
                supported += 1;
                let camera = [x + 3745.0, y - 3311.0, floor + 1400.0];
                let clear = [6700.0, 7000.0, 7300.0].iter().any(|z| {
                    first_building(&objects.buildings, camera, [star[0], star[1], *z]).is_none()
                });
                if !clear { continue; }
                in_range += 1;
                let from_entry = ((x - entry[0]).powi(2) + (y - entry[1]).powi(2)).sqrt();
                candidates.push((from_entry, [x, y, floor], distance));
            }
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("Temple 2 Starthench1: supported pre-alert samples {supported}, clear rays {in_range}");
        for (from_entry, at, from_star) in candidates.iter().take(20) {
            println!("candidate at ({:.0},{:.0},{:.0}), from entry {:.0}, from Starthench1 {:.0}",
                at[0], at[1], at[2], from_entry, from_star);
        }
        assert!(supported > 0, "Temple 2 search found no supported floor samples");
    }

    #[test]
    #[ignore = "read-only Temple 2 bow sightline diagnostic; requires KQ8_GAME_DIR"]
    fn temple2_henchbow1_separated_pre_alert_sightlines() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let world = World::open(&game, "temple2").unwrap();
        let mut log = Log::create("temple2-henchbow1-sightline").unwrap();
        let ground = load_ground(&game, &world, &mut log).unwrap();
        let objects = load_objects(&game, &world, &ground.terrain, &mut log, None, None);
        let entry = [102494.0_f32, 80849.0];
        let bow = [96355.0_f32, 92153.0];
        let star1 = [103958.0_f32, 92659.0];
        let star2 = [90758.0_f32, 92262.0];
        let mut supported = 0;
        let mut separated = 0;
        let mut candidates = Vec::new();
        for y in (76000..=100000).step_by(500) {
            for x in (90000..=113000).step_by(500) {
                let (x, y) = (x as f32, y as f32);
                let distance = |to: [f32; 2]| ((x - to[0]).powi(2) + (y - to[1]).powi(2)).sqrt();
                let from_bow = distance(bow);
                if !(8500.0..=11700.0).contains(&from_bow) { continue; }
                let floor = objects.buildings.iter().filter_map(|b| {
                    b.line_hit([x, y, 8000.0], [x, y, 4500.0]).map(|p| p[2])
                }).max_by(f32::total_cmp);
                let Some(floor) = floor.filter(|z| (5900.0..=6200.0).contains(z)) else { continue; };
                supported += 1;
                if distance(star1) <= 9300.0 || distance(star2) <= 9300.0 { continue; }
                separated += 1;
                let camera = [x + 3745.0, y - 3311.0, floor + 1400.0];
                let target = [bow[0], bow[1], 7000.0];
                if first_building(&objects.buildings, camera, target).is_some() ||
                    first_building(&objects.buildings, [x, y, floor + 1000.0], target).is_some() {
                    continue;
                }
                let from_entry = distance(entry);
                candidates.push((from_entry, [x, y, floor], from_bow));
            }
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("Temple 2 henchbow1: supported samples {supported}, separated from both Starthench guards {separated}, clear camera and projectile rays {}", candidates.len());
        for (from_entry, at, from_bow) in candidates.iter().take(20) {
            println!("candidate at ({:.0},{:.0},{:.0}), from entry {:.0}, from henchbow1 {:.0}",
                at[0], at[1], at[2], from_entry, from_bow);
        }
        assert!(supported > 0, "Temple 2 bow search found no supported floor samples");
    }

    fn first_building(
        buildings: &[kq8_core::collide::BuildingCollider],
        from: [f32; 3],
        to: [f32; 3],
    ) -> Option<(String, [f32; 3])> {
        buildings.iter().filter_map(|b| {
            let p = b.line_hit(from, to)?;
            let dist = (0..3).map(|k| (p[k] - from[k]).powi(2)).sum::<f32>();
            Some((b.name.clone(), p, dist))
        }).min_by(|a, b| a.2.total_cmp(&b.2)).map(|(n, p, _)| (n, p))
    }
}

#[cfg(test)]
mod original_snowmane_supply_audit {
    use super::*;

    #[test]
    #[ignore = "read-only original inventory/script audit; requires KQ8_GAME_DIR"]
    fn original_clarity_and_invisible_sources() {
        let game = GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for name in WORLDS {
            let world = World::open(&game, name).unwrap();
            for file in ["WorldInv.cs", "newWorld.cs"] {
                let Some(Ok((source, bytes))) = world.load(file) else { continue };
                for (line_number, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                    let lower = line.to_ascii_lowercase();
                    if lower.contains("clarity") || lower.contains("invisible") {
                        println!("{name}/{file} {source}:{}: {line}", line_number + 1);
                    }
                }
            }
        }
        let ice = World::open(&game, "IceWorld").unwrap();
        for (file, source, result) in ice.entries_ending(".cs") {
            let bytes = result.unwrap();
            for (line_number, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                let lower = line.to_ascii_lowercase();
                if lower.contains("clarity") || lower.contains("invisible") {
                    println!("IceWorld/{file} {source}:{}: {line}", line_number + 1);
                }
            }
        }
    }
}
