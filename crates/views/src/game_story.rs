//! How a game went after the draft (specs/15-game-story.md), as Replay shows it: the facts
//! only, which the interface words and draws.

use champions::Champions;
use core_model::{GameRecord, Side, Taken, COURSE_STEP_S};
use draft_engine::{swings, Swing, Weights};
use serde::Serialize;
use std::collections::BTreeMap;

/// The loser is said to have been ahead from here on.
const LOSER_FROM_S: u32 = 600;
const EARLY_END_S: u32 = 900;
/// What belongs to a swing reaches this far before and after it.
const AROUND_S: u32 = 3;
/// From this chance on the loser's best moment is told in games of ten, and from the
/// second one as all ten: "nearly every game".
const TOLD_FROM: f32 = 0.75;
const NEARLY_ALL: f32 = 0.95;

/// Gold other than `lead` is rounded to hundreds.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct GameStory {
    pub length: u32,
    /// Blue's gold less red's, every 10 seconds from 0:00. The last entry is the end of the
    /// game, which can be less than 10 seconds after the one before.
    pub lead: Vec<i32>,
    /// `None` without a result, for a game that ended before 10:00, or without a trained
    /// model.
    pub loser: Option<Loser>,
    /// Blue's lead at 15:00; `None` if the game had ended.
    pub at_15: Option<i32>,
    /// In time order; `None` without a trained model.
    pub swings: Option<Vec<SwingStory>>,
    /// The one in `swings` that was clearly the biggest; `None` also without a trained model.
    pub biggest: Option<u32>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct Loser {
    pub side: Side,
    /// When their chance was highest, of the times they led from 10:00 on; `None` if never.
    pub best: Option<Best>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct Best {
    pub at: u32,
    pub gold: u32,
    /// From a chance of 75% on, how many of 10 games such a team wins; 10 from 95% on.
    pub wins_of_ten: Option<u8>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct SwingStory {
    pub from: u32,
    pub to: u32,
    pub gained: Side,
    /// Deaths of blue and red.
    pub deaths: [u32; 2],
    /// The gaining side's first, then in the order of [`Taken`].
    pub objectives: Vec<TakenCount>,
    /// Blue's lead before and after.
    pub lead: [i32; 2],
    /// `None` also when the app can't tell who it was.
    pub first_death: Option<FirstDeath>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct TakenCount {
    pub side: Side,
    pub what: Taken,
    pub count: u32,
}

/// The champion that died first.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct FirstDeath {
    pub side: Side,
    pub name: String,
}

/// `None` for a game without gold. `weights` is `None` without a trained model: then only
/// what the data itself shows is told, the length, the lead and `at_15`.
pub fn game_story(
    g: &GameRecord,
    weights: Option<&Weights>,
    champions: &Champions,
) -> Option<GameStory> {
    let gold = g.course.gold();
    if gold.is_empty() {
        return None;
    }
    let length = g.course.length;
    let lead: Vec<i32> = gold
        .iter()
        .map(|&[blue, red]| blue as i32 - red as i32)
        .collect();
    let chances = weights.map(|w| w.game_chances(&gold));
    let loser = chances
        .as_ref()
        .zip(g.winner.filter(|_| length >= LOSER_FROM_S))
        .map(|(chances, winner)| loser(winner.opponent(), &lead, chances, length));
    let at_15 = lead
        .get((EARLY_END_S / COURSE_STEP_S) as usize)
        .filter(|_| length >= EARLY_END_S)
        .map(|&l| hundreds(l));
    let found = chances.as_deref().map(swings);
    let told = found.as_ref().map(|found| {
        (0..found.shown.len())
            .map(|i| swing_story(g, champions, &lead, &found.shown, i))
            .collect()
    });
    Some(GameStory {
        length,
        lead,
        loser,
        at_15,
        swings: told,
        biggest: found
            .and_then(|f| f.biggest)
            .and_then(|i| u32::try_from(i).ok()),
    })
}

fn hundreds(gold: i32) -> i32 {
    (gold + 50 * gold.signum()) / 100 * 100
}

/// The time of a step: the last one is the end of the game, not the next full step.
fn time(step: usize, length: u32) -> u32 {
    (step as u32 * COURSE_STEP_S).min(length)
}

fn loser(side: Side, lead: &[i32], chances: &[f32], length: u32) -> Loser {
    let first = (LOSER_FROM_S / COURSE_STEP_S) as usize;
    let mut best: Option<(f32, Best)> = None;
    for (step, (&blue_lead, &blue)) in lead.iter().zip(chances).enumerate().skip(first) {
        let (gold, chance) = match side {
            Side::Blue => (hundreds(blue_lead), blue),
            Side::Red => (-hundreds(blue_lead), 1.0 - blue),
        };
        // Only a higher one replaces it, so of equal ones the earlier stays.
        if gold > 0 && best.as_ref().is_none_or(|b| chance > b.0) {
            let moment = Best {
                at: time(step, length),
                gold: gold.unsigned_abs(),
                wins_of_ten: games_of_ten(chance),
            };
            best = Some((chance, moment));
        }
    }
    Loser {
        side,
        best: best.map(|b| b.1),
    }
}

fn games_of_ten(chance: f32) -> Option<u8> {
    if chance >= NEARLY_ALL {
        Some(10)
    } else {
        (chance >= TOLD_FROM).then(|| (chance * 10.0).round() as u8)
    }
}

/// What happened in the swing at `i` of `shown`.
fn swing_story(
    g: &GameRecord,
    champions: &Champions,
    lead: &[i32],
    shown: &[Swing],
    i: usize,
) -> SwingStory {
    let s = shown[i];
    // Where two swings touch, that moment is the earlier one's and neither reaches further
    // into the other, so that nothing counts twice.
    let follows = i > 0 && shown[i - 1].to == s.from;
    let followed = shown.get(i + 1).is_some_and(|next| next.from == s.to);
    let start = if follows {
        s.from + 1
    } else {
        s.from.saturating_sub(AROUND_S)
    };
    let end = if followed { s.to } else { s.to + AROUND_S };
    let during = start..=end;

    let mut deaths = [0; 2];
    let mut first_death = None;
    let died = g.course.deaths.iter().filter(|d| during.contains(&d.t));
    for (n, death) in died.enumerate() {
        deaths[usize::from(death.side == Side::Red)] += 1;
        if n == 0 {
            first_death = death
                .who
                .and_then(|who| g.participants.get(usize::from(who)))
                .and_then(|p| champions.by_id(&p.champion))
                .map(|c| FirstDeath {
                    side: death.side,
                    name: c.name.clone(),
                });
        }
    }
    // Keyed so that the gaining side's come first.
    let mut taken = BTreeMap::new();
    for o in g.course.objectives.iter().filter(|o| during.contains(&o.t)) {
        *taken.entry((o.side != s.gained, o.what)).or_insert(0) += 1;
    }
    let objectives = taken
        .into_iter()
        .map(|((other, what), count)| TakenCount {
            side: if other { s.gained.opponent() } else { s.gained },
            what,
            count,
        })
        .collect();
    let lead_at = |t: u32| {
        let step = (t / COURSE_STEP_S) as usize;
        hundreds(lead.get(step).copied().unwrap_or_default())
    };
    SwingStory {
        from: s.from.min(g.course.length),
        to: s.to.min(g.course.length),
        gained: s.gained,
        deaths,
        objectives,
        lead: [lead_at(s.from), lead_at(s.to)],
        first_death,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::testing::{course, drafted_game};
    use core_model::Side::{Blue, Red};
    use core_model::{Course, Death, Objective};

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    /// A drafted game that went as `course` says.
    fn game(course: Course, winner: Option<Side>) -> GameRecord {
        let picks = [
            ["Aatrox", "XinZhao", "Ahri", "Jinx", "Rell"],
            ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"],
        ];
        let mut g = drafted_game(("s", 1), "2026-01-10", ["C9", "TL"], picks, Blue, winner);
        g.course = course;
        g
    }

    fn story(g: &GameRecord) -> GameStory {
        game_story(g, Some(&Weights::default()), &champs()).unwrap()
    }

    fn swings_of(s: &GameStory) -> &[SwingStory] {
        s.swings.as_deref().unwrap()
    }

    /// Half an hour that red won.
    fn lost_by_blue(lead: impl Fn(u32) -> i32) -> Loser {
        story(&game(course(1800, lead), Some(Red))).loser.unwrap()
    }

    /// Blue is 4,100 ahead at 24:10, loses that by 25:50, and then the game.
    fn thrown(t: u32) -> i32 {
        let t = t as i32;
        match t {
            0..=1450 => 4100 * t / 1450,
            1451..=1460 => 4100,
            1461..=1550 => 4100 - 4400 * (t - 1460) / 90,
            _ => -300 - 1700 * (t - 1550) / 250,
        }
    }

    #[test]
    fn says_that_a_game_was_lost_from_ahead() {
        let s = story(&game(course(1800, thrown), Some(Red)));
        assert_eq!((s.length, s.lead.len(), s.lead[145]), (1800, 181, 4100));
        let best = Best {
            at: 1450,
            gold: 4100,
            wins_of_ten: Some(8),
        };
        let loser = Loser {
            side: Blue,
            best: Some(best),
        };
        assert_eq!(s.loser, Some(loser));
        assert_eq!(s.at_15, Some(2500));
        let swing = SwingStory {
            from: 1460,
            to: 1550,
            gained: Red,
            deaths: [0, 0],
            objectives: vec![],
            lead: [4100, -300],
            first_death: None,
        };
        assert_eq!((s.swings, s.biggest), (Some(vec![swing]), Some(0)));
    }

    #[test]
    fn says_that_the_loser_was_ahead_at_times() {
        let loser = lost_by_blue(|t| {
            let t = t as i32;
            if t <= 1050 {
                1200 * t / 1050
            } else {
                1200 - 3 * (t - 1050)
            }
        });
        let best = Best {
            at: 1050,
            gold: 1200,
            wins_of_ten: None,
        };
        assert_eq!((loser.side, loser.best), (Blue, Some(best)));
    }

    #[test]
    fn says_that_the_loser_was_never_ahead() {
        assert_eq!(lost_by_blue(|t| -(t as i32)).best, None);
        // 40 gold would read as "0 gold ahead".
        assert_eq!(lost_by_blue(|_| 40).best, None);
        assert_eq!(
            lost_by_blue(|t| if t < 600 { 1000 } else { -1000 }).best,
            None
        );
    }

    #[test]
    fn the_loser_counts_as_ahead_from_exactly_ten_minutes_and_50_gold() {
        let s = story(&game(
            course(1800, |t| if t == 600 { 50 } else { 0 }),
            Some(Red),
        ));
        assert_eq!(s.lead[60], 50);
        let best = s.loser.unwrap().best.unwrap();
        assert_eq!((best.at, best.gold), (600, 100));
    }

    #[test]
    fn the_loser_can_be_red_and_best_at_the_end() {
        let s = story(&game(course(1255, |t| -2 * t as i32), Some(Blue)));
        let best = Best {
            at: 1255,
            gold: 2500,
            wins_of_ten: None,
        };
        let loser = Loser {
            side: Red,
            best: Some(best),
        };
        assert_eq!(s.loser, Some(loser));
    }

    #[test]
    fn rounds_the_chance_to_games_of_ten() {
        let of_ten = [0.749, 0.75, 0.84, 0.86, 0.94, 0.95, 0.99].map(games_of_ten);
        assert_eq!(
            of_ten,
            [None, Some(8), Some(8), Some(9), Some(9), Some(10), Some(10)]
        );
    }

    fn died(t: u32, side: Side, who: u8) -> Death {
        Death {
            t,
            side,
            who: Some(who),
        }
    }

    fn took(t: u32, side: Side, what: Taken) -> Objective {
        Objective { t, side, what }
    }

    /// Red gains 3,000 gold from 20:00 to 21:00. Blue's Xin Zhao died 3 seconds before.
    fn swung() -> GameRecord {
        let mut c = course(1800, |t| -(t.saturating_sub(1200).min(60) as i32) * 50);
        c.deaths = vec![
            died(1196, Red, 6),
            died(1197, Blue, 1),
            died(1263, Red, 5),
            died(1264, Blue, 2),
        ];
        c.objectives = vec![
            took(1196, Red, Taken::Inhibitor),
            took(1200, Blue, Taken::Dragon),
            took(1210, Red, Taken::Tower),
            took(1220, Red, Taken::Tower),
            took(1250, Red, Taken::Baron),
            took(1264, Red, Taken::Inhibitor),
        ];
        game(c, Some(Red))
    }

    #[test]
    fn a_swing_has_what_happened_in_it() {
        let s = story(&swung());
        let [swing] = swings_of(&s) else {
            panic!("{:?}", s.swings);
        };
        assert_eq!((swing.from, swing.to, swing.gained), (1200, 1260, Red));
        assert_eq!((swing.deaths, swing.lead), ([1, 1], [0, -3000]));
        let count = |side, what, count| TakenCount { side, what, count };
        assert_eq!(
            swing.objectives,
            [
                count(Red, Taken::Baron, 1),
                count(Red, Taken::Tower, 2),
                count(Blue, Taken::Dragon, 1),
            ]
        );
        let first = FirstDeath {
            side: Blue,
            name: "Xin Zhao".into(),
        };
        assert_eq!(swing.first_death, Some(first));
    }

    #[test]
    fn nobody_is_named_when_the_first_death_is_unknown() {
        let mut no_player = swung();
        no_player.course.deaths[1].who = None;
        let mut no_champion = swung();
        no_champion.participants[1].champion = core_model::ChampionId("Newchamp".into());
        for g in [no_player, no_champion] {
            let s = story(&g);
            let swing = &swings_of(&s)[0];
            assert_eq!((swing.deaths, &swing.first_death), ([1, 1], &None));
        }
    }

    #[test]
    fn what_happens_between_touching_swings_counts_once() {
        // Blue gains until 21:00, and red takes it back at once.
        let mut c = course(1800, |t| {
            let up = t.saturating_sub(1200).min(60);
            let down = t.saturating_sub(1260).min(60);
            (up - down) as i32 * 50
        });
        c.deaths = vec![died(1258, Blue, 1), died(1260, Red, 5), died(1262, Blue, 2)];
        c.objectives = vec![took(1260, Blue, Taken::Baron)];
        let s = story(&game(c, None));
        let [first, second] = swings_of(&s) else {
            panic!("{:?}", s.swings);
        };
        assert_eq!((first.from, first.to, second.from), (1200, 1260, 1260));
        assert_eq!((first.deaths, second.deaths), ([1, 1], [1, 0]));
        assert_eq!(
            (first.objectives.len(), second.objectives.len()),
            (1, 0),
            "{s:?}"
        );
        let name = |swing: &SwingStory| swing.first_death.as_ref().unwrap().name.clone();
        assert_eq!(
            (name(first).as_str(), name(second).as_str()),
            ("Xin Zhao", "Ahri")
        );
    }

    #[test]
    fn a_swing_ends_no_later_than_the_game() {
        let lead = |t: u32| -(t.saturating_sub(1200) as i32) * 60;
        let s = story(&game(course(1255, lead), Some(Red)));
        let swing = swings_of(&s).last().unwrap();
        assert_eq!((swing.to, swing.lead[1]), (1255, -3300));
    }

    #[test]
    fn a_short_game_says_less() {
        let s = story(&game(course(840, |t| t as i32), Some(Red)));
        assert_eq!(s.at_15, None);
        assert!(s.loser.is_some());
        let s = story(&game(course(540, |t| t as i32), Some(Red)));
        assert_eq!((s.at_15, s.loser), (None, None));
    }

    #[test]
    fn a_game_of_exactly_15_minutes_says_who_led_then() {
        let s = story(&game(course(900, |t| t as i32), Some(Red)));
        assert_eq!(s.at_15, Some(900));
    }

    #[test]
    fn without_a_result_there_is_no_loser() {
        let s = story(&game(course(1800, thrown), None));
        assert_eq!((&s.loser, swings_of(&s).len()), (&None, 1));
    }

    #[test]
    fn without_gold_there_is_no_story() {
        let g = game(Course::default(), Some(Red));
        assert_eq!(game_story(&g, Some(&Weights::default()), &champs()), None);
    }
}
