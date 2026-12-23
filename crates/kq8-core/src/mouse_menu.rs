//! The camera preferences: the style, a row of Options, and the sensitivity,
//! on the Controls page. Saved in `mouse.json`, named for the page they had.
use serde::{Deserialize, Serialize};

pub const MIN_PERCENT: u16 = 25;
pub const MAX_PERCENT: u16 = 200;
pub const STEP_PERCENT: u16 = 5;

/// Modern: the over-the-shoulder view with a crosshair (ours). Classic: the
/// original game's camera.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum CameraStyle { #[default] Modern, Classic }

impl CameraStyle {
    pub fn label(self) -> &'static str {
        match self { Self::Modern => "Modern", Self::Classic => "Classic" }
    }

    pub fn other(self) -> Self {
        match self { Self::Modern => Self::Classic, Self::Classic => Self::Modern }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MouseSettings {
    pub camera_sensitivity_percent: u16,
    #[serde(default)]
    pub camera_style: CameraStyle,
}

impl Default for MouseSettings {
    fn default() -> Self { Self { camera_sensitivity_percent: 100, camera_style: CameraStyle::Modern } }
}

impl MouseSettings {
    pub fn valid(self) -> bool {
        (MIN_PERCENT..=MAX_PERCENT).contains(&self.camera_sensitivity_percent)
            && self.camera_sensitivity_percent % STEP_PERCENT == 0
    }

    pub fn camera_gain(self) -> f32 { f32::from(self.camera_sensitivity_percent) / 80.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mouse_file_from_before_the_style_row_still_loads() {
        let old: MouseSettings = serde_json::from_str(r#"{"camera_sensitivity_percent":135}"#).unwrap();
        assert_eq!(old,MouseSettings { camera_sensitivity_percent: 135, camera_style: CameraStyle::Modern });
    }

    #[test]
    fn default_gain_is_twenty_five_percent_faster_and_limits_are_valid() {
        assert_eq!(MouseSettings::default().camera_gain(),1.25);
        assert_eq!(MouseSettings { camera_sensitivity_percent: MIN_PERCENT, ..Default::default() }.camera_gain(),0.3125);
        assert_eq!(MouseSettings { camera_sensitivity_percent: MAX_PERCENT, ..Default::default() }.camera_gain(),2.5);
        assert!(!MouseSettings { camera_sensitivity_percent: 0, ..Default::default() }.valid());
    }
}
