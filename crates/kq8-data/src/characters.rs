//! Characters (M4 step 4d-1): the people and creatures of class
//! `KQMonster` and `KQGeometryTalker`, as their files describe them.
//!
//! Rules from `docs/behaviour/characters.md` (session A, 2026-10-19):
//!
//! - Rule 1: the two character classes.
//! - Rule 3: a world's monster list (`monsters.kq`, `[Monsters]`,
//!   `KQMonsterManager`, `numMonsters`, `monster0`…): one line per
//!   character, fields separated by tabs, in the order name, type, team,
//!   extra health, extra damage, extra protection, extra experience, x,
//!   y, z, heading, dependents, movement, items held, items dropped, chase
//!   mode, alarm radius, birth delay, attack distance, attack delay. `@` =
//!   the type's value, `none` = none.
//! - Rule 4: the type names a line of `GAME/Kq/Monstats.mtl`
//!   (`KQMonsterTypeList`), whose `KQFile` column names the character's
//!   own `.kq` file; `type(a.bmp,b.bmp)` is a skin swap (draw `b` where
//!   the model uses `a`); quotes around a field are dropped; z −1 = on the
//!   ground; the movement field `none` (never wanders), `loop n x y z …`,
//!   `patrol n …`, `random`.
//! - Rule 6: the keys a character reads, with their defaults (rule 13:
//!   `flags` 0x10; rule 8: gravity on; rule 36: `shadowMask` 2; "Numbers
//!   and units": `wanders` 1, `birthDelay` 0).
//! - Rule 25: `lips=<section>` names a `KQLips` section with
//!   `lip0`…`lip7`; the face texture is `baseLip`, else `lip0`.
//! - Rule 27: the geometry mouth's movements.
//!
//! The column layout of the two lists was checked against the files'
//! own commented header lines (`;monsterX=` and `;typeX=`, data).

use crate::kq_text::{self, Section};
use crate::objects::{current_loop, movement_loops, CurrentLoop};

/// `flags` bit: `Stop` starts at a random frame and speed when Wait
/// begins (rule 13).
pub const RANDOM_STOP: u32 = 0x10;
/// A character's `flags` when its file has no `flags=` key (rule 13).
pub const DEFAULT_FLAGS: u32 = RANDOM_STOP;
/// A character's `shadowMask` when its file has none (rule 36).
pub const DEFAULT_SHADOW_MASK: u32 = 2;

/// The geometry mouth (rule 27): lip-sync code n (0–7) starts movement
/// `GEOMETRY_MOUTH[n]`; code 16 starts `rest` too.
pub const GEOMETRY_MOUTH: [&str; 8] = ["rest", "f", "m", "r", "w", "ih", "ah", "e"];

/// The movements gesture codes 8–15 ask for (rule 28); code 16 asks for
/// `stop`.
pub const GESTURES: [&str; 8] = ["gesturea", "gestureb", "gesturec", "gestured", "gesturee", "gesturef", "gestureg", "gestureh"];

/// The world's shadow mask when no script sets one (rule 36: the
/// program's own value).
pub const BUILT_IN_SHADOW_MASK: u32 = 1;

/// `setShadowMask <n>` in a start-up script such as `MASK/Options.cs`
/// (rule 36): the last value given, `None` if there is none.
pub fn shadow_mask_setting(script: &[u8]) -> Option<u32> {
    let text: String = script.iter().map(|&b| b as char).collect();
    let mut found = None;
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let mut words = line.split_whitespace();
        if words.next().is_some_and(|w| w.eq_ignore_ascii_case("setShadowMask")) {
            if let Some(v) = words.next().and_then(|v| v.parse::<f64>().ok()) {
                found = Some(v as u32);
            }
        }
    }
    found
}

/// Rule 36: an object casts a shadow when (the world's mask) AND (its own
/// `shadowMask`) is not 0, shadows are allowed (`allowShadows`), and it
/// is solid (`translucency` 256).
pub fn casts_shadow(world_mask: u32, own_mask: u32, allowed: bool, translucency: f32) -> bool {
    world_mask & own_mask != 0 && allowed && translucency >= 256.0
}

/// Character files with their movements in an external ANM. This includes
/// Dead City's Death (`talking.md` rule 18a) and Temple 4's Lucreto
/// (`fighting.md` rule 23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Monster,
    MandragorTree,
    MandragorRoot,
    DragonBody,
    DragonHead,
    GeometryTalker,
    Death,
    Lucreto,
    TowerSkeleton,
}

impl Class {
    /// `classType=` value → class, ignoring capitals; `None` for any
    /// other class.
    pub fn of(class_type: &str) -> Option<Self> {
        let c = class_type.trim();
        if c.eq_ignore_ascii_case("KQMonster") {
            Some(Class::Monster)
        } else if c.eq_ignore_ascii_case("KQMandragorTree") {
            Some(Class::MandragorTree)
        } else if c.eq_ignore_ascii_case("KQMandragorRoot") {
            Some(Class::MandragorRoot)
        } else if c.eq_ignore_ascii_case("KQDragonBody") {
            Some(Class::DragonBody)
        } else if c.eq_ignore_ascii_case("KQDragonHead") {
            Some(Class::DragonHead)
        } else if c.eq_ignore_ascii_case("KQGeometryTalker") {
            Some(Class::GeometryTalker)
        } else if c.eq_ignore_ascii_case("KQDeath") {
            Some(Class::Death)
        } else if c.eq_ignore_ascii_case("KQLucreto") {
            Some(Class::Lucreto)
        } else if c.eq_ignore_ascii_case("KQTowerSkeleton") {
            Some(Class::TowerSkeleton)
        } else {
            None
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Class::Monster => "KQMonster",
            Class::MandragorTree => "KQMandragorTree",
            Class::MandragorRoot => "KQMandragorRoot",
            Class::DragonBody => "KQDragonBody",
            Class::DragonHead => "KQDragonHead",
            Class::GeometryTalker => "KQGeometryTalker",
            Class::Death => "KQDeath",
            Class::Lucreto => "KQLucreto",
            Class::TowerSkeleton => "KQTowerSkeleton",
        }
    }
}

/// A field that may say `@` (the type's value).
#[derive(Debug, Clone, PartialEq)]
pub enum Field<T> {
    /// `@`.
    FromType,
    Value(T),
}

impl<T: Clone> Field<T> {
    /// The value, or `from_type` for `@`.
    pub fn or(&self, from_type: T) -> T {
        match self {
            Field::FromType => from_type,
            Field::Value(v) => v.clone(),
        }
    }
}

/// The movement field (rule 4). Wandering itself is M5; only whether the
/// character may wander and its points are kept.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Wander {
    /// `none`: never wanders.
    None,
    /// `loop n x y z …`: the n points in order.
    Loop(Vec<[f32; 3]>),
    /// `patrol n x y z …`: the n points, then back again (M5).
    Patrol(Vec<[f32; 3]>),
    /// `random`: no points.
    Random,
}

impl Wander {
    /// Reads the field; `Err` names what is wrong.
    pub fn parse(text: &str) -> Result<Self, String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let Some(first) = words.first() else { return Err("empty movement field".into()) };
        if first.eq_ignore_ascii_case("none") {
            return Ok(Wander::None);
        }
        if first.eq_ignore_ascii_case("random") {
            return Ok(Wander::Random);
        }
        let patrol = first.eq_ignore_ascii_case("patrol");
        if !patrol && !first.eq_ignore_ascii_case("loop") {
            return Err(format!("movement '{text}' is not none, loop, patrol or random"));
        }
        let n: usize = words.get(1).and_then(|w| w.parse().ok()).ok_or(format!("movement '{text}': no point count"))?;
        let numbers: Vec<f32> = words[2..].iter().map(|w| w.parse::<f32>()).collect::<Result<_, _>>().map_err(|_| format!("movement '{text}': a point is not numbers"))?;
        if numbers.len() < 3 * n {
            return Err(format!("movement '{text}': {n} points named, {} numbers given", numbers.len()));
        }
        let points = numbers.chunks(3).take(n).map(|c| [c[0], c[1], c[2]]).collect();
        Ok(if patrol { Wander::Patrol(points) } else { Wander::Loop(points) })
    }

    /// The character may wander once active (`wanders` 1, rule 4).
    pub fn wanders(&self) -> bool {
        !matches!(self, Wander::None)
    }
}

/// The chase mode field (`character-movement.md` rule 27): `chase a b`
/// sets home radius a and chase radius b; `guard` and `none` set both
/// to 0 (the character never moves after Connor).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChaseMode {
    Guard,
    None,
    Chase { home_radius: f32, chase_radius: f32 },
}

impl ChaseMode {
    /// Reads the field; `Err` names what is wrong.
    pub fn parse(text: &str) -> Result<Self, String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        match words.as_slice() {
            [w] if w.eq_ignore_ascii_case("guard") => Ok(ChaseMode::Guard),
            [w] if w.eq_ignore_ascii_case("none") => Ok(ChaseMode::None),
            [w, a, b, ..] if w.eq_ignore_ascii_case("chase") => match (a.parse(), b.parse()) {
                (Ok(home_radius), Ok(chase_radius)) => Ok(ChaseMode::Chase { home_radius, chase_radius }),
                _ => Err(format!("chase mode '{text}': the radii are not numbers")),
            },
            _ => Err(format!("chase mode '{text}' is not guard, none or chase <home> <chase>")),
        }
    }

    /// (home radius, chase radius).
    pub fn radii(&self) -> (f32, f32) {
        match *self {
            ChaseMode::Chase { home_radius, chase_radius } => (home_radius, chase_radius),
            _ => (0.0, 0.0),
        }
    }
}

/// The first number of a field (`attackDist` can carry more:
/// `slime`'s `5000 0.4 3.0`; only the distance is used here).
fn first_number(text: &str) -> Option<f32> {
    text.split_whitespace().next()?.parse().ok()
}

/// The attack distance field's second and third numbers, `tooClose
/// farEnough` (`fighting.md` rule 37: `slime`'s `5000 0.4 3.0`); `None`
/// when the field has only the distance.
fn more_numbers(text: &str) -> Option<[f32; 2]> {
    let w: Vec<f32> = text.split_whitespace().skip(1).filter_map(|w| w.parse().ok()).collect();
    (w.len() >= 2).then(|| [w[0], w[1]])
}

/// One entry of an item list (`invHold`, `invDrop`): the type as written
/// (the `INVITEM_` prefix may be missing, `items.md` rule 2) and how many
/// (`SilverCoins(3)` = 3; `fighting.md` rule 31).
#[derive(Debug, Clone, PartialEq)]
pub struct ItemEntry {
    pub name: String,
    pub quantity: i64,
}

/// An item list field (`fighting.md` rules 2, 31): comma separated,
/// quotes allowed; `none` and `@` (and empty) are no items.
pub fn item_entries(text: &str) -> Vec<ItemEntry> {
    let t = unquote(text);
    if t.is_empty() || t == "@" || t.eq_ignore_ascii_case("none") {
        return Vec::new();
    }
    t.split(',')
        .map(unquote)
        .filter(|w| !w.is_empty() && *w != "@" && !w.eq_ignore_ascii_case("none"))
        .map(|w| match w.split_once('(') {
            Some((n, rest)) => ItemEntry { name: n.trim().to_string(), quantity: rest.trim_end_matches(')').trim().parse().unwrap_or(1) },
            None => ItemEntry { name: w.to_string(), quantity: 1 },
        })
        .collect()
}

/// A whole-number column that may be `@` (counted as 0, `fighting.md`
/// rule 2).
fn whole_or_zero(text: &str) -> Result<i64, String> {
    if text == "@" || text.is_empty() {
        return Ok(0);
    }
    text.parse::<f64>().map(|v| v as i64).map_err(|_| format!("'{text}' is not a number"))
}

/// Field positions in a `monsterN=` value (rule 3).
mod line {
    pub const NAME: usize = 0;
    pub const TYPE: usize = 1;
    pub const TEAM: usize = 2;
    pub const EXTRA: usize = 3;
    pub const X: usize = 7;
    pub const HEADING: usize = 10;
    pub const MOVEMENT: usize = 12;
    pub const INV_HOLD: usize = 13;
    pub const INV_DROP: usize = 14;
    pub const CHASE_MODE: usize = 15;
    pub const ALARM_RADIUS: usize = 16;
    pub const BIRTH_DELAY: usize = 17;
    pub const ATTACK_DIST: usize = 18;
    pub const ATTACK_DELAY: usize = 19;
    pub const COUNT: usize = 20;
}

