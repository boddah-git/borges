/// Identifies one emitted event. Later events have greater ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecordId(pub(crate) u64);

/// Identifies a registered reactor. Ids grow in registration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReactorId(pub(crate) u64);

/// Identifies a scheduled event, so it can be canceled. Ids grow in
/// scheduling order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TimerId(pub(crate) u64);

impl RecordId {
    /// The number behind the id, to pass to other languages.
    #[must_use]
    pub fn get(self) -> u64 {
        self.0
    }
}

impl ReactorId {
    /// The number behind the id, to pass to other languages.
    #[must_use]
    pub fn get(self) -> u64 {
        self.0
    }

    /// An id that came back from another language.
    #[must_use]
    pub fn from_raw(id: u64) -> Self {
        Self(id)
    }
}

impl TimerId {
    /// The number behind the id, to pass to other languages.
    #[must_use]
    pub fn get(self) -> u64 {
        self.0
    }

    /// An id that came back from another language.
    #[must_use]
    pub fn from_raw(id: u64) -> Self {
        Self(id)
    }
}
