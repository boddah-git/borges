use super::Reactors;
use crate::{error::DispatchError, model::Time};

/// Delivers queued events to reactors, first in, first out.
pub trait Dispatcher: Reactors {
    /// Runs until the queue is empty, including events emitted on the way.
    ///
    /// # Errors
    ///
    /// `ChainLimit` if a chain of reactions grows too long.
    fn dispatch(&mut self, context: &mut Self::Context) -> Result<(), DispatchError>;

    /// Moves the clock to `time`, dispatching scheduled events as they come
    /// due. The clock never goes backwards.
    ///
    /// # Errors
    ///
    /// As [`Dispatcher::dispatch`].
    fn advance_to(&mut self, time: Time, context: &mut Self::Context) -> Result<(), DispatchError>;
}
