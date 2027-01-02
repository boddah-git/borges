use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

use crate::{
    interface::{Emitter, Named, Requester, Scheduler},
    model::{
        Event, Payload, Record, RecordId, RecordName, Rejected, Rejection, Request, Time, TimerId,
        Validated, Value,
    },
};

/// Builds `Validated<R>`, or `Rejected<R>` when given a rejection.
pub(super) type Verdict = fn(RecordId, &Record, Option<&Rejection>) -> Option<Value>;

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Event,
    /// The builder is missing until a codec says what type the bytes are.
    Request(Option<Verdict>),
}

/// Emits a scheduled event.
type Fire<C> = Box<dyn FnOnce(&mut Outbox<C>)>;

pub(super) struct Pending {
    pub(super) record: Record,
    pub(super) kind: Kind,
}

pub(super) fn verdict<R: Request>(
    request_id: RecordId,
    record: &Record,
    rejection: Option<&Rejection>,
) -> Option<Value> {
    let request = record.shared::<R>()?;
    Some(match rejection {
        None => Arc::new(Validated {
            request_id,
            request,
        }),
        Some(rejection) => Arc::new(Rejected {
            request_id,
            request,
            rejection: rejection.clone(),
        }),
    })
}

/// The queue and the clock. Reactors and resolvers get it to say what happens
/// next.
pub struct Outbox<C> {
    pub(super) queue: VecDeque<Pending>,
    /// The record being delivered, which causes whatever is queued meanwhile.
    pub(super) current: Option<Record>,
    pub(super) now: Time,
    pub(super) timers: BTreeMap<(Time, TimerId), Fire<C>>,
    /// Scheduled for a time that wasn't in the future: due on the next advance.
    pub(super) overdue: BTreeMap<TimerId, Fire<C>>,
    next_record: u64,
    next_timer: u64,
}

impl<C: 'static> Outbox<C> {
    pub(super) fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            current: None,
            now: Time::ZERO,
            timers: BTreeMap::new(),
            overdue: BTreeMap::new(),
            next_record: 0,
            next_timer: 0,
        }
    }

    pub(super) fn push(&mut self, name: RecordName, payload: Payload, kind: Kind) -> RecordId {
        let id = RecordId(self.next_record);
        self.next_record += 1;
        let record = match &self.current {
            Some(cause) => cause.child(id, name, self.now, payload),
            None => Record::new_root(id, name, self.now, payload),
        };
        self.queue.push_back(Pending { record, kind });
        id
    }
}

impl<C: 'static> Outbox<C> {
    fn schedule(&mut self, at: Time, fire: Fire<C>) -> TimerId {
        let id = TimerId(self.next_timer);
        self.next_timer += 1;
        if at > self.now {
            self.timers.insert((at, id), fire);
        } else {
            self.overdue.insert(id, fire);
        }
        id
    }
}

impl<C: 'static> Emitter for Outbox<C> {
    fn emit<E: Event>(&mut self, event: E) -> RecordId {
        self.push(RecordName::event::<E>(), Payload::value(event), Kind::Event)
    }
}

impl<C: 'static> Requester for Outbox<C> {
    fn request<R: Request>(&mut self, request: R) -> RecordId {
        let kind = Kind::Request(Some(verdict::<R>));
        self.push(RecordName::request::<R>(), Payload::value(request), kind)
    }
}

impl<C: 'static> Named for Outbox<C> {
    fn emit_named(&mut self, name: &str, bytes: &[u8]) -> RecordId {
        self.push(RecordName::parse(name), Payload::bytes(bytes), Kind::Event)
    }

    fn request_named(&mut self, name: &str, bytes: &[u8]) -> RecordId {
        let kind = Kind::Request(None);
        self.push(RecordName::parse(name), Payload::bytes(bytes), kind)
    }

    fn schedule_named_at(&mut self, at: Time, name: &str, bytes: &[u8]) -> TimerId {
        let (name, payload) = (RecordName::parse(name), Payload::bytes(bytes));
        self.schedule(
            at,
            Box::new(move |outbox| {
                outbox.push(name, payload, Kind::Event);
            }),
        )
    }
}

impl<C: 'static> Scheduler for Outbox<C> {
    fn now(&self) -> Time {
        self.now
    }

    fn schedule_at<E: Event>(&mut self, at: Time, event: E) -> TimerId {
        self.schedule(
            at,
            Box::new(move |outbox| {
                outbox.emit(event);
            }),
        )
    }

    fn cancel(&mut self, timer: TimerId) -> bool {
        if self.overdue.remove(&timer).is_some() {
            return true;
        }
        let key = self.timers.keys().find(|(_, id)| *id == timer).copied();
        key.is_some_and(|key| self.timers.remove(&key).is_some())
    }
}
