use super::{Emitter, Scheduler};
use crate::model::{Event, Priority, ReactorId};

/// Registers the listeners that run in step with the simulation.
pub trait Reactors {
    /// The game state reactors may change. It is lent to them during dispatch.
    type Context;

    /// Where reactors put what they want to happen next.
    type Outbox: Emitter + Scheduler;

    /// Runs `reactor` for every event of type `E`. Lower priorities run first,
    /// and equal priorities run in registration order.
    fn react<E, F>(&mut self, priority: Priority, reactor: F) -> ReactorId
    where
        E: Event,
        F: FnMut(&E, &mut Self::Context, &mut Self::Outbox) + 'static;

    /// Returns `false` if there is no such reactor.
    fn remove(&mut self, reactor: ReactorId) -> bool;
}
