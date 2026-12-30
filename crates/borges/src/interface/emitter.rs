use crate::model::{Event, EventId};

/// Accepts events. Both the bus and a reactor's outbox are emitters.
pub trait Emitter {
    /// Queues an event behind the ones already waiting. No reactor runs yet.
    fn emit<E: Event>(&mut self, event: E) -> EventId;
}
