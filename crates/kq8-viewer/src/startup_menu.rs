//! Bevy input and display for the original startup menu.
use crate::keyboard_input::Keyboard;
use crate::option_settings::Preferences;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{CursorIcon, CustomCursor, CustomCursorImage, Monitor, OnMonitor, PrimaryMonitor, PrimaryWindow};
use kq8_audio::{Command, Output};
use kq8_core::credits;
use kq8_core::graphics_menu;
use kq8_core::modern_display::{Choice as DisplayChoice, Ratio, ViewMode};
use kq8_core::controls_menu;
use kq8_core::keyboard_menu;
use kq8_core::modern_display::SmoothAnimation;
use kq8_core::mouse_menu::CameraStyle;
pub use kq8_core::main_menu::Key;
use kq8_core::main_menu::{Action, Art, Choice};
use kq8_core::options_menu;
use kq8_core::save_menu::{self, Mode};
use kq8_core::sound::Groups;
use kq8_data::{aud, GameDir};
use std::{collections::BTreeMap, sync::Arc};
use std::{collections::VecDeque, path::Path};

#[cfg(test)]
#[path = "ending_lifetime.rs"]
mod ending_lifetime;
#[cfg(all(test, windows))]
#[path = "movie_failure_tests.rs"]
mod movie_failure_tests;
#[cfg(test)]
#[path = "display_transition_tests.rs"]
mod display_transition_tests;
#[cfg(test)]
#[path = "help_menu_tests.rs"]
mod help_menu_tests;
#[cfg(all(test, windows))]
#[path = "software_surface_tests.rs"]
mod software_surface_tests;
#[cfg(test)]
#[path = "graphics_lifecycle_tests.rs"]
mod graphics_lifecycle_tests;
#[cfg(test)]
#[path = "controls_menu_tests.rs"]
mod controls_menu_tests;
#[cfg(all(test, windows))]
#[path = "graphics_profile_frontend_tests.rs"]
mod graphics_profile_frontend_tests;

/// The original screen object survives leaving Options and opening Main
/// again. Active ownership moves into Menu; Back returns it here.
#[derive(Resource)]
struct RetainedGraphics(graphics_menu::Screen);

#[derive(Resource, Default)]
pub struct MenuRequest(pub bool, pub Vec<Key>);

#[derive(Resource)]
struct Source {
    game: std::path::PathBuf,
    sound: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, bevy::ecs::schedule::ScheduleLabel)]
struct DisplayMenu;

/// A failed asynchronous restore has already taken its world down. Present
/// the startup menu again so the player can pick another save or start New.
pub fn return_to_title(world: &mut World) -> Result<(), String> {
    let log = world.resource::<crate::Shared>().log.clone();
    let source = world.resource::<Source>();
    let mut menu = Menu::open(
        &source.game,
        Vec::new(),
        source.sound,
        &mut log.lock().unwrap(),
    )?;
    menu.state = session_menu_choice(world);
    if let Some(sound) = world.get_resource::<crate::sound_view::SoundSim>() { sound.menu_pause(true); }
    world.insert_resource(menu);
    world.run_schedule(DisplayMenu);
    Ok(())
}

pub fn register(app: &mut App, game: &Path, sound: bool) {
    if !app.world().contains_resource::<Preferences>() {
        app.insert_resource(Preferences::load(game));
    }
    app.insert_resource(Source {
        game: game.to_path_buf(),
        sound,
    })
    .add_systems(First, crate::option_settings::apply_to_world)
    .init_resource::<MenuRequest>()
    .init_resource::<PresentationQueue>()
    .add_systems(DisplayMenu, show)
    .add_systems(Update, fade_theme.run_if(resource_exists::<FadingTheme>))
    .add_systems(
        Last,
        (
            open_presentation,
            open_if_requested,
            finish_capture,
            typed_name,
            step.run_if(resource_exists::<Menu>),
        )
            .chain()
            .before(crate::world_build::world_change_step),
    );
    crate::display_mode::register(app, crate::display_mode::VIEWER_CAPABILITIES);
}

#[derive(Default, Resource)]
struct PresentationQueue(VecDeque<credits::Presentation>);

pub fn movie_active(world: &World) -> bool {
    world
        .get_resource::<Menu>()
        .is_some_and(|menu| menu.movie.is_some())
}

fn open_presentation(world: &mut World) {
    if let Some(mut sim) = world.get_resource_mut::<crate::door_view::DoorSim>() {
        let requests = std::mem::take(&mut sim.active.world.presentations);
        world.resource_mut::<PresentationQueue>().0.extend(requests);
    }
    if !world.contains_resource::<Menu>() {
        present_next(world);
    }
}

fn present_next(world: &mut World) {
    use credits::Presentation;
    while let Some(request) = world.resource_mut::<PresentationQueue>().0.pop_front() {
        let result = match request {
            Presentation::EndGame => {
                crate::world_build::end_gameplay(world);
                if let Err(error) = return_to_title(world) {
                    world.resource::<crate::Shared>().log.lock().unwrap()
                        .summary(format!("ending: could not open Main: {error}"));
                }
                if !world.resource::<PresentationQueue>().0.is_empty() {
                    continue;
                }
                Ok(())
            }
            Presentation::Movie(name) => {
                let after = if world.contains_resource::<Menu>() {
                    MovieReturn::Menu
                } else if gameplay_available(world) {
                    MovieReturn::Gameplay
                } else {
                    MovieReturn::Title
                };
                open_movie(world, &name, after)
            }
            Presentation::Credits => open_ending_credits(world),
        };
        if let Err(e) = result {
            world
                .resource::<crate::Shared>()
                .log
                .lock()
                .unwrap()
                .summary(format!("presentation: {e}"));
            continue;
        }
        break;
    }
}

/// The movie player can call this after the preceding final AVI has ended.
/// The completed region and Connor remain available for late score sampling.
pub fn open_ending_credits(world: &mut World) -> Result<(), String> {
    let source = world.resource::<Source>();
    let log = world.resource::<crate::Shared>().log.clone();
    let page = credits_screen(world)?;
    let choice = session_menu_choice(world);
    if world.contains_resource::<Menu>() {
        let has_saves = !crate::world_build::list_slots()?.is_empty();
        let mut menu = world.resource_mut::<Menu>();
        menu.state = choice;
        menu.state.set_saves(has_saves);
        menu.options = None;
        menu.graphics = None;
        menu.controls = None;
        menu.slot_page = None;
        menu.credits = Some(page);
        credit_status(world, "doCredits");
        redraw(world);
        return Ok(());
    }
    let mut menu = Menu::open(
        &source.game,
        Vec::new(),
        source.sound,
        &mut log.lock().unwrap(),
    )?;
    menu.state = choice;
    menu.credits = Some(page);
    if let Some(sound) = world.get_resource::<crate::sound_view::SoundSim>() {
        sound.menu_pause(true);
    }
    world.insert_resource(menu);
    world.run_schedule(DisplayMenu);
    credit_status(world, "doCredits");
    Ok(())
}

fn credits_screen(world: &World) -> Result<credits::Screen, String> {
    let graphics = &world.resource::<Preferences>().settings.graphics;
    let size = world.get_resource::<Menu>().map_or_else(
        || kq8_core::caption::screen(graphics.high_resolution), |menu| menu.art.size());
    let now = world.resource::<Time<Real>>().elapsed();
    let mut page = credits::Screen::open(&world.resource::<Source>().game, size, now)?;
    page.set_palette(graphics.brightness,
        kq8_data::palette::Output::from_mode(&graphics.mode).unwrap_or(kq8_data::palette::Output::Direct3D));
    Ok(page)
}

fn credit_status(world: &World, source: &str) {
    let menu = world.resource::<Menu>();
    let Some(page) = menu.credits.as_ref() else {
        return;
    };
    world
        .resource::<crate::Shared>()
        .log
        .lock()
        .unwrap()
        .summary(format!(
            "credits: {source} 400.MSG card {}/{}, team photo {}, score {:?}",
            page.index + 1,
            page.count(),
            page.team_photo(),
            page.score()
        ));
}

fn end_credits(world: &mut World) {
    let slots = crate::world_build::scan_slots();
    let choice = session_menu_choice(world);
    let mut menu = world.resource_mut::<Menu>();
    menu.credits = None;
    menu.options = None;
    menu.graphics = None;
    menu.controls = None;
    menu.slot_page = None;
    menu.state = choice;
    if let Ok((slots, corrupt)) = &slots {
        menu.state.set_saves(!slots.is_empty());
        if let Some(id) = corrupt { menu.state.ask_corrupt(*id); }
    }
    if let Some(output) = &menu.audio.output { output.send([Command::Stop { id: THEME_ID }]); }
    menu.audio.play("theme.aud");
    menu.main_clock = std::time::Instant::now();
    menu.shown = Some(menu.main_clock);
    menu.mask_frame = 0;
    if let Err(error) = slots {
        world.resource::<crate::Shared>().log.lock().unwrap().summary(format!("menu: could not scan saves: {error}"));
    }
    world
        .resource::<crate::Shared>()
        .log
        .lock()
        .unwrap()
        .summary("credits: returned to Main after one-second theme fade");
    redraw(world);
}

