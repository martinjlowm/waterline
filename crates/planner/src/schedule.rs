//! Which days to water on, and which plants to water on each of them.

use vstd::prelude::*;

verus! {

/// The largest day number the planner accepts, counted from 1970-01-01.
pub const LAST_DAY: u32 = 1_000_000;

/// How far ahead of its deadline a plant can join a visit made for another plant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grouping {
    Exact,
    Balanced,
    Eager,
}

/// A plant can join a visit `shortest_days` after its last watering, and needs one after
/// `longest_days`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Gap {
    pub shortest_days: u32,
    pub longest_days: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cadence {
    pub last_watered_day: u32,
    /// `gaps[n]` holds on the day `n` days after the first planned day.
    pub gaps: Vec<Gap>,
}

/// One trip with the watering can. `plants` holds indices into the cadences.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Visit {
    pub day: u32,
    pub plants: Vec<usize>,
}

impl Gap {
    pub open spec fn valid(self) -> bool {
        1 <= self.shortest_days <= self.longest_days
    }

    /// The interval is the longest gap, so grouping only ever waters a plant sooner.
    pub fn new(interval_days: u32, grouping: Grouping) -> (gap: Self)
        ensures
            gap.valid(),
            1 <= interval_days ==> gap.longest_days == interval_days,
            grouping is Exact ==> gap.shortest_days == gap.longest_days,
            3 * gap.shortest_days >= 2 * gap.longest_days,
    {
        let longest_days = if interval_days < 1 {
            1
        } else {
            interval_days
        };
        let pulled_forward_days = match grouping {
            Grouping::Exact => 0,
            Grouping::Balanced => longest_days / 4,
            Grouping::Eager => longest_days / 3,
        };
        Gap { shortest_days: longest_days - pulled_forward_days, longest_days }
    }
}

