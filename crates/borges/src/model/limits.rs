/// How far one chain may grow before dispatch gives up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainLimits {
    /// The most causes that may separate a record from its root.
    pub max_depth: u32,
    /// The most records one chain may contain, root included.
    pub max_records: u32,
}

impl Default for ChainLimits {
    fn default() -> Self {
        Self {
            max_depth: 64,
            max_records: 256,
        }
    }
}

/// Which of the [`ChainLimits`] was exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Depth,
    Records,
}
