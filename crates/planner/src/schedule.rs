//! Which days to water on, and which plants to water on each of them.

use vstd::prelude::*;

verus! {

/// The largest day number the planner accepts, counted from 1970-01-01.
pub const LAST_DAY: u32 = 1_000_000;

pub const LONGEST_GAP_DAYS: u32 = 366;

/// How far ahead of its deadline a plant can join a visit made for another plant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grouping {
    Exact,
    Balanced,
    Eager,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cadence {
    pub last_watered_day: u32,
    pub shortest_gap_days: u32,
    pub longest_gap_days: u32,
}

/// One trip with the watering can. `plants` holds indices into the cadences.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Visit {
    pub day: u32,
    pub plants: Vec<usize>,
}

impl Cadence {
    pub open spec fn valid(self) -> bool {
        &&& self.last_watered_day <= LAST_DAY
        &&& 1 <= self.shortest_gap_days <= self.longest_gap_days <= LONGEST_GAP_DAYS
    }

    fn is_valid(&self) -> (valid: bool)
        ensures
            valid == self.valid(),
    {
        self.last_watered_day <= LAST_DAY && 1 <= self.shortest_gap_days && self.shortest_gap_days
            <= self.longest_gap_days && self.longest_gap_days <= LONGEST_GAP_DAYS
    }

    /// The interval is the longest gap, so grouping only ever waters a plant sooner.
    pub fn new(last_watered_day: u32, interval_days: u32, grouping: Grouping) -> (cadence: Self)
        ensures
            cadence.valid(),
            last_watered_day <= LAST_DAY ==> cadence.last_watered_day == last_watered_day,
            1 <= interval_days <= LONGEST_GAP_DAYS ==> cadence.longest_gap_days == interval_days,
            grouping is Exact ==> cadence.shortest_gap_days == cadence.longest_gap_days,
            3 * cadence.shortest_gap_days >= 2 * cadence.longest_gap_days,
    {
        let longest_gap_days = if interval_days < 1 {
            1
        } else if interval_days > LONGEST_GAP_DAYS {
            LONGEST_GAP_DAYS
        } else {
            interval_days
        };
        let pulled_forward_days = match grouping {
            Grouping::Exact => 0,
            Grouping::Balanced => longest_gap_days / 4,
            Grouping::Eager => longest_gap_days / 3,
        };
        Cadence {
            last_watered_day: if last_watered_day > LAST_DAY {
                LAST_DAY
            } else {
                last_watered_day
            },
            shortest_gap_days: longest_gap_days - pulled_forward_days,
            longest_gap_days,
        }
    }
}

pub open spec fn lists(plants: Seq<usize>, plant: int) -> bool {
    exists|slot: int| 0 <= slot < plants.len() && #[trigger] plants[slot] == plant
}

pub open spec fn waters(visit: Visit, plant: int) -> bool {
    lists(visit.plants@, plant)
}

/// The day `plant` was last watered, once the first `count` visits have happened.
pub open spec fn last_watering(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    count: int,
    plant: int,
) -> int
    decreases count,
{
    if count <= 0 {
        cadences[plant].last_watered_day as int
    } else if waters(visits[count - 1], plant) {
        visits[count - 1].day as int
    } else {
        last_watering(cadences, visits, count - 1, plant)
    }
}

pub open spec fn later(a: int, b: int) -> int {
    if a >= b {
        a
    } else {
        b
    }
}

/// The last day `plant` can wait for. An overdue plant waits for `today`.
pub open spec fn deadline(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    count: int,
    plant: int,
    today: int,
) -> int {
    later(last_watering(cadences, visits, count, plant) + cadences[plant].longest_gap_days, today)
}

pub open spec fn visit_is_sound(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    k: int,
    today: int,
    horizon: int,
) -> bool {
    let visit = visits[k];
    &&& today <= visit.day <= horizon
    &&& k > 0 ==> visits[k - 1].day < visit.day
    &&& forall|slot: int|
        0 <= slot < visit.plants@.len() ==> #[trigger] visit.plants@[slot] < cadences.len()
    // No plant is watered too soon, and every plant that can join the visit does.
    &&& forall|plant: int|
        0 <= plant < cadences.len() ==> (#[trigger] waters(visit, plant) <==> visit.day
            >= last_watering(cadences, visits, k, plant) + cadences[plant].shortest_gap_days)
    // No plant waits past its deadline.
    &&& forall|plant: int|
        0 <= plant < cadences.len() ==> visit.day <= #[trigger] deadline(
            cadences,
            visits,
            k,
            plant,
            today,
        )
    // The visit cannot be postponed, because some plant is at its deadline.
    &&& exists|plant: int|
        0 <= plant < cadences.len() && visit.day == #[trigger] deadline(
            cadences,
            visits,
            k,
            plant,
            today,
        )
}

