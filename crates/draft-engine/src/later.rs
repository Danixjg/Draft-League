//! What each player is likely to pick in the next games of a series. Under hard Fearless
//! a pick is gone for both teams, so a champion everybody wants is less likely to be
//! left the more games come first.

use crate::history::FLOOR;
use crate::logit::{odds, value};
use crate::model::{role_index, DraftModel, ROLES};
use crate::state::DraftState;
use crate::team::Teams;
use core_model::{ActionKind, ChampionId, Role, Side};

/// Why a player would pick a champion before a draft starts: how often everybody does,
/// and how often they do. Both logarithms.
pub(crate) type Habits = [f32; 2];

/// See [`DraftModel::next_games`].
pub struct NextGames<'a> {
    model: &'a DraftModel,
    /// Champions nobody has picked in this series yet, as places in the roster.
    open: Vec<usize>,
    /// The odds of each, by side and role.
    odds: [[Vec<f32>; 5]; 2],
    /// How likely each is to be left by the picks still to come in this draft, and by a
    /// whole game.
    left_now: Vec<f32>,
    left_game: Vec<f32>,
}

impl DraftModel {
    /// The games after the draft `s`, with everything picked so far.
    pub fn next_games(&self, s: &DraftState, teams: Teams<'_>) -> NextGames<'_> {
        let roster = self.history().roster();
        let picked = |c: &ChampionId| {
            let mut picks = s.actions.iter().filter(|a| a.kind == ActionKind::Pick);
            s.locked.contains(c) || picks.any(|a| &a.champion == c)
        };
        let open: Vec<usize> = (0..roster.len()).filter(|&i| !picked(&roster[i])).collect();
        let values = [Side::Blue, Side::Red].map(|side| {
            ROLES.map(|role| {
                let habits = self.habits(teams.on(side), role);
                let of = |&i: &usize| value(&self.weights.next, &habits[i]);
                open.iter().map(of).collect::<Vec<f32>>()
            })
        });
        let all = values
            .each_ref()
            .map(|roles| roles.each_ref().map(|v| odds(v)));

        let mut left_now = vec![1.0; open.len()];
        let mut left_game = vec![1.0; open.len()];
        // A banned champion can't be picked in this game.
        let banned: Vec<bool> = open.iter().map(|&i| s.is_unavailable(&roster[i])).collect();
        for (i, side) in [Side::Blue, Side::Red].into_iter().enumerate() {
            let unfilled = self.open_roles(s, side);
            for role in ROLES {
                let r = role_index(role);
                for (left, p) in left_game.iter_mut().zip(&all[i][r]) {
                    *left *= 1.0 - p;
                }
                if unfilled.contains(&role) {
                    let mut now = values[i][r].clone();
                    for (v, banned) in now.iter_mut().zip(&banned) {
                        if *banned {
                            *v = f32::NEG_INFINITY;
                        }
                    }
                    for (left, p) in left_now.iter_mut().zip(odds(&now)) {
                        *left *= 1.0 - p;
                    }
                }
            }
        }
        NextGames {
            model: self,
            open,
            odds: all,
            left_now,
            left_game,
        }
    }

    /// What speaks for each champion as a pick in `role`, whatever the draft.
    pub(crate) fn habits(
        &self,
        profile: Option<&crate::team::TeamProfile>,
        role: Role,
    ) -> Vec<Habits> {
        let shares = self.history().pick_shares(role);
        let player = self.player_shares(profile, role, &shares);
        let ln = |x: f32| (x + FLOOR).ln();
        (0..shares.len())
            .map(|i| [ln(shares[i]), ln(player[i])])
            .collect()
    }
}

impl<'a> NextGames<'a> {
    /// Every champion `side` could pick in `role`, `ahead` games after this one, with its
    /// odds, the most likely first. 0 is this game before its draft.
    pub fn odds(&self, side: Side, role: Role, ahead: u8) -> Vec<(&'a ChampionId, f32)> {
        let from = &self.odds[usize::from(side == Side::Red)][role_index(role)];
        let mut out: Vec<(usize, f32)> = from
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let games = i32::from(ahead.saturating_sub(1));
                let now = if ahead == 0 { 1.0 } else { self.left_now[i] };
                (self.open[i], p * now * self.left_game[i].powi(games))
            })
            .collect();
        let all: f32 = out.iter().map(|(_, p)| p).sum();
        out.iter_mut().for_each(|(_, p)| *p /= all);
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let roster = self.model.history().roster();
        out.into_iter().map(|(i, p)| (&roster[i], p)).collect()
    }
}
