use std::any::Any;
use std::sync::Arc;

use super::{RecordId, Time};

/// An emitted event or a request, and where it came from. Cloning is cheap: clones share
/// the payload.
#[derive(Debug, Clone)]
pub struct Record {
    id: RecordId,
    cause: Option<RecordId>,
    root: RecordId,
    depth: u32,
    time: Time,
    payload: Arc<dyn Any + Send + Sync>,
}

impl Record {
    /// A record nothing else caused. It starts a new chain.
    pub(crate) fn new_root<T: Any + Send + Sync>(id: RecordId, time: Time, payload: T) -> Self {
        Self {
            id,
            cause: None,
            root: id,
            depth: 0,
            time,
            payload: Arc::new(payload),
        }
    }

    /// A record caused by this one, in the same chain.
    pub(crate) fn child<T: Any + Send + Sync>(&self, id: RecordId, time: Time, payload: T) -> Self {
        Self {
            id,
            cause: Some(self.id),
            root: self.root,
            depth: self.depth.saturating_add(1),
            time,
            payload: Arc::new(payload),
        }
    }

    /// The payload itself, shared, if it is a `T`.
    pub(crate) fn shared<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        Arc::clone(&self.payload).downcast().ok()
    }

    pub fn id(&self) -> RecordId {
        self.id
    }

    /// The record that directly caused this one.
    pub fn cause(&self) -> Option<RecordId> {
        self.cause
    }

    /// The first record of the chain. A root is its own root.
    pub fn root(&self) -> RecordId {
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

    pub fn is<T: Any>(&self) -> bool {
        self.payload.is::<T>()
    }

    /// The payload, if it is a `T`.
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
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
        let root = Record::new_root(RecordId(0), Time::ZERO, Hit(5));
        let child = root.child(RecordId(1), Time(3), Died);
        let grandchild = child.child(RecordId(2), Time(3), Died);

        assert_eq!(
            (root.cause(), root.root(), root.depth()),
            (None, root.id(), 0)
        );
        assert_eq!(grandchild.cause(), Some(child.id()));
        assert_eq!((grandchild.root(), grandchild.depth()), (root.id(), 2));
    }

    #[test]
    fn payloads_are_told_apart_by_type() {
        let record = Record::new_root(RecordId(0), Time::ZERO, Hit(5));

        assert!(record.is::<Hit>());
        assert_eq!(record.downcast_ref::<Hit>().map(|hit| hit.0), Some(5));
        assert!(record.downcast_ref::<Died>().is_none());
    }
}
