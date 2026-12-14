//! Temple 3 Hall of Order grid rule from docs/behaviour/push-tile.md
//! (Q228). Animation and collision-body movement are separate owners.

use std::collections::{BTreeMap, BTreeSet};

pub const TILE_NAMES: [&str; 9] = ["order01", "order02", "order03", "order04", "order05",
    "order06", "order07", "order08", "order09"];
pub const SOLVED_CELLS: [i32; 9] = [11, 12, 13, 21, 22, 23, 31, 32, 33];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction { Right, Left, Down, Up }

impl Direction {
    /// The original tests X first, then Y only if X is zero. These
    /// comparisons are exact; a slanted contact is not rounded.
    pub fn from_contact(axis: [f32; 2]) -> Option<Self> {
        match axis {
            [-1.0, _] => Some(Self::Right),
            [1.0, _] => Some(Self::Left),
            [0.0, 1.0] => Some(Self::Down),
            [0.0, -1.0] => Some(Self::Up),
            _ => None,
        }
    }

    pub fn movement(self) -> &'static str {
        match self { Self::Right => "right", Self::Left => "left",
            Self::Down => "down", Self::Up => "up" }
    }

    fn delta(self) -> i32 {
        match self { Self::Right => 1, Self::Left => -1,
            Self::Down => 10, Self::Up => -10 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileMove { pub name: String, pub from: i32, pub to: i32 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushResult {
    /// Farthest tile first, so a caller can move a chain without a
    /// transient occupied cell in front of it.
    pub moved: Vec<TileMove>,
    pub blocked: bool,
    pub newly_solved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PushTiles {
    /// Lower-case identity to logical 5×5 cell code.
    pub cells: BTreeMap<String, i32>,
    pub solved: bool,
}

impl PushTiles {
    pub fn valid(&self) -> bool {
        Self::from_entries(self.cells.iter().map(|(name, cell)| (name.clone(), *cell))).is_ok()
    }

    pub fn from_entries(entries: impl IntoIterator<Item = (String, i32)>) -> Result<Self, String> {
        let mut cells = BTreeMap::new();
        let mut occupied = BTreeSet::new();
        for (name, cell) in entries {
            let key = name.to_ascii_lowercase();
            if !TILE_NAMES.contains(&key.as_str()) || !valid_cell(cell)
                || cells.insert(key.clone(), cell).is_some() || !occupied.insert(cell)
            {
                return Err(format!("invalid or duplicate Hall of Order tile {name} at {cell}"));
            }
        }
        if cells.len() != TILE_NAMES.len() {
            return Err(format!("Hall of Order has {} of nine distinct tiles", cells.len()));
        }
        Ok(Self { cells, solved: false })
    }

    pub fn cell_center(cell: i32) -> Option<[f32; 3]> {
        valid_cell(cell).then_some([98_440.0 + 780.0 * (cell % 10) as f32,
            132_310.0 - 780.0 * (cell / 10) as f32, 4_000.0])
    }

    pub fn push(&mut self, name: &str, direction: Direction) -> Option<PushResult> {
        // A completed board is solid scenery. A second contact can already
        // be queued on the update that moves the winning chain.
        if self.solved { return None; }
        let key = name.to_ascii_lowercase();
        let start = *self.cells.get(&key)?;
        let mut chain = vec![(key, start)];
        let mut ahead = step(start, direction);
        while let Some(cell) = ahead {
            let Some((name, _)) = self.cells.iter().find(|(_, &occupied)| occupied == cell) else { break };
            chain.push((name.clone(), cell));
            ahead = step(cell, direction);
        }
        let blocked = ahead.is_none();
        let mut moved = Vec::new();
        if !blocked {
            for (name, from) in chain.into_iter().rev() {
                let to = step(from, direction).expect("chain end has an empty cell");
                self.cells.insert(name.clone(), to);
                moved.push(TileMove { name, from, to });
            }
        }
        self.solved = self.is_solved();
        Some(PushResult { moved, blocked, newly_solved: self.solved })
    }

    pub fn is_solved(&self) -> bool {
        TILE_NAMES.into_iter().zip(SOLVED_CELLS)
            .all(|(name, cell)| self.cells.get(name) == Some(&cell))
    }
}

fn valid_cell(cell: i32) -> bool {
    (0..=4).contains(&(cell / 10)) && (0..=4).contains(&(cell % 10))
}

fn step(cell: i32, direction: Direction) -> Option<i32> {
    let next = cell + direction.delta();
    (valid_cell(next) && match direction {
        Direction::Right | Direction::Left => next / 10 == cell / 10,
        Direction::Down | Direction::Up => next % 10 == cell % 10,
    }).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_direction_chain_boundary_and_solution() {
        assert_eq!(Direction::from_contact([-1.0, 0.0]), Some(Direction::Right));
        assert_eq!(Direction::from_contact([1.0, 0.0]), Some(Direction::Left));
        assert_eq!(Direction::from_contact([0.0, 1.0]), Some(Direction::Down));
        assert_eq!(Direction::from_contact([0.0, -1.0]), Some(Direction::Up));
        assert_eq!(Direction::from_contact([0.7, 0.7]), None);
        let initial = [21, 32, 31, 12, 11, 23, 33, 13, 22];
        let mut tiles = PushTiles::from_entries(TILE_NAMES.into_iter().zip(initial)
            .map(|(name, cell)| (name.into(), cell))).unwrap();
        let result = tiles.push("order01", Direction::Right).unwrap();
        assert_eq!(result.moved.iter().map(|m| (m.from, m.to)).collect::<Vec<_>>(),
            vec![(23, 24), (22, 23), (21, 22)]);
        assert!(!result.blocked && !result.newly_solved);
        assert_eq!(PushTiles::cell_center(22), Some([100_000.0, 130_750.0, 4_000.0]));

        let blocked = [20, 21, 22, 23, 24, 30, 31, 32, 33];
        let mut tiles = PushTiles::from_entries(TILE_NAMES.into_iter().zip(blocked)
            .map(|(name, cell)| (name.into(), cell))).unwrap();
        let result = tiles.push("order01", Direction::Right).unwrap();
        assert!(result.blocked && result.moved.is_empty());
        assert_eq!(tiles.cells["order01"], 20);

        let almost = [10, 12, 13, 21, 22, 23, 31, 32, 33];
        let mut tiles = PushTiles::from_entries(TILE_NAMES.into_iter().zip(almost)
            .map(|(name, cell)| (name.into(), cell))).unwrap();
        assert!(tiles.push("order01", Direction::Right).unwrap().newly_solved);
        assert!(tiles.solved);
        let final_board = tiles.clone();
        for tile in TILE_NAMES {
            for direction in [Direction::Right, Direction::Left, Direction::Up, Direction::Down] {
                assert_eq!(tiles.push(tile, direction), None);
            }
        }
        assert_eq!(tiles, final_board);
    }
}
