use crate::{error::ReadError, model::Record};

/// Reads dispatched events and requests at its own pace, possibly on another thread.
pub trait Observer: Send {
    /// Returns the unread records without blocking. The batch may be empty.
    ///
    /// # Errors
    ///
    /// `Gap` if records were dropped before being read. Reading again continues
    /// from the oldest one kept. `Closed` once nothing more can arrive.
    fn try_read(&mut self) -> Result<Vec<Record>, ReadError>;
}
