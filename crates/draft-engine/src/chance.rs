//! How likely a team is to win a series, from two things that told winners apart in past
//! games: whom it has beaten, and how many champions its players really play. The second
//! counts from game 2 on, when Fearless has taken the first ones.
//!
//! The champions drafted don't move it: once these two are known, they didn't help to
//! tell who wins.

use crate::logit::odds;
use crate::model::DraftModel;
use crate::series::Series;
use crate::team::TeamProfile;

/// By how much `us` leads in results and in pool depth, which doesn't count in the first
/// game.
pub(crate) fn leads(
    model: &DraftModel,
    us: &TeamProfile,
    them: &TeamProfile,
    first: bool,
) -> [f32; 2] {
    let rating = |t: &TeamProfile| model.history().rating(&t.team);
    let depth = if first {
        0.0
    } else {
        us.depth() - them.depth()
    };
    [rating(us) - rating(them), depth]
}

impl DraftModel {
    /// How likely `us` is to win `series` from here, against `them`.
    pub fn series_chance(&self, us: &TeamProfile, them: &TeamProfile, series: &Series) -> f32 {
        let win = |first: bool| {
            let lead = leads(self, us, them, first);
            let value = crate::logit::value(&self.weights.win, &lead);
            odds(&[value, 0.0])[0]
        };
        let (wins, losses) = series.score();
        let played = u8::try_from(series.games().len()).unwrap_or(u8::MAX);
        let left = series.best_of().saturating_sub(played);
        let needed = series.best_of() / 2 + 1;
        from_here(
            [win(true), win(false)],
            played == 0,
            left,
            wins,
            losses,
            needed,
        )
    }
}

/// `[first, later]`: the chance to win a game.
fn from_here(win: [f32; 2], first: bool, left: u8, wins: u8, losses: u8, needed: u8) -> f32 {
    if wins >= needed {
        return 1.0;
    }
    if losses >= needed {
        return 0.0;
    }
    if left == 0 {
        // Only when results weren't entered: whoever has more, else nobody knows.
        return match wins.cmp(&losses) {
            std::cmp::Ordering::Less => 0.0,
            std::cmp::Ordering::Equal => 0.5,
            std::cmp::Ordering::Greater => 1.0,
        };
    }
    let p = win[usize::from(!first)];
    let then = |wins, losses| from_here(win, false, left - 1, wins, losses, needed);
    p * then(wins + 1, losses) + (1.0 - p) * then(wins, losses + 1)
}
