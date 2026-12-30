use std::any::Any;
use std::sync::Arc;

use super::{EventId, Time};

/// Something that can be emitted. Derive it for your own types with
/// `#[derive(Event)]` (the `macros` feature, on by default), or implement it:
///
/// ```
/// use borges::model::Event;
///
/// struct DoorOpened;
/// impl Event for DoorOpened {}
/// ```
pub trait Event: Any + Send + Sync {}

/// An emitted event and where it came from. Cloning is cheap: clones share
/// the payload.
#[derive(Debug, Clone)]
pub struct EventRecord {
    id: EventId,
    cause: Option<EventId>,
    root: EventId,
    depth: u32,
    time: Time,
    payload: Arc<dyn Any + Send + Sync>,
}

impl EventRecord {
    /// An event nothing else caused. It starts a new chain.
    pub(crate) fn root_event<E: Event>(id: EventId, time: Time, event: E) -> Self {
        Self {
            id,
            cause: None,
            root: id,
            depth: 0,
            time,
            payload: Arc::new(event),
        }
    }

    /// An event caused by this one, in the same chain.
    pub(crate) fn child<E: Event>(&self, id: EventId, time: Time, event: E) -> Self {
        Self {
            id,
            cause: Some(self.id),
            root: self.root,
            depth: self.depth.saturating_add(1),
            time,
            payload: Arc::new(event),
        }
    }

    pub fn id(&self) -> EventId {
        self.id
    }

    /// The event that directly caused this one.
    pub fn cause(&self) -> Option<EventId> {
        self.cause
    }

    /// The first event of the chain. A root event is its own root.
    pub fn root(&self) -> EventId {
        self.root
    }

    /// How many causes separate this event from its root.
    pub fn depth(&self) -> u32 {
        self.depth
    }

    /// The game time at which it was emitted.
    pub fn time(&self) -> Time {
        self.time
    }

    pub fn is<E: Event>(&self) -> bool {
        self.payload.is::<E>()
    }

    /// The payload, if it is an `E`.
    pub fn downcast_ref<E: Event>(&self) -> Option<&E> {
        self.payload.downcast_ref()
    }
}

#[cfg(all(test, feature = "macros"))]
mod tests {
    use super::*;
    use crate::model::Event; // brings in the derive too

    #[derive(Event)]
    struct Hit(u32);

    #[derive(Event)]
    struct Died;

    #[test]
    fn children_stay_in_their_parents_chain() {
        let root = EventRecord::root_event(EventId(0), Time::ZERO, Hit(5));
        let child = root.child(EventId(1), Time(3), Died);
        let grandchild = child.child(EventId(2), Time(3), Died);

        assert_eq!(
            (root.cause(), root.root(), root.depth()),
            (None, root.id(), 0)
        );
        assert_eq!(grandchild.cause(), Some(child.id()));
        assert_eq!((grandchild.root(), grandchild.depth()), (root.id(), 2));
    }

    #[test]
    fn payloads_are_told_apart_by_type() {
        let record = EventRecord::root_event(EventId(0), Time::ZERO, Hit(5));

        assert!(record.is::<Hit>());
        assert_eq!(record.downcast_ref::<Hit>().map(|hit| hit.0), Some(5));
        assert!(record.downcast_ref::<Died>().is_none());
    }
}
