//! Dead City tower encounter, fighting.md section 7a and rule 23.
use crate::active::{Request, WorldState};
use crate::character::state_number;
use crate::collide::{BallStack, Placement};
use crate::connor_mover::MoverWorld;
use crate::fight::HitKind;
use kq8_data::{characters::TowerKeys, msg::Tuple};

#[derive(Debug, Clone)]
pub struct Tower {
    pub keys: TowerKeys,
    pub move_time: f64,
    /// Original save-only time of day, five seconds after world entry.
    pub time_to_run: f64,
    pub stagger_ended: bool,
    pub flinch_pause: f64,
    greeted: bool,
    /// Where the camera was before the greeting; it flies back there.
    old_camera: Option<[f32; 3]>,
    fall: Option<Fall>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Fall {
    origin: Placement,
    landing: Option<[f32; 3]>,
    screamed: bool,
    ended: bool,
    mail: Option<String>,
}

/// Mutable tower-only state; its immutable rules still come from GOG data.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct SavedTower {
    move_due: f64,
    time_to_run_due: f64,
    stagger_ended: bool,
    flinch_pause: f64,
    greeted: bool,
    fall: Option<Fall>,
}

impl SavedTower {
    pub(crate) fn valid(&self) -> bool {
        let finite = |point: [f32; 3]| point.into_iter().all(f32::is_finite);
        self.move_due.is_finite() && self.time_to_run_due.is_finite()
            && self.flinch_pause.is_finite() && self.flinch_pause >= 0.0
            && self.fall.as_ref().is_none_or(|fall| {
                finite(fall.origin.position) && fall.origin.rotation.into_iter().all(finite)
                    && fall.landing.is_none_or(finite)
                    && fall.mail.as_ref().is_none_or(|name| !name.is_empty() && name.len() <= 256 && !name.chars().any(char::is_control))
            })
    }
}

impl Tower {
    pub fn new(keys: TowerKeys) -> Self {
        Self { move_time: keys.move_time, time_to_run: 5.0, keys, stagger_ended: false, flinch_pause: crate::fight::FLINCH_PAUSE, greeted: false, old_camera: None, fall: None }
    }

    /// The alarm radius it should have now: 0 until it has greeted Connor.
    pub(crate) fn alarm_radius(&self) -> f32 {
        if self.greeted { self.keys.real_alarm } else { 0. }
    }

    pub(crate) fn take(&self, now: f64) -> SavedTower {
        SavedTower {
            move_due: if self.move_time == 0.0 { 0.0 } else { self.move_time - now },
            time_to_run_due: self.time_to_run - now,
            stagger_ended: self.stagger_ended, flinch_pause: self.flinch_pause,
            greeted: self.greeted, fall: self.fall.clone(),
        }
    }

    pub(crate) fn restore(&mut self, saved: &SavedTower, now: f64) {
        self.move_time = if saved.move_due == 0.0 { 0.0 } else { saved.move_due + now };
        self.time_to_run = saved.time_to_run_due + now;
        self.stagger_ended = saved.stagger_ended;
        self.flinch_pause = saved.flinch_pause;
        self.greeted = saved.greeted;
        self.fall.clone_from(&saved.fall);
    }
}

fn floor_below(scene: &dyn MoverWorld, from: [f32; 3], depth: f32) -> Option<[f32; 3]> {
    let [x, y, z] = from;
    let to = [x, y, z - depth];
    let point = BallStack { radius: 0., heights: vec![0.] };
    let hit = scene.sweep(&point, from, to).map(|h| h.touch[2]);
    let terrain = scene.ground(x, y).map(|(height, _)| height).filter(|&height| height >= to[2] && height <= z);
    hit.into_iter().chain(terrain).max_by(f32::total_cmp).map(|h| [x, y, h])
}

impl WorldState {
    fn tower_say(&mut self, actor: &str, verb: u8, case: u8, seq: u8) {
        let first = Tuple::new(2000, 16, verb, case, seq);
        let text = self.talk.queue(&crate::talk::Speak { issuer: actor.into(), first, last: seq, nofade: false }, self.now());
        self.fight_note(actor, format!("tower line {first}: {text}"));
    }

    fn tower_camera(&mut self, spot: [f32; 3], aim: [f32; 3]) {
        let (tilt, heading) = crate::camera::view_angles(std::array::from_fn(|k| aim[k] - spot[k]));
        self.requests.push(Request::Move { who: "KQCamera".into(), flags: 0, position: spot, turn: [tilt, 0., heading], at: "tower fall".into() });
    }

    fn tower_controls(&mut self, on: bool) {
        self.requests.push(Request::CameraFollow { connor: on, at: "tower skeleton".into() });
        self.requests.push(Request::HandsOff { on: !on, at: "tower skeleton".into() });
    }

