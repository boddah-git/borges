use super::{Emitter, Requester, Scheduler};
use crate::model::{Event, Priority, ReactorId};

/// Registers the listeners that run in step with the simulation.
pub trait Reactors {
    /// The game state. Reactors read it, and resolvers change it.
    type Context;

    /// Where listeners put what they want to happen next.
    type Outbox: Emitter + Requester + Scheduler;

    /// Runs `reactor` for every event of type `E`. Lower priorities run first,
    /// and equal priorities run in registration order.
    fn react<E, F>(&mut self, priority: Priority, reactor: F) -> ReactorId
    where
        E: Event,
        F: FnMut(&E, &Self::Context, &mut Self::Outbox) + 'static;

    /// Returns `false` if there is no such reactor.
    fn remove(&mut self, reactor: ReactorId) -> bool;
}