impl Cadence {
    pub open spec fn covers(self, days: int) -> bool {
        &&& days <= self.gaps@.len()
        &&& forall|n: int| 0 <= n < self.gaps@.len() ==> (#[trigger] self.gaps@[n]).valid()
    }

    fn is_covering(&self, days: usize) -> (covering: bool)
        ensures
            covering == self.covers(days as int),
    {
        let mut n = 0;
        while n < self.gaps.len()
            invariant
                n <= self.gaps@.len(),
                forall|m: int| 0 <= m < n ==> (#[trigger] self.gaps@[m]).valid(),
            decreases self.gaps@.len() - n,
        {
            let gap = self.gaps[n];
            if gap.shortest_days < 1 || gap.longest_days < gap.shortest_days {
                assert(!self.gaps@[n as int].valid());
                return false;
            }
            n += 1;
        }
        days <= self.gaps.len()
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

pub open spec fn ready(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    count: int,
    plant: int,
    today: int,
    day: int,
) -> bool {
    day >= last_watering(cadences, visits, count, plant) + cadences[plant].gaps@[day
        - today].shortest_days
}

pub open spec fn due(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    count: int,
    plant: int,
    today: int,
    day: int,
) -> bool {
    day >= last_watering(cadences, visits, count, plant) + cadences[plant].gaps@[day
        - today].longest_days
}

pub open spec fn first_open_day(visits: Seq<Visit>, count: int, today: int) -> int {
    if count <= 0 {
        today
    } else {
        visits[count - 1].day + 1
    }
}

pub open spec fn none_due_before(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    count: int,
    today: int,
    end: int,
) -> bool {
    forall|plant: int, day: int|
        0 <= plant < cadences.len() && first_open_day(visits, count, today) <= day < end
            ==> !#[trigger] due(cadences, visits, count, plant, today, day)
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
    &&& first_open_day(visits, k, today) <= visit.day
    &&& forall|slot: int|
        0 <= slot < visit.plants@.len() ==> #[trigger] visit.plants@[slot] < cadences.len()
    // No plant is watered too soon, and every plant that can join the visit does.
    &&& forall|plant: int|
        0 <= plant < cadences.len() ==> (#[trigger] waters(visit, plant) <==> ready(
            cadences,
            visits,
            k,
            plant,
            today,
            visit.day as int,
        ))
    // No plant waits past the first day it is due.
    &&& none_due_before(cadences, visits, k, today, visit.day as int)
    // The visit cannot be postponed, because some plant is due.
    &&& exists|plant: int|
        0 <= plant < cadences.len() && #[trigger] due(
            cadences,
            visits,
            k,
            plant,
            today,
            visit.day as int,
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
    &&& none_due_before(cadences, visits, visits.len() as int, today, horizon + 1)
}

pub open spec fn accepts(cadences: Seq<Cadence>, today: int, horizon: int) -> bool {
    &&& horizon <= LAST_DAY
    &&& forall|i: int|
        0 <= i < cadences.len() ==> (#[trigger] cadences[i]).covers(horizon + 1 - today)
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

proof fn none_due_ignores_later_visits(
    cadences: Seq<Cadence>,
    visits: Seq<Visit>,
    next: Visit,
    count: int,
    today: int,
    end: int,
)
    requires
        0 <= count <= visits.len(),
        none_due_before(cadences, visits, count, today, end),
    ensures
        none_due_before(cadences, visits.push(next), count, today, end),
{
    let extended = visits.push(next);
    if count > 0 {
        assert(extended[count - 1] == visits[count - 1]);
    }
    assert forall|plant: int, day: int|
        0 <= plant < cadences.len() && first_open_day(extended, count, today) <= day
            < end implies !#[trigger] due(cadences, extended, count, plant, today, day) by {
        last_watering_ignores_later_visits(cadences, visits, next, count, plant);
        assert(!due(cadences, visits, count, plant, today, day));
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
    let day = visits[k].day as int;
    assert(extended[k] == visits[k]);
    if k > 0 {
        assert(extended[k - 1] == visits[k - 1]);
    }
    assert forall|plant: int| #![auto] true implies last_watering(cadences, extended, k, plant)
        == last_watering(cadences, visits, k, plant) by {
        last_watering_ignores_later_visits(cadences, visits, next, k, plant);
    }
    none_due_ignores_later_visits(cadences, visits, next, k, today, day);
    let forced = choose|plant: int|
        0 <= plant < cadences.len() && #[trigger] due(cadences, visits, k, plant, today, day);
    assert(due(cadences, extended, k, forced, today, day));
}

fn all_cover(cadences: &[Cadence], days: usize) -> (covering: bool)
    ensures
        covering <==> forall|i: int|
            0 <= i < cadences.len() ==> (#[trigger] cadences[i]).covers(days as int),
{
    let mut i = 0;
    while i < cadences.len()
        invariant
            i <= cadences.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] cadences[j]).covers(days as int),
        decreases cadences.len() - i,
    {
        if !cadences[i].is_covering(days) {
            return false;
        }
        i += 1;
    }
    true
}

fn has_waited(last_day: u32, gap_days: u32, day: u32) -> (waited: bool)
    ensures
        waited == (day >= last_day + gap_days),
{
    day >= last_day && day - last_day >= gap_days
}

/// `n` is the position of `day` in the gaps of each cadence.
fn any_due(cadences: &[Cadence], last_days: &[u32], n: usize, day: u32) -> (found: bool)
    requires
        cadences.len() == last_days.len(),
        forall|i: int| 0 <= i < cadences.len() ==> n < (#[trigger] cadences[i]).gaps@.len(),
    ensures
        found <==> exists|i: int|
            0 <= i < cadences.len() && day >= #[trigger] last_days[i]
                + cadences[i].gaps@[n as int].longest_days,
{
    let mut i = 0;
    while i < cadences.len()
        invariant
            i <= cadences.len(),
            cadences.len() == last_days.len(),
            forall|j: int| 0 <= j < cadences.len() ==> n < (#[trigger] cadences[j]).gaps@.len(),
            forall|j: int|
                0 <= j < i ==> day < #[trigger] last_days[j]
                    + cadences[j].gaps@[n as int].longest_days,
        decreases cadences.len() - i,
    {
        if has_waited(last_days[i], cadences[i].gaps[n].longest_days, day) {
            return true;
        }
        i += 1;
    }
    false
}

fn ready_plants(cadences: &[Cadence], last_days: &[u32], n: usize, day: u32) -> (plants: Vec<usize>)
    requires
        cadences.len() == last_days.len(),
        forall|i: int| 0 <= i < cadences.len() ==> n < (#[trigger] cadences[i]).gaps@.len(),
    ensures
        forall|slot: int| 0 <= slot < plants.len() ==> #[trigger] plants[slot] < cadences.len(),
        forall|i: int|
            0 <= i < cadences.len() ==> (day >= #[trigger] last_days[i]
                + cadences[i].gaps@[n as int].shortest_days <==> lists(plants@, i)),
{
    let mut plants: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < cadences.len()
        invariant
            i <= cadences.len(),
            cadences.len() == last_days.len(),
            forall|j: int| 0 <= j < cadences.len() ==> n < (#[trigger] cadences[j]).gaps@.len(),
            forall|slot: int| 0 <= slot < plants.len() ==> #[trigger] plants[slot] < i,
            forall|j: int|
                0 <= j < i ==> (day >= #[trigger] last_days[j]
                    + cadences[j].gaps@[n as int].shortest_days <==> lists(plants@, j)),
        decreases cadences.len() - i,
    {
        let ghost before = plants@;
        if has_waited(last_days[i], cadences[i].gaps[n].shortest_days, day) {
            plants.push(i);
            proof {
                assert(plants@[before.len() as int] == i);
                assert forall|j: int| 0 <= j < i implies lists(before, j) == #[trigger] lists(
                    plants@,
                    j,
                ) by {
                    if lists(before, j) {
                        let slot = choose|slot: int|
                            0 <= slot < before.len() && #[trigger] before[slot] == j;
                        assert(plants@[slot] == j);
                    }
                    if lists(plants@, j) {
                        let slot = choose|slot: int|
                            0 <= slot < plants@.len() && #[trigger] plants@[slot] == j;
                        assert(before[slot] == j);
                    }
                }
            }
        }
        i += 1;
    }
    plants
}

fn water_ready(cadences: &[Cadence], last_days: &[u32], n: usize, day: u32) -> (after: Vec<u32>)
    requires
        cadences.len() == last_days.len(),
        forall|i: int| 0 <= i < cadences.len() ==> n < (#[trigger] cadences[i]).gaps@.len(),
    ensures
        after.len() == last_days.len(),
        forall|i: int|
            0 <= i < after.len() ==> #[trigger] after[i] == if day >= last_days[i]
                + cadences[i].gaps@[n as int].shortest_days {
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
            forall|j: int| 0 <= j < cadences.len() ==> n < (#[trigger] cadences[j]).gaps@.len(),
            forall|j: int|
                0 <= j < i ==> #[trigger] after[j] == if day >= last_days[j]
                    + cadences[j].gaps@[n as int].shortest_days {
                    day
                } else {
                    last_days[j]
                },
        decreases last_days.len() - i,
    {
        if has_waited(last_days[i], cadences[i].gaps[n].shortest_days, day) {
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
/// Each visit waits until a plant is due, then takes every plant that is ready. `None`
/// means that the horizon is out of range, or that a cadence does not cover every day.
pub fn plan(cadences: &[Cadence], today: u32, horizon: u32) -> (planned: Option<Vec<Visit>>)
    ensures
        planned is Some <==> accepts(cadences@, today as int, horizon as int),
        planned matches Some(visits) ==> schedule_is_sound(
            cadences@,
            visits@,
            today as int,
            horizon as int,
        ),
{
    if horizon > LAST_DAY {
        return None;
    }
    let days = if today <= horizon {
        (horizon - today + 1) as usize
    } else {
        0
    };
    if !all_cover(cadences, days) {
        proof {
            let short = choose|i: int|
                0 <= i < cadences.len() && !(#[trigger] cadences[i]).covers(days as int);
            assert(!cadences@[short].covers(horizon + 1 - today));
        }
        return None;
    }
    proof {
        assert forall|i: int| 0 <= i < cadences.len() implies (#[trigger] cadences@[i]).covers(
            horizon + 1 - today,
        ) by {
            assert(cadences[i].covers(days as int));
        }
    }
    let mut visits: Vec<Visit> = Vec::new();
    let mut last_days = initial_last_days(cadences);
    let mut day = today;

    while day <= horizon
        invariant
            horizon <= LAST_DAY,
            accepts(cadences@, today as int, horizon as int),
            today <= day,
            day <= horizon + 1 || day == today,
            cadences.len() == last_days.len(),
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
            first_open_day(visits@, visits.len() as int, today as int) <= day,
            none_due_before(
                cadences@,
                visits@,
                visits.len() as int,
                today as int,
                day as int,
            ),
        decreases horizon + 1 - day,
    {
        let n = (day - today) as usize;
        assert forall|i: int| 0 <= i < cadences.len() implies n < (
        #[trigger] cadences[i]).gaps@.len() by {
            assert(cadences@[i].covers(horizon + 1 - today));
        }
        let ghost old_visits = visits@;
        let ghost count = old_visits.len() as int;
        if any_due(cadences, &last_days, n, day) {
            let plants = ready_plants(cadences, &last_days, n, day);
            let after = water_ready(cadences, &last_days, n, day);
            let visit = Visit { day, plants };

            proof {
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
                ) <==> ready(cadences@, extended, count, plant, today as int, day as int)) by {
                    assert(last_days[plant] == last_watering(cadences@, extended, count, plant));
                }
                none_due_ignores_later_visits(
                    cadences@,
                    old_visits,
                    visit,
                    count,
                    today as int,
                    day as int,
                );
                let forced = choose|i: int|
                    0 <= i < cadences.len() && day >= #[trigger] last_days[i]
                        + cadences[i].gaps@[n as int].longest_days;
                assert(due(cadences@, extended, count, forced, today as int, day as int));
                if count > 0 {
                    assert(extended[count - 1] == old_visits[count - 1]);
                }
                assert(visit_is_sound(cadences@, extended, count, today as int, horizon as int));
                assert forall|plant: int| 0 <= plant < cadences.len() implies #[trigger] after[plant]
                    == last_watering(cadences@, extended, count + 1, plant) by {
                    assert(extended[count] == visit);
                    assert(last_days[plant] == last_watering(cadences@, extended, count, plant));
                    assert(waters(visit, plant) <==> day >= last_days[plant]
                        + cadences[plant].gaps@[n as int].shortest_days);
                }
            }
            visits.push(visit);
            last_days = after;
        } else {
            proof {
                assert forall|plant: int, d: int|
                    0 <= plant < cadences.len() && first_open_day(old_visits, count, today as int)
                        <= d < day + 1 implies !#[trigger] due(
                    cadences@,
                    old_visits,
                    count,
                    plant,
                    today as int,
                    d,
                ) by {
                    if d == day {
                        assert(last_days[plant] == last_watering(
                            cadences@,
                            old_visits,
                            count,
                            plant,
                        ));
                    }
                }
            }
        }
        day += 1;
    }
    Some(visits)
}

} // verus!
