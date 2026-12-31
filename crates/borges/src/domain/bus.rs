use std::{any::TypeId, mem};

use rustc_hash::FxHashMap;

use super::{BusObserver, Outbox, history::History};
use crate::{
    error::{DispatchError, RegisterError},
    interface::{
        Dispatcher, Emitter, Observable, Reactors, Requester, Resolvers, Scheduler, Validators,
    },
    model::{
        ChainLimits, Event, IntoVerdict, Limit, Priority, ReactorId, Record, RecordId, RecordName,
        Rejected, Rejection, Request, Time, TimerId, Validated,
    },
};

type Reaction<C> = Box<dyn FnMut(&Record, &C, &mut Outbox<C>)>;
type Check<C> = Box<dyn FnMut(&Record, &C) -> Result<(), Rejection>>;
type Resolution<C> = Box<dyn FnMut(&Record, &mut C, &mut Outbox<C>)>;

/// Listeners of one kind, by record name, each list kept in running order.
type Listeners<F> = FxHashMap<RecordName, Vec<((Priority, ReactorId), F)>>;

/// How many records observers can fall behind by, unless changed.
const HISTORY_CAPACITY: usize = 4096;

/// The single-threaded event bus. `C` is the game state.
pub struct Bus<C> {
    outbox: Outbox<C>,
    reactors: Listeners<Reaction<C>>,
    validators: Listeners<Check<C>>,
    /// The type each name belongs to. The first to use a name keeps it.
    names: FxHashMap<RecordName, TypeId>,
    resolvers: FxHashMap<RecordName, Resolution<C>>,
    limits: ChainLimits,
    history: History,
    /// Records delivered so far in each unfinished chain.
    chains: FxHashMap<RecordId, u32>,
    next_reactor: u64,
}

impl<C: 'static> Default for Bus<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: 'static> Bus<C> {
    pub fn new() -> Self {
        Self::with_limits(ChainLimits::default())
    }

    pub fn with_limits(limits: ChainLimits) -> Self {
        Self {
            outbox: Outbox::new(),
            reactors: FxHashMap::default(),
            validators: FxHashMap::default(),
            names: FxHashMap::default(),
            resolvers: FxHashMap::default(),
            limits,
            history: History::new(HISTORY_CAPACITY),
            chains: FxHashMap::default(),
            next_reactor: 0,
        }
    }

    /// Sets how many records are kept for observers that haven't read them.
    #[must_use]
    pub fn with_history_capacity(mut self, capacity: usize) -> Self {
        self.history.set_capacity(capacity);
        self
    }

    pub(super) fn deliver_event(
        &mut self,
        record: &Record,
        context: &mut C,
    ) -> Result<(), DispatchError> {
        if let Some(reactors) = self.reactors.get_mut(&record.name()) {
            for (_, react) in reactors {
                react(record, context, &mut self.outbox);
            }
        }
        Ok(())
    }

    pub(super) fn deliver_request<R: Request>(
        &mut self,
        record: &Record,
        context: &mut C,
    ) -> Result<(), DispatchError> {
        let kind = record.name();
        let (Some(resolve), Some(request)) = (self.resolvers.get_mut(&kind), record.shared::<R>())
        else {
            return Err(DispatchError::Unresolved {
                request: std::any::type_name::<R>(),
            });
        };

        let verdict = self
            .validators
            .get_mut(&kind)
            .into_iter()
            .flatten()
            .try_for_each(|(_, check)| check(record, context));

        match verdict {
            Ok(()) => {
                // Queued before anything the resolver does.
                self.outbox.emit(Validated {
                    request_id: record.id(),
                    request,
                });
                resolve(record, context, &mut self.outbox);
            }
            Err(rejection) => {
                self.outbox.emit(Rejected {
                    request_id: record.id(),
                    request,
                    rejection,
                });
            }
        }
        Ok(())
    }

    /// Gives `name` to the type, unless a different one has it.
    fn claim(&mut self, name: RecordName, kind: TypeId) -> bool {
        *self.names.entry(name).or_insert(kind) == kind
    }

    /// As [`Bus::claim`], for a listener being registered.
    fn claim_for<T: 'static>(&mut self, name: RecordName) -> Result<(), RegisterError> {
        if self.claim(name, TypeId::of::<T>()) {
            Ok(())
        } else {
            Err(RegisterError::NameTaken { name })
        }
    }

    /// Counts a record against its chain. A chain over its limits is dropped.
    fn check_limits(&mut self, record: &Record) -> Result<(), DispatchError> {
        let root = record.root();
        let records = self.chains.entry(root).or_default();
        *records = records.saturating_add(1);

        let limit = if record.depth() > self.limits.max_depth {
            Limit::Depth
        } else if *records > self.limits.max_records {
            Limit::Records
        } else {
            return Ok(());
        };
        self.outbox
            .queue
            .retain(|pending| pending.record.root() != root);
        Err(DispatchError::ChainLimit { root, limit })
    }

    fn next_reactor_id(&mut self) -> ReactorId {
        let id = ReactorId(self.next_reactor);
        self.next_reactor += 1;
        id
    }

    fn insert<F>(list: &mut Vec<((Priority, ReactorId), F)>, key: (Priority, ReactorId), f: F) {
        let position = list.partition_point(|(other, _)| *other < key);
        list.insert(position, (key, f));
    }

    fn discard<F>(listeners: &mut Listeners<F>, reactor: ReactorId) -> bool {
        listeners.values_mut().any(|list| {
            let before = list.len();
            list.retain(|((_, id), _)| *id != reactor);
            list.len() < before
        })
    }
}