pub open spec fn schedule_is_sound(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    today: int,
    horizon: int,
) -> bool {
    &&& forall|k: int|
        0 <= k < visits.len() ==> #[trigger] visit_is_sound(cadences, visits, k, today, horizon)
    // Nothing that falls due by the horizon is left out.
    &&& forall|plant: int|
        0 <= plant < cadences.len() ==> #[trigger] deadline(
            cadences,
            visits,
            visits.len() as int,
            plant,
            today,
        ) > horizon
}

pub open spec fn accepts(cadences: Seq<Cadence>, horizon: int) -> bool {
    &&& horizon <= LAST_DAY
    &&& forall|i: int| 0 <= i < cadences.len() ==> (#[trigger] cadences[i]).valid()
}

proof fn last_watering_ignores_later_visits(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    next: Visit,
    count: int,
    plant: int,
)
    requires
        count <= visits.len(),
    ensures
        last_watering(cadences, visits.push(next), count, plant) == last_watering(
            cadences,
            visits,
            count,
            plant,
        ),
    decreases count,
{
    if count > 0 {
        assert(visits.push(next)[count - 1] == visits[count - 1]);
        last_watering_ignores_later_visits(cadences, visits, next, count - 1, plant);
    }
}

proof fn soundness_ignores_later_visits(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    next: Visit,
    k: int,
    today: int,
    horizon: int,
)
    requires
        0 <= k < visits.len(),
        visit_is_sound(cadences, visits, k, today, horizon),
    ensures
        visit_is_sound(cadences, visits.push(next), k, today, horizon),
{
    let extended = visits.push(next);
    assert(extended[k] == visits[k]);
    if k > 0 {
        assert(extended[k - 1] == visits[k - 1]);
    }
    assert forall|plant: int| #![auto] true implies last_watering(cadences, extended, k, plant)
        == last_watering(cadences, visits, k, plant) by {
        last_watering_ignores_later_visits(cadences, visits, next, k, plant);
    }
    let forced = choose|plant: int|
        0 <= plant < cadences.len() && visits[k].day == #[trigger] deadline(
            cadences,
            visits,
            k,
            plant,
            today,
        );
    assert(extended[k].day == deadline(cadences, extended, k, forced, today));
    assert forall|plant: int| 0 <= plant < cadences.len() implies extended[k].day
        <= #[trigger] deadline(cadences, extended, k, plant, today) by {
        assert(visits[k].day <= deadline(cadences, visits, k, plant, today));
    }
}

fn all_valid(cadences: &[Cadence]) -> (valid: bool)
    ensures
        valid <==> forall|i: int| 0 <= i < cadences.len() ==> (#[trigger] cadences[i]).valid(),
{
    let mut i = 0;
    while i < cadences.len()
        invariant
            i <= cadences.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] cadences[j]).valid(),
        decreases cadences.len() - i,
    {
        if !cadences[i].is_valid() {
            return false;
        }
        i += 1;
    }
    true
}

