use std::{
    any::Any,
    collections::{BTreeMap, VecDeque},
};

use super::Bus;
use crate::{
    error::DispatchError,
    interface::{Emitter, Requester, Scheduler},
    model::{Event, Record, RecordId, RecordName, Request, Time, TimerId},
};

/// Delivers one queued record. It remembers the record's type.
type Deliver<C> = fn(&mut Bus<C>, &Record, &mut C) -> Result<(), DispatchError>;

/// Emits a scheduled event.
type Fire<C> = Box<dyn FnOnce(&mut Outbox<C>)>;

pub(super) struct Pending<C> {
    pub(super) record: Record,
    pub(super) deliver: Deliver<C>,
}

/// The queue and the clock. Reactors and resolvers get it to say what happens
/// next.
pub struct Outbox<C> {
    pub(super) queue: VecDeque<Pending<C>>,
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

    pub(super) fn push<T: Any + Send + Sync>(
        &mut self,
        name: RecordName,
        payload: T,
        deliver: Deliver<C>,
    ) -> RecordId {
        let id = RecordId(self.next_record);
        self.next_record += 1;
        let record = match &self.current {
            Some(cause) => cause.child(id, name, self.now, payload),
            None => Record::new_root(id, name, self.now, payload),
        };
        self.queue.push_back(Pending { record, deliver });
        id
    }
}

impl<C: 'static> Emitter for Outbox<C> {
    fn emit<E: Event>(&mut self, event: E) -> RecordId {
        self.push(RecordName::event::<E>(), event, Bus::deliver_event)
    }
}

impl<C: 'static> Requester for Outbox<C> {
    fn request<R: Request>(&mut self, request: R) -> RecordId {
        self.push(
            RecordName::request::<R>(),
            request,
            Bus::deliver_request::<R>,
        )
    }
}

impl<C: 'static> Scheduler for Outbox<C> {
    fn now(&self) -> Time {
        self.now
    }

    fn schedule_at<E: Event>(&mut self, at: Time, event: E) -> TimerId {
        let id = TimerId(self.next_timer);
        self.next_timer += 1;
        let fire: Fire<C> = Box::new(move |outbox| {
            outbox.emit(event);
        });
        if at > self.now {
            self.timers.insert((at, id), fire);
        } else {
            self.overdue.insert(id, fire);
        }
        id
    }

    fn cancel(&mut self, timer: TimerId) -> bool {
        if self.overdue.remove(&timer).is_some() {
            return true;
        }
        let key = self.timers.keys().find(|(_, id)| *id == timer).copied();
        key.is_some_and(|key| self.timers.remove(&key).is_some())
    }
}
