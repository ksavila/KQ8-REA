//! Viewer Options → Controls and Camera Style → saved preferences.
use super::*;
use crate::{Shared, Stats};
use kq8_core::mouse_menu::MouseSettings;
use std::sync::Mutex;

/// What `step` reads.
fn app_input(world: &mut World) {
    world.init_resource::<ButtonInput<KeyCode>>();
    world.init_resource::<ButtonInput<MouseButton>>();
    world.init_resource::<AccumulatedMouseScroll>();
    world.init_resource::<Time<Real>>();
    world.spawn((Window::default(),PrimaryWindow));
    let mut menu = world.resource_mut::<Menu>();
    menu.shown = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(1));
}

fn turn_wheel(world: &mut World, notches: f32) {
    world.resource_mut::<AccumulatedMouseScroll>().delta.y = notches;
    step(world);
    world.resource_mut::<AccumulatedMouseScroll>().delta.y = 0.0;
}

/// The page's pixels, with its turning masks at the same picture.
fn redrawn(world: &World) -> Vec<u8> {
    let menu = world.resource::<Menu>();
    menu.controls.as_ref().unwrap().render(&world.resource::<Keyboard>().active,world.resource::<Preferences>().mouse,&menu.art,0).rgba
}

#[test]
#[ignore = "requires KQ8_GAME_DIR"]
fn sensitivity_and_camera_style_apply_live_and_survive_leaving_their_pages() {
    let path: std::path::PathBuf = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR").into();
    let mut log = crate::log::Log::create("controls-menu-route").unwrap();
    let mut menu = Menu::open(&path,vec![],false,&mut log).unwrap();
    menu.art.resize(false);
    menu.options = Some(options_menu::Screen::open_modern(&path,&menu.art).unwrap());
    let mut app = App::new();
    app.insert_resource(Source { game:path.clone(),sound:false });
    app.insert_resource(Preferences::isolated_for_test(&path,options_menu::Settings::default()));
    app.insert_resource(Keyboard::load(&path,false));
    app.insert_resource(Shared { log:Arc::new(Mutex::new(log)),stats:Arc::new(Mutex::new(Stats::default())) });
    app.init_resource::<Assets<Image>>();
    menu.image = app.world_mut().resource_mut::<Assets<Image>>().add(image(&menu.art,&menu.state,0));
    app.insert_resource(menu);
    let world = app.world_mut();
    option_key(world,Key::Down);
    option_key(world,Key::Enter);
    assert!(world.resource::<Menu>().controls.is_some());
    controls_key(world,Key::Right);
    let changed = world.resource::<Preferences>().mouse;
    assert_eq!(changed,MouseSettings { camera_sensitivity_percent: 105, ..Default::default() });
    assert_eq!(changed.camera_gain(),1.3125,"the changed preference reaches camera input immediately");
    // The wheel, down and then up, through the menus' own input step.
    app_input(world);
    let top = redrawn(world);
    turn_wheel(world,-1.0);
    let below = redrawn(world);
    assert_ne!(top,below,"the list scrolls");
    turn_wheel(world,1.0);
    assert_eq!(top,redrawn(world));
    // Only this page takes the next key as a new one.
    use kq8_core::gamepad::Place;
    controls_key(world,Key::Down);
    controls_key(world,Key::Down);
    controls_key(world,Key::Enter);
    assert_eq!(world.resource::<Menu>().pad_place(),Place::Menu { choosing_key: true });
    controls_key(world,Key::Escape);
    assert_eq!(world.resource::<Menu>().pad_place(),Place::Menu { choosing_key: false });
    controls_key(world,Key::Escape);
    assert!(world.resource::<Menu>().controls.is_none());
    let saved = world.resource::<Preferences>().isolated_path().with_file_name("mouse.json");
    let read = || serde_json::from_slice::<MouseSettings>(&std::fs::read(&saved).unwrap()).unwrap();
    assert_eq!(read(),changed);
    // Camera Style is the row below, switched without a page.
    option_key(world,Key::Down);
    option_key(world,Key::Enter);
    let classic = MouseSettings { camera_style: CameraStyle::Classic, ..changed };
    assert_eq!(world.resource::<Preferences>().mouse,classic);
    assert!(world.resource::<Menu>().controls.is_none());
    option_key(world,Key::Escape);
    assert_eq!(read(),classic);
    std::fs::remove_file(saved).unwrap();
}
