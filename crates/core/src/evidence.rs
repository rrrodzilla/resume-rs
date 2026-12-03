//! Interval arithmetic behind evidence (spec section 3) and gaps (section 7).

use crate::time::{Interval, Month, Tenure};

/// The smallest number of uncovered months that counts as a gap.
pub(crate) const GAP_THRESHOLD: Tenure = Tenure::from_months(3);

/// Merges intervals into a sorted list with no overlaps and no empty entries.
pub(crate) fn union(intervals: impl IntoIterator<Item = Interval>) -> Vec<Interval> {
    let mut sorted: Vec<Interval> = intervals.into_iter().filter(|i| !i.is_empty()).collect();
    sorted.sort_by_key(|interval| interval.start);
    sorted.into_iter().fold(Vec::new(), |mut merged, next| {
        match merged.last_mut() {
            Some(last) if next.start <= last.end => last.end = last.end.max(next.end),
            _ => merged.push(next),
        }
        merged
    })
}

/// Distinct months in the union of `periods`, ignoring months before `since`.
pub(crate) fn evidence(
    periods: impl IntoIterator<Item = Interval>,
    since: Option<Month>,
) -> Tenure {
    let clipped = periods.into_iter().map(|period| Interval {
        start: since.map_or(period.start, |month| period.start.max(month)),
        end: period.end,
    });
    Tenure::from_months(
        union(clipped)
            .into_iter()
            .map(|interval| interval.tenure().months())
            .sum(),
    )
}

/// Runs of at least [`GAP_THRESHOLD`] months in `window` that `covered` misses.
pub(crate) fn gaps(covered: impl IntoIterator<Item = Interval>, window: Interval) -> Vec<Interval> {
    let mut found = Vec::new();
    let mut cursor = window.start;
    for block in union(covered) {
        found.push(Interval {
            start: cursor,
            end: block.start,
        });
        cursor = cursor.max(block.end);
    }
    found.push(Interval {
        start: cursor,
        end: window.end,
    });
    found
        .into_iter()
        .map(|gap| gap.intersection(window))
        .filter(|gap| !gap.is_empty() && gap.tenure() >= GAP_THRESHOLD)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::BTreeSet;

    fn interval(start: u32, end: u32) -> Interval {
        Interval {
            start: Month::from_ordinal(start),
            end: Month::from_ordinal(end),
        }
    }

    fn arbitrary_intervals() -> impl Strategy<Value = Vec<Interval>> {
        prop::collection::vec((24_000u32..24_120, 0u32..40), 0..8).prop_map(|pairs| {
            pairs
                .into_iter()
                .map(|(start, len)| interval(start, start + len))
                .collect()
        })
    }

    fn months(intervals: &[Interval]) -> BTreeSet<u32> {
        intervals
            .iter()
            .flat_map(|i| i.start.ordinal()..i.end.ordinal())
            .collect()
    }

    proptest! {
        #[test]
        fn evidence_counts_distinct_months(
            periods in arbitrary_intervals(),
            since in prop::option::of(24_000u32..24_160),
        ) {
            let expected = months(&periods)
                .into_iter()
                .filter(|month| since.is_none_or(|s| *month >= s))
                .count();
            let actual = evidence(periods, since.map(Month::from_ordinal));
            prop_assert_eq!(actual.months() as usize, expected);
        }

        #[test]
        fn gaps_are_exactly_the_long_uncovered_runs(periods in arbitrary_intervals()) {
            let window = interval(24_000, 24_160);
            let covered = months(&periods);
            let mut expected = BTreeSet::new();
            let mut run = Vec::new();
            for month in 24_000..=24_160 {
                if month < 24_160 && !covered.contains(&month) {
                    run.push(month);
                } else {
                    if run.len() >= 3 {
                        expected.extend(run.iter().copied());
                    }
                    run.clear();
                }
            }
            prop_assert_eq!(months(&gaps(periods, window)), expected);
        }
    }

    #[test]
    fn adjacent_half_open_periods_do_not_overlap() {
        assert!(!interval(10, 20).overlaps(interval(20, 30)));
        assert!(interval(10, 21).overlaps(interval(20, 30)));
    }
}