/// Both the regular real-time update and keyboard delivery check the
/// same deadline. No key or pointer event is an unconditional next card.
fn update_credits(world: &mut World, key: Option<Key>) -> bool {
    let now = world.resource::<Time<Real>>().elapsed();
    let result = world.resource_scope(|world, mut menu: Mut<Menu>| {
        menu.credits.as_mut().unwrap().update(now, key, || credits::ScoreState {
            game_started: world.resource::<crate::world_build::WorldChange>().game_started,
            connor: world.get_resource::<crate::door_view::DoorSim>()
                .and_then(|sim| sim.active.world.connor_stats),
        })
    });
    let result = match result {
        Ok(result) => result,
        Err(error) => {
            world.resource::<crate::Shared>().log.lock().unwrap().summary(format!("credits: {error}"));
            world.resource_mut::<Menu>().credits.as_mut().unwrap()
                .update(now, Some(Key::Escape), credits::ScoreState::default).unwrap()
        }
    };
    match result {
        credits::Update::Main => { end_credits(world); return true; }
        credits::Update::BeginExit => {
            world.resource::<crate::Shared>().log.lock().unwrap().summary("credits: fading menu theme for one second before Main");
        }
        credits::Update::Changed => { credit_status(world, "timer"); redraw(world); }
        credits::Update::Stay => {}
    }
    let menu = world.resource::<Menu>();
    if let (Some(fade), Some(output)) = (menu.credits.as_ref().and_then(|page| page.exit_gain(now)), &menu.audio.output) {
        let gain = menu.audio.groups.loudness(4) * fade;
        output.send([Command::Gains { id: THEME_ID, gains: [gain; 2] }]);
    }
    false
}

fn gameplay_available(world: &World) -> bool {
    let session = world.resource::<crate::world_build::WorldChange>();
    session.game_started && session.gameplay_available
        && world.get_resource::<crate::door_view::DoorSim>().is_some_and(|sim|
            sim.active.world.scripted_death != kq8_core::connor::ScriptedDeath::GameOver)
        && !world.get_resource::<crate::connor_view::ConnorSim>().is_some_and(|connor|
            connor.walker.mode == kq8_core::connor::Mode::Dead)
}

fn session_menu_choice(world: &World) -> Choice {
    if gameplay_available(world) { Choice::in_game() } else { Choice::default() }
}

fn open_if_requested(world: &mut World) {
    if world.contains_resource::<Menu>()
        || !world
            .resource::<crate::world_build::WorldChange>()
            .accepts_menu()
    {
        return;
    }
    let requested = std::mem::take(&mut *world.resource_mut::<MenuRequest>());
    let Some(connor) = world.get_resource::<crate::connor_view::ConnorSim>() else {
        return;
    };
    let dead = connor.walker.mode == kq8_core::connor::Mode::Dead
        || world.get_resource::<crate::door_view::DoorSim>().is_some_and(|sim|
            sim.active.world.scripted_death == kq8_core::connor::ScriptedDeath::GameOver);
    let escape = world
        .resource::<ButtonInput<KeyCode>>()
        .just_pressed(KeyCode::Escape);
    if !dead && !escape && !requested.0 {
        return;
    }
    if !dead && connor.hands_off {
        world.resource::<crate::Shared>().log.lock().unwrap().summary(
            format!("menu: gameplay menu request blocked by handsOff at Connor update {}", connor.updates));
        return;
    }
    let log = world.resource::<crate::Shared>().log.clone();
    let source = world.resource::<Source>();
    let menu = Menu::open(
        &source.game,
        requested.1,
        source.sound,
        &mut log.lock().unwrap(),
    );
    match menu {
        Err(e) => {
            log.lock()
                .unwrap()
                .summary(format!("menu: could not open: {e}"));
        }
        Ok(mut menu) => {
            if dead {
                if let Some(mut gui) = world.get_resource_mut::<crate::gui_view::Gui>() {
                    if gui.popup.take().is_some() {
                        gui.panels.set(kq8_core::panels::Group::Popup, false, "the death menu opens");
                    }
                }
            }
            menu.state = session_menu_choice(world);
            if let Some(sim) = world.get_resource::<crate::sound_view::SoundSim>() {
                sim.menu_pause(true);
            }
            // Freeze the clock immediately. Capture the gameplay view before
            // an opaque menu node is added to the render target (rule 7).
            if !dead {
                let entity = world
                    .spawn(Screenshot::primary_window())
                    .observe(captured)
                    .id();
                menu.capture = Some((entity, std::time::Instant::now()));
                world.insert_resource(menu);
            } else {
                world.insert_resource(menu);
                world.run_schedule(DisplayMenu);
            }
        }
    }
}

fn captured(
    event: On<ScreenshotCaptured>,
    menu: Option<ResMut<Menu>>,
    gui: Option<Res<crate::gui_view::Gui>>,
) {
    let (Some(mut menu), Some(gui)) = (menu, gui) else {
        return;
    };
    if menu.capture.is_none_or(|(e, _)| e != event.entity) {
        return;
    }
    if let Ok(dynamic) = event.image.clone().try_into_dynamic() {
        let pixels = dynamic.to_rgba8();
        menu.current_thumbnail = save_menu::thumbnail(
            pixels.as_raw(),
            pixels.width() as usize,
            pixels.height() as usize,
            &gui.palette,
        );
    }
    menu.capture = None;
}

fn finish_capture(world: &mut World) {
    let Some(menu) = world.get_resource::<Menu>() else {
        return;
    };
    if menu.shown.is_some() {
        return;
    }
    if let Some((_, started)) = menu.capture {
        // A minimised window or lost GPU surface can skip readback. Use the
        // original no-thumbnail picture and keep the save menu accessible.
        if started.elapsed().as_secs_f32() < 2.0 {
            return;
        }
    }
    world.resource_mut::<Menu>().capture = None;
    let available = world.resource::<Menu>().current_thumbnail.is_some();
    world
        .resource::<crate::Shared>()
        .log
        .lock()
        .unwrap()
        .summary(format!(
            "menu: captured 160x120 gameplay thumbnail={available}"
        ));
    world.run_schedule(DisplayMenu);
}

pub fn ordinary_launch(args: &[String]) -> bool {
    let mut iter = args.iter().map(String::as_str);
    while let Some(flag) = iter.next() {
        match flag {
            "--game" | "--renderer" | "--sound" | "--light" | "--haze" | "--dynamic"
            | "--camera" | "--corners" | "--palette" | "--display-profile" => {
                iter.next();
            }
            "--smooth" | "--windowed" | "--fullscreen" | "--dev-keys" => {}
            _ => return false,
        }
    }
    true
}

pub fn parse_keys(input: &str) -> Result<Vec<Key>, String> {
    let mut out = Vec::new();
    for token in input.split(',') {
        if let Some(word) = token.strip_prefix("bind=") {
            let v = keyboard_menu::virtual_key(word)
                .ok_or_else(|| format!("unsupported physical key {word}"))?;
            out.push(Key::Physical(v));
            continue;
        }
        if let Some(text) = token.strip_prefix("type=") {
            out.extend(text.chars().map(Key::Character));
            continue;
        }
        if let Some((op, coords)) = token.split_once('=') {
            if matches!(op, "click" | "drag") {
                let (x, y) = coords
                    .split_once('x')
                    .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))
                    .ok_or_else(|| format!("expected {op}=XxY"))?;
                out.push(if op == "click" {
                    Key::Click(x, y)
                } else {
                    Key::Drag(x, y)
                });
                continue;
            }
        }
        out.push(match token {
            "up" => Key::Up,
            "down" => Key::Down,
            "left" => Key::Left,
            "right" => Key::Right,
            "enter" => Key::Enter,
            "release" => Key::Release,
            "escape" => Key::Escape,
            "delete" => Key::Delete,
            "backspace" => Key::Backspace,
            "tab" => Key::Tab,
            "mouse-up" => Key::MouseUp,
            _ => return Err(format!("unsupported --menu-input key {token}")),
        });
    }
    Ok(out)
}

fn image(art: &Art, choice: &Choice, frame: usize) -> Image {
    canvas_image(art.render_frame(choice, frame))
}

fn canvas_image(canvas: kq8_core::gui_draw::Canvas) -> Image {
    let mut image = crate::object_light::texture_image(
        canvas.width,
        canvas.height,
        canvas.rgba,
        bevy::image::ImageAddressMode::ClampToEdge,
    );
    image.sampler = bevy::image::ImageSampler::nearest();
    image
}

#[derive(Clone, Copy, Debug)]
enum MovieReturn {
    Menu,
    Gameplay,
    Title,
}

struct MoviePage {
    name: String,
    after: MovieReturn,
    playback: Result<crate::movie_player::Playback, String>,
    cursor_visible: Option<bool>,
}