/// Field positions in a `typeN=` value of `Monstats.mtl` (its own header
/// line `;typeX=`, data).
mod kind {
    pub const CLASS: usize = 0;
    pub const NAME: usize = 1;
    pub const HEALTH: usize = 2;
    pub const FILE: usize = 6;
    pub const MOVEMENT: usize = 7;
    pub const INV_HOLD: usize = 8;
    pub const INV_DROP: usize = 9;
    pub const CHASE_MODE: usize = 10;
    pub const ALARM_RADIUS: usize = 11;
    pub const BIRTH_DELAY: usize = 12;
    pub const ATTACK_DIST: usize = 13;
    pub const ATTACK_DELAY: usize = 14;
    pub const COUNT: usize = 15;
}

/// A field with surrounding quotes dropped (rule 4).
fn unquote(field: &str) -> &str {
    let f = field.trim();
    f.strip_prefix('"').and_then(|f| f.strip_suffix('"')).unwrap_or(f).trim()
}

/// A number field that may be `@`.
fn number_field(text: &str, what: &str) -> Result<Field<f32>, String> {
    if text == "@" {
        return Ok(Field::FromType);
    }
    text.parse().map(Field::Value).map_err(|_| format!("{what} '{text}' is not a number"))
}

/// One line of a world's monster list (rules 3, 4).
#[derive(Debug, Clone, PartialEq)]
pub struct MonsterLine {
    /// The key it was read from, e.g. `monster17`.
    pub key: String,
    pub name: String,
    /// The type's name, before any bracket (`sprigan` for
    /// `"sprigan(test2.bmp,test3.bmp)"`).
    pub type_name: String,
    /// The skin swap of the type field: (texture in the model, texture
    /// drawn instead).
    pub skin: Option<(String, String)>,
    /// x, y, z; z −1 = on the ground (rule 4).
    pub position: [f32; 3],
    pub heading: f32,
    /// The movement field; `@` = the type's.
    pub movement: Field<Wander>,
    pub alarm_radius: Field<f32>,
    pub birth_delay: Field<f32>,
    /// The team (`windguys`); `None` for `@` or empty (the type list has
    /// no team column).
    pub team: Option<String>,
    /// `guard`, `none`, `chase a b`; `@` = the type's.
    pub chase: Field<ChaseMode>,
    /// The attack distance (first number); `@` = the type's.
    pub attack_dist: Field<f32>,
    /// The fight (`fighting.md` rules 2, 31, 37; M5 5c-1): `xtraHealth`,
    /// `xtraDamage`, `xtraProtect`, `xtraExp` (`@` = 0); the items it
    /// holds and drops; `attackDelay` (`@` = the type's); the attack
    /// distance's `tooClose farEnough`, if given.
    pub extra: [i64; 4],
    pub inv_hold: Vec<ItemEntry>,
    pub inv_drop: Vec<ItemEntry>,
    pub attack_delay: Field<f32>,
    pub attack_more: Option<[f32; 2]>,
}

impl MonsterLine {
    /// The script's `KQMonster::add` accepts either a full monster-list
    /// value or only name and type (characters.md rule 4). The script
    /// interpreter has already split quoted fields into individual words.
    pub fn from_command(words: &[String]) -> Result<Self, String> {
        match words {
            [name, type_name] if !name.is_empty() && !type_name.is_empty() => {
                let (type_name, skin) = split_skin(unquote(type_name))?;
                Ok(Self {
                    key: "KQMonster::add".into(),
                    name: name.clone(),
                    type_name,
                    skin,
                    position: [0.0; 3],
                    heading: 0.0,
                    movement: Field::FromType,
                    alarm_radius: Field::FromType,
                    birth_delay: Field::FromType,
                    team: None,
                    chase: Field::FromType,
                    attack_dist: Field::FromType,
                    extra: [0; 4],
                    inv_hold: Vec::new(),
                    inv_drop: Vec::new(),
                    attack_delay: Field::FromType,
                    attack_more: None,
                })
            }
            fields if fields.len() == line::COUNT => Self::parse("KQMonster::add", &fields.join("\t")),
            fields => Err(format!("KQMonster::add: {} fields, expected 2 or {}", fields.len(), line::COUNT)),
        }
    }

    /// Reads one `monsterN=` value.
    pub fn parse(key: &str, value: &str) -> Result<Self, String> {
        let fields: Vec<&str> = value.split('\t').map(unquote).collect();
        if fields.len() < line::COUNT {
            return Err(format!("{key}: {} fields, {} expected", fields.len(), line::COUNT));
        }
        let (type_name, skin) = split_skin(fields[line::TYPE]).map_err(|e| format!("{key}: {e}"))?;
        let mut position = [0.0; 3];
        for (k, v) in position.iter_mut().enumerate() {
            let text = fields[line::X + k];
            *v = text.parse().map_err(|_| format!("{key}: {} '{text}' is not a number", ["x", "y", "z"][k]))?;
        }
        let heading_text = fields[line::HEADING];
        let heading = heading_text.parse().map_err(|_| format!("{key}: heading '{heading_text}' is not a number"))?;
        let movement = match fields[line::MOVEMENT] {
            "@" => Field::FromType,
            m => Field::Value(Wander::parse(m).map_err(|e| format!("{key}: {e}"))?),
        };
        let chase = match fields[line::CHASE_MODE] {
            "@" => Field::FromType,
            c => Field::Value(ChaseMode::parse(c).map_err(|e| format!("{key}: {e}"))?),
        };
        let attack_dist = match fields[line::ATTACK_DIST] {
            "@" => Field::FromType,
            a => Field::Value(first_number(a).ok_or(format!("{key}: attack distance '{a}' is not a number"))?),
        };
        let team = Some(fields[line::TEAM]).filter(|t| !t.is_empty() && *t != "@").map(str::to_string);
        let mut extra = [0i64; 4];
        for (k, v) in extra.iter_mut().enumerate() {
            *v = whole_or_zero(fields[line::EXTRA + k]).map_err(|e| format!("{key}: {} {e}", ["xtraHealth", "xtraDamage", "xtraProtect", "xtraExp"][k]))?;
        }
        Ok(MonsterLine {
            extra,
            inv_hold: item_entries(fields[line::INV_HOLD]),
            inv_drop: item_entries(fields[line::INV_DROP]),
            attack_delay: number_field(fields[line::ATTACK_DELAY], "attack delay").map_err(|e| format!("{key}: {e}"))?,
            attack_more: more_numbers(fields[line::ATTACK_DIST]),
            team,
            chase,
            attack_dist,
            key: key.to_string(),
            name: fields[line::NAME].to_string(),
            type_name,
            skin,
            position,
            heading,
            movement,
            alarm_radius: number_field(fields[line::ALARM_RADIUS], "alarm radius").map_err(|e| format!("{key}: {e}"))?,
            birth_delay: number_field(fields[line::BIRTH_DELAY], "birth delay").map_err(|e| format!("{key}: {e}"))?,
        })
    }
}

/// `type(a.bmp,b.bmp)` → (`type`, Some((a.bmp, b.bmp))) (rule 4).
fn split_skin(field: &str) -> Result<(String, Option<(String, String)>), String> {
    let Some((name, rest)) = field.split_once('(') else { return Ok((field.trim().to_string(), None)) };
    let inner = rest.strip_suffix(')').ok_or(format!("type '{field}' has no closing bracket"))?;
    let (from, to) = inner.split_once(',').ok_or(format!("type '{field}': skin swap without a comma"))?;
    Ok((name.trim().to_string(), Some((from.trim().to_string(), to.trim().to_string()))))
}

/// A world's monster list (rule 3), with the lines that could not be read.
#[derive(Debug, Clone, Default)]
pub struct MonsterList {
    /// The section's name, e.g. `Monsters`.
    pub name: String,
    /// `numMonsters`, if given.
    pub declared: Option<usize>,
    pub lines: Vec<MonsterLine>,
}

impl MonsterList {
    /// Reads `monster0` … `monster<numMonsters − 1>` of the section.
    pub fn from_section(s: &Section) -> (Self, Vec<String>) {
        let mut problems = Vec::new();
        let declared = match s.number("numMonsters") {
            Some(Ok(n)) if n >= 0.0 => Some(n as usize),
            Some(_) => {
                problems.push(format!("[{}] numMonsters is not a count", s.name));
                None
            }
            None => {
                problems.push(format!("[{}] has no numMonsters", s.name));
                None
            }
        };
        let mut lines = Vec::new();
        for k in 0..declared.unwrap_or(0) {
            let key = format!("monster{k}");
            match s.get(&key) {
                None => problems.push(format!("[{}] has no {key}", s.name)),
                Some(v) => match MonsterLine::parse(&key, v) {
                    Ok(l) => lines.push(l),
                    Err(e) => problems.push(e),
                },
            }
        }
        (MonsterList { name: s.name.clone(), declared, lines }, problems)
    }
}

/// A line of `GAME/Kq/Monstats.mtl` (rule 4).
#[derive(Debug, Clone, PartialEq)]
pub struct MonsterType {
    /// The key it was read from, e.g. `type4`.
    pub key: String,
    /// `KQMonsterType` in every line of the data.
    pub class: String,
    /// `goblin2`.
    pub name: String,
    /// The character's own `.kq` file (`KQFile`), e.g. `goblin2.kq`.
    pub file: String,
    pub movement: Wander,
    pub alarm_radius: f32,
    pub birth_delay: f32,
    pub chase: ChaseMode,
    pub attack_dist: f32,
    /// The fight (`fighting.md` rules 2, 31, 37; M5 5c-1): `Health`,
    /// `Damage`, `Protect`, `Experience`; the items it holds and drops;
    /// `attackDelay`; the attack distance's `tooClose farEnough`.
    pub stats: [i64; 4],
    pub inv_hold: Vec<ItemEntry>,
    pub inv_drop: Vec<ItemEntry>,
    pub attack_delay: f32,
    pub attack_more: Option<[f32; 2]>,
}

/// The type list (rule 4).
#[derive(Debug, Clone, Default)]
pub struct MonsterTypes {
    pub declared: Option<usize>,
    pub types: Vec<MonsterType>,
}

impl MonsterTypes {
    /// Reads `type0` … `type<numTypes − 1>` of the file's first section.
    pub fn parse(bytes: &[u8]) -> (Self, Vec<String>) {
        let file = kq_text::parse(bytes);
        let mut problems = Vec::new();
        let Some(s) = file.first() else { return (Self::default(), vec!["the type list has no section".into()]) };
        let declared = s.number("numTypes").and_then(Result::ok).filter(|n| *n >= 0.0).map(|n| n as usize);
        if declared.is_none() {
            problems.push(format!("[{}] has no numTypes count", s.name));
        }
        let mut types = Vec::new();
        for k in 0..declared.unwrap_or(0) {
            let key = format!("type{k}");
            let Some(v) = s.get(&key) else {
                problems.push(format!("[{}] has no {key}", s.name));
                continue;
            };
            let f: Vec<&str> = v.split('\t').map(unquote).collect();
            if f.len() < kind::COUNT {
                problems.push(format!("{key}: {} fields, {} expected", f.len(), kind::COUNT));
                continue;
            }
            let number = |i: usize, what: &str| f[i].parse::<f32>().map_err(|_| format!("{key}: {what} '{}' is not a number", f[i]));
            let read = || -> Result<MonsterType, String> {
                Ok(MonsterType {
                    key: key.clone(),
                    class: f[kind::CLASS].to_string(),
                    name: f[kind::NAME].to_string(),
                    file: f[kind::FILE].to_string(),
                    movement: Wander::parse(f[kind::MOVEMENT]).map_err(|e| format!("{key}: {e}"))?,
                    alarm_radius: number(kind::ALARM_RADIUS, "alarm radius")?,
                    birth_delay: number(kind::BIRTH_DELAY, "birth delay")?,
                    chase: ChaseMode::parse(f[kind::CHASE_MODE]).map_err(|e| format!("{key}: {e}"))?,
                    attack_dist: first_number(f[kind::ATTACK_DIST]).ok_or(format!("{key}: attack distance '{}' is not a number", f[kind::ATTACK_DIST]))?,
                    stats: {
                        let mut st = [0i64; 4];
                        for (k, v) in st.iter_mut().enumerate() {
                            *v = whole_or_zero(f[kind::HEALTH + k]).map_err(|e| format!("{key}: {} {e}", ["Health", "Damage", "Protect", "Experience"][k]))?;
                        }
                        st
                    },
                    inv_hold: item_entries(f[kind::INV_HOLD]),
                    inv_drop: item_entries(f[kind::INV_DROP]),
                    attack_delay: number(kind::ATTACK_DELAY, "attack delay")?,
                    attack_more: more_numbers(f[kind::ATTACK_DIST]),
                })
            };
            match read() {
                Ok(t) => types.push(t),
                Err(e) => problems.push(e),
            }
        }
        (MonsterTypes { declared, types }, problems)
    }

