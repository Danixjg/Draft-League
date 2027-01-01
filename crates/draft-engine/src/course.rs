//! How likely a team is to win a game under way, from its gold lead and the time, and
//! where that chance swung.

use crate::logit::{odds, value};
use crate::model::Weights;
use core_model::{Side, COURSE_STEP_S};

/// A swing is looked for within this many seconds, from `FROM_S` on: before that, little
/// gold moves the chance a lot.
const WITHIN_S: u32 = 90;
pub(crate) const FROM_S: u32 = 300;
/// A change of the chance counts from this much, and is clearly the biggest from this
/// much more than the next.
const SHOWN_FROM: f32 = 0.15;
const CLEARLY: f32 = 0.10;
const SHOWN: usize = 3;

/// Between two moments, in seconds, `gained`'s chance rose by `by`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    pub from: u32,
    pub to: u32,
    pub gained: Side,
    pub by: f32,
}

/// The biggest changes of the chance in one game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swings {
    /// At most three, in time order.
    pub shown: Vec<Swing>,
    /// The one in `shown` that was clearly the biggest.
    pub biggest: Option<usize>,
}

/// What the chance is made of at `t` seconds: the gold lead as a share of all gold, and
/// that share times the time, both for blue.
pub(crate) fn lead_reasons(gold: [u32; 2], t: u32) -> [f32; 2] {
    let [blue, red] = gold.map(|g| g as f32);
    let all = blue + red;
    let share = if all > 0.0 { (blue - red) / all } else { 0.0 };
    [10.0 * share, 10.0 * share * t as f32 / 1800.0]
}

impl Weights {
    /// Blue's chance to win at each step of [`core_model::Course::gold`].
    pub fn game_chances(&self, gold: &[[u32; 2]]) -> Vec<f32> {
        gold.iter()
            .zip(0u32..)
            .map(|(&gold, step)| {
                let lead = lead_reasons(gold, step * COURSE_STEP_S);
                odds(&[value(&self.course, &lead), 0.0])[0]
            })
            .collect()
    }
}

