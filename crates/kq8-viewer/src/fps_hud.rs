//! Live drawing rate on the last line of the gameplay viewer overlay.

use std::time::{Duration, Instant};

use bevy::prelude::*;

const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
const LABEL_TOP: f32 = 140.0; // God mode is the preceding line at 118 px.

#[derive(Component)]
pub struct FpsLabel;

#[derive(Default)]
pub(crate) struct FpsSample {
    start: Option<Instant>,
    frames: u32,
}

impl FpsSample {
    fn observe(&mut self, now: Instant) -> Option<u32> {
        let Some(start) = self.start else {
            self.start = Some(now);
            return None;
        };
        self.frames += 1;
        let elapsed = now.saturating_duration_since(start);
        if elapsed < SAMPLE_INTERVAL {
            return None;
        }
        let fps = (f64::from(self.frames) / elapsed.as_secs_f64()).round() as u32;
        self.start = Some(now);
        self.frames = 0;
        Some(fps)
    }
}

pub fn setup(mut commands: Commands) {
    commands.spawn((
        Text::new("Draw FPS: --"),
        TextFont { font_size: FontSize::Px(16.0), ..default() },
        TextColor(Color::WHITE),
        Node { position_type: PositionType::Absolute, top: Val::Px(LABEL_TOP), left: Val::Px(10.0), ..default() },
        FpsLabel,
    ));
}

pub fn update(
    mut sample: Local<FpsSample>,
    change: Res<crate::world_build::WorldChange>,
    mut seen: Local<u64>,
    mut labels: Query<&mut Text, With<FpsLabel>>,
) {
    if crate::world_build::new_world(&change, &mut seen) {
        *sample = FpsSample::default();
    }
    if let Some(fps) = sample.observe(Instant::now()) {
        for mut label in &mut labels {
            label.0 = format!("Draw FPS: {fps}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_draw_frames_over_elapsed_wall_time() {
        let mut sample = FpsSample::default();
        let start = Instant::now();
        assert_eq!(sample.observe(start), None);
        for n in 1..60 {
            assert_eq!(sample.observe(start + Duration::from_millis(n * 1000 / 60)), None);
        }
        assert_eq!(sample.observe(start + Duration::from_secs(1)), Some(60));
        for n in 1..30 {
            assert_eq!(sample.observe(start + Duration::from_secs(1) + Duration::from_millis(n * 1000 / 30)), None);
        }
        assert_eq!(sample.observe(start + Duration::from_secs(2)), Some(30));
    }

    #[test]
    fn starts_below_the_existing_overlay_lines() {
        let mut app = App::new();
        app.add_systems(Update, setup);
        app.update();
        let mut labels = app.world_mut().query_filtered::<(&Text, &Node), With<FpsLabel>>();
        let found: Vec<_> = labels.iter(app.world()).collect();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0.0, "Draw FPS: --");
        assert_eq!(found[0].1.top, Val::Px(140.0));
        assert_eq!(found[0].1.left, Val::Px(10.0));
    }
}