    pub(crate) fn tower_notified(&mut self, actor: &str, data: &[String]) {
        let Some(i) = self.character_index(actor) else { return };
        let Some(t) = self.anims[i].character.as_mut().and_then(|c| c.tower.as_mut()) else { return };
        if data.first().is_none_or(|s| !s.eq_ignore_ascii_case("Connor")) { return; }
        let state = |k: usize| data.get(k).and_then(|v| v.parse::<u32>().ok());
        let (old, new) = (state(1), state(2));
        if new == Some(state_number::SWAP_WEAPONS) {
            if self.weapon_mode == crate::weapons::WeaponMode::Ranged { self.tower_say(actor, 0, 102, 1); }
        } else if old == Some(state_number::ROPE) && !t.greeted {
            // Its trap covers only the top, so it can't hear him start to
            // climb: the scene comes when he gets off the rope.
            t.greeted = true;
            t.old_camera = self.camera_at;
            self.tower_greeting(i);
            self.tower_say(actor, 0, 18, 1);
        }
    }

    fn tower_greeting(&mut self, i: usize) {
        let lock = crate::connor_inventory::rope_lock(self, true, "tower greeting");
        self.requests.push(Request::HandsOff { on: true, at: "tower greeting".into() });
        let connor = self.connor_at;
        let a = &mut self.anims[i];
        let (base, name) = (a.player.base, a.player.name.clone());
        if let (Some(c), Some(at)) = (a.character.as_mut(), connor) { c.ask_turn([at[0], at[1]]); }
        self.requests.push(Request::CamSpot { spot: base.to_world([0., -500., 1200.]), newlist: true, at: "tower greeting".into() });
        self.requests.push(Request::CamCut { aim: base.position, roll: 0., at: "tower greeting".into() });
        self.fight_note(&name, format!("tower greeting: Connor got off the rope{lock}"));
    }

    /// A camera flight ended. The original tells Connor's listeners with
    /// Cue 201; only the tower skeleton is known to need it from here.
    pub fn camera_flight_ended(&mut self) {
        let listeners = self.connor_listeners();
        for name in listeners {
            let tower = self.character_index(&name).is_some_and(|i| self.anims[i].character.as_ref().is_some_and(|c| c.tower.is_some()));
            if tower { self.queue.send(self.now(), 0., &name, "KQCueEvent", &["201".into()], "camera flight ended"); }
        }
    }

    /// These are native scene lines. The ordinary speech callback's request
    /// for Stop would otherwise interrupt the fall animations.
    pub(crate) fn tower_speech_ended(&mut self, actor: &str, line: Tuple) -> bool {
        let Some(i) = self.character_index(actor) else { return false };
        if self.anims[i].character.as_ref().and_then(|c| c.tower.as_ref()).is_none() { return false; }
        if line == Tuple::new(2000, 16, 0, 18, 1) {
            self.music.push(crate::music::MusicRequest::Push("mtower.aud".into()));
            let aim = self.anims[i].player.base.position;
            let back = self.anims[i].character.as_mut().and_then(|c| c.tower.as_mut()).and_then(|t| t.old_camera.take());
            if let Some(spot) = back {
                // The flight's end brings Cue 201 (camera_flight_ended).
                self.requests.push(Request::CamSpot { spot, newlist: true, at: "tower greeting ends".into() });
                self.requests.push(Request::CamFly { aim, seconds: None, end_roll: None, at: "tower greeting ends".into() });
            } else {
                self.queue.send(self.now(), 0., actor, "KQCueEvent", &["201".into()], "tower greeting ended, no camera");
            }
        }
        line.file == 2000 && line.noun == 16 && matches!((line.verb, line.case), (0, 18 | 102) | (12, 22))
    }

    pub(crate) fn tower_fall_start(&mut self, i: usize) {
        crate::connor_inventory::rope_lock(self, true, "tower fall");
        let a = &mut self.anims[i];
        let name = a.player.name.clone();
        let tower = a.character.as_mut().unwrap().tower.as_mut().unwrap();
        tower.fall = Some(Fall { origin: a.player.base, landing: None, screamed: false, ended: false, mail: None });
        self.requests.push(Request::ConnorWait { at: "tower fall".into() });
        self.tower_controls(false);
        self.tower_say(&name, 12, 22, 1);
    }