impl<C: 'static> Emitter for Bus<C> {
    fn emit<E: Event>(&mut self, event: E) -> RecordId {
        self.outbox.emit(event)
    }
}

impl<C: 'static> Requester for Bus<C> {
    fn request<R: Request>(&mut self, request: R) -> RecordId {
        self.outbox.request(request)
    }
}

impl<C: 'static> Scheduler for Bus<C> {
    fn now(&self) -> Time {
        self.outbox.now()
    }

    fn schedule_at<E: Event>(&mut self, at: Time, event: E) -> TimerId {
        self.outbox.schedule_at(at, event)
    }

    fn cancel(&mut self, timer: TimerId) -> bool {
        self.outbox.cancel(timer)
    }
}

impl<C: 'static> Reactors for Bus<C> {
    type Context = C;
    type Outbox = Outbox<C>;

    fn react<E, F>(
        &mut self,
        priority: Priority,
        mut reactor: F,
    ) -> Result<ReactorId, RegisterError>
    where
        E: Event,
        F: FnMut(&E, &C, &mut Outbox<C>) + 'static,
    {
        let name = RecordName::event::<E>();
        self.claim_for::<E>(name)?;
        let id = self.next_reactor_id();
        let react: Reaction<C> = Box::new(move |record, context, outbox| {
            if let Some(event) = record.downcast_ref::<E>() {
                reactor(event, context, outbox);
            }
        });
        let list = self.reactors.entry(name).or_default();
        Self::insert(list, (priority, id), react);
        Ok(id)
    }

    fn remove(&mut self, reactor: ReactorId) -> bool {
        Self::discard(&mut self.reactors, reactor) || Self::discard(&mut self.validators, reactor)
    }
}

impl<C: 'static> Validators for Bus<C> {
    fn validate<R, V, F>(
        &mut self,
        priority: Priority,
        mut validator: F,
    ) -> Result<ReactorId, RegisterError>
    where
        R: Request,
        V: IntoVerdict,
        F: FnMut(&R, &C) -> V + 'static,
    {
        let name = RecordName::request::<R>();
        self.claim_for::<R>(name)?;
        let id = self.next_reactor_id();
        let check: Check<C> = Box::new(move |record, context| {
            record
                .downcast_ref::<R>()
                .map_or(Ok(()), |request| validator(request, context).into_verdict())
        });
        let list = self.validators.entry(name).or_default();
        Self::insert(list, (priority, id), check);
        Ok(id)
    }
}

impl<C: 'static> Resolvers for Bus<C> {
    fn resolve<R, F>(&mut self, mut resolver: F) -> Result<(), RegisterError>
    where
        R: Request,
        F: FnMut(&R, &mut C, &mut Outbox<C>) + 'static,
    {
        let kind = RecordName::request::<R>();
        self.claim_for::<R>(kind)?;
        if self.resolvers.contains_key(&kind) {
            return Err(RegisterError::AlreadyResolved {
                request: std::any::type_name::<R>(),
            });
        }
        self.resolvers.insert(
            kind,
            Box::new(move |record, context, outbox| {
                if let Some(request) = record.downcast_ref::<R>() {
                    resolver(request, context, outbox);
                }
            }),
        );
        Ok(())
    }

    fn remove_resolver<R: Request>(&mut self) -> bool {
        let name = RecordName::request::<R>();
        self.names.get(&name) == Some(&TypeId::of::<R>()) && self.resolvers.remove(&name).is_some()
    }
}

impl<C: 'static> Observable for Bus<C> {
    type Observer = BusObserver;

    fn observe(&self) -> BusObserver {
        self.history.observer()
    }
}

impl<C: 'static> Dispatcher for Bus<C> {
    fn dispatch(&mut self, context: &mut C) -> Result<(), DispatchError> {
        while let Some(pending) = self.outbox.queue.pop_front() {
            self.check_limits(&pending.record)?;
            let name = pending.record.name();
            if !self.claim(name, pending.record.payload_type()) {
                return Err(DispatchError::NameTaken { name });
            }
            self.history.push(&pending.record);
            self.outbox.current = Some(pending.record.clone());
            let result = (pending.deliver)(self, &pending.record, context);
            self.outbox.current = None;
            result?;
        }
        self.chains.clear();
        Ok(())
    }

    fn advance_to(&mut self, time: Time, context: &mut C) -> Result<(), DispatchError> {
        self.dispatch(context)?;

        // Taken up front, so ones scheduled from here on wait for the next call.
        for fire in mem::take(&mut self.outbox.overdue).into_values() {
            fire(&mut self.outbox);
        }
        self.dispatch(context)?;

        while let Some(timer) = self.outbox.timers.first_entry() {
            let (at, _) = *timer.key();
            if at > time {
                break;
            }
            let fire = timer.remove();
            self.outbox.now = at;
            fire(&mut self.outbox);
            self.dispatch(context)?;
        }
        self.outbox.now = self.outbox.now.max(time);
        Ok(())
    }
}