#[derive(Resource)]
pub struct Menu {
    art: Art,
    state: Choice,
    slot_page: Option<(save_menu::Screen, save_menu::Art)>,
    options: Option<options_menu::Screen>,
    graphics: Option<graphics_menu::Screen>,
    controls: Option<controls_menu::Screen>,
    movie: Option<MoviePage>,
    credits: Option<credits::Screen>,
    main_clock: std::time::Instant,
    option_clock: std::time::Instant,
    child_clock: std::time::Instant,
    mask_frame: usize,
    cursor_frame: usize,
    typed: Vec<char>,
    capture: Option<(Entity, std::time::Instant)>,
    current_thumbnail: Option<Vec<u8>>,
    keys: VecDeque<Key>,
    shown: Option<std::time::Instant>,
    image: Handle<Image>,
    audio: MenuAudio,
    old_cursor: Option<CursorIcon>,
    return_pointer: Option<Vec2>,
    paused_at_update: Option<u64>,
}

impl Menu {
    pub(crate) fn plays_movie(&self) -> bool { self.movie.is_some() }

    /// What a gamepad's buttons do here (M8).
    pub(crate) fn pad_place(&self) -> kq8_core::gamepad::Place {
        use kq8_core::gamepad::Place;
        if self.movie.is_some() { return Place::Film; }
        Place::Menu { choosing_key: self.controls.as_ref().is_some_and(|c| c.capture) }
    }

    /// Types a name for a new save, for a player without a keyboard (M8).
    pub(crate) fn name_new_save(&mut self, world: &str) -> Option<String> {
        let number = self.slot_page.as_ref()?.0.unnamed_slot().filter(|_| self.typed.is_empty())?;
        let name = format!("{world} {number}");
        self.typed.extend(name.chars());
        Some(name)
    }

    fn active_mask_frame(&self) -> Option<(&'static str, usize)> {
        if self.movie.is_some() || self.credits.is_some() || self.slot_page.is_some() {
            return None;
        }
        let (page, clock) = if self.graphics.is_some() {
            ("Graphics", self.child_clock)
        } else if self.controls.is_some() {
            ("Controls", self.child_clock)
        } else if self.options.is_some() {
            ("Options", self.option_clock)
        } else {
            ("Main", self.main_clock)
        };
        Some((page, crate::gui_view::picture_tick(clock.elapsed().as_secs_f64() * 1000.0)))
    }

    pub fn open(
        path: &Path,
        keys: Vec<Key>,
        sound: bool,
        log: &mut crate::log::Log,
    ) -> Result<Self, String> {
        let graphics = Preferences::load(path).settings.graphics;
        let mut art = Art::open(path)?;
        art.resize(graphics.high_resolution);
        art.set_palette(graphics.brightness,kq8_data::palette::Output::from_mode(&graphics.mode).unwrap_or(kq8_data::palette::Output::Direct3D));
        Ok(Self {
            art,
            state: Choice::default(),
            slot_page: None,
            options: None,
            graphics: None,
            controls: None,
            movie: None,
            credits: None,
            main_clock: std::time::Instant::now(),
            option_clock: std::time::Instant::now(),
            child_clock: std::time::Instant::now(),
            mask_frame: 0,
            cursor_frame: 0,
            typed: Vec::new(),
            capture: None,
            current_thumbnail: None,
            keys: keys.into(),
            shown: None,
            image: default(),
            audio: MenuAudio::open(path, sound, log)?,
            old_cursor: None,
            return_pointer: None,
            paused_at_update: None,
        })
    }
}

struct MenuAudio {
    output: Option<Output>,
    sounds: BTreeMap<&'static str, Arc<aud::Sound>>,
    groups: Groups,
    next_id: u64,
}

const THEME_ID: u64 = 0;
const MOVIE_ID: u64 = u64::MAX;

impl MenuAudio {
    fn open(path: &Path, sound: bool, log: &mut crate::log::Log) -> Result<Self, String> {
        let game = GameDir::open(path).map_err(|e| e.to_string())?;
        let mut sounds = BTreeMap::new();
        for name in ["theme.aud", "click.aud", "intrface.aud"] {
            let Some(path) = aud::find(&game, "", name) else {
                log.summary(format!("menu: missing sound {name}"));
                continue;
            };
            match std::fs::read(path)
                .map_err(|e| e.to_string())
                .and_then(|b| aud::parse(&b))
            {
                Ok(sample) => {
                    sounds.insert(name, Arc::new(sample));
                }
                Err(e) => log.summary(format!("menu: cannot decode {name}: {e}")),
            }
        }
        let output = if sound {
            Output::open()
                .map_err(|e| log.summary(format!("menu: no audio output: {e}")))
                .ok()
        } else {
            None
        };
        Ok(Self {
            output,
            sounds,
            groups: Groups::default(),
            next_id: 1,
        })
    }

    fn play(&mut self, name: &'static str) {
        let theme = name == "theme.aud";
        let gain = self.groups.loudness(if theme { 4 } else { 1 });
        if let (Some(out), Some(sound)) = (&self.output, self.sounds.get(name)) {
            out.send([Command::Start {
                id: if theme { THEME_ID } else { self.next_id },
                sound: sound.clone(),
                looping: theme,
                gains: [gain; 2],
            }]);
        }
        self.next_id += 1;
    }
}

#[derive(Resource)]
pub struct FadingTheme {
    output: Output,
    started: std::time::Instant,
    gain: f32,
}

pub fn fade_theme(theme: Res<FadingTheme>, mut commands: Commands) {
    let remaining = (1.0 - theme.started.elapsed().as_secs_f32()).max(0.0);
    if remaining == 0.0 {
        theme.output.send([Command::Stop { id: THEME_ID }]);
        commands.remove_resource::<FadingTheme>();
    } else {
        theme.output.send([Command::Gains {
            id: THEME_ID,
            gains: [theme.gain * remaining; 2],
        }]);
    }
}

#[derive(Component)]
struct MenuRoot;

