use crate::model::{Event, Time, TimerId};

/// Emits events at a later game time.
pub trait Scheduler {
    fn now(&self) -> Time;

    /// Schedules an event, which starts a new chain when it fires. A time that isn't in the future is due on the next
    /// advance. Events due at the same time keep their scheduling order.
    fn schedule_at<E: Event>(&mut self, at: Time, event: E) -> TimerId;

    /// Cancels a scheduled event. Returns `false` if it already fired or was
    /// canceled.
    fn cancel(&mut self, timer: TimerId) -> bool;
}
