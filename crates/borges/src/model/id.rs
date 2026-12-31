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
