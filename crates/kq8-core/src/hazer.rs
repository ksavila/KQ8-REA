//! Local world-haze controller from docs/behaviour/hazer.md (Q229).
//! This is CPU state. The viewer applies an edge change to its existing
//! haze materials; no texture or geometry is changed by this class.

#[derive(Debug, Clone, PartialEq)]
pub struct Hazer {
    pub name: String,
    pub center: [f32; 3],
    pub radius: f32,
    pub inner_radius: f32,
    pub center_factor: f32,
    pub collision_mask: u32,
    /// Set when Connor first enters; cleared after leaving the volume.
    pub original_edge: Option<f32>,
    pub haze_edge: Option<f32>,
}

impl Hazer {
    pub fn new(name: String, center: [f32; 3], radius: f32, inner_radius: f32,
        center_factor: f32, collision_mask: u32) -> Result<Self, String>
    {
        if name.is_empty() || !center.iter().all(|n| n.is_finite())
            || !radius.is_finite() || radius <= 0.0
            || !inner_radius.is_finite() || inner_radius < 0.0
            || !center_factor.is_finite() || center_factor < 0.0
        {
            return Err(format!("invalid KQHazer settings for {name:?}"));
        }
        Ok(Self { name, center, radius, inner_radius: inner_radius.min(radius),
            center_factor, collision_mask, original_edge: None, haze_edge: None })
    }

    /// The original class uses a three-dimensional entry test.
    pub fn contains(&self, player: [f32; 3]) -> bool {
        (0..3).map(|axis| (player[axis] - self.center[axis]).powi(2)).sum::<f32>()
            < self.radius * self.radius
    }

    /// Once active, the edge fades by horizontal distance only.
    pub fn edge_at(&self, player: [f32; 3], original: f32) -> f32 {
        let horizontal = ((player[0] - self.center[0]).powi(2)
            + (player[1] - self.center[1]).powi(2)).sqrt();
        if horizontal <= self.inner_radius { return original * self.center_factor; }
        if horizontal >= self.radius { return original; }
        let blend = (horizontal - self.inner_radius) / (self.radius - self.inner_radius);
        original * (self.center_factor + (1.0 - self.center_factor) * blend)
    }

    /// Return a changed world edge. The edge in force on entry is
    /// captured once and restored when Connor leaves this volume.
    pub fn update(&mut self, player: [f32; 3], current_edge: f32) -> Option<f32> {
        if !self.contains(player) {
            let original = self.original_edge.take()?;
            self.haze_edge = None;
            return Some(original);
        }
        let original = *self.original_edge.get_or_insert(current_edge);
        let next = self.edge_at(player, original);
        let changed = self.haze_edge.replace(next).map_or(current_edge != next, |old| old != next);
        changed.then_some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::Hazer;

    #[test]
    fn spherical_entry_and_horizontal_haze_gradient_are_distinct() {
        let h = Hazer::new("litehaze".into(), [0.0; 3], 15_000.0, 3_000.0, 2.0, 4).unwrap();
        assert!(h.contains([0.0, 0.0, 14_000.0]));
        assert!(!h.contains([0.0, 0.0, 15_000.0]));
        assert_eq!(h.edge_at([0.0, 0.0, 14_000.0], 10_000.0), 20_000.0);
        assert_eq!(h.edge_at([9_000.0, 0.0, 0.0], 10_000.0), 15_000.0);
        assert_eq!(h.edge_at([15_000.0, 0.0, 0.0], 10_000.0), 10_000.0);
    }

    #[test]
    fn entry_captures_the_old_edge_and_exit_restores_it() {
        let mut h = Hazer::new("litehaze".into(), [0.0; 3], 15_000.0, 3_000.0, 2.0, 4).unwrap();
        assert_eq!(h.update([20_000.0, 0.0, 0.0], 10_000.0), None);
        assert_eq!(h.update([0.0; 3], 10_000.0), Some(20_000.0));
        assert_eq!(h.original_edge, Some(10_000.0));
        assert_eq!(h.update([9_000.0, 0.0, 0.0], 20_000.0), Some(15_000.0));
        assert_eq!(h.update([9_000.0, 0.0, 0.0], 15_000.0), None);
        assert_eq!(h.update([0.0, 0.0, 15_000.0], 15_000.0), Some(10_000.0));
        assert_eq!(h.original_edge, None);
    }
}
