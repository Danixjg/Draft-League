//! The game clock, as far as it can be trusted.

/// Largest step forward the clock takes on the word of one envelope.
const MAX_CLOCK_JUMP_S: f64 = 300.0;

/// The game clock in seconds, without pauses.
///
/// GRID sometimes sends a wild value (seen: 1619 s, then 35,302,736 s, then 1623 s, in
/// an envelope stamped a year later), so a big jump forward needs a second envelope.
#[derive(Default)]
pub(crate) struct Clock {
    now: f64,
    /// A jump not confirmed yet, and the envelope it came in.
    jump: Option<(f64, u64)>,
}

impl Clock {
    pub(crate) fn set(&mut self, seconds: f64, envelope: u64) {
        if seconds > self.now + MAX_CLOCK_JUMP_S {
            let confirmed = self.jump.is_some_and(|(to, sent)| {
                sent != envelope && (seconds - to).abs() <= MAX_CLOCK_JUMP_S
            });
            if !confirmed {
                if self.jump.is_none_or(|(_, sent)| sent != envelope) {
                    self.jump = Some((seconds, envelope));
                }
                return;
            }
        }
        self.jump = None;
        self.now = seconds;
    }

    /// Whole seconds; 0 before the game starts.
    pub(crate) fn seconds(&self) -> u32 {
        self.now.max(0.0) as u32
    }
}
