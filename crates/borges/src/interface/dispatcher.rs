use super::{Resolvers, Validators};
use crate::{error::DispatchError, model::Time};

/// Delivers queued events to reactors and requests to resolvers, first in,
/// first out.
pub trait Dispatcher: Resolvers + Validators {
    /// Runs until the queue is empty, including what is queued on the way.
    ///
    /// # Errors
    ///
    /// `ChainLimit` if a chain grows past its limits, or `Unresolved` if a
    /// request has no resolver.
    fn dispatch(&mut self, context: &mut Self::Context) -> Result<(), DispatchError>;

    /// Moves the clock to `time`, dispatching scheduled events as they come
    /// due. The clock never goes backwards.
    ///
    /// # Errors
    ///
    /// As [`Dispatcher::dispatch`].
    fn advance_to(&mut self, time: Time, context: &mut Self::Context) -> Result<(), DispatchError>;
}