pub fn show(
    mut commands: Commands,
    mut menu: ResMut<Menu>,
    mut images: ResMut<Assets<Image>>,
    shared: Res<crate::Shared>,
    preferences: Res<Preferences>,
    camera: Query<(), With<Camera3d>>,
    window: Query<(Entity, &Window, Option<&CursorIcon>), With<PrimaryWindow>>,
    sim: Option<Res<crate::door_view::DoorSim>>,
    time: Option<Res<Time<Real>>>,
    runtime: Option<Res<crate::graphics_runtime::Runtime>>,
) {
    menu.art.resize(preferences.settings.graphics.high_resolution);
    if let Some(runtime) = runtime {
        match crate::graphics_runtime::runtime_output(&runtime) {
            Ok(output) => menu.art.set_palette(preferences.settings.graphics.brightness, output),
            Err(error) => shared.log.lock().unwrap().summary(format!("palette: menu retained previous colors; {error}")),
        }
    } else if let Ok((_, window, _)) = window.single() {
        let graphics = &preferences.settings.graphics;
        if let Some(output) = kq8_data::palette::Output::from_mode(&graphics.mode) {
            match crate::system_palette::for_software_surface(output, window.mode == bevy::window::WindowMode::Windowed) {
                Ok((output, source)) => {
                    menu.art.set_palette(graphics.brightness, output);
                    if let Some(source) = source {
                        shared.log.lock().unwrap().summary(format!("palette: menu Software window uses Windows static colors via {source:?}"));
                    }
                }
                Err(error) => shared.log.lock().unwrap().summary(format!("palette: menu retained previous colors; {error}")),
            }
        }
    }
    match crate::world_build::scan_slots() {
        Ok((slots, corrupt)) => {
            menu.state.set_saves(!slots.is_empty());
            if let Some(id) = corrupt {
                menu.state.ask_corrupt(id);
            }
        }
        Err(e) => shared
            .log
            .lock()
            .unwrap()
            .summary(format!("menu: could not scan saves: {e}")),
    }
    menu.image = images.add(if let Some(page) = &menu.movie {
        canvas_image(
            menu.art
                .movie_screen(page.playback.is_err().then_some(&page.name)),
        )
    } else if let Some(page) = &menu.credits {
        canvas_image(page.render())
    } else {
        image(&menu.art, &menu.state, 0)
    });
    menu.shown = Some(std::time::Instant::now());
    menu.paused_at_update = sim.map(|s| s.active.world.updates);
    preferences.settings.apply_groups(&mut menu.audio.groups);
    // Credits.KQ specifies only selection and movement sounds. Options
    // already has the menu theme; killGame opens Main before its movie.
    let cue = if menu.movie.is_some() {
        "movie"
    } else if menu.credits.is_none() {
        menu.audio.play("theme.aud");
        "theme.aud"
    } else {
        "ending credits"
    };
    if let Ok((window, _, cursor)) = window.single() {
        menu.old_cursor = cursor.cloned();
        menu.cursor_frame = crate::gui_view::picture_tick(time.as_ref().map_or(0.0,|t|t.elapsed().as_millis() as f64)) % menu.art.cursor_frames().max(1);
        let handle = images.add(canvas_image(menu.art.cursor_frame(menu.cursor_frame)));
        commands
            .entity(window)
            .insert(CursorIcon::Custom(CustomCursor::Image(CustomCursorImage {
                handle,
                hotspot: (0, 0),
                ..default()
            })));
    }
    if camera.is_empty() {
        commands.spawn((Camera2d, MenuRoot));
    }
    commands
        .spawn((
            MenuRoot,
            GlobalZIndex(i32::MAX),
            Node {
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::BLACK),
        ))
        .with_children(|p| {
            p.spawn((
                ImageNode {
                    image: menu.image.clone(),
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
                Node {
                    width: Val::Px(640.),
                    height: Val::Px(480.),
                    ..default()
                },
                MenuPicture,
            ));
        });
    shared.log.lock().unwrap().summary(format!(
        "menu: shown {:?}, {cue}, world clock stopped at {:?}",
        menu.state, menu.paused_at_update
    ));
}

#[derive(Component)]
pub struct MenuPicture;

fn typed_name(
    mut chars: MessageReader<bevy::input::keyboard::KeyboardInput>,
    menu: Option<ResMut<Menu>>,
) {
    let Some(mut menu) = menu else {
        chars.clear();
        return;
    };
    let editing = menu
        .slot_page
        .as_ref()
        .is_some_and(|(s, _)| s.mode == Mode::Save);
    for event in chars.read() {
        if editing && event.state.is_pressed() {
            if let Some(text) = &event.text {
                menu.typed.extend(text.chars().filter(|c| !c.is_control()));
            }
        }
    }
}

fn redraw(world: &mut World) {
    let advanced = world.resource::<Menu>().active_mask_frame().and_then(|(page, frame)| {
        let mut menu = world.resource_mut::<Menu>();
        let previous = std::mem::replace(&mut menu.mask_frame, frame);
        (previous == 0 && frame > 0).then_some((page, frame))
    });
    let menu = world.resource::<Menu>();
    let image = if let Some(page) = &menu.movie {
        canvas_image(
            menu.art
                .movie_screen(page.playback.is_err().then_some(&page.name)),
        )
    } else if let Some(page) = &menu.credits {
        canvas_image(page.render())
    } else if let Some(page) = &menu.graphics {
        canvas_image(page.render(&world.resource::<Preferences>().settings.graphics, &menu.art, menu.mask_frame))
    } else if let Some(page) = &menu.controls {
        canvas_image(page.render(
            &world.resource::<Keyboard>().active,
            world.resource::<Preferences>().mouse,
            &menu.art,
            menu.mask_frame,
        ))
    } else if let Some(page) = &menu.options {
        canvas_image(page.render(
            &world.resource::<Preferences>().settings,
            &menu.art,
            menu.mask_frame,
        ))
    } else {
        match &menu.slot_page {
            Some((state, art)) => canvas_image(art.render(state, &menu.art)),
            None => image(&menu.art, &menu.state, menu.mask_frame),
        }
    };
    let handle = menu.image.clone();
    if let Some(mut target) = world.resource_mut::<Assets<Image>>().get_mut(&handle) {
        *target = image;
    }
    if let Some((page, frame)) = advanced {
        world.resource::<crate::Shared>().log.lock().unwrap().detail(format!("menu: {page} mask advanced on its 100 ms clock to tick {frame}"));
    }
}

/// Resize existing menu objects in place. Their selections, captured key,
/// list/name state, clocks, modal state and audio ownership are retained.
pub(crate) fn resize_presentation(world: &mut World, size: [u32; 2]) {
    let high_available = crate::display_mode::high_available(world);
    let Some(mut menu) = world.get_resource_mut::<Menu>() else { return };
    menu.art.resize(size == [800, 600]);
    let menu = &mut *menu;
    if let Some(page) = &mut menu.options { page.resize(&menu.art); }
    if let Some(page) = &mut menu.graphics {
        if !page.has_device_inventory() { page.set_high_resolution_available(high_available); }
        page.resize(&menu.art);
    }
    if let Some(page) = &mut menu.controls { page.resize(&menu.art); }
    if let Some((_, art)) = &mut menu.slot_page { art.resize(size); }
    redraw(world);
    refresh_cursor(world, true);
}

/// Refresh the existing screen after accepted presentation, preserving its
/// focus and remembered targets. The saved fullscreen name is not active
/// renderer identity when the original Software window device is in use.
pub(crate) fn refresh_graphics_device(world: &mut World) {
    let Some((inventory, active)) = world.get_resource::<crate::graphics_runtime::Runtime>()
        .and_then(|runtime|runtime.active().map(|surface|(runtime.inventory(),surface.clone()))) else { return };
    if let Some(mut menu) = world.get_resource_mut::<Menu>() {
        if let Some(screen) = &mut menu.graphics {
            if screen.has_device_inventory() { screen.set_active_device(active.device,active.high); }
            else { screen.set_device_inventory(inventory,active.device,active.high); }
        }
        redraw(world);
    }
}

pub(crate) fn refresh_modern_display(world: &mut World, choice: DisplayChoice) {
    if let Some(mut menu) = world.get_resource_mut::<Menu>() {
        if let Some(screen) = &mut menu.graphics { screen.set_modern_choice(choice); }
        redraw(world);
    }
}

/// Windows refused a size: take it out of the open Graphics page.
pub(crate) fn refresh_modern_host(world: &mut World) {
    if !world.contains_resource::<Menu>() { return; }
    let (native,modes) = modern_host_modes(world);
    if let Some(screen) = &mut world.resource_mut::<Menu>().graphics { screen.set_modern_host(native,modes); }
    redraw(world);
}

fn modern_host_modes(world: &mut World) -> ([u32; 2],Vec<[u32; 2]>) {
    let window_monitor = world.query_filtered::<&OnMonitor,With<PrimaryWindow>>()
        .iter(world).next().map(|on|on.0);
    let primary = world.query_filtered::<Entity,With<PrimaryMonitor>>().iter(world).next();
    let monitor = window_monitor.or(primary).and_then(|entity|world.get::<Monitor>(entity));
    monitor.map_or(([640,480],Vec::new()), |monitor| {
        ([monitor.physical_width,monitor.physical_height],
            monitor.video_modes.iter().map(|mode|mode.physical_size.to_array())
                .filter(|&pixels|!crate::graphics_runtime::refused(world,monitor.name.as_deref(),pixels)).collect())
    })
}

fn active_modern_choice(world: &World) -> Option<DisplayChoice> {
    let surface = world.get_resource::<crate::graphics_runtime::Runtime>()?.active()?;
    Some(surface.modern_choice.unwrap_or_else(|| {
        let pixels = surface.pixels();
        DisplayChoice { mode: if surface.presentation == crate::graphics_runtime::Presentation::Windowed {
            ViewMode::Windowed } else { ViewMode::Fullscreen },
            ratio: Ratio::nearest(pixels), pixels }
    }))
}

fn restore_palette(world: &mut World, why: &str) {
    if let Err(error) = crate::graphics_runtime::apply_palette(world,why) {
        world.resource::<crate::Shared>().log.lock().unwrap().summary(format!(
            "palette: retained previous surface; {error} ({why})"));
    }
}

fn refresh_cursor(world: &mut World, force: bool) {
    let Some(menu) = world.get_resource::<Menu>() else { return };
    if menu.movie.is_some() { return; }
    let real_ms = world.get_resource::<Time<Real>>().map_or(0.0,|t|t.elapsed().as_millis() as f64);
    let frame = crate::gui_view::picture_tick(real_ms) % menu.art.cursor_frames().max(1);
    if !force && frame == menu.cursor_frame { return; }
    let image = canvas_image(menu.art.cursor_frame(frame));
    world.resource_mut::<Menu>().cursor_frame = frame;
    let handle = world.resource_mut::<Assets<Image>>().add(image);
    if let Ok(window) = world.query_filtered::<Entity,With<PrimaryWindow>>().single(world) {
        world.entity_mut(window).insert(CursorIcon::Custom(CustomCursor::Image(CustomCursorImage {
            handle, hotspot:(0,0), ..default()
        })));
    }
}

/// The slider applies to the active menu surface immediately (Q186).
/// Refresh cached backdrop pixels while retaining each panel's selection.
pub fn palette_changed(world: &mut World, values: crate::live_palette::Values, why: &str) {
    if !world.contains_resource::<Menu>() { return; }
    let (handle,cursor) = {
        let mut menu = world.resource_mut::<Menu>();
        let Menu { art,graphics,controls,options,slot_page,.. } = &mut *menu;
        art.set_palette(values.brightness,values.output);
        if let Some((_, page_art)) = slot_page { page_art.set_palette(values.brightness, values.output); }
        if let Some(page) = graphics { page.palette_changed(art); }
        if let Some(page) = controls { page.palette_changed(art); }
        if let Some(page) = options { page.palette_changed(art); }
        (menu.image.clone(),canvas_image(menu.art.cursor_frame(menu.cursor_frame)))
    };
    let sample = |world:&World| {
        let menu = world.resource::<Menu>();
        let image = world.resource::<Assets<Image>>().get(&handle)?;
        let rgba = image.data.as_deref()?;
        match menu.graphics.as_ref() {
            Some(page) => Some(crate::live_palette::fingerprint(&page.palette_sample(rgba,image.width(),image.height())?)),
            None => Some(crate::live_palette::fingerprint(rgba)),
        }
    };
    let before = sample(world);
    redraw(world);
    let after = sample(world);
    let cursor = world.resource_mut::<Assets<Image>>().add(cursor);
    if let Ok(window) = world.query_filtered::<Entity,With<PrimaryWindow>>().single(world) {
        world.entity_mut(window).insert(CursorIcon::Custom(CustomCursor::Image(CustomCursorImage { handle:cursor,hotspot:(0,0),..default() })));
    }
    world.resource::<crate::Shared>().log.lock().unwrap().summary(format!("palette: menu live brightness {}, layout-masked static pixels before {before:?}, after {after:?}; Graphics and Options backdrops refreshed ({why})",values.brightness));
}

fn option_key(world: &mut World, key: Key) {
    let log = world.resource::<crate::Shared>().log.clone();
    let old = world.resource::<Preferences>().settings.clone();
    let mut settings = old.clone();
    let (back, style) = {
        let mut menu = world.resource_mut::<Menu>();
        let page = menu.options.as_mut().unwrap();
        let back = page.input(key, &mut settings);
        let style = page.camera_style;
        if settings != old {
            settings.apply_groups(&mut menu.audio.groups);
            if old.volume[0] != settings.volume[0] {
                if let Some(output) = &menu.audio.output {
                    output.send([Command::Gains {
                        id: THEME_ID,
                        gains: [menu.audio.groups.loudness(4); 2],
                    }]);
                }
            }
            log.lock().unwrap().summary(format!(
                "options: {key:?} -> {settings:?}, theme gain {:.2}",
                menu.audio.groups.loudness(4)
            ));
        }
        match key {
            Key::Up | Key::Down | Key::Left | Key::Right | Key::Tab => menu.audio.play("click.aud"),
            Key::Click(_, _) | Key::Enter => menu.audio.play("intrface.aud"),
            _ => {}
        }
        (back, style)
    };
    if settings != old {
        world.resource_mut::<Preferences>().settings = settings.clone();
    }
    if style != world.resource::<Preferences>().mouse.camera_style {
        world.resource_mut::<Preferences>().mouse.camera_style = style;
        log.lock().unwrap().summary(format!("options: camera style {}", style.label()));
    }
    if back == options_menu::Destination::Credits {
        match credits_screen(world) {
            Ok(screen) => {
                world.resource_mut::<Menu>().credits = Some(screen);
                credit_status(world, "Options");
            }
            Err(e) => log.lock().unwrap().summary(format!("credits: {e}")),
        }
    } else if back == options_menu::Destination::Graphics {
        let (native,modes) = modern_host_modes(world);
        let choice = active_modern_choice(world).unwrap_or_else(||DisplayChoice {
            mode: ViewMode::Windowed, ratio: Ratio::FourThree, pixels: [640,480] });
        let screen = match world.remove_resource::<RetainedGraphics>() {
            Some(RetainedGraphics(screen)) => Ok(screen),
            None => graphics_menu::Screen::open_modern(&world.resource::<Source>().game,
                &world.resource::<Menu>().art,choice,native,modes.clone()),
        };
        match screen {
            Ok(mut screen) => {
                screen.set_modern_host(native,modes);
                screen.set_modern_choice(choice);
                screen.set_draw_fps(world.resource::<Preferences>().draw_fps);
                screen.set_anti_aliasing(world.resource::<Preferences>().anti_aliasing);
                screen.set_anisotropic(world.resource::<Preferences>().anisotropic);
                screen.set_smooth_animation(SmoothAnimation { on: crate::smooth_view::on() });
                if let Some(runtime) = world.get_resource::<crate::graphics_runtime::Runtime>() {
                    if let Some(active) = runtime.active() {
                        screen.set_device_inventory(runtime.inventory(),active.device.clone(),active.high);
                    }
                } else if !screen.has_device_inventory() { screen.set_high_resolution_available(crate::display_mode::high_available(world)); }
                screen.resize(&world.resource::<Menu>().art);
                screen.palette_changed(&world.resource::<Menu>().art);
                let mut menu = world.resource_mut::<Menu>();
                menu.child_clock = std::time::Instant::now();
                menu.mask_frame = 0;
                menu.graphics = Some(screen);
                log.lock().unwrap().summary(format!("graphics: opened modern display controls; {:?}, native {native:?}",choice));
                restore_palette(world,"Graphics setup");
            }
            Err(e) => log.lock().unwrap().summary(format!("graphics: could not open: {e}")),
        }
    } else if back == options_menu::Destination::Controls {
        let source = &world.resource::<Source>().game;
        let modern = style == CameraStyle::Modern;
        match controls_menu::Screen::open(source, &world.resource::<Menu>().art, modern) {
            Ok(mut screen) => {
                screen.keys = world.resource::<Keyboard>().keys;
                let mut menu = world.resource_mut::<Menu>();
                menu.child_clock = std::time::Instant::now();
                menu.mask_frame = 0;
                menu.controls = Some(screen);
                log.lock().unwrap().summary(format!("controls: opened with the {} camera's actions", style.label()));
            }
            Err(e) => log.lock().unwrap().summary(format!("controls: could not open: {e}")),
        }
    } else if back == options_menu::Destination::Back {
        match world.resource_mut::<Preferences>().store() {
            Ok(()) => log
                .lock()
                .unwrap()
                .summary(format!("options: back to main, {settings:?}")),
            Err(e) => log
                .lock()
                .unwrap()
                .summary(format!("options: settings could not be saved: {e}")),
        }
        world.resource_mut::<Menu>().options = None;
    }
    redraw(world);
}

fn graphics_key(world: &mut World, key: Key) {
    let log = world.resource::<crate::Shared>().log.clone();
    let old = world.resource::<Preferences>().settings.graphics.clone();
    let old_display = active_modern_choice(world);
    let (native,modes) = modern_host_modes(world);
    let mut graphics = old.clone();
    let profile = world.contains_resource::<crate::graphics_runtime::Runtime>();
    let list = |world: &World| world.resource::<Menu>().graphics.as_ref().and_then(|page| page.open_list());
    let list_before = list(world);
    let (action, device, display, draw_fps, anti_aliasing, anisotropic, smooth_animation) = {
        let mut menu = world.resource_mut::<Menu>();
        menu.graphics.as_mut().unwrap().set_modern_host(native,modes);
        let cue = menu.graphics.as_ref().unwrap().sound(key);
        let action = menu.graphics.as_mut().unwrap().input(key, &mut graphics);
        let device = profile.then(||menu.graphics.as_mut().unwrap().take_device_selection()).flatten();
        let display = menu.graphics.as_mut().unwrap().take_modern_request();
        let draw_fps = menu.graphics.as_mut().unwrap().take_draw_fps_request();
        let anti_aliasing = menu.graphics.as_mut().unwrap().take_anti_aliasing_request();
        let anisotropic = menu.graphics.as_mut().unwrap().take_anisotropic_request();
        let smooth_animation = menu.graphics.as_mut().unwrap().take_smooth_animation_request();
        if let Some(cue) = cue { menu.audio.play(cue); }
        (action, device, display, draw_fps, anti_aliasing, anisotropic, smooth_animation)
    };
    match (list_before, list(world)) {
        (None, Some((name, count))) => log.lock().unwrap().summary(format!("graphics: {name} list open, {count} choices")),
        (Some((name, _)), None) => log.lock().unwrap().summary(format!("graphics: {name} list closed, {}",
            display.map_or("no display change".to_owned(), |choice| format!("chose {} at {}x{}", choice.ratio.label(), choice.pixels[0], choice.pixels[1])))),
        _ => {}
    }
    if let Some(draw_fps) = draw_fps {
        world.resource_mut::<Preferences>().draw_fps = draw_fps;
        world.resource_mut::<bevy::winit::WinitSettings>().focused_mode =
            crate::option_settings::draw_fps_settings(draw_fps).focused_mode;
        log.lock().unwrap().summary(format!("graphics: draw FPS cap set to {}",draw_fps.label()));
    }
    if let Some(anti_aliasing) = anti_aliasing {
        world.resource_mut::<Preferences>().anti_aliasing = anti_aliasing;
        log.lock().unwrap().summary(format!("graphics: anti-aliasing set to {}",anti_aliasing.label()));
    }
    if let Some(anisotropic) = anisotropic {
        world.resource_mut::<Preferences>().anisotropic = anisotropic;
        log.lock().unwrap().summary(format!("graphics: anisotropic filtering set to {}",anisotropic.label()));
    }
    if let Some(smooth_animation) = smooth_animation {
        world.resource_mut::<Preferences>().smooth_animation = smooth_animation;
        log.lock().unwrap().summary(format!("graphics: {}",crate::smooth_view::set(smooth_animation.on)));
    }
    if graphics.high_resolution != old.high_resolution {
        let requested = crate::display_mode::Size::from_high(graphics.high_resolution);
        if let Err(error) = crate::display_mode::request(world, requested) {
            log.lock().unwrap().summary(format!("display: {error}"));
        }
        // The window/camera acknowledgement owns this preference change.
        graphics.high_resolution = old.high_resolution;
    }
    if graphics != old {
        world.resource_mut::<Preferences>().settings.graphics = graphics.clone();
        if graphics.dynamic_lighting != old.dynamic_lighting {
            crate::light_view::apply_menu_dynamic(world, graphics.dynamic_lighting);
        }
        if graphics.shadow_mask != old.shadow_mask {
            crate::shadow_view::apply_menu_mask(world, graphics.shadow_mask);
        }
        if graphics.brightness != old.brightness {
            restore_palette(world,"Graphics slider");
        }
        log.lock().unwrap().summary(format!("graphics: {key:?} -> {graphics:?}"));
    }
    if let Some(device) = device {
        if let Err(error) = crate::graphics_runtime::device_action(world,device) {
            log.lock().unwrap().summary(format!("graphics runtime: {error}"));
        }
    }
    if let Some(choice) = display {
        if old_display.is_some_and(|previous| previous.mode == ViewMode::Windowed
            && choice.mode == ViewMode::Fullscreen && previous.ratio != choice.ratio) {
            log.lock().unwrap().summary(format!(
                "display: this monitor has no exclusive {} mode; using its advertised {}x{} fullscreen mode (closest ratio family {})",
                old_display.unwrap().ratio.label(),choice.pixels[0],choice.pixels[1],choice.ratio.label()));
        }
        match world.resource_mut::<crate::graphics_runtime::Runtime>().request_display(choice) {
            Ok(Some(request)) => log.lock().unwrap().summary(format!("display: requested {:?} {:?} {:?}; awaiting host acknowledgement",choice.mode,choice.ratio,request.surface.pixels())),
            Ok(None) => {},
            Err(error) => log.lock().unwrap().summary(format!("display: {error}")),
        }
    }
    if action == graphics_menu::Action::Back {
        match world.resource_mut::<Preferences>().store() {
            Ok(()) => log.lock().unwrap().summary("graphics: returned to Options; saved local preferences"),
            Err(e) => log.lock().unwrap().summary(format!("graphics: could not save preferences: {e}")),
        }
        let screen = world.resource_mut::<Menu>().graphics.take();
        if let Some(screen) = screen {
            world.insert_resource(RetainedGraphics(screen));
        }
    }
    redraw(world);
}

fn controls_key(world: &mut World, key: Key) {
    use controls_menu::Action;
    let log = world.resource::<crate::Shared>().log.clone();
    let mut bindings = world.resource::<Keyboard>().active;
    let mut settings = world.resource::<Preferences>().mouse;
    let (action, own_keys) = {
        let mut menu = world.resource_mut::<Menu>();
        let Menu { art, controls, .. } = &mut *menu;
        let page = controls.as_mut().unwrap();
        let action = page.input(key, &mut bindings, &mut settings, art);
        let own_keys = page.keys;
        match key {
            Key::Up | Key::Down | Key::Left | Key::Right | Key::Tab => menu.audio.play("click.aud"),
            Key::Enter | Key::Click(_, _) | Key::Physical(_) => menu.audio.play("intrface.aud"),
            _ => {}
        }
        (action, own_keys)
    };
    if settings != world.resource::<Preferences>().mouse {
        world.resource_mut::<Preferences>().mouse = settings;
        log.lock().unwrap().summary(format!("controls: camera sensitivity {}%", settings.camera_sensitivity_percent));
    }
    match action {
        Action::Capture => log.lock().unwrap().summary("controls: press desired key"),
        Action::Rejected => log.lock().unwrap().summary("controls: key in use; retry"),
        Action::Bound(row, v) => {
            world.resource_mut::<Keyboard>().active = bindings;
            log.lock().unwrap().summary(format!("controls: assigned row {row} to Windows key {v}"));
        }
        Action::Assigned(action, v) => {
            world.resource_mut::<Keyboard>().keys = own_keys;
            log.lock().unwrap().summary(format!("controls: assigned {} to Windows key {v}", action.name()));
        }
        Action::Shows(tab) => log.lock().unwrap().summary(format!("controls: shows the {tab:?} tab")),
        Action::Back => {
            world.resource_mut::<Menu>().controls = None;
            let keys = world.resource_mut::<Keyboard>().store();
            let sensitivity = world.resource_mut::<Preferences>().store();
            log.lock().unwrap().summary(match keys.and(sensitivity) {
                Ok(()) => "controls: returned to Options".to_owned(),
                Err(e) => format!("controls: returned to Options; could not save: {e}"),
            });
        }
        Action::None => {}
    }
    redraw(world);
}

fn open_slots(world: &mut World, mode: Mode) -> Result<(), String> {
    let slots = crate::world_build::list_slots()?;
    let path = &world.resource::<Source>().game;
    let mut art = save_menu::Art::open(path, mode)?;
    let graphics = &world.resource::<Preferences>().settings.graphics;
    art.set_palette(graphics.brightness,kq8_data::palette::Output::from_mode(&graphics.mode).unwrap_or(kq8_data::palette::Output::Direct3D));
    art.resize(world.resource::<Menu>().art.size());
    let mut state = save_menu::Screen::new(mode, slots);
    let preview = match (mode, state.selected_slot()) {
        (Mode::Save, _) => world.resource::<Menu>().current_thumbnail.clone(),
        (Mode::Load, Some(slot)) => crate::world_build::thumbnail(slot).unwrap_or_else(|e| {
            world
                .resource::<crate::Shared>()
                .log
                .lock()
                .unwrap()
                .summary(format!("menu: thumbnail {slot}: {e}"));
            None
        }),
        _ => None,
    };
    state.set_preview(preview.as_deref(), &world.resource::<Menu>().art);
    world.resource_mut::<Menu>().slot_page = Some((state, art));
    redraw(world);
    Ok(())
}

fn slot_key(world: &mut World, key: Key) -> Action {
    use save_menu::Command;
    let (mode, old_slot, command) = {
        let mut menu = world.resource_mut::<Menu>();
        let (state, art) = menu.slot_page.as_mut().unwrap();
        let mode = state.mode;
        let old_slot = state.selected_slot();
        let command = state.input(key, art);
        let cue = match key {
            Key::Up | Key::Down | Key::Tab | Key::Left | Key::Right => Some("click.aud"),
            Key::Enter | Key::Click(_, _) => Some("intrface.aud"),
            _ => None,
        };
        if let Some(name) = cue {
            menu.audio.play(name);
        }
        (mode, old_slot, command)
    };
    // Re-scan after each mutation. Subscreens leave the clock and theme alone.
    let log = world.resource::<crate::Shared>().log.clone();
    if command != Command::None {
        log.lock()
            .unwrap()
            .summary(format!("menu: {mode:?} screen -> {command:?}"));
    }
    let restore = matches!(command, Command::Load(_));
    let result = match command {
        Command::None => Ok(()),
        Command::Save(id, label) => crate::world_build::save_slot_with_thumbnail(
            world,
            id,
            &label,
            world.resource::<Menu>().current_thumbnail.clone(),
        )
        .map(|()| {
            let mut menu = world.resource_mut::<Menu>();
            menu.state.set_saves(true);
            menu.slot_page = None;
        }),
        Command::Load(id) => crate::world_build::load_slot(world, id),
        Command::Back => {
            world.resource_mut::<Menu>().slot_page = None;
            Ok(())
        }
        Command::Delete(id) => crate::world_build::delete_slot(id)
            .and_then(|()| crate::world_build::list_slots())
            .map(|slots| {
                let mut menu = world.resource_mut::<Menu>();
                menu.state.set_saves(!slots.is_empty());
                if slots.is_empty() && mode == Mode::Load {
                    menu.slot_page = None;
                } else if let Some((page, _)) = &mut menu.slot_page {
                    page.after_delete(slots);
                }
            }),
    };
    match result {
        Ok(()) if restore => return Action::Resume,
        Err(e) => {
            log.lock()
                .unwrap()
                .summary(format!("menu: {mode:?} failed: {e}"));
            if let Some((page, _)) = &mut world.resource_mut::<Menu>().slot_page {
                page.failed();
            }
        }
        _ => {}
    }
    let menu = &mut *world.resource_mut::<Menu>();
    if let Some((state, _)) = &mut menu.slot_page {
        if mode == Mode::Load && state.selected_slot() != old_slot {
            let preview =
                state
                    .selected_slot()
                    .and_then(|slot| match crate::world_build::thumbnail(slot) {
                        Ok(image) => image,
                        Err(e) => {
                            log.lock()
                                .unwrap()
                                .summary(format!("menu: thumbnail {slot}: {e}"));
                            None
                        }
                    });
            state.set_preview(preview.as_deref(), &menu.art);
        }
    }
    redraw(world);
    Action::Stay
}

pub fn step(world: &mut World) {
    if crate::display_mode::pending(world) { return; }
    let Some(win) = world
        .query_filtered::<&Window, With<bevy::window::PrimaryWindow>>()
        .iter(world)
        .next()
    else {
        return;
    };
    let size = Vec2::new(win.width(), win.height());
    // Use the current canvas dimensions. Credits and movies retain their
    // independent canvas until their own presentation rules are applied.
    let menu = world.resource::<Menu>();
    let dimensions = world.resource::<Assets<Image>>().get(&menu.image)
        .map(|image| [image.texture_descriptor.size.width, image.texture_descriptor.size.height])
        .unwrap_or(menu.art.size());
    let logical = Vec2::new(dimensions[0] as f32, dimensions[1] as f32);
    let (origin, scale) = crate::display_mode::canvas_frame(size, dimensions);
    if scale <= 0. {
        return;
    }
    let pos = win
        .cursor_position()
        .map(|p| (p - origin) / scale);
    for mut node in world
        .query_filtered::<&mut Node, With<MenuPicture>>()
        .iter_mut(world)
    {
        if node.width != Val::Px(scale * logical.x) || node.height != Val::Px(scale * logical.y) {
            node.width = Val::Px(scale * logical.x);
            node.height = Val::Px(scale * logical.y);
        }
    }
    if world.resource::<Menu>().movie.is_some() {
        play_movie_frame(world);
        return;
    }
    if world
        .resource::<Menu>()
        .shown
        .is_none_or(|at| at.elapsed().as_secs_f32() < 0.2)
    {
        return;
    }
    if world.resource::<Menu>().credits.is_some() {
        if update_credits(world, None) { return; }
    } else if let Some((_, tick)) = world.resource::<Menu>().active_mask_frame() {
        if tick != world.resource::<Menu>().mask_frame {
            redraw(world);
        }
    }
    refresh_cursor(world, false);
    let mut input = Vec::new();
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let capturing = world
        .resource::<Menu>()
        .controls
        .as_ref()
        .is_some_and(|s| s.capture);
    let turned = world.get_resource::<AccumulatedMouseScroll>().map_or(0.0, crate::keyboard_input::wheel_notches);
    if capturing {
        for &code in keys.get_just_pressed() {
            let key = if code == KeyCode::Escape {
                Some(Key::Escape)
            } else {
                crate::keyboard_input::virtual_key(code).map(Key::Physical)
            };
            if let Some(key) = key {
                input.push((key, true));
            }
        }
    }
    for (code, key) in [
        (KeyCode::ArrowUp, Key::Up),
        (KeyCode::ArrowDown, Key::Down),
        (KeyCode::ArrowLeft, Key::Left),
        (KeyCode::ArrowRight, Key::Right),
        (KeyCode::Escape, Key::Escape),
        (KeyCode::Enter, Key::Enter),
        (KeyCode::Backspace, Key::Backspace),
        (KeyCode::Delete, Key::Delete),
        (KeyCode::Tab, Key::Tab),
    ] {
        if !capturing && keys.just_pressed(code) {
            input.push((key, true));
        }
    }
    if keys.just_released(KeyCode::Enter) {
        input.push((Key::Release, true));
    }
    let mouse = world.resource::<ButtonInput<MouseButton>>();
    if let Some(p) = pos {
        if mouse.just_pressed(MouseButton::Left) {
            input.push((Key::Click(p.x.floor() as i32, p.y.floor() as i32), true));
        } else if mouse.pressed(MouseButton::Left)
            && (world
                .resource::<Menu>()
                .slot_page
                .as_ref()
                .is_some_and(|(s, _)| s.dragging())
                || world
                    .resource::<Menu>()
                    .options
                    .as_ref()
                    .is_some_and(|s| s.dragging)
                || world
                    .resource::<Menu>()
                    .graphics
                    .as_ref()
                    .is_some_and(|s| s.dragging)
                || world
                    .resource::<Menu>()
                    .controls
                    .as_ref()
                    .is_some_and(|s| s.dragging()))
        {
            input.push((Key::Drag(p.x.floor() as i32, p.y.floor() as i32), true));
        }
    }
    if mouse.just_released(MouseButton::Left)
        && (world.resource::<Menu>().slot_page.is_some()
            || world.resource::<Menu>().options.is_some()
            || world.resource::<Menu>().graphics.is_some()
            || world.resource::<Menu>().controls.is_some())
    {
        input.push((Key::MouseUp, true));
    }
    input.extend(
        std::mem::take(&mut world.resource_mut::<Menu>().typed)
            .into_iter()
            .map(|c| (Key::Character(c), true)),
    );
    if let Some(key) = world.resource_mut::<Menu>().keys.pop_front() {
        input.push((key, false));
    }
    // Three rows for each notch of the wheel, as in most lists.
    if turned != 0.0 && !capturing {
        if let Some(page) = &mut world.resource_mut::<Menu>().controls { page.scroll(-3.0 * turned); }
        if world.resource::<Menu>().controls.is_some() { redraw(world); }
    }
    if input.is_empty() {
        return;
    }
    for (key, live) in input {
        if world.resource::<Menu>().credits.is_some() {
            if update_credits(world, Some(key)) { return; }
            continue;
        }
        if world.resource::<Menu>().graphics.is_some() {
            let before = world.resource::<Menu>().graphics.as_ref().and_then(|page| page.key_pointer());
            if let Some(p) = pos {
                world.resource_mut::<Menu>().graphics.as_mut().unwrap().pointer_moved([p.x.floor() as i32,p.y.floor() as i32]);
            }
            graphics_key(world, key);
            let after = world.resource::<Menu>().graphics.as_ref().and_then(|page| page.key_pointer());
            let pointer = if live && before.is_none() && after.is_some() {
                world.resource_mut::<Menu>().return_pointer = pos.map(|p| origin + p * scale);
                after.map(|[x,y]| origin + Vec2::new(x as f32,y as f32) * scale)
            } else if before.is_some() && after.is_none() {
                world.resource_mut::<Menu>().return_pointer.take()
            } else { None };
            if let Some(pointer) = pointer {
                if let Ok(mut window) = world.query_filtered::<&mut Window,With<PrimaryWindow>>().single_mut(world) {
                    window.set_cursor_position(Some(pointer));
                }
            }
            continue;
        }
        if world.resource::<Menu>().controls.is_some() {
            controls_key(world, key);
            continue;
        }
        if world.resource::<Menu>().options.is_some() {
            option_key(world, key);
            continue;
        }
        let (action, image, cue, pointer) = if world.resource::<Menu>().slot_page.is_some() {
            (slot_key(world, key), None, None, None)
        } else {
            let mut menu = world.resource_mut::<Menu>();
            let rows = menu.art.rows;
            let old = menu.state.clone();
            let key = menu.art.input_key(&old, key);
            let cue = old.sound(key, &rows);
            if let Some(name) = cue {
                menu.audio.play(name);
            }
            let action = menu.state.input(key, &rows);
            let pointer =
                if live && old.key_pointer().is_none() && menu.state.key_pointer().is_some() {
                    let origin = (size - logical * scale) * 0.5;
                    menu.return_pointer = pos.map(|p| p * scale + origin);
                    menu.art
                        .key_pointer(&menu.state)
                        .map(|[x, y]| origin + Vec2::new(x as f32, y as f32) * scale)
                } else if old.key_pointer().is_some() && menu.state.key_pointer().is_none() {
                    menu.return_pointer.take()
                } else {
                    None
                };
            let image =
                (menu.state != old).then(|| (menu.image.clone(), image(&menu.art, &menu.state, menu.mask_frame)));
            (action, image, cue, pointer)
        };
        if let Some(pointer) = pointer {
            if let Ok(mut window) = world
                .query_filtered::<&mut Window, With<PrimaryWindow>>()
                .single_mut(world)
            {
                window.set_cursor_position(Some(pointer));
            }
        }
        if let Some((handle, image)) = image {
            if let Some(mut target) = world.resource_mut::<Assets<Image>>().get_mut(&handle) {
                *target = image;
            }
        }
        world
            .resource::<crate::Shared>()
            .log
            .lock()
            .unwrap()
            .summary(format!(
                "menu: {key:?} -> {:?}, {action:?}, cue={cue:?}",
                world.resource::<Menu>().state
            ));
        match action {
            Action::Quit => {
                world.write_message(AppExit::Success);
                return;
            }
            Action::Start(_) | Action::Resume => {
                close_menu(world, true);
                if let Action::Start(level) = action {
                    world.resource_mut::<crate::door_view::HeldItem>().1 = Some(level);
                    crate::world_build::first_world(world);
                } else if let Some(sim) = world.get_resource::<crate::sound_view::SoundSim>() {
                    sim.menu_pause(false);
                }
                return;
            }
            Action::Save | Action::Load => {
                let mode = if action == Action::Save {
                    Mode::Save
                } else {
                    Mode::Load
                };
                if let Err(e) = open_slots(world, mode) {
                    world
                        .resource::<crate::Shared>()
                        .log
                        .lock()
                        .unwrap()
                        .summary(format!("menu: could not open {mode:?} screen: {e}"));
                }
            }
            Action::DeleteCorrupt(id) => {
                match crate::world_build::delete_slot(id)
                    .and_then(|_| crate::world_build::list_slots())
                {
                    Ok(slots) => world
                        .resource_mut::<Menu>()
                        .state
                        .set_saves(!slots.is_empty()),
                    Err(e) => world
                        .resource::<crate::Shared>()
                        .log
                        .lock()
                        .unwrap()
                        .summary(format!("menu: could not delete unreadable save {id}: {e}")),
                }
                redraw(world);
            }
            Action::Options => match options_menu::Screen::open_modern(
                &world.resource::<Source>().game,
                &world.resource::<Menu>().art,
            ) {
                Ok(mut page) => {
                    page.camera_style = world.resource::<Preferences>().mouse.camera_style;
                    let mut menu = world.resource_mut::<Menu>();
                    menu.options = Some(page);
                    menu.option_clock = std::time::Instant::now();
                    menu.mask_frame = 0;
                    redraw(world);
                }
                Err(e) => world
                    .resource::<crate::Shared>()
                    .log
                    .lock()
                    .unwrap()
                    .summary(format!("menu: could not open Options: {e}")),
            },
            Action::Replay => {
                if let Err(e) = open_movie(world, "W32opn_1.dll", MovieReturn::Menu) {
                    world
                        .resource::<crate::Shared>()
                        .log
                        .lock()
                        .unwrap()
                        .summary(format!("movie: {e}"));
                }
                return;
            }
            Action::Stay => {}
        }
    }
}

fn close_menu(world: &mut World, fade: bool) {
    let roots: Vec<_> = world
        .query_filtered::<Entity, With<MenuRoot>>()
        .iter(world)
        .collect();
    for e in roots {
        world.despawn(e);
    }
    if let Some(menu) = world.remove_resource::<Menu>() {
        if let Some(before) = menu.paused_at_update {
            let after = world
                .get_resource::<crate::door_view::DoorSim>()
                .map(|s| s.active.world.updates);
            world
                .resource::<crate::Shared>()
                .log
                .lock()
                .unwrap()
                .summary(format!(
                    "menu: leaving at update {after:?}, entered at {before}"
                ));
        }
        if let Some(window) = world
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .iter(world)
            .next()
        {
            world
                .entity_mut(window)
                .insert(menu.old_cursor.unwrap_or_default());
        }
        if let Some(output) = menu.audio.output.filter(|_| fade) {
            world.insert_resource(FadingTheme {
                output,
                gain: menu.audio.groups.loudness(4),
                started: std::time::Instant::now(),
            });
        }
    }
}
fn open_movie(world: &mut World, name: &str, after: MovieReturn) -> Result<(), String> {
    let source = world.resource::<Source>();
    let log = world.resource::<crate::Shared>().log.clone();
    // A missing movie returns to the calling presentation sequence; it
    // must not block the following doCredits behind an acknowledgement.
    let game = GameDir::open(&source.game).map_err(|e| e.to_string())?;
    let movie_path = game.find(name).ok_or_else(|| format!("missing movie {name}"))?;
    let new_menu = !world.contains_resource::<Menu>();
    let page = if new_menu {
        Some(Menu::open(
            &source.game,
            Vec::new(),
            source.sound,
            &mut log.lock().unwrap(),
        )?)
    } else {
        None
    };
    let playback = (|| {
        if !["W32opn_1.dll", "W32mdl_1.dll", "W32ndg_1.dll"]
            .iter()
            .any(|film| film.eq_ignore_ascii_case(name))
        {
            return Err(format!("unknown KQ8 movie {name}"));
        }
        crate::movie_player::Playback::open(&movie_path)
    })();
    let message = match &playback {
        Ok(m) => format!(
            "opening {name}: {} intervals, {} holds, {} stereo samples at {} Hz",
            m.frames,
            m.hold_count(),
            m.audio.frames(),
            m.audio.rate
        ),
        Err(e) => format!("{name} unavailable: {e}; awaiting acknowledgement"),
    };
    log.lock().unwrap().summary(format!("movie: {message}"));
    if let Some(page) = page {
        world.insert_resource(page);
    }
    // The original closes game sound around its independent AVI soundtrack.
    world.remove_resource::<FadingTheme>();
    if let Some(mut sound) = world.get_resource_mut::<crate::sound_view::SoundSim>() {
        sound.begin_movie();
    }
    let cursor_visible = world
        .query_filtered::<&mut bevy::window::CursorOptions, With<PrimaryWindow>>()
        .iter_mut(world)
        .next()
        .map(|mut c| {
            let before = c.visible;
            c.visible = false;
            before
        });
    let mut menu = world.resource_mut::<Menu>();
    if let Some(out) = &menu.audio.output {
        out.send([Command::StopOneShots, Command::Pause { id: THEME_ID }]);
    }
    menu.movie = Some(MoviePage {
        name: name.to_owned(),
        after,
        playback,
        cursor_visible,
    });
    if new_menu {
        world.run_schedule(DisplayMenu);
    } else {
        redraw(world);
    }
    Ok(())
}

fn leave_movie(world: &mut World, reason: &str) {
    let mut menu = world.resource_mut::<Menu>();
    let page = menu.movie.take().unwrap();
    let counts = page
        .playback
        .as_ref()
        .map(|m| {
            format!(
                " after {} intervals, {} decoded pictures",
                m.shown, m.decoded
            )
        })
        .unwrap_or_default();
    if let Some(out) = &menu.audio.output {
        out.send([Command::Stop { id: MOVIE_ID }]);
    }
    menu.shown = Some(std::time::Instant::now());
    if let Some(visible) = page.cursor_visible {
        if let Some(mut c) = world
            .query_filtered::<&mut bevy::window::CursorOptions, With<PrimaryWindow>>()
            .iter_mut(world)
            .next()
        {
            c.visible = visible;
        }
    }
    let elapsed = page
        .playback
        .as_ref()
        .ok()
        .and_then(|m| m.started)
        .map(|at| at.elapsed().as_millis());
    world
        .resource::<crate::Shared>()
        .log
        .lock()
        .unwrap()
        .summary(format!(
            "movie: {} {reason}{counts}, returning to {:?}, elapsed ms {elapsed:?}",
            page.name, page.after
        ));
    restore_palette(world,"return from film");
    if !world.resource::<PresentationQueue>().0.is_empty() {
        if let Some(sound) = world.get_resource::<crate::sound_view::SoundSim>() { sound.end_movie(true); }
        if let Some(out) = &world.resource::<Menu>().audio.output { out.send([Command::Resume { id: THEME_ID }]); }
        present_next(world);
        return;
    }
    match page.after {
        MovieReturn::Gameplay => {
            close_menu(world, false);
            if let Some(sound) = world.get_resource::<crate::sound_view::SoundSim>() {
                sound.end_movie(false);
            }
        }
        MovieReturn::Menu => {
            if let Some(sound) = world.get_resource::<crate::sound_view::SoundSim>() {
                sound.end_movie(true);
            }
            if let Some(out) = &world.resource::<Menu>().audio.output {
                out.send([Command::Resume { id: THEME_ID }]);
            }
            redraw(world);
        }
        MovieReturn::Title => {
            if world.resource::<PresentationQueue>().0.is_empty() {
                world.resource_mut::<Menu>().audio.play("theme.aud");
                redraw(world);
            } else {
                present_next(world);
            }
        }
    }
}

fn play_movie_frame(world: &mut World) {
    use crate::movie_player::Update;
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let escape = keys.just_pressed(KeyCode::Escape);
    let enter = keys.just_pressed(KeyCode::Enter);
    let log = world.resource::<crate::Shared>().log.clone();
    let mut menu = world.resource_mut::<Menu>();
    let page = menu.movie.as_ref().unwrap();
    let failed = page.playback.is_err();
    let started = page.playback.as_ref().is_ok_and(|m| m.started.is_some());
    let queued = match menu.keys.front() {
        Some(Key::Enter) if failed => true,
        Some(Key::Escape) if failed || started => true,
        _ => false,
    };
    if queued {
        menu.keys.pop_front();
    }
    if failed {
        if enter || escape || queued {
            leave_movie(world, "acknowledged");
        }
        return;
    }
    if escape || queued {
        leave_movie(world, "skipped");
        return;
    }
    let page = menu.movie.as_mut().unwrap();
    let movie = page.playback.as_mut().unwrap();
    match movie.step(std::time::Instant::now()) {
        Ok(Update::Wait) => {}
        Ok(Update::Frame(pixels)) => {
            if !started {
                let sound = movie.audio.clone();
                log.lock().unwrap().summary(format!(
                    "movie: {} first picture, PCM start {} stereo samples",
                    page.name,
                    sound.frames()
                ));
                if let Some(out) = &menu.audio.output {
                    out.send([Command::Start {
                        id: MOVIE_ID,
                        sound,
                        looping: false,
                        gains: [1.; 2],
                    }]);
                }
            }
            let image = menu.image.clone();
            if let Some(mut target) = world.resource_mut::<Assets<Image>>().get_mut(&image) {
                target.data = Some(pixels);
            }
        }
        Ok(Update::Finished) => leave_movie(world, "finished"),
        Err(e) => {
            log.lock().unwrap().summary(format!(
                "movie: {} failed: {e}; awaiting acknowledgement",
                page.name
            ));
            page.playback = Err(e);
            if let Some(out) = &menu.audio.output {
                out.send([Command::Stop { id: MOVIE_ID }]);
            }
            redraw(world);
        }
    }
}
