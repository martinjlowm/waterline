use vstd::prelude::*;

verus! {

/// The index of the highest revision. Equal revisions resolve to the first one.
pub fn newest(revisions: &[u64]) -> (index: Option<usize>)
    ensures
        index is None <==> revisions.len() == 0,
        index matches Some(found) ==> {
            &&& found < revisions.len()
            &&& forall|i: int|
                0 <= i < revisions.len() ==> #[trigger] revisions[i] <= revisions[found as int]
            &&& forall|i: int| 0 <= i < found ==> #[trigger] revisions[i] < revisions[found as int]
        },
{
    if revisions.is_empty() {
        return None;
    }
    let mut found = 0;
    let mut i = 1;
    while i < revisions.len()
        invariant
            found < i <= revisions.len(),
            forall|j: int| 0 <= j < i ==> #[trigger] revisions[j] <= revisions[found as int],
            forall|j: int| 0 <= j < found ==> #[trigger] revisions[j] < revisions[found as int],
        decreases revisions.len() - i,
    {
        if revisions[i] > revisions[found] {
            found = i;
        }
        i += 1;
    }
    Some(found)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolution {
    KeepLocal,
    AdoptRemote,
    Conflict,
}

/// Compares the browser with the calendar. `synced` is the last revision both held.
pub fn resolve(local: u64, synced: u64, remote: u64) -> (resolution: Resolution)
    ensures
// Adopting the calendar never discards a change that exists only in the browser.

        resolution is AdoptRemote ==> local <= synced < remote,
        // Keeping the browser never overwrites a change that exists only in the calendar.
        resolution is KeepLocal ==> remote <= synced,
        resolution is Conflict <==> local > synced && remote > synced,
{
    if remote <= synced {
        Resolution::KeepLocal
    } else if local <= synced {
        Resolution::AdoptRemote
    } else {
        Resolution::Conflict
    }
}

} // verus!