    /// The type called `name`: exact first, then ignoring capitals (the
    /// note does not say; `character-verify` counts how often the second
    /// is needed). The bool is true when only the second matched.
    pub fn find(&self, name: &str) -> Option<(&MonsterType, bool)> {
        if let Some(t) = self.types.iter().find(|t| t.name == name) {
            return Some((t, false));
        }
        self.types.iter().find(|t| t.name.eq_ignore_ascii_case(name)).map(|t| (t, true))
    }
}

/// The keys a character reads (rule 6), with their defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterKeys {
    pub class: Class,
    pub tower: Option<TowerKeys>,
    /// Root position relative to its sibling Mandragor tree, in the tree's axes.
    pub mandragor_offset: Option<[f32; 3]>,
    /// Seconds between a Mandragor root's `die` ending and its next `birth`.
    pub mandragor_rebirth_delay: Option<f32>,
    /// Horizontal response radius and push distance for a Mandragor root.
    pub mandragor_too_close: Option<f32>,
    pub mandragor_repel_dist: Option<f32>,
    /// Seconds before a temporarily defeated Dragon head starts rebirth.
    pub dragon_dead_pause: Option<f32>,
    /// Dragon head bite reach; its fire Do uses the ordinary attack distance.
    pub dragon_bite_rad: Option<f32>,
    /// Authored visual effect file named for a Dragon head's attack2.
    pub dragon_fire_file: Option<String>,
    /// Model-space launch points used if the attack frame lacks the projectile's mesh.
    pub shoot_offsets: Vec<(String, [f32; 3])>,
    /// `animFile=`: its movement list.
    pub anim_file: Option<String>,
    /// `idleAnimFile=`: fidgets, only for active characters (M5).
    pub idle_anim_file: Option<String>,
    /// `lips=`: the `KQLips` section's name.
    pub lips: Option<String>,
    /// `baseLip=`: the face texture, if not `lip0`.
    pub base_lip: Option<String>,
    /// `flags=` (replaces the default 0x10, rule 13); a value that is not
    /// a whole number counts as 0, as for objects.
    pub flags: u32,
    /// `monUseGravity=` (default on except the DragonHead and Mandragor
    /// constructors, character-movement.md rule 8 and dragon.md Q226).
    pub gravity: bool,
    /// `noTurn=1` blocks every turn (rule 23).
    pub no_turn: bool,
    /// `wanders=` (default 1).
    pub wanders: bool,
    /// `monsterType=`: the box's name (rule 9).
    pub monster_type: Option<String>,
    /// `shadowMask=` (default 2, rule 36).
    pub shadow_mask: u32,
    /// `flyingObject=1` (M5).
    pub flying: bool,
    /// `birthDelay=` (default 0, rule 12).
    pub birth_delay: f32,
    /// `alarmRadius=`, if given (M5).
    pub alarm_radius: Option<f32>,
    /// `originalBmp=` / `alternateBmp=` (rule 4): the skin swap.
    pub skin: Option<(String, String)>,
    /// `stepUpAmount=` / `stepDownAmount=`, if given (rule 8).
    pub step_up: Option<f32>,
    pub step_down: Option<f32>,
    /// `colliderType=` / `colliderMask=`, else the character's own
    /// defaults 0x42 / 0x281F (rule 8, Q122).
    pub collider_type: u32,
    pub collider_mask: u32,
    /// Explicit collisionShape=2. Missing keys retain the normal character stack.
    pub box_collision: bool,
    /// `GBMsg`, `GBNoun`, `GBVerb`, `GBCase`, `GBSeq`: the goodbye line
    /// (`conversation.md` rule 20); `None` when file and noun are both 0
    /// (a missing key counts as 0).
    pub goodbye: Option<crate::msg::Tuple>,
    /// `WBMsg`…`WBSeq`: the welcome-back line (rule 20).
    pub welcome_back: Option<crate::msg::Tuple>,
    /// `AlarmMsg`…`AlarmSeq` and `AlarmEnd`: the line run spoken on
    /// first alarm (`character-movement.md` rule 23).
    pub alarm_line: Option<(crate::msg::Tuple, u8)>,
    /// `SurpriseMsg`…`SurpriseSeq` and `SurpriseNSeq`: the authored
    /// unseen-hit speech data (`fighting.md` rule 25, Q214). The second
    /// value is retained as written; selection belongs to combat.
    pub surprise_line: Option<(crate::msg::Tuple, u8)>,
    /// `homeRadius=`, `chaseRadius=`, `attackDist=`, if given
    /// (`character-movement.md` rules 25, 27).
    pub home_radius: Option<f32>,
    pub chase_radius: Option<f32>,
    pub attack_dist: Option<f32>,
    /// `team=`, if given (rules 20, 24).
    pub team: Option<String>,
    /// `canAlwaysSeeConner=1`: the sight test is skipped (rule 20).
    pub can_always_see: bool,
    /// `wanderAndStop=1`: stops wandering at the end of its points (rule 11).
    pub wander_and_stop: bool,
    /// `doMode=` (ranged characters, the fight study).
    pub do_mode: i32,
    /// The fight (`fighting.md` "Data used"; M5 5c-1): the corpse shapes
    /// (rule 32), the ouch sound (rule 24), the flinch (rule 23), fleeing
    /// (rule 37). `None` = not in the file (the rule's default applies).
    pub dead_dts: Option<String>,
    pub ided_kqs: Option<String>,
    pub projd_kqs: Option<String>,
    pub ouch_sound: Option<String>,
    pub normal_react_percent: Option<f32>,
    pub special_react_anim: Option<String>,
    pub special_react_percent: Option<f32>,
    pub likely_to_flee: Option<f32>,
    pub must_flee: bool,
    /// `reactPause` (in the data, not in `fighting.md`: Q136; none in
    /// Daventry). Read for the log only.
    pub react_pause: Option<f32>,
    /// KQLucreto's distance for exchanging the close and ranged actors.
    pub lucreto_change_dist: Option<f32>,
}

/// A character's own collision type and mask when its file sets none
/// (`characters.md` rule 8, Q122).
pub const CHARACTER_TYPE: u32 = 0x42;
pub const CHARACTER_MASK: u32 = 0x281F;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TowerKeys {
    pub real_alarm: f32,
    pub stun_pause: f64,
    pub react_pause: f64,
    pub move_time: f64,
}

pub fn shoot_offsets(section: &Section) -> Vec<(String, [f32; 3])> {
    section.entries.iter().filter(|(key, _)| key.to_ascii_lowercase().starts_with("shootoffsets")).filter_map(|(_, value)| {
        let mut words = value.split_whitespace();
        Some((words.next()?.to_string(), [words.next()?.parse().ok()?, words.next()?.parse().ok()?, words.next()?.parse().ok()?]))
    }).collect()
}

impl CharacterKeys {
    /// `None` when the section is not a character.
    pub fn from_section(s: &Section) -> Option<Self> {
        let class = Class::of(s.get("classType")?)?;
        let text = |k: &str| s.get(k).map(|v| v.split(|c: char| c.is_whitespace() || c == '#').next().unwrap_or("").to_string()).filter(|v| !v.is_empty());
        let number = |k: &str| s.number(k).and_then(Result::ok);
        let switch = |k: &str, default: bool| number(k).map_or(default, |v| v != 0.0);
        let mandragor = matches!(class, Class::MandragorTree | Class::MandragorRoot);
        Some(CharacterKeys {
            tower: (class == Class::TowerSkeleton).then(|| TowerKeys {
                real_alarm: number("realAlarm").unwrap_or(0.) as f32,
                stun_pause: number("stunPause").unwrap_or(3.),
                react_pause: number("reactPause").unwrap_or(2.),
                move_time: number("moveTime").unwrap_or(0.),
            }),
            shoot_offsets: shoot_offsets(s),
            mandragor_offset: (class == Class::MandragorRoot).then(|| {
                Some([
                    number("offsetX")? as f32,
                    number("offsetY")? as f32,
                    number("offsetZ")? as f32,
                ])
            }).flatten(),
            mandragor_rebirth_delay: (class == Class::MandragorRoot).then(|| number("rebirthDelay").map(|v| v as f32)).flatten(),
            mandragor_too_close: (class == Class::MandragorRoot).then(|| number("tooClose").map(|v| v as f32)).flatten(),
            mandragor_repel_dist: (class == Class::MandragorRoot).then(|| number("repelDist").map(|v| v as f32)).flatten(),
            dragon_dead_pause: (class == Class::DragonHead).then(|| number("deadPause").unwrap_or(3.0) as f32),
            dragon_bite_rad: (class == Class::DragonHead).then(|| number("biteRad").unwrap_or(250.0) as f32),
            dragon_fire_file: (class == Class::DragonHead).then(|| text("fireFile")).flatten(),
            class,
            anim_file: text("animFile"),
            idle_anim_file: text("idleAnimFile"),
            lips: text("lips"),
            base_lip: text("baseLip"),
            flags: s.get("flags").map_or(DEFAULT_FLAGS, |f| f.trim().parse::<i64>().unwrap_or(0) as u32),
            gravity: !mandragor && switch("monUseGravity", class != Class::DragonHead),
            no_turn: switch("noTurn", false),
            wanders: switch("wanders", true),
            monster_type: text("monsterType"),
            shadow_mask: number("shadowMask").map_or(DEFAULT_SHADOW_MASK, |v| v as u32),
            flying: switch("flyingObject", false),
            birth_delay: number("birthDelay").map_or(0.0, |v| v as f32),
            alarm_radius: number("alarmRadius").map(|v| v as f32),
            skin: text("originalBmp").zip(text("alternateBmp")),
            step_up: number("stepUpAmount").map(|v| v as f32),
            step_down: number("stepDownAmount").map(|v| v as f32),
            collider_type: number("colliderType").map_or(if mandragor || class == Class::DragonHead { 0x4042 } else { CHARACTER_TYPE }, |v| v as i64 as u32),
            collider_mask: number("colliderMask").map_or(CHARACTER_MASK, |v| v as i64 as u32),
            box_collision: number("collisionShape") == Some(2.0),
            goodbye: line_keys(s, "GB"),
            welcome_back: line_keys(s, "WB"),
            alarm_line: alarm_line_keys(s),
            surprise_line: line_keys(s, "Surprise").map(|first| (first, number("SurpriseNSeq").unwrap_or(0.0) as u8)),
            home_radius: number("homeRadius").map(|v| v as f32),
            chase_radius: number("chaseRadius").map(|v| v as f32),
            attack_dist: number("attackDist").map(|v| v as f32),
            team: text("team"),
            can_always_see: switch("canAlwaysSeeConner", false),
            wander_and_stop: switch("wanderAndStop", false),
            do_mode: number("doMode").map_or(0, |v| v as i32),
            dead_dts: text("deadDts"),
            ided_kqs: text("idedKqs"),
            projd_kqs: text("projdKqs"),
            ouch_sound: text("ouchSound"),
            normal_react_percent: number("normalReactPercent").map(|v| v as f32),
            special_react_anim: text("specialReactAnim"),
            special_react_percent: number("specialReactPercent").map(|v| v as f32),
            likely_to_flee: number("likelyToFlee").map(|v| v as f32),
            must_flee: switch("mustFlee", false),
            react_pause: number("reactPause").map(|v| v as f32),
            lucreto_change_dist: (class == Class::Lucreto).then(|| number("changeDist").unwrap_or(2000.) as f32),
        })
    }

    /// `flags` bit 0x10: `Stop` at a random frame and speed (rule 13).
    pub fn random_stop(&self) -> bool {
        self.flags & RANDOM_STOP != 0
    }
}