/// The swings in blue's chance at each step, as [`Weights::game_chances`] gives it.
pub fn swings(chances: &[f32]) -> Swings {
    let first = (FROM_S / COURSE_STEP_S) as usize;
    let within = (WITHIN_S / COURSE_STEP_S) as usize;
    let time = |step: usize| step as u32 * COURSE_STEP_S;
    let mut rises = Vec::new();
    for (to, &now) in chances.iter().enumerate().skip(first + 1) {
        for gained in [Side::Blue, Side::Red] {
            let of = |blue: f32| match gained {
                Side::Blue => blue,
                Side::Red => 1.0 - blue,
            };
            // Backwards, so of equal lows the latest is taken.
            let low = (first.max(to.saturating_sub(within))..to)
                .rev()
                .min_by(|&a, &b| of(chances[a]).total_cmp(&of(chances[b])));
            let Some(from) = low else { continue };
            let by = of(now) - of(chances[from]);
            if by > 0.0 {
                rises.push(Swing {
                    from: time(from),
                    to: time(to),
                    gained,
                    by,
                });
            }
        }
    }
    // Stable, so of equal ones the earlier stays first.
    rises.sort_by(|a, b| b.by.total_cmp(&a.by));
    // The biggest, then the biggest that overlaps none of those taken, and so on. One may
    // start where another ended: a lead can be lost as soon as it is won.
    let mut taken: Vec<Swing> = Vec::new();
    for rise in rises {
        if taken.len() == SHOWN {
            break;
        }
        if taken.iter().all(|t| rise.to <= t.from || rise.from >= t.to) {
            taken.push(rise);
        }
    }
    let clear = taken
        .first()
        .filter(|top| taken.get(1).is_none_or(|next| top.by - next.by >= CLEARLY))
        .copied();
    taken.retain(|s| s.by >= SHOWN_FROM);
    taken.sort_by_key(|s| s.from);
    let biggest = clear.and_then(|top| taken.iter().position(|s| *s == top));
    Swings {
        shown: taken,
        biggest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half an hour of chances that hold until the next change, given as (seconds, chance).
    fn steps(changes: &[(u32, f32)]) -> Vec<f32> {
        (0..=1800 / COURSE_STEP_S)
            .map(|i| {
                let now = changes.iter().rev().find(|c| c.0 <= i * COURSE_STEP_S);
                now.map_or(0.5, |c| c.1)
            })
            .collect()
    }

    fn found(s: &Swings) -> Vec<(u32, u32, Side)> {
        s.shown.iter().map(|x| (x.from, x.to, x.gained)).collect()
    }

    #[test]
    fn the_same_share_of_gold_counts_for_more_later() {
        let weights = Weights {
            course: [2.0, 3.0],
            ..Weights::default()
        };
        let at = |gold: [u32; 2], step: usize| weights.game_chances(&vec![gold; step + 1])[step];
        assert_eq!(at([9_000, 9_000], 90), 0.5);
        // A tenth of all gold ahead: odds of e² at 0:00 and e⁵ at 30:00.
        assert!((at([11_000, 9_000], 0) - 0.8808).abs() < 1e-3);
        assert!((at([11_000, 9_000], 180) - 0.9933).abs() < 1e-3);
        assert!((at([11_000, 9_000], 90) + at([9_000, 11_000], 90) - 1.0).abs() < 1e-6);
        assert_eq!(at([0, 0], 0), 0.5);
    }

    #[test]
    fn swings_are_found_where_they_happened() {
        let s = swings(&steps(&[(0, 0.5), (610, 0.9), (1210, 0.7)]));
        assert_eq!(found(&s), [(600, 610, Side::Blue), (1200, 1210, Side::Red)]);
        assert!((s.shown[0].by - 0.4).abs() < 1e-6);
        assert!((s.shown[1].by - 0.2).abs() < 1e-6);
        assert_eq!(s.biggest, Some(0));
    }

    #[test]
    fn about_equal_swings_are_not_marked() {
        let s = swings(&steps(&[(0, 0.5), (610, 0.8), (1210, 0.55)]));
        assert_eq!((s.shown.len(), s.biggest), (2, None));
    }

    #[test]
    fn the_next_change_counts_even_when_it_is_not_shown() {
        let s = swings(&steps(&[(0, 0.5), (610, 0.7), (1210, 0.58)]));
        assert_eq!((s.shown.len(), s.biggest), (1, None));
        let alone = swings(&steps(&[(0, 0.5), (610, 0.7)]));
        assert_eq!((alone.shown.len(), alone.biggest), (1, Some(0)));
    }

    #[test]
    fn nothing_before_five_minutes() {
        assert_eq!(swings(&steps(&[(0, 0.5), (300, 0.9)])), Swings::default());
        let s = swings(&steps(&[(0, 0.5), (310, 0.9)]));
        assert_eq!(found(&s), [(300, 310, Side::Blue)]);
    }

    #[test]
    fn at_most_three_in_time_order() {
        let s = swings(&steps(&[
            (0, 0.5),
            (610, 0.7),
            (810, 0.52),
            (1010, 0.82),
            (1210, 0.4),
        ]));
        assert_eq!(
            found(&s),
            [
                (600, 610, Side::Blue),
                (1000, 1010, Side::Blue),
                (1200, 1210, Side::Red)
            ]
        );
        assert_eq!(s.biggest, Some(2));
    }

    #[test]
    fn a_swing_back_at_once_counts() {
        let s = swings(&steps(&[(0, 0.5), (610, 0.9), (620, 0.5)]));
        assert_eq!(found(&s), [(600, 610, Side::Blue), (610, 620, Side::Red)]);
        assert_eq!(s.biggest, None);
    }

    #[test]
    fn a_fall_that_starts_at_the_peak_counts() {
        let s = swings(&steps(&[
            (0, 0.5),
            (610, 0.6),
            (620, 0.7),
            (630, 0.8),
            (640, 0.7),
            (650, 0.6),
            (660, 0.5),
        ]));
        assert_eq!(found(&s), [(600, 630, Side::Blue), (630, 660, Side::Red)]);
        assert_eq!(s.biggest, None);
    }

    #[test]
    fn a_slow_rise_is_cut_into_swings_that_do_not_overlap() {
        let rise: Vec<_> = (0..=30)
            .map(|i| (600 + i * 10, 0.3 + 0.02 * i as f32))
            .collect();
        let s = swings(&steps(&[&[(0, 0.3)][..], &rise].concat()));
        assert!(s.shown.len() > 1, "{s:?}");
        for pair in s.shown.windows(2) {
            assert!(pair[1].from >= pair[0].to, "{s:?}");
        }
        // About equally big, so none is chosen.
        assert_eq!(s.biggest, None);
    }

    #[test]
    fn fourteen_points_are_no_swing() {
        let s = swings(&steps(&[(0, 0.5), (610, 0.64)]));
        assert_eq!(s, Swings::default());
    }
}
