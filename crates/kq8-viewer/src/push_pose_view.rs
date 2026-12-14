//! Keeps Connor's Temple 3 push pose outside the moving block's visible face.
//! This changes drawing only; the mover and tile script keep their positions.

use std::collections::{HashMap, HashSet};

use kq8_core::collide::BoxCollider;

use crate::load::{Animation, ConnorMovement};

#[derive(Default)]
pub struct Frames(HashMap<usize, Vec<Vec<[f32; 3]>>>);

impl Frames {
    pub fn from_assets(movements: &[ConnorMovement], animations: &[Animation]) -> Self {
        let wanted: HashSet<usize> = movements.iter()
            .filter(|m| m.name.starts_with("tempush.anm/"))
            .map(|m| m.animation).collect();
        let mut frames = HashMap::new();
        for index in wanted {
            let Some(animation) = animations.get(index) else { continue };
            let Some(source) = &animation.source else { continue };
            let poses = (0..animation.frame_count).map(|frame| {
                source.shape.geometry(source.first + frame).triangles.into_iter()
                    .flat_map(|triangle| triangle.positions).collect::<Vec<_>>()
            }).collect();
            frames.insert(index, poses);
        }
        Self(frames)
    }

    pub fn get(&self, animation: usize, frame: usize) -> Option<&[[f32; 3]]> {
        self.0.get(&animation)?.get(frame).map(Vec::as_slice)
    }
}

/// The tile face's outward normal is the original push contact axis.
/// Return the smallest drawing offset away from that face in game units.
pub fn correction(
    pose: &[[f32; 3]],
    root: [f32; 3],
    rotation: [[f32; 3]; 3],
    tile: &BoxCollider,
    contact_axis: [f32; 2],
) -> f32 {
    let axis = if contact_axis[0].abs() == 1.0 && contact_axis[1] == 0.0 { 0 }
        else if contact_axis[1].abs() == 1.0 && contact_axis[0] == 0.0 { 1 }
        else { return 0.0 };
    // The authored Hall of Order blocks have an unrotated collision box.
    if tile.placement.rotation.iter().enumerate().any(|(i, row)|
        row.iter().enumerate().any(|(j, value)| (*value - if i == j { 1.0 } else { 0.0 }).abs() > 0.0001)) {
        return 0.0;
    }
    let outward = contact_axis[axis];
    let face = tile.placement.position[axis]
        + if outward > 0.0 { tile.max[axis] } else { tile.min[axis] };
    let distance = (face - root[axis]) * -outward;
    // A tile that has slid behind Connor is no longer the pose target.
    if !(-1.0..=1_500.0).contains(&distance) { return 0.0; }
    let lateral = 1 - axis;
    let side = root[lateral] - tile.placement.position[lateral];
    if side < tile.min[lateral] - 500.0 || side > tile.max[lateral] + 500.0 { return 0.0; }
    let reach = pose.iter().map(|p| {
        let component = p[0] * rotation[0][axis]
            + p[1] * rotation[1][axis]
            + p[2] * rotation[2][axis];
        component * -outward
    }).fold(0.0_f32, f32::max);
    (reach - distance + 1.0).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kq8_core::collide::Placement;

    #[test]
    fn only_the_drawn_pose_recedes_by_its_measured_overlap() {
        let tile = BoxCollider { name: "order01".into(), min: [-375.0,-375.0,0.0],
            max: [375.0,375.0,850.0], placement: Placement::at([0.0,800.0,0.0]),
            kind: Default::default() };
        let rotation = kq8_data::objects::rotation([0.0, 0.0, std::f32::consts::PI]);
        let pose = [[0.0,-600.0,800.0]];
        assert_eq!(correction(&pose, [0.0,0.0,0.0], rotation, &tile, [0.0,-1.0]), 176.0);
        let mut moved = tile.clone();
        moved.placement.position[1] += 200.0;
        assert_eq!(correction(&pose, [0.0,0.0,0.0], rotation, &moved, [0.0,-1.0]), 0.0);
        assert_eq!(correction(&pose, [0.0,0.0,0.0], rotation, &tile, [0.0,1.0]), 0.0);
    }
}