/// `<p>Msg`, `<p>Noun`, `<p>Verb`, `<p>Case`, `<p>Seq` as a line
/// (`conversation.md` rule 20): a missing key is 0; file and noun both 0
/// = no line.
fn line_keys(s: &Section, p: &str) -> Option<crate::msg::Tuple> {
    let n = |k: &str| s.number(&format!("{p}{k}")).and_then(Result::ok).unwrap_or(0.0) as i64;
    let t = crate::msg::Tuple::new(n("Msg") as u16, n("Noun") as u8, n("Verb") as u8, n("Case") as u8, n("Seq") as u8);
    (t.file != 0 || t.noun != 0).then_some(t)
}

/// Q213: keyed alarm speech is admitted by `AlarmMsg + AlarmSeq`, not
/// the generic nonzero-file-or-noun check used by conversation lines.
fn alarm_line_keys(s: &Section) -> Option<(crate::msg::Tuple, u8)> {
    let n = |k: &str| s.number(k).and_then(Result::ok).unwrap_or(0.0) as i64;
    let msg = n("AlarmMsg");
    let seq = n("AlarmSeq");
    if msg + seq == 0 { return None; }
    let first = crate::msg::Tuple::new(msg as u16, n("AlarmNoun") as u8,
        n("AlarmVerb") as u8, n("AlarmCase") as u8, seq as u8);
    Some((first, s.number("AlarmEnd").and_then(Result::ok).map_or(first.seq, |end| end as u8)))
}

/// The mouth (rule 25): the face texture and `lip0`…`lip7`.
#[derive(Debug, Clone, PartialEq)]
pub struct Lips {
    /// The section named by `lips=`.
    pub section: String,
    /// `baseLip`, else `lip0`.
    pub face: String,
    /// `lip0`…`lip7`; `None` where the section has no such key.
    pub shapes: [Option<String>; 8],
}

impl Lips {
    /// The `KQLips` section `keys.lips` names, looked up in `file`;
    /// `None` without `lips=`, `Err` when the section is missing or has
    /// neither `baseLip` nor `lip0`.
    pub fn of(file: &[Section], keys: &CharacterKeys) -> Option<Result<Self, String>> {
        let name = keys.lips.as_deref()?;
        let Some(s) = file.iter().find(|s| s.name.eq_ignore_ascii_case(name)) else {
            return Some(Err(format!("lips={name}: no section [{name}] in the file")));
        };
        let shapes: [Option<String>; 8] = std::array::from_fn(|n| s.get(&format!("lip{n}")).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()));
        let face = keys.base_lip.clone().or_else(|| shapes[0].clone());
        Some(match face {
            Some(face) => Ok(Lips { section: s.name.clone(), face, shapes }),
            None => Err(format!("[{name}] has no lip0 and the character no baseLip")),
        })
    }

    /// The texture drawn for mouth shape `n`: `lip<n>`, `lip0` for 8 or
    /// more (rule 25); `None` if the section lacks it.
    pub fn texture(&self, n: u16) -> Option<&str> {
        let n = if n > 7 { 0 } else { n as usize };
        self.shapes[n].as_deref()
    }
}

/// Connor.kq selects a different set of movement files for each view (Q193).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ConnorAnimLists {
    pub stowed: Option<String>,
    pub hand: Vec<(String, String)>,
    pub ranged: Vec<(String, String)>,
}

impl ConnorAnimLists {
    pub fn from_file(file: &[Section], actor: &Section, first_person: bool) -> Self {
        let [stowed, hand, ranged] = if first_person {
            ["FpAnimList", "ShortFpAnimList", "LongFpAnimList"]
        } else {
            ["AnimList", "ShortAnimList", "LongAnimList"]
        };
        let read = |key: &str| -> Vec<(String, String)> {
            let Some(list) = actor
                .get(key)
                .and_then(|name| file.iter().find(|s| s.name.eq_ignore_ascii_case(name.trim())))
            else {
                return Vec::new();
            };
            let mut rows = Vec::new();
            for (key, value) in &list.entries {
                let Some(index) = key
                    .to_ascii_lowercase()
                    .strip_prefix("animlist")
                    .and_then(|n| n.parse::<usize>().ok())
                else {
                    continue;
                };
                let mut words = value.split_whitespace();
                if let (Some(item), Some(filename)) = (words.next(), words.next()) {
                    rows.push((index, (item.to_owned(), filename.to_owned())));
                }
            }
            rows.sort_by_key(|(index, _)| *index);
            rows.into_iter().map(|(_, row)| row).collect()
        };
        Self {
            stowed: read(stowed).into_iter().next().map(|(_, file)| file),
            hand: read(hand),
            ranged: read(ranged),
        }
    }

    /// The actual file named for the selected item. An unlisted type has no match.
    pub fn equipped<'a>(list: &'a [(String, String)], item: &str) -> Option<&'a str> {
        let prefix = crate::items::PREFIX;
        let item = match item.split_at_checked(prefix.len()) {
            Some((head, name)) if head.eq_ignore_ascii_case(prefix) => name,
            _ => item,
        };
        list.iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(item))
            .map(|(_, file)| file.as_str())
    }
}

/// A `.anm` movement list (`KQAnimLoopList`, the same format as
/// `Conner.anm`, rule 6): its section's name and every movement in list
/// order.
#[derive(Debug, Clone)]
pub struct AnimList {
    pub name: String,
    pub movements: Vec<(String, CurrentLoop)>,
    /// The parsed file, kept to look up the current movement.
    file: Vec<Section>,
}

impl AnimList {
    /// Reads a `.anm` file: the list is its first section.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let file = kq_text::parse(bytes);
        let name = file.first().map(|s| s.name.clone()).ok_or("the .anm file has no section")?;
        let asks = Self::asking(&name, None);
        let movements = movement_loops(&file, &asks)?.ok_or("no animation list")?;
        Ok(AnimList { name, movements, file })
    }

    /// A section naming the list (and a current movement), as an object
    /// that carries the list itself would (`objects.md`).
    fn asking(list: &str, current: Option<&str>) -> Section {
        let mut entries = vec![("animLoops".to_string(), list.to_string())];
        if let Some(c) = current {
            entries.push(("currAnimName".to_string(), c.to_string()));
        }
        Section { name: "CharacterAsks".into(), entries }
    }

    /// The movement shown at load: `currAnimName`, or movement 0 if it is
    /// empty or unknown (rule 12.2; `fell_back` says which).
    pub fn current(&self, curr: Option<&str>) -> Result<CurrentLoop, String> {
        current_loop(&self.file, &Self::asking(&self.name, curr.map(str::trim).filter(|c| !c.is_empty())))?.ok_or("no animation list".into())
    }

    /// Index of the movement called `name`, ignoring capitals (first
    /// match, as `anim-scripts.md` rule 5).
    pub fn index(&self, name: &str) -> Option<usize> {
        self.movements.iter().position(|(n, _)| n.eq_ignore_ascii_case(name))
    }

    pub fn has(&self, name: &str) -> bool {
        self.index(name).is_some()
    }
}

/// `attackDist`'s default (`character-movement.md` rule 25).
pub const DEFAULT_ATTACK_DIST: f32 = 1250.0;

/// What a character's movement rules need, with the monster list's (or
/// its type's, for `@`) values replacing the `.kq` keys
/// (`character-movement.md` rules 9, 23, 27; `characters.md` rule 31).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AiSettings {
    pub wander: Wander,
    /// May wander once active: the list's movement field, else `wanders`.
    pub wanders: bool,
    pub alarm_radius: f32,
    pub home_radius: f32,
    pub chase_radius: f32,
    pub attack_dist: f32,
    pub team: Option<String>,
    pub can_always_see: bool,
    pub wander_and_stop: bool,
    pub do_mode: i32,
    /// The authored speech run on first alarm; absent in Daventry.
    #[serde(default)]
    pub alarm_line: Option<(crate::msg::Tuple, u8)>,
    /// The monster-list type name (or a direct `.kq` `monsterType`)
    /// used for built-in alarm cries (Q213).
    #[serde(default)]
    pub monster_type: Option<String>,
    /// Authored unseen-hit line and sequence count (`fighting.md` rule 25).
    #[serde(default)]
    pub surprise_line: Option<(crate::msg::Tuple, u8)>,
    /// Where each value came from, for the log.
    pub from: String,
}

impl AiSettings {
    /// From the keys alone (a `.kq`-loaded character). A missing
    /// `alarmRadius`, `homeRadius` or `chaseRadius` counts as 0 (**our
    /// reading**: the note gives no default; every Daventry character
    /// loaded this way has `wanders=0`, so it never moves either way).
    pub fn from_keys(keys: &CharacterKeys) -> Self {
        AiSettings {
            wander: if keys.wanders { Wander::Random } else { Wander::None },
            wanders: keys.wanders,
            alarm_radius: keys.alarm_radius.unwrap_or(0.0),
            home_radius: keys.home_radius.unwrap_or(0.0),
            chase_radius: keys.chase_radius.unwrap_or(0.0),
            attack_dist: keys.attack_dist.unwrap_or(DEFAULT_ATTACK_DIST),
            team: keys.team.clone(),
            can_always_see: keys.can_always_see,
            wander_and_stop: keys.wander_and_stop,
            do_mode: keys.do_mode,
            alarm_line: keys.alarm_line,
            monster_type: keys.monster_type.clone(),
            surprise_line: keys.surprise_line,
            from: "its .kq keys".into(),
        }
    }

    /// For a monster-list line of type `kind`: its movement, alarm radius,
    /// chase mode and attack distance (`@` = the type's) replace the keys;
    /// the team is the line's.
    pub fn from_line(keys: &CharacterKeys, line: &MonsterLine, kind: &MonsterType) -> Self {
        let mut s = Self::from_keys(keys);
        s.monster_type = Some(kind.name.clone());
        s.wander = line.movement.or(kind.movement.clone());
        s.wanders = s.wander.wanders();
        s.alarm_radius = line.alarm_radius.or(kind.alarm_radius);
        (s.home_radius, s.chase_radius) = line.chase.or(kind.chase).radii();
        s.attack_dist = line.attack_dist.or(kind.attack_dist);
        s.team = line.team.clone();
        let src = |f: bool| if f { "type" } else { "line" };
        s.from = format!(
            "movement {}, alarm {}, chase {}, attack {} (character-movement.md rules 9, 23, 27)",
            src(line.movement == Field::FromType),
            src(line.alarm_radius == Field::FromType),
            src(line.chase == Field::FromType),
            src(line.attack_dist == Field::FromType)
        );
        s
    }

    /// One line for the logs.
    pub fn describe(&self) -> String {
        let wander = match &self.wander {
            Wander::None => "none".to_string(),
            Wander::Random => "random".to_string(),
            Wander::Loop(p) => format!("loop of {}", p.len()),
            Wander::Patrol(p) => format!("patrol of {}", p.len()),
        };
        format!(
            "wanders {} ({wander}); alarm radius {}; home radius {}; chase radius {}; attack distance {}; team {}; canAlwaysSeeConner {}; wanderAndStop {}; doMode {}; from {}",
            if self.wanders { "yes" } else { "no" },
            self.alarm_radius,
            self.home_radius,
            self.chase_radius,
            self.attack_dist,
            self.team.as_deref().unwrap_or("none"),
            u8::from(self.can_always_see),
            u8::from(self.wander_and_stop),
            self.do_mode,
            self.from
        )
    }
}

/// The Flame Sword's id: a character holding one hits with fire
/// (`fighting.md` rule 14).
pub const FLAME_SWORD_ID: i64 = 1110;
/// Protection is capped at this whenever it is set (`fighting.md` rule 1).
pub const PROTECTION_CAP: i64 = 100;