    pub(crate) fn tower_ground_step(&mut self, i: usize, scene: &dyn MoverWorld) -> bool {
        let now = self.now();
        let a = &mut self.anims[i];
        let p = a.player.base;
        let name = a.player.name.clone();
        let c = a.character.as_mut().unwrap();
        let t = c.tower.as_mut().unwrap();
        if let Some(f) = t.fall.as_mut() {
            if f.landing.is_none() {
                f.landing = floor_below(scene, f.origin.to_world([0., 2000., 0.]), 100_000.);
            }
            return true;
        }
        let stagger = (a.player.movement_name().eq_ignore_ascii_case("reactback") && !a.player.has_ended()) || t.stagger_ended;
        if stagger {
            t.move_time = now + t.keys.stun_pause;
            if floor_below(scene, p.to_world([0., 400., 0.]), 1000.).is_none() {
                self.fight_note(&name, "reactback: no support 400 behind, starts the fall");
                self.character_dies(i, HitKind::Normal, false);
            } else if std::mem::take(&mut t.stagger_ended) {
                c.set_state(&mut a.player, "Wait", &[], now);
            }
            return true;
        }
        false
    }

    pub(crate) fn tower_has_forward_ground(&self, i: usize, scene: &dyn MoverWorld) -> bool {
        floor_below(scene, self.anims[i].player.base.to_world([0., -1000., 0.]), 1000.).is_some()
    }

    pub(crate) fn tower_fall_end(&mut self, i: usize, movement: &str) -> bool {
        let a = &mut self.anims[i];
        let name = a.player.name.clone();
        let c = a.character.as_mut().unwrap();
        let Some(fall) = c.tower.as_mut().and_then(|t| t.fall.as_mut()) else { return false };
        let p = fall.origin;
        let landing = fall.landing.unwrap_or_else(|| p.to_world([0., 2000., 0.]));
        let mut camera = None;
        let mut cue_delay = None;
        let next = match movement.to_ascii_lowercase().as_str() {
            "teeter" => {
                let spot = p.to_world([0., 2000., -5000.]);
                camera = Some((spot, std::array::from_fn(|k| p.position[k] + (spot[k] - p.position[k]) * 0.9)));
                cue_delay = Some(2.18);
                Some("die")
            }
            "die" => {
                let around = Placement { position: landing, ..p };
                camera = Some((around.to_world([3000., 0., 2000.]), landing));
                a.player.base.position = p.to_world([0., 600., 0.]);
                a.player.base.position[2] = landing[2] + 5000.;
                Some("die2")
            }
            "die2" => {
                a.player.base.position = landing;
                Some("fallend")
            }
            "fallend" => {
                fall.ended = true;
                cue_delay = Some(3.);
                None
            }
            _ => return true,
        };
        c.fight.as_mut().unwrap().dying = Some(next.map(String::from));
        if let Some(m) = next { a.player.start(m); }
        if let Some((spot, aim)) = camera { self.tower_camera(spot, aim); }
        if next == Some("fallend") {
            let start = self.items.objects.len();
            self.drop_items(i);
            self.lay_kept_drop(i);
            let mail = self.items.objects[start..].iter().find(|o| o.kind.eq_ignore_ascii_case("INVITEM_ChainMailShirt")).map(|o| o.name.clone());
            self.anims[i].character.as_mut().unwrap().tower.as_mut().unwrap().fall.as_mut().unwrap().mail = mail;
        }
        if let Some(delay) = cue_delay {
            self.queue.send(self.now(), delay, &name, "KQCueEvent", &["50".into()], "tower fall");
        }
        self.fight_note(&name, format!("tower {movement} ended, next {next:?}"));
        true
    }

    pub(crate) fn tower_cue(&mut self, actor: &str, cue: Option<&String>) -> bool {
        let Some(i) = self.character_index(actor) else { return false };
        let c = self.anims[i].character.as_mut().unwrap();
        let Some(t) = c.tower.as_mut() else { return false };
        match cue.map(String::as_str) {
            Some("201") => {
                if let Some(ai) = &mut c.ai { ai.settings.alarm_radius = t.keys.real_alarm; }
                self.fight_note(actor, "tower Cue 201: enabled its real alarm radius");
                self.tower_controls(true);
                crate::connor_inventory::rope_lock(self, false, "tower Cue 201");
                if self.connor_invisible() { self.tower_say(actor, 0, 98, 1); }
            }
            Some("50") => {
                let Some(fall) = t.fall.as_mut() else { return false };
                if !fall.screamed {
                    fall.screamed = true;
                    self.tower_say(actor, 12, 22, 2);
                } else if fall.ended {
                    let mail = fall.mail.take();
                    if let Some(p) = self.connor_at {
                        let placement = Placement { position: p, rotation: kq8_data::objects::rotation([0., 0., self.connor_heading]) };
                        self.tower_camera(placement.to_world([0., -5000., 1000.]), p);
                    }
                    self.tower_controls(true);
                    crate::connor_inventory::rope_lock(self, false, "tower fall ended");
                    self.music.push(crate::music::MusicRequest::Pop("mtower.aud".into()));
                    self.death_ended(i, self.now());
                    if let Some(item) = mail.and_then(|name| self.items.objects.iter_mut().find(|o| o.name == name)) { item.script = Some("chainmal.cs".into()); }
                }
            }
            _ => return false,
        }
        true
    }
}
