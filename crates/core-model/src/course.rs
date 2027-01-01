//! How a game went after the draft: gold, deaths and objectives.

use crate::ids::Side;
use serde::{Deserialize, Serialize};

/// Seconds in one step of [`Course::earned`].
pub const COURSE_STEP_S: u32 = 10;

/// One game's course. Times are game time in seconds, without pauses.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Course {
    /// Seconds until the game was won.
    pub length: u32,
    /// What blue and red earned in each step, in tens of gold; the first entry is what they
    /// had at 0:00. Empty when the data has no gold.
    pub earned: Vec<[u16; 2]>,
    /// In time order, as are the objectives.
    pub deaths: Vec<Death>,
    pub objectives: Vec<Objective>,
}

impl Course {
    /// Blue's and red's gold at each step, from 0:00.
    pub fn gold(&self) -> Vec<[u32; 2]> {
        self.earned
            .iter()
            .scan([0, 0], |total: &mut [u32; 2], step| {
                for (sum, tens) in total.iter_mut().zip(step) {
                    *sum += u32::from(*tens) * 10;
                }
                Some(*total)
            })
            .collect()
    }
}

/// `side` died.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Death {
    pub t: u32,
    pub side: Side,
    /// Their place in [`GameRecord::participants`](crate::GameRecord::participants); `None`
    /// if they aren't there.
    pub who: Option<u8>,
}

/// `side` took it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Objective {
    pub t: u32,
    pub side: Side,
    pub what: Taken,
}

/// Something a side takes on the map, in the order a list shows them.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Taken {
    Baron,
    ElderDragon,
    Dragon,
    Atakhan,
    RiftHerald,
    Inhibitor,
    Tower,
}