/// What a character brings to the fight (`fighting.md` rules 1, 2, 23, 24,
/// 31, 32, 34, 37; M5 5c-1): its five stats (health, hand damage, ranged
/// damage, protection, experience), worked out from its monster-list line
/// and type, and the keys the fight reads. Before the combat level
/// (rule 3, applied when it enters the world).
#[derive(Debug, Clone, PartialEq)]
pub struct FightSettings {
    /// Its type's name (`goblin2`; the first-kill tip, rule 33).
    pub type_name: String,
    pub stats: [i64; 5],
    /// `attackDelay` in seconds (the line's, `@` = the type's).
    pub attack_delay: f32,
    /// The `LongWeapon` it holds (its `IDName`) and that item's projectile
    /// file: it is ranged (rule 34).
    pub ranged_weapon: Option<String>,
    pub shoot_fallback: [f32; 3],
    pub projectile: Option<String>,
    /// It holds a Flame Sword: its hits are `Fire` (rule 14).
    pub fire: bool,
    /// Its drop list: the line's `invDrop`, then the type's (rule 31).
    pub drops: Vec<ItemEntry>,
    /// The attack distance's `tooClose farEnough` (rule 37), if given.
    pub attack_more: Option<[f32; 2]>,
    pub dead_dts: Option<String>,
    pub ided_kqs: Option<String>,
    pub projd_kqs: Option<String>,
    pub ouch_sound: Option<String>,
    pub normal_react_percent: Option<f32>,
    pub special_react_anim: Option<String>,
    pub special_react_percent: Option<f32>,
    pub likely_to_flee: Option<f32>,
    pub must_flee: bool,
    /// How the stats were made, for the log (held items, missing ones).
    pub from: String,
}

impl FightSettings {
    /// Rule 2 for a monster-list line of type `kind`: type + extra (`@` =
    /// 0); `Damage` fills hand and ranged; protection capped at 100; then
    /// each held item (the type's, then the line's): its health and
    /// protection added; a `LongWeapon` adds its ranged damage and becomes
    /// the weapon it shoots with, anything else adds its hand damage.
    /// Items' experience is not added. A held item missing from the item
    /// list is skipped (noted in `from`).
    pub fn from_line(keys: &CharacterKeys, line: &MonsterLine, kind: &MonsterType, items: &crate::items::ItemTypes) -> Self {
        let t = &kind.stats;
        let x = &line.extra;
        let damage = t[1] + x[1];
        let mut stats = [t[0] + x[0], damage, damage, (t[2] + x[2]).min(PROTECTION_CAP), t[3] + x[3]];
        let (mut ranged_weapon, mut projectile, mut fire) = (None, None, false);
        let mut held = Vec::new();
        for e in kind.inv_hold.iter().chain(&line.inv_hold) {
            let Some(it) = items.find(&e.name) else {
                held.push(format!("{} (not in the item list: skipped)", e.name));
                continue;
            };
            stats[0] += it.stats[0];
            stats[3] = (stats[3] + it.stats[3]).min(PROTECTION_CAP);
            if it.category.eq_ignore_ascii_case("LongWeapon") {
                stats[2] += it.stats[2];
                ranged_weapon = Some(it.name.clone());
                projectile = it.extra.clone();
                held.push(format!("{} (LongWeapon: ranged +{}, health +{}, protection +{})", it.name, it.stats[2], it.stats[0], it.stats[3]));
            } else {
                stats[1] += it.stats[1];
                fire |= it.id == Some(FLAME_SWORD_ID);
                held.push(format!("{} (hand +{}, health +{}, protection +{})", it.name, it.stats[1], it.stats[0], it.stats[3]));
            }
        }
        let attack_more = match line.attack_dist {
            Field::Value(_) => line.attack_more,
            Field::FromType => kind.attack_more,
        };
        FightSettings {
            shoot_fallback: ranged_weapon.as_ref().and_then(|weapon| {
                keys.shoot_offsets.iter().find(|(name, _)| name.eq_ignore_ascii_case(weapon))
                    .or_else(|| keys.shoot_offsets.iter().find(|(name, _)| name.eq_ignore_ascii_case("INVITEM_All")))
            }).map_or([0.; 3], |(_, offset)| *offset),
            type_name: kind.name.clone(),
            stats,
            attack_delay: line.attack_delay.or(kind.attack_delay),
            ranged_weapon,
            projectile,
            fire,
            drops: line.inv_drop.iter().chain(&kind.inv_drop).cloned().collect(),
            attack_more,
            dead_dts: keys.dead_dts.clone(),
            ided_kqs: keys.ided_kqs.clone(),
            projd_kqs: keys.projd_kqs.clone(),
            ouch_sound: keys.ouch_sound.clone(),
            normal_react_percent: keys.normal_react_percent,
            special_react_anim: keys.special_react_anim.clone(),
            special_react_percent: keys.special_react_percent,
            likely_to_flee: keys.likely_to_flee,
            must_flee: keys.must_flee,
            from: format!(
                "type {} {:?} + extra {:?}; holds {}",
                kind.name,
                kind.stats,
                line.extra,
                if held.is_empty() { "nothing".to_string() } else { held.join(", ") }
            ),
        }
    }

    /// One line for the logs.
    pub fn describe(&self) -> String {
        let drops = if self.drops.is_empty() {
            "nothing".to_string()
        } else {
            self.drops.iter().map(|d| if d.quantity == 1 { d.name.clone() } else { format!("{} x{}", d.name, d.quantity) }).collect::<Vec<_>>().join(", ")
        };
        format!(
            "stats {:?} (health, hand, ranged, protection, experience); attack delay {} s; {}{}; drops {drops}; corpse {} / ice {} / projectile {}; ouch {}{}{}{}",
            self.stats,
            self.attack_delay,
            match &self.ranged_weapon {
                Some(w) => format!("ranged with {w} (shoots {})", self.projectile.as_deref().unwrap_or("nothing")),
                None => "melee".to_string(),
            },
            if self.fire { "; hits with fire (Flame Sword)" } else { "" },
            self.dead_dts.as_deref().unwrap_or("none"),
            self.ided_kqs.as_deref().unwrap_or("none"),
            self.projd_kqs.as_deref().unwrap_or("none"),
            self.ouch_sound.as_deref().unwrap_or("none (default sword.aud)"),
            self.normal_react_percent.map_or(String::new(), |v| format!("; normalReactPercent {v}")),
            self.likely_to_flee.map_or(String::new(), |v| format!("; likelyToFlee {v}")),
            self.attack_more.map_or(String::new(), |m| format!("; tooClose {} farEnough {}", m[0], m[1])),
        )
    }
}

/// A projectile file (`classType=KQProjectile`, e.g. `Prscbolt.kq`;
/// `fighting.md` rule 36, M5 5c-9; `ranged-weapons.md` rule 26, M5 5f-1):
/// its shape, speed, range, mask and kind.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectileKeys {
    pub shape: Option<String>,
    /// `velocity`, units per second (default 2,000).
    pub speed: f32,
    /// `maxDistance`, units (default 8,000).
    pub max_distance: f32,
    /// `meshName`: the model part the shooter's bolt starts at (rule 24).
    pub mesh_name: Option<String>,
    /// `colliderMask` (default 0x1F, rule 26).
    pub collider_mask: u32,
    /// `weaponType`: 2 Fire, 3 Ice, otherwise the hit is `Projectile`.
    pub weapon_type: Option<i64>,
    /// Optional particle effect file named by the projectile's `emitter` key.
    pub emitter: Option<String>,
    /// Authored arc height parameter and first horizontal progress rate
    /// (`rock-projectiles.md` Q202), not ballistic height/upward speed.
    pub parabola: Option<(f32, f32)>,
    pub ouch_sound: Option<String>,
    pub script: Option<String>,
    pub drain: Option<DrainKeys>,
    /// Its shape's `BOUNDS.KQ` box, filled in by the loader (rule 29).
    pub bounds: Option<([f32; 3], [f32; 3])>,
    /// `classType=KQHammer` (`azriel-hammer.md` rule 6): Azriel's Hammer,
    /// which flies back; then `modifier`, `minDamage`, `maxDamage` (default
    /// 0) give its damage (rule 8).
    pub hammer: bool,
    pub modifier: i64,
    pub min_damage: i64,
    pub max_damage: i64,
}

/// `ranged-weapons.md` rule 26: the defaults of a projectile file's keys.
pub const PROJECTILE_SPEED: f32 = 2000.0;
pub const PROJECTILE_RANGE: f32 = 8000.0;
pub const PROJECTILE_MASK: u32 = 0x1F;
/// `azriel-hammer.md` rule 6: the hammer's mask on its way out (a bolt's
/// 0x1F plus 0x200 and 0x2000).
pub const HAMMER_MASK: u32 = 0x221F;
/// A projectile's own collision type (rule 26).
pub const PROJECTILE_TYPE: u32 = 1;

/// Dead City's PRweeper.kq (ranged-weapons.md section 9).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DrainKeys {
    pub duration: f32,
    pub segment: String,
    pub end: String,
    pub sound: String,
    pub fire_anim: String,
    pub hurt_anim: String,
    pub done_anim: String,
    pub shoot_height: f32,
    pub hit_height: f32,
}

impl ProjectileKeys {
    /// Reads ordinary projectiles, Azriel's hammer and the Weeper's drain.
    pub fn from_section(s: &Section) -> Option<Self> {
        let class = s.get("classType")?.trim();
        let hammer = class.eq_ignore_ascii_case("KQHammer");
        let weeper = class.eq_ignore_ascii_case("KQWeepBolt");
        if !hammer && !weeper && !class.eq_ignore_ascii_case("KQProjectile") {
            return None;
        }
        let number = |k: &str| s.number(k).and_then(Result::ok);
        let whole = |k: &str| number(k).map_or(0, |v| v as i64);
        let drain = if weeper {
            Some(DrainKeys {
                duration: number("duration")? as f32,
                segment: s.get("suckFile")?.trim().into(), end: s.get("suckEnd")?.trim().into(),
                sound: s.get("suckSound")?.trim().into(),
                fire_anim: s.get("fireAnim")?.trim().into(), hurt_anim: s.get("hurtAnim")?.trim().into(),
                done_anim: s.get("doneAnim")?.trim().into(),
                shoot_height: number("shootOffset")? as f32, hit_height: number("hitOffset")? as f32,
            })
        } else { None };
        Some(ProjectileKeys {
            shape: s.get("shapeName").map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            speed: number("velocity").map_or(PROJECTILE_SPEED, |v| v as f32),
            max_distance: number("maxDistance").map_or(PROJECTILE_RANGE, |v| v as f32),
            mesh_name: s.get("meshName").map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            collider_mask: number("colliderMask").map_or(if hammer { HAMMER_MASK } else { PROJECTILE_MASK }, |v| v as u32),
            weapon_type: number("weaponType").map(|v| v as i64),
            emitter: s.get("emitter").map(str::trim).filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("none")).map(str::to_owned),
            parabola: (whole("parabola") != 0).then(|| (number("peakHeightOffset").unwrap_or(0.) as f32, number("upVelocity").unwrap_or(0.) as f32)),
            ouch_sound: s.get("ouchSound").map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none")).map(str::to_owned),
            drain,
            script: s.get("script").map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none")).map(str::to_owned),
            bounds: None,
            hammer,
            modifier: if hammer { whole("modifier") } else { 0 },
            min_damage: if hammer { whole("minDamage") } else { 0 },
            max_damage: if hammer { whole("maxDamage") } else { 0 },
        })
    }
}

/// A `KQSkinList` section (`Connor.kq`: `ConnerSkinList`,
/// `ConnerFpSkinList`, `ConnerLipsList`; `potions.md` rules 25, 30):
/// `skinN=<file> <bits>` and `invItemN=<item type>`. Our reading of the
/// data: item N stands for bit 2^N (it fits the note: Strength, item 11,
/// is bit 2048 in the skin lists; Clarity, item 2, bit 4 in the face list).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SkinList {
    pub entries: Vec<(String, u32)>,
    pub items: Vec<String>,
}

impl SkinList {
    pub fn from_section(s: &Section) -> Option<Self> {
        if !s.get("classType")?.trim().eq_ignore_ascii_case("KQSkinList") {
            return None;
        }
        let count = |k: &str| s.number(k).and_then(Result::ok).unwrap_or(0.0).max(0.0) as usize;
        let entries = (0..count("nSkin"))
            .filter_map(|n| {
                let v = s.get(&format!("skin{n}"))?;
                let words: Vec<&str> = v.split_whitespace().collect();
                Some((words.first()?.to_string(), words.get(1).and_then(|b| b.parse().ok()).unwrap_or(0)))
            })
            .collect();
        let items = (0..count("nInvItems")).filter_map(|n| s.get(&format!("invItem{n}")).map(|v| v.trim().to_string())).collect();
        Some(SkinList { entries, items })
    }

    /// The bit of item type `kind` (any case, with or without `INVITEM_`).
    pub fn bit_of(&self, kind: &str) -> Option<u32> {
        let full = crate::items::full_name(kind);
        self.items.iter().position(|i| i.eq_ignore_ascii_case(&full)).map(|n| 1 << n)
    }

