use super::{Emitter, Requester, Scheduler};
use crate::error::RegisterError;
use crate::model::{Event, Priority, ReactorId};

/// Registers the listeners that run in step with the simulation.
pub trait Reactors {
    /// The game state. Reactors read it, and resolvers change it.
    type Context;

    /// Where listeners put what they want to happen next.
    type Outbox: Emitter + Requester + Scheduler;

    /// Runs `reactor` for every event of type `E`. Lower priorities run first,
    /// and equal priorities run in registration order.
    ///
    /// # Errors
    ///
    /// `NameTaken` if another type already has this name.
    fn react<E, F>(&mut self, priority: Priority, reactor: F) -> Result<ReactorId, RegisterError>
    where
        E: Event,
        F: FnMut(&E, &Self::Context, &mut Self::Outbox) + 'static;

    /// Returns `false` if there is no such reactor.
    fn remove(&mut self, reactor: ReactorId) -> bool;
}
