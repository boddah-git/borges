use std::any::{Any, TypeId};
use std::sync::Arc;

use super::{RecordId, RecordName, Rejection, Time};

/// An emitted event or a request, and where it came from. Cloning is cheap: clones share
/// the payload.
#[derive(Debug, Clone)]
pub struct Record {
    id: RecordId,
    name: RecordName,
    cause: Option<RecordId>,
    root: RecordId,
    depth: u32,
    time: Time,
    payload: Payload,
}

pub(crate) type Value = Arc<dyn Any + Send + Sync>;

/// A Rust value, its encoded form, or both.
#[derive(Debug, Clone, Default)]
pub(crate) struct Payload {
    pub(crate) value: Option<Value>,
    pub(crate) bytes: Option<Arc<[u8]>>,
    /// Why the request was refused, on a `Rejected` record.
    pub(crate) rejection: Option<Arc<Rejection>>,
}

impl Payload {
    pub(crate) fn value<T: Any + Send + Sync>(value: T) -> Self {
        Self {
            value: Some(Arc::new(value)),
            ..Self::default()
        }
    }

    pub(crate) fn bytes(bytes: &[u8]) -> Self {
        Self {
            bytes: Some(bytes.into()),
            ..Self::default()
        }
    }
}

impl Record {
    /// A record nothing else caused. It starts a new chain.
    pub(crate) fn new_root(id: RecordId, name: RecordName, time: Time, payload: Payload) -> Self {
        Self {
            id,
            name,
            cause: None,
            root: id,
            depth: 0,
            time,
            payload,
        }
    }

    /// A record caused by this one, in the same chain.
    pub(crate) fn child(
        &self,
        id: RecordId,
        name: RecordName,
        time: Time,
        payload: Payload,
    ) -> Self {
        Self {
            id,
            name,
            cause: Some(self.id),
            root: self.root,
            depth: self.depth.saturating_add(1),
            time,
            payload,
        }
    }

    pub(crate) fn payload(&self) -> &Payload {
        &self.payload
    }

    pub(crate) fn payload_mut(&mut self) -> &mut Payload {
        &mut self.payload
    }

    /// The Rust type of the value, if there is one.
    pub(crate) fn value_type(&self) -> Option<TypeId> {
        self.payload.value.as_ref().map(|value| (**value).type_id())
    }

    /// The value itself, shared, if it is a `T`.
    pub(crate) fn shared<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        self.payload.value.clone()?.downcast().ok()
    }

    /// The encoded payload, if it came from another language or one needed it.
    pub fn bytes(&self) -> Option<&[u8]> {
        self.payload.bytes.as_deref()
    }

    /// Why the request was refused, if this is a `Rejected` record.
    pub fn rejection(&self) -> Option<&Rejection> {
        self.payload.rejection.as_deref()
    }

    pub fn id(&self) -> RecordId {
        self.id
    }

    pub fn name(&self) -> RecordName {
        self.name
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
        self.downcast_ref::<T>().is_some()
    }

    /// The payload, if it is a `T`.
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.payload.value.as_ref()?.downcast_ref()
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
        let root = Record::new_root(
            RecordId(0),
            RecordName::event::<Hit>(),
            Time::ZERO,
            Payload::value(Hit(5)),
        );
        let child = root.child(
            RecordId(1),
            RecordName::event::<Died>(),
            Time(3),
            Payload::value(Died),
        );
        let grandchild = child.child(
            RecordId(2),
            RecordName::event::<Died>(),
            Time(3),
            Payload::value(Died),
        );

        assert_eq!(
            (root.cause(), root.root(), root.depth()),
            (None, root.id(), 0)
        );
        assert_eq!(grandchild.cause(), Some(child.id()));
        assert_eq!((grandchild.root(), grandchild.depth()), (root.id(), 2));
    }

    #[test]
    fn payloads_are_told_apart_by_type() {
        let record = Record::new_root(
            RecordId(0),
            RecordName::event::<Hit>(),
            Time::ZERO,
            Payload::value(Hit(5)),
        );

        assert!(record.is::<Hit>());
        assert_eq!(record.downcast_ref::<Hit>().map(|hit| hit.0), Some(5));
        assert!(record.downcast_ref::<Died>().is_none());
    }
}
