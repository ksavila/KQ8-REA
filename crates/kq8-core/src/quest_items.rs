//! Choosing the item in use without the pointer (M8; docs/DESIGN.md "M8
//! modern controls" rule 4). Taking and putting back go through the bar's
//! own click rules (`inventory.md` rule 9, `ropeandhook.md` rules 8-9).
use crate::active::WorldState;
use crate::connor_inventory::{bar_click_with_owner, empty_bar_click, BarOwner, BarResult, SCROLL};

/// What can be taken now, in the bar's order: quest items as they were
/// added, coins, rocks, and the rope only where it can be used. Left out:
/// what the original refuses to hold, such as the scroll.
pub fn choices(w: &WorldState, owner: BarOwner) -> Vec<String> {
    let mut found: Vec<(u8, u64, String)> = w.items.objects.iter().filter(|o| o.carried_by(crate::talk::CONNOR)).filter_map(|o| {
        let kind = w.items.kind(&o.kind)?;
        let place = match kind.category.as_str() {
            "QuestItem" if !kind.name.eq_ignore_ascii_case(SCROLL) => 0,
            "Money" if o.quantity > 0 => 1,
            "Rock" if o.quantity > 0 && !owner.refuses_rocks() => 2,
            crate::rope::ROPE_CATEGORY if w.rope.status != crate::rope::Status::None && !w.connor_roping => 3,
            _ => return None,
        };
        kind.cursor.as_ref()?;
        Some((place, o.added, o.name.clone()))
    }).collect();
    found.sort();
    found.into_iter().map(|(.., name)| name).collect()
}

/// One step from `now`, around the end; no item (`None`) comes first.
pub fn cycle(choices: &[String], now: Option<&str>, next: bool) -> Option<String> {
    let places = choices.len() + 1;
    let at = now.and_then(|n| choices.iter().position(|c| c == n)).map_or(0, |k| k + 1);
    let to = (if next { at + 1 } else { at + places - 1 }) % places;
    to.checked_sub(1).map(|k| choices[k].clone())
}

/// Makes `item` the item in use, or puts the one in use back (`None`).
/// True if that is how it stands afterwards.
pub fn take(w: &mut WorldState, item: Option<&str>, hands_off: bool, owner: BarOwner, how: &str) -> bool {
    if w.hand.as_deref() == item { return true; }
    if hands_off || w.connor_dying { return false; }
    // Something may have changed since it was chosen: he left the rope's
    // place, or a script took the item.
    if item.is_some_and(|i| !choices(w, owner).iter().any(|c| c == i)) { return false; }
    if let Some(held) = w.hand.clone() {
        // The rope is put back its own way, which frees the view.
        if w.connor_rope().as_ref() == Some(&held) {
            bar_click_with_owner(w, &held, true, hands_off, owner, how);
        } else if item.is_none() {
            empty_bar_click(w, hands_off, how);
        }
    }
    match item {
        Some(item) => bar_click_with_owner(w, item, true, hands_off, owner, how) == BarResult::Hold,
        None => w.hand.is_none(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::active::Active;
    use crate::item::{Items, Place};

    pub(crate) fn active(carried: &[&str]) -> (Active, Vec<String>) {
        let rows = [
            ("INVITEM_Mushroom", 1, "HealthItem", "none"), ("INVITEM_RopeAndHook", 0, "Rope", "IDBMA_CURS"),
            ("INVITEM_Rock", 1, "Rock", "IDBMA_CURS"), ("INVITEM_SilverCoins", 1, "Money", "IDBMA_CURS"),
            ("INVITEM_Scroll", 0, "QuestItem", "IDBMA_CURS"), ("INVITEM_Candle", 0, "QuestItem", "IDBMA_CURS"),
            ("INVITEM_Sealed", 0, "QuestItem", "none"), ("INVITEM_KeepKey", 0, "QuestItem", "IDBMA_CURS"),
        ];
        let mut text = format!("[InventoryItemTypeList]\nnumItems={}\n", rows.len());
        for (n, (name, stacks, category, cursor)) in rows.iter().enumerate() {
            text.push_str(&format!("item{n}=\tKQInventoryItemType\t{name}\t1\t0\t0\t0\t0\t0\t{stacks}\t{category}\tIDBMP_X\t1 0 0 1\tNoModeChange\t0\t1\tnone\tnone\tnone\tx.kqs\t{cursor}\t1\t256\n"));
        }
        let mut a = Active::new(Default::default(), vec![], vec![], ["Connor".to_string()], Vec::<(String, Vec<u8>)>::new());
        a.world.items = Items::new(kq8_data::items::ItemTypes::parse(text.as_bytes()).0, []);
        a.world.connor_at = Some([1.0, 2.0, 3.0]);
        let names = carried.iter().map(|kind| {
            let place = Place::World { position: [0.0; 3], angles: [0.0; 3] };
            let name = a.world.items.make(kind, 1, place).unwrap().name.clone();
            crate::connor_inventory::receive(&mut a.world, &name, None, "test");
            name
        }).collect();
        (a, names)
    }

    #[test]
    fn choices_follow_the_bar_and_leave_out_what_cannot_be_held() {
        let (mut a, n) = active(&["RopeAndHook", "Rock", "Mushroom", "SilverCoins", "Scroll", "KeepKey", "Sealed", "Candle"]);
        let [rope, rock, coins, key, candle] = [0, 1, 3, 5, 7].map(|k: usize| n[k].clone());
        assert_eq!(choices(&a.world, BarOwner::Ordinary), [key.clone(), candle.clone(), coins.clone(), rock.clone()]);
        assert_eq!(choices(&a.world, BarOwner::Tile), [key.clone(), candle.clone(), coins.clone()], "a puzzle refuses rocks");
        a.world.rope.status = crate::rope::Status::Bottom;
        assert_eq!(choices(&a.world, BarOwner::Ordinary), [key, candle, coins, rock, rope]);
    }

    #[test]
    fn cycling_goes_around_through_no_item() {
        let list = ["a", "b"].map(String::from);
        let step = |now, next| cycle(&list, now, next);
        assert_eq!([step(None, true), step(Some("a"), true), step(Some("b"), true)], [Some("a".into()), Some("b".into()), None]);
        assert_eq!([step(None, false), step(Some("a"), false)], [Some("b".into()), None]);
        assert_eq!(step(Some("gone"), true).as_deref(), Some("a"));
        assert_eq!(cycle(&[], None, true), None);
    }

    #[test]
    fn taking_never_toggles_and_the_rope_frees_the_view() {
        let (mut a, n) = active(&["KeepKey", "RopeAndHook"]);
        let (key, rope) = (n[0].as_str(), n[1].as_str());
        let go = |a: &mut Active, item, off| take(&mut a.world, item, off, BarOwner::Ordinary, "test");
        assert!(go(&mut a, Some(key), false) && go(&mut a, Some(key), false), "taking it again keeps it");
        assert_eq!(a.world.hand.as_deref(), Some(key));
        assert!(!go(&mut a, None, true), "refused in handsOff");
        assert!(!go(&mut a, Some(rope), false), "no rope place here");
        assert_eq!(a.world.hand.as_deref(), Some(key), "a refused choice changes nothing");
        a.world.rope.status = crate::rope::Status::Top;
        assert!(go(&mut a, Some(rope), false) && a.world.rope_first_person_lock);
        assert!(go(&mut a, Some(key), false) && !a.world.rope_first_person_lock);
        assert_eq!(a.world.hand.as_deref(), Some(key));
        assert!(go(&mut a, None, false) && a.world.hand.is_none());
    }
}
