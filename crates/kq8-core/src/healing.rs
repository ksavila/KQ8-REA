//! Which of the eight healing and potion slots is selected (M8;
//! docs/DESIGN.md "M8 modern controls" rule 3). Selecting uses nothing.
use crate::connor_inventory::SLOT_TYPES;

pub const SLOTS: usize = SLOT_TYPES.len();

/// The selected slot while `slot` was the last choice: itself, or the next
/// one carried once it is empty. `None` with nothing carried.
pub fn selected(slot: usize, carried: [bool; SLOTS]) -> Option<usize> {
    (0..SLOTS).map(|k| (slot + k) % SLOTS).find(|k| carried[*k])
}

/// One press of next (or previous): the nearest carried slot that way,
/// around the end. Empty slots are skipped.
pub fn cycle(slot: usize, carried: [bool; SLOTS], next: bool) -> Option<usize> {
    let from = selected(slot, carried)?;
    (1..=SLOTS).map(|k| if next { from + k } else { from + SLOTS - k } % SLOTS).find(|k| carried[*k])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carrying(slots: &[usize]) -> [bool; SLOTS] {
        std::array::from_fn(|k| slots.contains(&k))
    }

    #[test]
    fn cycling_skips_empty_slots_and_goes_around() {
        let c = carrying(&[0, 2, 7]);
        let mut at = 0;
        let mut seen = Vec::new();
        for _ in 0..3 { at = cycle(at, c, true).unwrap(); seen.push(at); }
        for _ in 0..3 { at = cycle(at, c, false).unwrap(); seen.push(at); }
        assert_eq!(seen, [2, 7, 0, 7, 2, 0]);
        assert_eq!(cycle(5, carrying(&[5]), true), Some(5), "the only one stays selected");
        assert_eq!(cycle(3, carrying(&[]), false), None);
    }

    #[test]
    fn an_emptied_slot_hands_over_to_the_next_one_carried() {
        assert_eq!(selected(2, carrying(&[2, 4])), Some(2));
        assert_eq!(selected(2, carrying(&[0, 4])), Some(4));
        assert_eq!(selected(6, carrying(&[1])), Some(1));
        assert_eq!(selected(6, carrying(&[])), None);
    }
}
