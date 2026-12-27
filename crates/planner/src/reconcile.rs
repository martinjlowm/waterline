//! Which calendar events to keep, create and delete.

use vstd::prelude::*;

verus! {

/// `matches[w]` is the existing event that wanted day `w` reuses. `None` creates one.
#[derive(Debug, PartialEq, Eq)]
pub struct Changes {
    pub matches: Vec<Option<usize>>,
    pub deletions: Vec<usize>,
}

pub open spec fn reused(matches: Seq<Option<usize>>, event: int) -> bool {
    exists|w: int| 0 <= w < matches.len() && #[trigger] matches[w] == Some(event as usize)
}

pub open spec fn deleted(deletions: Seq<usize>, event: int) -> bool {
    exists|d: int| 0 <= d < deletions.len() && #[trigger] deletions[d] == event
}

pub open spec fn match_is_sound(
    existing_days: Seq<u32>,
    wanted_day: u32,
    matched: Option<usize>,
) -> bool {
    match matched {
        Some(event) => event < existing_days.len() && existing_days[event as int] == wanted_day,
        None => forall|e: int|
            0 <= e < existing_days.len() ==> #[trigger] existing_days[e] != wanted_day,
    }
}

fn event_on(existing_days: &[u32], wanted_day: u32) -> (matched: Option<usize>)
    ensures
        match_is_sound(existing_days@, wanted_day, matched),
{
    let mut e = 0;
    while e < existing_days.len()
        invariant
            e <= existing_days.len(),
            forall|j: int| 0 <= j < e ==> #[trigger] existing_days[j] != wanted_day,
        decreases existing_days.len() - e,
    {
        if existing_days[e] == wanted_day {
            return Some(e);
        }
        e += 1;
    }
    None
}

fn is_reused(matches: &[Option<usize>], event: usize) -> (found: bool)
    ensures
        found == reused(matches@, event as int),
{
    let mut w = 0;
    while w < matches.len()
        invariant
            w <= matches.len(),
            forall|j: int| 0 <= j < w ==> #[trigger] matches[j] != Some(event),
        decreases matches.len() - w,
    {
        if let Some(matched) = matches[w] {
            if matched == event {
                assert(matches@[w as int] == Some(event));
                return true;
            }
        }
        w += 1;
    }
    false
}

/// Every existing event is either reused or deleted, never both. If two events share a
/// day, one is reused and the other is deleted.
pub fn reconcile(existing_days: &[u32], wanted_days: &[u32]) -> (changes: Changes)
    ensures
        changes.matches.len() == wanted_days.len(),
        forall|w: int|
            0 <= w < wanted_days.len() ==> match_is_sound(
                existing_days@,
                wanted_days[w],
                #[trigger] changes.matches[w],
            ),
        forall|e: int|
            0 <= e < existing_days.len() ==> (#[trigger] deleted(changes.deletions@, e)
                <==> !reused(changes.matches@, e)),
        forall|d: int|
            0 <= d < changes.deletions.len() ==> #[trigger] changes.deletions[d]
                < existing_days.len(),
{
    let mut matches: Vec<Option<usize>> = Vec::new();
    let mut w = 0;
    while w < wanted_days.len()
        invariant
            w <= wanted_days.len(),
            matches.len() == w,
            forall|j: int|
                0 <= j < w ==> match_is_sound(
                    existing_days@,
                    wanted_days[j],
                    #[trigger] matches[j],
                ),
        decreases wanted_days.len() - w,
    {
        matches.push(event_on(existing_days, wanted_days[w]));
        w += 1;
    }

    let mut deletions: Vec<usize> = Vec::new();
    let mut e = 0;
    while e < existing_days.len()
        invariant
            e <= existing_days.len(),
            forall|d: int| 0 <= d < deletions.len() ==> #[trigger] deletions[d] < e,
            forall|j: int|
                0 <= j < e ==> (#[trigger] deleted(deletions@, j) <==> !reused(matches@, j)),
        decreases existing_days.len() - e,
    {
        let ghost before = deletions@;
        let keep = is_reused(&matches, e);
        if !keep {
            deletions.push(e);
        }
        proof {
            if !keep {
                assert(deletions@[before.len() as int] == e);
            }
            assert forall|j: int| 0 <= j < e implies deleted(before, j) == #[trigger] deleted(
                deletions@,
                j,
            ) by {
                if deleted(before, j) {
                    let d = choose|d: int| 0 <= d < before.len() && #[trigger] before[d] == j;
                    assert(deletions@[d] == j);
                }
                if deleted(deletions@, j) {
                    let d = choose|d: int|
                        0 <= d < deletions@.len() && #[trigger] deletions@[d] == j;
                    assert(before[d] == j);
                }
            }
        }
        e += 1;
    }
    Changes { matches, deletions }
}

} // verus!