fn first_deadline(cadences: &[Cadence], last_days: &[u32], today: u32) -> (day: u32)
    requires
        0 < cadences.len() == last_days.len(),
        forall|i: int| 0 <= i < cadences.len() ==> (#[trigger] cadences[i]).valid(),
        forall|i: int| 0 <= i < last_days.len() ==> #[trigger] last_days[i] <= LAST_DAY,
    ensures
        forall|i: int|
            0 <= i < cadences.len() ==> day <= later(
                #[trigger] last_days[i] + cadences[i].longest_gap_days,
                today as int,
            ),
        exists|i: int|
            0 <= i < cadences.len() && day == later(
                #[trigger] last_days[i] + cadences[i].longest_gap_days,
                today as int,
            ),
{
    let mut first = last_days[0] + cadences[0].longest_gap_days;
    let ghost mut holder: int = 0;
    let mut i = 1;
    while i < cadences.len()
        invariant
            1 <= i <= cadences.len(),
            cadences.len() == last_days.len(),
            forall|j: int| 0 <= j < cadences.len() ==> (#[trigger] cadences[j]).valid(),
            forall|j: int| 0 <= j < last_days.len() ==> #[trigger] last_days[j] <= LAST_DAY,
            0 <= holder < i,
            first == last_days[holder] + cadences[holder].longest_gap_days,
            forall|j: int|
                0 <= j < i ==> first <= #[trigger] last_days[j] + cadences[j].longest_gap_days,
        decreases cadences.len() - i,
    {
        let due = last_days[i] + cadences[i].longest_gap_days;
        if due < first {
            first = due;
            proof {
                holder = i as int;
            }
        }
        i += 1;
    }
    let day = if first >= today {
        first
    } else {
        today
    };
    assert(day == later(last_days[holder] + cadences[holder].longest_gap_days, today as int));
    day
}

fn ready_plants(cadences: &[Cadence], last_days: &[u32], day: u32) -> (ready: Vec<usize>)
    requires
        cadences.len() == last_days.len(),
        forall|i: int| 0 <= i < cadences.len() ==> (#[trigger] cadences[i]).valid(),
        forall|i: int| 0 <= i < last_days.len() ==> #[trigger] last_days[i] <= LAST_DAY,
    ensures
        forall|slot: int| 0 <= slot < ready.len() ==> #[trigger] ready[slot] < cadences.len(),
        forall|i: int|
            0 <= i < cadences.len() ==> (day >= #[trigger] last_days[i]
                + cadences[i].shortest_gap_days <==> lists(ready@, i)),
{
    let mut ready: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < cadences.len()
        invariant
            i <= cadences.len(),
            cadences.len() == last_days.len(),
            forall|j: int| 0 <= j < cadences.len() ==> (#[trigger] cadences[j]).valid(),
            forall|j: int| 0 <= j < last_days.len() ==> #[trigger] last_days[j] <= LAST_DAY,
            forall|slot: int| 0 <= slot < ready.len() ==> #[trigger] ready[slot] < i,
            forall|j: int|
                0 <= j < i ==> (day >= #[trigger] last_days[j] + cadences[j].shortest_gap_days
                    <==> lists(ready@, j)),
        decreases cadences.len() - i,
    {
        let ghost before = ready@;
        if day >= last_days[i] + cadences[i].shortest_gap_days {
            ready.push(i);
            proof {
                assert(ready@[before.len() as int] == i);
                assert forall|j: int| 0 <= j < i implies lists(before, j) == #[trigger] lists(
                    ready@,
                    j,
                ) by {
                    if lists(before, j) {
                        let slot = choose|slot: int|
                            0 <= slot < before.len() && #[trigger] before[slot] == j;
                        assert(ready@[slot] == j);
                    }
                    if lists(ready@, j) {
                        let slot = choose|slot: int|
                            0 <= slot < ready@.len() && #[trigger] ready@[slot] == j;
                        assert(before[slot] == j);
                    }
                }
            }
        }
        i += 1;
    }
    ready
}

fn water_ready(cadences: &[Cadence], last_days: &[u32], day: u32) -> (after: Vec<u32>)
    requires
        cadences.len() == last_days.len(),
        forall|i: int| 0 <= i < cadences.len() ==> (#[trigger] cadences[i]).valid(),
        forall|i: int| 0 <= i < last_days.len() ==> #[trigger] last_days[i] <= LAST_DAY,
    ensures
        after.len() == last_days.len(),
        forall|i: int|
            0 <= i < after.len() ==> #[trigger] after[i] == if day >= last_days[i]
                + cadences[i].shortest_gap_days {
                day
            } else {
                last_days[i]
            },
{
    let mut after: Vec<u32> = Vec::new();
    let mut i = 0;
    while i < last_days.len()
        invariant
            i <= last_days.len(),
            after.len() == i,
            cadences.len() == last_days.len(),
            forall|j: int| 0 <= j < cadences.len() ==> (#[trigger] cadences[j]).valid(),
            forall|j: int| 0 <= j < last_days.len() ==> #[trigger] last_days[j] <= LAST_DAY,
            forall|j: int|
                0 <= j < i ==> #[trigger] after[j] == if day >= last_days[j]
                    + cadences[j].shortest_gap_days {
                    day
                } else {
                    last_days[j]
                },
        decreases last_days.len() - i,
    {
        if day >= last_days[i] + cadences[i].shortest_gap_days {
            after.push(day);
        } else {
            after.push(last_days[i]);
        }
        i += 1;
    }
    after
}

fn initial_last_days(cadences: &[Cadence]) -> (last_days: Vec<u32>)
    ensures
        last_days.len() == cadences.len(),
        forall|i: int|
            0 <= i < cadences.len() ==> #[trigger] last_days[i] == cadences[i].last_watered_day,
{
    let mut last_days: Vec<u32> = Vec::new();
    let mut i = 0;
    while i < cadences.len()
        invariant
            i <= cadences.len(),
            last_days.len() == i,
            forall|j: int|
                0 <= j < i ==> #[trigger] last_days[j] == cadences[j].last_watered_day,
        decreases cadences.len() - i,
    {
        last_days.push(cadences[i].last_watered_day);
        i += 1;
    }
    last_days
}

/// Plans every visit from `today` to `horizon`, both included.
///
/// Each visit waits until a plant reaches its deadline, then takes every plant that is
/// ready. `None` means that a cadence or the horizon is out of range.
pub fn plan(cadences: &[Cadence], today: u32, horizon: u32) -> (planned: Option<Vec<Visit>>)
    ensures
        planned is Some <==> accepts(cadences@, horizon as int),
        planned matches Some(visits) ==> schedule_is_sound(
            cadences@,
            visits@,
            today as int,
            horizon as int,
        ),
{
    if horizon > LAST_DAY || !all_valid(cadences) {
        return None;
    }
    let mut visits: Vec<Visit> = Vec::new();
    if cadences.is_empty() {
        return Some(visits);
    }
    let mut last_days = initial_last_days(cadences);
    let ghost mut first_open_day: int = today as int;

    loop
        invariant
            accepts(cadences@, horizon as int),
            0 < cadences.len() == last_days.len(),
            forall|i: int| 0 <= i < last_days.len() ==> #[trigger] last_days[i] <= LAST_DAY,
            forall|i: int|
                0 <= i < last_days.len() ==> #[trigger] last_days[i] == last_watering(
                    cadences@,
                    visits@,
                    visits.len() as int,
                    i,
                ),
            forall|k: int|
                0 <= k < visits.len() ==> #[trigger] visit_is_sound(
                    cadences@,
                    visits@,
                    k,
                    today as int,
                    horizon as int,
                ),
            first_open_day >= today,
            visits.len() > 0 ==> first_open_day == visits[visits.len() - 1].day + 1,
            forall|i: int|
                0 <= i < last_days.len() ==> first_open_day <= later(
                    #[trigger] last_days[i] + cadences[i].longest_gap_days,
                    today as int,
                ),
        decreases horizon + 1 - first_open_day,
    {
        let day = first_deadline(cadences, &last_days, today);
        if day > horizon {
            proof {
                assert forall|plant: int| 0 <= plant < cadences.len() implies #[trigger] deadline(
                    cadences@,
                    visits@,
                    visits@.len() as int,
                    plant,
                    today as int,
                ) > horizon by {
                    assert(last_days[plant] == last_watering(
                        cadences@,
                        visits@,
                        visits@.len() as int,
                        plant,
                    ));
                }
            }
            return Some(visits);
        }
        let ready = ready_plants(cadences, &last_days, day);
        let after = water_ready(cadences, &last_days, day);
        let visit = Visit { day, plants: ready };

        proof {
            let old_visits = visits@;
            let count = old_visits.len() as int;
            let extended = old_visits.push(visit);
            assert forall|k: int| 0 <= k < count implies #[trigger] visit_is_sound(
                cadences@,
                extended,
                k,
                today as int,
                horizon as int,
            ) by {
                soundness_ignores_later_visits(
                    cadences@,
                    old_visits,
                    visit,
                    k,
                    today as int,
                    horizon as int,
                );
            }
            assert forall|plant: int| 0 <= plant < cadences.len() implies last_watering(
                cadences@,
                extended,
                count,
                plant,
            ) == #[trigger] last_days[plant] by {
                last_watering_ignores_later_visits(cadences@, old_visits, visit, count, plant);
            }
            assert forall|plant: int| 0 <= plant < cadences.len() implies (#[trigger] waters(
                visit,
                plant,
            ) <==> visit.day >= last_watering(cadences@, extended, count, plant)
                + cadences[plant].shortest_gap_days) by {
                assert(last_days[plant] == last_watering(cadences@, extended, count, plant));
            }
            assert forall|plant: int| 0 <= plant < cadences.len() implies visit.day
                <= #[trigger] deadline(cadences@, extended, count, plant, today as int) by {
                assert(last_days[plant] == last_watering(cadences@, extended, count, plant));
            }
            let forced = choose|i: int|
                0 <= i < cadences.len() && day == later(
                    #[trigger] last_days[i] + cadences[i].longest_gap_days,
                    today as int,
                );
            assert(visit.day == deadline(cadences@, extended, count, forced, today as int));
            assert(first_open_day <= day);
            assert(visit_is_sound(cadences@, extended, count, today as int, horizon as int));
            assert forall|plant: int| 0 <= plant < cadences.len() implies #[trigger] after[plant]
                == last_watering(cadences@, extended, count + 1, plant) by {
                assert(extended[count] == visit);
                assert(last_days[plant] == last_watering(cadences@, extended, count, plant));
                assert(waters(visit, plant) <==> day >= last_days[plant]
                    + cadences[plant].shortest_gap_days);
            }
            first_open_day = day + 1;
        }
        visits.push(visit);
        last_days = after;
    }
}

} // verus!