    /// The entry for exactly `bits`.
    pub fn exact(&self, bits: u32) -> Option<&str> {
        self.entries.iter().find(|(_, b)| *b == bits).map(|(f, _)| f.as_str())
    }

    /// The entry for `bits`; when that combination is missing, the entry
    /// with the most of the wanted bits and no other (`potions.md` "Do not
    /// reproduce" 3; on a tie the higher value: helmet + Strength → the
    /// Strength entry, as the note's example).
    pub fn best(&self, bits: u32) -> Option<&str> {
        self.best_index(bits).map(|index| self.entries[index].0.as_str())
    }

    /// F2 uses the same skin entry index in the other view's list (Q193).
    pub fn best_index(&self, bits: u32) -> Option<usize> {
        self.entries.iter().position(|(_, mask)| *mask == bits).or_else(|| {
            self.entries.iter().enumerate().filter(|(_, (_, mask))| mask & !bits == 0)
                .max_by_key(|(_, (_, mask))| (mask.count_ones(), *mask)).map(|(index, _)| index)
        })
    }
}

/// A `KQOrbitObj` file (`GAME/Kq/orbit1.kq`: the shape that circles
/// Connor while the shield potion runs; `potions.md` rule 20). Missing
/// numbers are 0.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitKeys {
    pub shape: Option<String>,
    pub radius: f32,
    /// `orbitStartAngX/Y/Z` and `orbitStepAngX/Y/Z`, radians.
    pub start_angle: [f32; 3],
    pub step_angle: [f32; 3],
    pub z_offset: f32,
    /// 256 = solid.
    pub translucency: f32,
    pub shadow_mask: i64,
}

