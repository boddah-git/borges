/// Game time in ticks. The game decides how long a tick is.
///
/// It is an integer so that adding steps never drifts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Time(pub u64);

impl Time {
    pub const ZERO: Self = Self(0);

    /// The time `ticks` after this one, stopping at the maximum.
    #[must_use]
    pub fn after(self, ticks: u64) -> Self {
        Self(self.0.saturating_add(ticks))
    }
}

/// When a reactor runs relative to others: lower values go first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Priority(pub i32);
