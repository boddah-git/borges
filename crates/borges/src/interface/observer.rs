use crate::{error::ReadError, model::EventRecord};

/// Reads dispatched events at its own pace, possibly on another thread.
pub trait Observer: Send {
    /// Returns the unread events without blocking. The batch may be empty.
    ///
    /// # Errors
    ///
    /// `Gap` if events were dropped before being read. Reading again continues
    /// from the oldest one kept. `Closed` once nothing more can arrive.
    fn try_read(&mut self) -> Result<Vec<EventRecord>, ReadError>;
}