impl OrbitKeys {
    pub fn from_section(s: &Section) -> Option<Self> {
        if !s.get("classType")?.trim().eq_ignore_ascii_case("KQOrbitObj") {
            return None;
        }
        let number = |k: &str| s.number(k).and_then(Result::ok).unwrap_or(0.0) as f32;
        Some(OrbitKeys {
            shape: s.get("shapeName").map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            radius: number("orbitRadius"),
            start_angle: ["orbitStartAngX", "orbitStartAngY", "orbitStartAngZ"].map(number),
            step_angle: ["orbitStepAngX", "orbitStepAngY", "orbitStepAngZ"].map(number),
            z_offset: number("orbitZoffset"),
            translucency: s.number("translucency").and_then(Result::ok).map_or(256.0, |v| v as f32),
            shadow_mask: number("shadowMask") as i64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connor_view_lists_follow_the_named_sections_and_entry_numbers() {
        let file = kq_text::parse(b"[Actor]\nAnimList=Body\nFpAnimList=Eyes\nShortFpAnimList=Hands\n[Body]\nAnimList0=None body.anm\n[Eyes]\nAnimList1=None later.anm\nAnimList0=None stowed.anm\n[Hands]\nAnimListExtra=Wrong wrong.anm\nAnimList2=Knife blade.anm\n");
        let first = ConnorAnimLists::from_file(&file, &file[0], true);
        let third = ConnorAnimLists::from_file(&file, &file[0], false);
        assert_eq!(third.stowed.as_deref(), Some("body.anm"));
        assert_eq!(first.stowed.as_deref(), Some("stowed.anm"));
        assert_eq!(first.hand.len(), 1);
        assert_eq!(
            ConnorAnimLists::equipped(&first.hand, "invitem_KNIFE"),
            Some("blade.anm")
        );
        assert_eq!(ConnorAnimLists::equipped(&first.hand, "Wrong"), None);
        assert!(first.ranged.is_empty() && third.hand.is_empty());
    }

    #[test]
    #[ignore = "requires the original GOG installation in KQ8_GAME_DIR"]
    fn connor_view_files_resolve_the_original_first_person_movements_and_arm_skins() {
        let game = crate::GameDir::open(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
        let read = |name: &str| {
            let path = game
                .find(&format!("GAME/Kq/{name}"))
                .unwrap_or_else(|| panic!("{name}"));
            std::fs::read(path).unwrap()
        };
        let file = kq_text::parse(&read("Connor.kq"));
        let actor = &file[0];
        let third = ConnorAnimLists::from_file(&file, actor, false);
        let first = ConnorAnimLists::from_file(&file, actor, true);
        assert_eq!(third.stowed.as_deref(), Some("conner.anm"));
        assert_eq!(first.stowed.as_deref(), Some("connerFp.anm"));
        for lists in [&third, &first] {
            assert_eq!((lists.hand.len(), lists.ranged.len()), (13, 10));
            for name in lists
                .stowed
                .iter()
                .chain(lists.hand.iter().chain(&lists.ranged).map(|(_, f)| f))
            {
                let bank = AnimList::parse(&read(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(!bank.movements.is_empty(), "{name}");
            }
        }
        for (list, item, expected) in [
            (&first.hand, "Fists", "conFisFp.anm"),
            (&first.hand, "SmallAx", "conAxeFp.anm"),
            (&first.ranged, "SmCrossBow", "Consbowfp.anm"),
            (&first.ranged, "ShortBow", "Coscbwfp.anm"),
            (&first.ranged, "NoRanged", "connerFp.anm"),
        ] {
            assert_eq!(ConnorAnimLists::equipped(list, item), Some(expected));
        }
        let bank = AnimList::parse(&read(first.stowed.as_deref().unwrap())).unwrap();
        let stop = bank.current(Some("stop")).unwrap();
        assert!(!stop.fell_back && stop.shape.eq_ignore_ascii_case("fp_stop.kqs"));
        let skin_section = actor.get("skinList_firstperson").unwrap();
        let skins =
            SkinList::from_section(file.iter().find(|s| s.name.eq_ignore_ascii_case(skin_section)).unwrap()).unwrap();
        let body_section = actor.get("skinList").unwrap();
        let body_skins = SkinList::from_section(file.iter().find(|s| s.name.eq_ignore_ascii_case(body_section)).unwrap()).unwrap();
        assert_eq!(skins.entries.len(), 76);
        for (bits, material) in [
            (0, "armcon0.bmp"),
            (1, "armcon1.bmp"),
            (2, "armcon0.bmp"),
            (3, "armcon1.bmp"),
            (2048, "armconfx.bmp"),
        ] {
            assert!(skins.exact(bits).is_some_and(|s| s.eq_ignore_ascii_case(material)));
            let index = body_skins.best_index(bits).unwrap();
            assert!(skins.entries[index].0.eq_ignore_ascii_case(material));
        }
        let sword_bank = ConnorAnimLists::equipped(&first.hand, "BroadSword").unwrap();
        let sword = AnimList::parse(&read(sword_bank))
            .unwrap()
            .current(Some("attack"))
            .unwrap();
        assert!(!sword.fell_back && sword.shape.eq_ignore_ascii_case("fp_bsatk.kqs"));
        let model = |name: &str| {
            let path = game.find(&format!("GAME/Common/{name}")).unwrap();
            crate::Shape::parse(&std::fs::read(path).unwrap()).unwrap()
        };
        let sword = model(&sword.shape);
        for part in ["body", "bsword"] {
            assert!(sword.nodes.iter().any(|n| usize::try_from(n.name)
                .ok()
                .and_then(|i| sword.names.get(i))
                .is_some_and(|s| s.eq_ignore_ascii_case(part))));
        }
        let has_material = |model: &crate::Shape, name: &str| {
            model
                .materials
                .as_ref()
                .unwrap()
                .materials
                .iter()
                .any(|m| m.texture.eq_ignore_ascii_case(name))
        };
        let base = skins.exact(0).unwrap();
        assert!(has_material(&model(&stop.shape), base) && has_material(&sword, base));
        assert!(has_material(&sword, "Monstr01.bmp"));
    }

    #[test]
    fn scripted_monster_add_uses_the_monster_list_fields() {
        let fields = "rat1 rat @ @ @ @ @ 1000 1000 -1 0 patrol,2,1000,1000,-1,64000,254000,-1 @ @ @ @ @ @ @ @";
        let words: Vec<String> = fields.split_whitespace().map(str::to_owned).collect();
        let actual = MonsterLine::from_command(&words).unwrap();
        let expected = MonsterLine::parse("KQMonster::add", &words.join("\t")).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual.position, [1000.0, 1000.0, -1.0]);
        assert_eq!(actual.movement, Field::FromType);

        let short = MonsterLine::from_command(&["guard".into(), "sprgnbowtype".into()]).unwrap();
        assert_eq!((short.name.as_str(), short.type_name.as_str(), short.position), ("guard", "sprgnbowtype", [0.0; 3]));
        assert_eq!(short.movement, Field::FromType);
        assert!(MonsterLine::from_command(&["missing".into()]).is_err());
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_dead_city_monster_add_lines_resolve_to_their_types() {
        let game = crate::GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let path = game.volume_path("DeadCity", "kq").unwrap();
        let archive = crate::VolArchive::open(&path).unwrap();
        let types_file = game.find("GAME/Kq/Monstats.mtl").unwrap();
        let (types, errors) = MonsterTypes::parse(&std::fs::read(types_file).unwrap());
        assert!(errors.is_empty(), "{errors:?}");
        let mut found = Vec::new();
        for file in ["RATKARMA.CS", "SKARMA.CS", "SNKARMA.CS", "WEEPER.CS", "WEEPERUP.CS"] {
            let entry = archive.find(file).unwrap();
            let data = archive.unpack(entry).unwrap().data;
            for source in String::from_utf8_lossy(&data).lines() {
                let words: Vec<String> = source.split_whitespace().map(str::to_owned).collect();
                let Some(index) = words.iter().position(|w| w.eq_ignore_ascii_case("KQMonster::add")) else { continue };
                let line = MonsterLine::from_command(&words[index + 1..]).unwrap();
                let (kind, _) = types.find(&line.type_name).unwrap();
                assert!(archive.find(&kind.file).is_some(), "{}: {}", line.name, kind.file);
                assert_eq!(line.movement, Field::FromType, "{}", line.name);
                found.push((line.name, line.type_name));
            }
        }
        assert_eq!(found.len(), 16);
        assert!(found.iter().any(|(name, kind)| name == "spiritW" && kind == "spirit"));
    }

    #[test]
    fn only_lucreto_reads_the_distance_for_changing_form() {
        let sections = kq_text::parse(b"[default]\nclassType=KQLucreto\n[custom]\nclassType=KQLucreto\nchangeDist=1500\n[other]\nclassType=KQMonster\nchangeDist=1500\n");
        let distances: Vec<_> = sections.iter().map(|s| CharacterKeys::from_section(s).unwrap().lucreto_change_dist).collect();
        assert_eq!(distances, [Some(2000.), Some(1500.), None]);
    }

    #[test]
    fn skin_lists() {
        let text = b"[ConnerLipsList]
classType=KQSkinList
nSkin=5
skin0=cf	0
skin1=chf	1
skin2=cclf	4
skin3=cironf	8
skin4=cclif	12
nInvItems=4
invItem0=INVITEM_Helmet
invItem1=INVITEM_TempleArmor
invItem2=INVITEM_Clarity
invItem3=INVITEM_Strength
";
        let l = SkinList::from_section(&crate::kq_text::parse(text)[0]).unwrap();
        assert_eq!((l.bit_of("Clarity"), l.bit_of("INVITEM_Strength"), l.bit_of("Dagger")), (Some(4), Some(8), None));
        assert_eq!((l.best(0), l.best(12), l.best(4)), (Some("cf"), Some("cclif"), Some("cclf")));
        assert_eq!(l.best(9), Some("cironf"), "helmet + Strength is missing: the Strength face");
        let skins = b"[S]
classType=KQSkinList
nSkin=2
skin0=con0.bmp	0
skin1=conude.bmp		4096
";
        assert_eq!(SkinList::from_section(&crate::kq_text::parse(skins)[0]).unwrap().exact(4096), Some("conude.bmp"));
    }

    #[test]
    fn orbit_keys() {
        let text = b"[orbit1]
classType=KQOrbitObj
shapeName=invulnfx.kqs
shadowMask=0
orbitRadius=500
orbitStepAngZ=.2
orbitZoffset=500
translucency=165
";
        let k = OrbitKeys::from_section(&crate::kq_text::parse(text)[0]).unwrap();
        assert_eq!((k.shape.as_deref(), k.radius, k.step_angle, k.z_offset, k.translucency), (Some("invulnfx.kqs"), 500.0, [0.0, 0.0, 0.2], 500.0, 165.0));
    }

    const LIST: &str = "[Monsters]\nclassType=KQMonsterManager\n;monsterX=\tname\ttype\nnumMonsters=4\n\
monster0=\tsprgnbow\tsprgnbowtype\t@\t100\t-13\t10\t8\t226700\t183000\t8370\t-1.57\t@\t@\t@\tINVITEM_SmCrossbow\tguard\t12000\t@\t12000\t1\n\
monster1=\tgobcon1\tgoblin\t@\t-5\t-3\t-4\t1\t279735\t227945\t-1\t6.1\t@\tloop 3 279735 227945 -1 270219 245074 -1 256417 241119 -1\t@\t\"INVITEM_SilverCoins(3),INVITEM_mushroom\"\tchase 4000 9000\t6000\t@\t@\t@\n\
monster2=\tbossprig\t\"sprigan(test2.bmp,test3.bmp)\"\t@\t200\t13\t25\t@\t217361\t284013\t24650\t1.8\t@\tnone\tx\ty\tchase 4000 6000\t5000\t@\t@\t0.2\n\
monster3=\tchicken3\tchicken\t@\t@\t@\t1\t-1\t244688\t216198\t-2\t0\t@\tpatrol 2 1 2 -2 3 4 -2\t@\t@\t@\t@\t1\t@\t1.5\t\t\n";

    #[test]
    fn monster_lines_are_read_field_by_field() {
        let file = kq_text::parse(LIST.as_bytes());
        let (list, problems) = MonsterList::from_section(&file[0]);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(list.lines.len(), 4);
        let bow = &list.lines[0];
        assert_eq!((bow.name.as_str(), bow.type_name.as_str()), ("sprgnbow", "sprgnbowtype"));
        assert_eq!(bow.position, [226700.0, 183000.0, 8370.0]);
        assert_eq!(bow.heading, -1.57);
        assert_eq!(bow.movement, Field::FromType);
        assert_eq!(bow.alarm_radius, Field::Value(12000.0));
        assert_eq!(bow.birth_delay, Field::FromType);
        let gob = &list.lines[1];
        assert_eq!(gob.position[2], -1.0);
        assert_eq!(gob.movement, Field::Value(Wander::Loop(vec![[279735.0, 227945.0, -1.0], [270219.0, 245074.0, -1.0], [256417.0, 241119.0, -1.0]])));
        let boss = &list.lines[2];
        assert_eq!(boss.type_name, "sprigan");
        assert_eq!(boss.skin, Some(("test2.bmp".into(), "test3.bmp".into())));
        assert_eq!(boss.movement, Field::Value(Wander::None));
        let chick = &list.lines[3];
        assert_eq!(chick.movement, Field::Value(Wander::Patrol(vec![[1.0, 2.0, -2.0], [3.0, 4.0, -2.0]])));
        assert_eq!(chick.birth_delay, Field::Value(1.0));
        // character-movement.md rules 23, 27 (M5 5a-1).
        assert_eq!(bow.chase, Field::Value(ChaseMode::Guard));
        assert_eq!(bow.attack_dist, Field::Value(12000.0));
        assert_eq!(gob.chase, Field::Value(ChaseMode::Chase { home_radius: 4000.0, chase_radius: 9000.0 }));
        assert_eq!((gob.team.as_deref(), gob.attack_dist.clone()), (None, Field::FromType));
        assert_eq!((chick.chase.clone(), chick.alarm_radius.clone()), (Field::FromType, Field::FromType));
        // fighting.md rules 2, 31 (M5 5c-1).
        let entry = |n: &str, q: i64| ItemEntry { name: n.into(), quantity: q };
        assert_eq!((bow.extra, bow.inv_hold.clone(), bow.inv_drop.clone()), ([100, -13, 10, 8], vec![], vec![entry("INVITEM_SmCrossbow", 1)]));
        assert_eq!((bow.attack_delay.clone(), bow.attack_more), (Field::Value(1.0), None));
        assert_eq!(gob.extra, [-5, -3, -4, 1]);
        assert_eq!(gob.inv_drop, vec![entry("INVITEM_SilverCoins", 3), entry("INVITEM_mushroom", 1)]);
        assert_eq!((boss.extra, boss.attack_delay.clone()), ([200, 13, 25, 0], Field::Value(0.2)));
        assert_eq!((chick.extra, chick.attack_delay.clone()), ([0, 0, 1, -1], Field::Value(1.5)));
    }

    #[test]
    fn fight_settings_follow_rule_2() {
        let list = "[Monsters]\nnumMonsters=2\n\
monster0=\tsprgnbow\tsprgnbowtype\t@\t100\t-13\t10\t8\t1\t2\t3\t0\t@\t@\t@\tINVITEM_SmCrossbow\tguard\t12000\t@\t12000\t1\n\
monster1=\tgoblin22\tgoblin2\t@\t-5\t-3\t-4\t@\t1\t2\t-1\t2\t@\t@\t@\t\"INVITEM_mushroom,INVITEM_mushroom\"\t@\t4000\t@\t@\t1\n";
        let (list, problems) = MonsterList::from_section(&kq_text::parse(list.as_bytes())[0]);
        assert!(problems.is_empty(), "{problems:?}");
        let types = "[T]\nnumTypes=2\n\
type0=\tKQMonsterType\tsprgnbowtype\t30\t10\t5\t7\tsprgnbow.kq\tnone\tINVITEM_SmCrossbow\tnone\tguard\t8000\t0\t6000\t0.5\n\
type1=\tKQMonsterType\tgoblin2\t20\t5\t4\t3\tgoblin2.kq\tnone\tnone\tnone\tchase 3000 6000\t3000\t0\t1500\t0.5\n";
        let (types, problems) = MonsterTypes::parse(types.as_bytes());
        assert!(problems.is_empty(), "{problems:?}");
        let items = b"[InventoryItemTypeList]\nnumItems=1\n\
item0=\tKQInventoryItemType\tINVITEM_SmCrossbow\t1130\t0\t0\t5\t0\t0\t0\tLongWeapon\tIDBMP_2RNG1\t62 0 0 1\tBowMode\t0\t0\tnone\tweapon.aud\tcrossbow.aud\tscbow.kqs\tnone\t400\t256\tPrscbolt.kq\n";
        let (items, _) = crate::items::ItemTypes::parse(items);
        let keys = CharacterKeys::from_section(&kq_text::parse(b"[G]\nclassType=KQMonster\ndeadDts=g2dead.kqs\nouchSound=gblnouch.aud\n")[0]).unwrap();
        // fighting.md rule 5's table: sprgnbow 130 / -3 / 2 / 15 / 15, ranged.
        let bow = FightSettings::from_line(&keys, &list.lines[0], &types.types[0], &items);
        assert_eq!(bow.stats, [130, -3, 2, 15, 15]);
        assert_eq!((bow.ranged_weapon.as_deref(), bow.projectile.as_deref(), bow.attack_delay), (Some("INVITEM_SmCrossbow"), Some("Prscbolt.kq"), 1.0));
        assert_eq!(bow.drops.len(), 1);
        // goblin22: 15 / 2 / 2 / 0 / 3, delay 1, two mushrooms dropped.
        let g = FightSettings::from_line(&keys, &list.lines[1], &types.types[1], &items);
        assert_eq!((g.stats, g.attack_delay, g.ranged_weapon.clone(), g.drops.len()), ([15, 2, 2, 0, 3], 1.0, None, 2));
        assert_eq!((g.dead_dts.as_deref(), g.ouch_sound.as_deref()), (Some("g2dead.kqs"), Some("gblnouch.aud")));
    }

    #[test]
    fn a_projectile_file_gives_shape_speed_and_range() {
        let p = ProjectileKeys::from_section(&kq_text::parse(b"[Arrow]\nclassType=KQProjectile\nshapeName=scbolt.kqs\nvelocity=8000\nmaxDistance=18000\n")[0]).unwrap();
        assert_eq!((p.shape.as_deref(), p.speed, p.max_distance), (Some("scbolt.kqs"), 8000.0, 18000.0));
        // ranged-weapons.md rule 26: the defaults, and the keys when given.
        assert_eq!((p.collider_mask, p.weapon_type, p.mesh_name.as_deref()), (0x1F, None, None));
        let bare = ProjectileKeys::from_section(&kq_text::parse(b"[A]\nclassType=KQProjectile\n")[0]).unwrap();
        assert_eq!((bare.speed, bare.max_distance), (2000.0, 8000.0));
        let m = ProjectileKeys::from_section(&kq_text::parse(b"[A]\nclassType=KQProjectile\ncolliderMask=13\nweaponType=3\nmeshName=arrow\n")[0]).unwrap();
        assert_eq!((m.collider_mask, m.weapon_type, m.mesh_name.as_deref()), (13, Some(3), Some("arrow")));
        assert!(ProjectileKeys::from_section(&kq_text::parse(b"[X]\nclassType=KQMonster\n")[0]).is_none());
        assert!(!p.hammer && p.modifier == 0);
    }

    #[test]
    fn a_hammer_file_gives_its_damage_keys() {
        // azriel-hammer.md rule 6: Daventry's prhammer.kq (data).
        let h = ProjectileKeys::from_section(&kq_text::parse(b"[Hammer]\nclassType=KQHammer\ncollisionDetail=1\n\nshapeName=hammer.kqs\nvelocity=24000\nmaxDistance=15000\nmeshName=hammer\nshadowMask=0\nmodifier=30\nminDamage=0\nmaxDamage=300\n")[0]).unwrap();
        assert!(h.hammer);
        assert_eq!((h.speed, h.max_distance, h.collider_mask, h.mesh_name.as_deref()), (24000.0, 15000.0, 0x221F, Some("hammer")));
        assert_eq!((h.modifier, h.min_damage, h.max_damage), (30, 0, 300));
        // Barren's: no damage keys, the defaults 0.
        let b = ProjectileKeys::from_section(&kq_text::parse(b"[Hammer]\nclassType=KQHammer\nvelocity=24000\n")[0]).unwrap();
        assert_eq!((b.modifier, b.min_damage, b.max_damage, b.max_distance), (0, 0, 0, 8000.0));
    }

    #[test]
    fn item_lists_and_the_extra_attack_numbers() {
        assert_eq!(item_entries("none"), vec![]);
        assert_eq!(item_entries("@"), vec![]);
        assert_eq!(item_entries("\"INVITEM_mushroom,INVITEM_mushroom\"").len(), 2);
        assert_eq!(item_entries("Crystal, SilverCoins(3)")[1], ItemEntry { name: "SilverCoins".into(), quantity: 3 });
        assert_eq!(more_numbers("5000 0.4 3.0"), Some([0.4, 3.0]));
        assert_eq!(more_numbers("1500"), None);
    }

    #[test]
    fn ai_settings_take_the_line_then_the_type() {
        let file = kq_text::parse(LIST.as_bytes());
        let (list, _) = MonsterList::from_section(&file[0]);
        let types = "[MonsterTypeList]
classType=KQMonsterTypeList
numTypes=1
type0=	KQMonsterType	chicken	5	5	2	1	chicken.kq	none	none	none	chase 3000 6000	0	0	1500	0.5
";
        let (t, problems) = MonsterTypes::parse(types.as_bytes());
        assert!(problems.is_empty(), "{problems:?}");
        let kq = kq_text::parse(b"[Chicken]
classType=KQMonster
alarmRadius=1500
animFile=chicken.anm
team=x
canAlwaysSeeConner=1
");
        let keys = CharacterKeys::from_section(&kq[0]).unwrap();
        let own = AiSettings::from_keys(&keys);
        assert_eq!((own.alarm_radius, own.attack_dist, own.team.as_deref(), own.can_always_see), (1500.0, DEFAULT_ATTACK_DIST, Some("x"), true));
        assert_eq!((own.home_radius, own.chase_radius, own.wander.clone()), (0.0, 0.0, Wander::Random));
        let s = AiSettings::from_line(&keys, &list.lines[3], &t.types[0]);
        // The list's values (or the type's for @) replace the keys.
        assert_eq!((s.alarm_radius, s.home_radius, s.chase_radius, s.attack_dist), (0.0, 3000.0, 6000.0, 1500.0));
        assert!(s.wanders && matches!(s.wander, Wander::Patrol(_)));
        assert_eq!(s.team, None);
        let g = AiSettings::from_line(&keys, &list.lines[1], &t.types[0]);
        assert_eq!((g.alarm_radius, g.home_radius, g.chase_radius), (6000.0, 4000.0, 9000.0));
        assert!(ChaseMode::parse("chase 1").is_err() && ChaseMode::parse("follow").is_err());
        assert_eq!(ChaseMode::parse("NONE").map(|c| c.radii()), Ok((0.0, 0.0)));
    }

    #[test]
    fn bad_lines_are_reported() {
        assert!(MonsterLine::parse("m", "a\tb").is_err());
        assert!(MonsterLine::parse("m", "a\tt(x.bmp\t@\t@\t@\t@\t@\t1\t2\t3\t0\t@\tnone\t@\t@\t@\t@\t@\t@\t@").is_err());
        assert!(Wander::parse("loop 2 1 2 3").is_err());
        assert!(Wander::parse("walk").is_err());
        assert_eq!(Wander::parse("random"), Ok(Wander::Random));
        assert!(!Wander::None.wanders() && Wander::Random.wanders());
    }

    #[test]
    fn types_name_their_files() {
        let text = "[MonsterTypeList]\nclassType=KQMonsterTypeList\nnumTypes=2\n\
type0=\tKQMonsterType\tsprigan\t30\t10\t5\t7\tsprigan.kq\tnone\tnone\tnone\tchase 4000 8000\t4000\t0\t1200\t1\n\
type1=\tKQMonsterType\tslime\t100\t20\t20\t5000\tslime.kq\tnone\tINVITEM_SlmSlime\tnone\tchase 3000 6000\t9000\t2\t5000 0.4 3.0\t0.5\n";
        let (t, problems) = MonsterTypes::parse(text.as_bytes());
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(t.types.len(), 2);
        let (s, folded) = t.find("sprigan").unwrap();
        assert_eq!((s.file.as_str(), folded), ("sprigan.kq", false));
        assert_eq!(t.find("SLIME").map(|(t, f)| (t.birth_delay, f)), Some((2.0, true)));
        assert!(t.find("nothing").is_none());
        // fighting.md rules 2, 37 (M5 5c-1).
        assert_eq!((s.stats, s.attack_delay, s.attack_more), ([30, 10, 5, 7], 1.0, None));
        let (sl, _) = t.find("slime").unwrap();
        assert_eq!((sl.inv_hold.len(), sl.attack_more), (1, Some([0.4, 3.0])));
    }

    #[test]
    fn shadows_follow_the_masks_and_solidity() {
        assert_eq!(shadow_mask_setting(b"KQSound::setSfxVol 0.14
setShadowMask 15
useDynamicLighting 1
"), Some(15));
        assert_eq!(shadow_mask_setting(b"set x 1
"), None);
        // Characters (2) and plain objects (8) cast with 15; not with the
        // built-in 1; shadowMask 0 never; see-through never; all off.
        assert!(casts_shadow(15, DEFAULT_SHADOW_MASK, true, 256.0));
        assert!(casts_shadow(15, 8, true, 256.0));
        assert!(!casts_shadow(BUILT_IN_SHADOW_MASK, DEFAULT_SHADOW_MASK, true, 256.0));
        assert!(!casts_shadow(15, 0, true, 256.0));
        assert!(!casts_shadow(15, 2, true, 165.0));
        assert!(!casts_shadow(15, 2, false, 256.0));
    }

    #[test]
    fn only_explicit_shape_two_uses_a_character_box() {
        for (key, expected) in [("", false), ("collisionShape=1", false), ("collisionShape=2", true)] {
            let input = format!("[Talker]\nclassType=KQGeometryTalker\n{key}\n");
            let sections = kq_text::parse(input.as_bytes());
            assert_eq!(CharacterKeys::from_section(&sections[0]).unwrap().box_collision, expected, "{key}");
        }
    }

    #[test]
    fn keys_have_the_note_defaults() {
        let file = kq_text::parse(b"[Chicken]\nclassType=KQMonster\nanimFile=chicken.anm\nshadowMask=0\n");
        let k = CharacterKeys::from_section(&file[0]).unwrap();
        assert_eq!(k.class, Class::Monster);
        assert_eq!(k.flags, 0x10);
        assert!(k.random_stop() && k.gravity && k.wanders && !k.no_turn);
        assert_eq!(k.shadow_mask, 0);
        assert_eq!(k.anim_file.as_deref(), Some("chicken.anm"));
        let file = kq_text::parse(b"[Uglybeast]\nclassType=KQGeometryTalker\nflags=32\nnoTurn=1\nwanders=0\nmonUseGravity=0\n");
        let k = CharacterKeys::from_section(&file[0]).unwrap();
        assert_eq!((k.class, k.flags, k.shadow_mask), (Class::GeometryTalker, 32, 2));
        assert!(!k.random_stop() && !k.gravity && !k.wanders && k.no_turn);
        let file = kq_text::parse(b"[Door]\nclassType=KQDoor\n");
        assert!(CharacterKeys::from_section(&file[0]).is_none());
    }

    #[test]
    fn goodbye_and_welcome_back_keys() {
        // conversation.md rule 20: a missing key is 0; file and noun 0 = none.
        let file = kq_text::parse(b"[Bob]\nclassType=KQMonster\nGBMsg=1000\nGBNoun=4\nGBCase=7\nGBSeq=1\nWBMsg=0\nWBNoun=0\nWBSeq=1\n");
        let k = CharacterKeys::from_section(&file[0]).unwrap();
        assert_eq!(k.goodbye, Some(crate::msg::Tuple::new(1000, 4, 0, 7, 1)));
        assert_eq!(k.welcome_back, None);
    }

    #[test]
    fn alarm_line_keys_keep_the_authored_sequence_run() {
        let file = kq_text::parse(b"[Witch]\nclassType=KQMonster\nAlarmMsg=3000\nAlarmNoun=4\nAlarmVerb=0\nAlarmCase=24\nAlarmSeq=1\nAlarmEnd=2\n");
        let keys = CharacterKeys::from_section(&file[0]).unwrap();
        let line = Some((crate::msg::Tuple::new(3000, 4, 0, 24, 1), 2));
        assert_eq!(keys.alarm_line, line);
        assert_eq!(AiSettings::from_keys(&keys).alarm_line, line);
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_swamp_and_dead_city_alarm_lines_reach_ai_settings() {
        let game = crate::GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        for (world, file, expected) in [
            ("Swamp", "SWMPWICH.KQ", crate::msg::Tuple::new(3000, 4, 0, 24, 1)),
            ("DeadCity", "SKEL3.KQ", crate::msg::Tuple::new(2000, 63, 0, 120, 1)),
        ] {
            let archive = crate::VolArchive::open(&game.volume_path(world, "kq").unwrap()).unwrap();
            let bytes = archive.unpack(archive.find(file).unwrap()).unwrap().data;
            let section = kq_text::parse(&bytes);
            let keys = CharacterKeys::from_section(&section[0]).unwrap();
            assert_eq!(AiSettings::from_keys(&keys).alarm_line, Some((expected, 2)), "{world}/{file}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_builtin_alarm_types_reach_ai_settings() {
        let game = crate::GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let types_file = game.find("GAME/Kq/Monstats.mtl").unwrap();
        let (types, errors) = MonsterTypes::parse(&std::fs::read(types_file).unwrap());
        assert!(errors.is_empty(), "{errors:?}");
        for (world, file, expected) in [
            ("DeadCity", "SKEL2.KQ", "skeleton2"),
            ("IceWorld", "orcbow.kq", "orcbow"),
            ("Barren", "dwarfbow.kq", "dwarfbow"),
            ("temple1", "henchspr.kq", "hencspr1"),
        ] {
            let (kind, _) = types.find(expected).unwrap();
            assert!(kind.file.eq_ignore_ascii_case(file), "{expected}: {}", kind.file);
            let archive = crate::VolArchive::open(&game.volume_path(world, "kq").unwrap()).unwrap();
            let bytes = archive.unpack(archive.find(file).unwrap()).unwrap().data;
            let section = kq_text::parse(&bytes);
            let keys = CharacterKeys::from_section(&section[0]).unwrap();
            let line = MonsterLine::from_command(&["sample".into(), expected.into()]).unwrap();
            let ai = AiSettings::from_line(&keys, &line, kind);
            assert!(ai.monster_type.as_deref().is_some_and(|kind| kind.eq_ignore_ascii_case(expected)),
                "{world}/{file}: {:?}", ai.monster_type);
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_dead_city_surprise_keys_are_read_without_selecting_a_line() {
        let game = crate::GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let archive = crate::VolArchive::open(&game.volume_path("DeadCity", "kq").unwrap()).unwrap();
        for (file, noun, count) in [
            ("SKEL2.KQ", 65, 4),
            ("SKELBOW.KQ", 65, 4),
            ("SKELBS.KQ", 65, 4),
            ("SKELETON.KQ", 65, 4),
            ("SKELKING.KQ", 15, 1),
            ("SKELTOWR.KQ", 16, 1),
        ] {
            let bytes = archive.unpack(archive.find(file).unwrap()).unwrap().data;
            let section = kq_text::parse(&bytes);
            let keys = CharacterKeys::from_section(&section[0]).unwrap();
            assert_eq!(keys.surprise_line, Some((crate::msg::Tuple::new(2000, noun, 0, 98, 1), count)), "{file}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn installed_dragon_heads_keep_their_defeat_pause_and_collision() {
        let game = crate::GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let archive = crate::VolArchive::open(&game.volume_path("IceWorld", "kq").unwrap()).unwrap();
        for file in ["draglhed.kq", "dragrhed.kq"] {
            let bytes = archive.unpack(archive.find(file).unwrap()).unwrap().data;
            let section = kq_text::parse(&bytes);
            let keys = CharacterKeys::from_section(&section[0]).unwrap();
            assert_eq!(keys.class, Class::DragonHead, "{file}");
            assert_eq!(keys.dragon_dead_pause, Some(3.0), "{file}");
            assert_eq!(keys.dragon_bite_rad, Some(3000.0), "{file}");
            assert_eq!(keys.dragon_fire_file.as_deref(), Some(if file.starts_with("dragl") { "draglfir.kq" } else { "dragrfir.kq" }), "{file}");
            assert_eq!((keys.collider_type, keys.collider_mask), (0x4042, 0), "{file}");
            assert!(!keys.gravity, "{file} lost the DragonHead constructor's no-gravity default");
        }
    }

    #[test]
    fn lips_give_the_face_and_shapes() {
        let file = kq_text::parse(b"[Wizard]\nclassType=KQMonster\nlips=WizardLips\n[WizardLips]\nclassType=KQLips\nlip0=WF0.bmp\nlip1=WF1.bmp\nlip7=WF7.bmp\n");
        let keys = CharacterKeys::from_section(&file[0]).unwrap();
        let lips = Lips::of(&file, &keys).unwrap().unwrap();
        assert_eq!(lips.face, "WF0.bmp");
        assert_eq!(lips.texture(1), Some("WF1.bmp"));
        assert_eq!(lips.texture(9), Some("WF0.bmp"));
        assert_eq!(lips.texture(3), None);
        let file = kq_text::parse(b"[X]\nclassType=KQMonster\nlips=Nope\n");
        let keys = CharacterKeys::from_section(&file[0]).unwrap();
        assert!(Lips::of(&file, &keys).unwrap().is_err());
    }

    #[test]
    fn anm_lists_give_movements_and_the_current_one() {
        let anm = b"[chickenAnimLoops]\nclassType=KQAnimLoopList\nnMovement=2\nMovement0=attack\nMovement1=stop\n\
[movement0]\nloop=chk_atk.kqs chk_atk 0.000000 1.0 0 0\n[movement1]\nloop=chk_stop.kqs chk_stop 0.000000 1.0 1 1\n";
        let list = AnimList::parse(anm).unwrap();
        assert_eq!(list.movements.len(), 2);
        assert_eq!(list.index("STOP"), Some(1));
        let c = list.current(Some("stop")).unwrap();
        assert_eq!((c.movement, c.fell_back, c.shape.as_str()), (1, false, "chk_stop.kqs"));
        let c = list.current(None).unwrap();
        assert_eq!((c.movement, c.fell_back), (0, true));
        let c = list.current(Some("dance")).unwrap();
        assert_eq!((c.movement, c.fell_back), (0, true));
    }
}
