use std::{any::TypeId, mem, sync::Arc};

use rustc_hash::FxHashMap;

use super::{
    BusObserver, Outbox,
    history::History,
    outbox::{Kind, Verdict, verdict},
};
use crate::{
    error::{DispatchError, RegisterError},
    interface::{
        Codecs, Decode, Dispatcher, Emitter, Encode, Named, NamedListeners, Observable, Reactors,
        Requester, Resolvers, Scheduler, Validators,
    },
    model::{
        ChainLimits, Event, IntoVerdict, Limit, Payload, Priority, ReactorId, Record, RecordId,
        RecordName, Rejection, Request, Time, TimerId, Value,
    },
};

type Reaction<C> = Box<dyn FnMut(&Record, &C, &mut Outbox<C>)>;
type Check<C> = Box<dyn FnMut(&Record, &C) -> Result<(), Rejection>>;
type Resolution<C> = Box<dyn FnMut(&Record, &mut C, &mut Outbox<C>)>;

/// What a listener reads from a record.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Value,
    Bytes,
}

struct Listener<F> {
    key: (Priority, ReactorId),
    form: Form,
    run: F,
}

/// Listeners of one kind, by record name, each list kept in running order.
type Listeners<F> = FxHashMap<RecordName, Vec<Listener<F>>>;

type Encoder = Box<dyn Fn(&Record) -> Option<Result<Vec<u8>, String>>>;
type Decoder = Box<dyn Fn(&[u8]) -> Result<Value, String>>;

struct Codec {
    /// Set for requests.
    verdict: Option<Verdict>,
    encode: Encoder,
    decode: Decoder,
}

/// Which forms the listeners of a name need.
#[derive(Default, Clone, Copy)]
struct Needs {
    value: bool,
    bytes: bool,
}

impl Needs {
    fn add(&mut self, form: Form) {
        match form {
            Form::Value => self.value = true,
            Form::Bytes => self.bytes = true,
        }
    }

    fn of<F>(listeners: &Listeners<F>, name: RecordName) -> Self {
        let mut needs = Self::default();
        for listener in listeners.get(&name).into_iter().flatten() {
            needs.add(listener.form);
        }
        needs
    }

    fn and(self, other: Self) -> Self {
        Self {
            value: self.value || other.value,
            bytes: self.bytes || other.bytes,
        }
    }
}

/// How many records observers can fall behind by, unless changed.
const HISTORY_CAPACITY: usize = 4096;

/// The single-threaded event bus. `C` is the game state.
pub struct Bus<C> {
    outbox: Outbox<C>,
    reactors: Listeners<Reaction<C>>,
    validators: Listeners<Check<C>>,
    /// The type each name belongs to. The first to use a name keeps it.
    names: FxHashMap<RecordName, TypeId>,
    resolvers: FxHashMap<RecordName, (Form, Resolution<C>)>,
    codecs: FxHashMap<RecordName, Codec>,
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
            codecs: FxHashMap::default(),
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

    /// Converts the payload into whatever forms are needed and missing.
    fn prepare(&self, record: &mut Record, needs: Needs) -> Result<(), DispatchError> {
        let name = record.name();
        let decode = needs.value && record.payload().value.is_none();
        let encode = needs.bytes && record.payload().bytes.is_none();
        if !decode && !encode {
            return Ok(());
        }
        let codec = self
            .codecs
            .get(&name)
            .ok_or(DispatchError::NoCodec { name })?;
        let failed = |message| DispatchError::Codec { name, message };

        if decode {
            let bytes = record.bytes().ok_or(DispatchError::NoCodec { name })?;
            let value = (codec.decode)(bytes).map_err(failed)?;
            record.payload_mut().value = Some(value);
        }
        if encode {
            let bytes = (codec.encode)(record)
                .ok_or(DispatchError::NoCodec { name })?
                .map_err(failed)?;
            record.payload_mut().bytes = Some(bytes.into());
        }
        Ok(())
    }

    /// Records the delivery, and makes the record the cause of what follows.
    fn publish(&mut self, record: &Record) {
        self.history.push(record);
        self.outbox.current = Some(record.clone());
    }

    /// Observers get bytes for any type that has a codec.
    fn observers_need(&self, name: RecordName) -> Needs {
        Needs {
            value: false,
            bytes: self.history.observed() && self.codecs.contains_key(&name),
        }
    }

    fn deliver_event(&mut self, mut record: Record, context: &mut C) -> Result<(), DispatchError> {
        let name = record.name();
        let needs = Needs::of(&self.reactors, name).and(self.observers_need(name));
        self.prepare(&mut record, needs)?;
        self.publish(&record);
        if let Some(reactors) = self.reactors.get_mut(&name) {
            for reactor in reactors {
                (reactor.run)(&record, context, &mut self.outbox);
            }
        }
        Ok(())
    }

    fn deliver_request(
        &mut self,
        mut record: Record,
        verdict: Option<Verdict>,
        context: &mut C,
    ) -> Result<(), DispatchError> {
        let name = record.name();
        let Some((form, _)) = self.resolvers.get(&name) else {
            return Err(DispatchError::Unresolved { request: name.kind });
        };
        let verdict = verdict.or_else(|| self.codecs.get(&name)?.verdict);
        let named = |kind| RecordName {
            kind,
            of: Some(name.kind),
        };
        let (validated, rejected) = (named("Validated"), named("Rejected"));
        let outcomes =
            Needs::of(&self.reactors, validated).and(Needs::of(&self.reactors, rejected));

        let mut needs = Needs::of(&self.validators, name)
            .and(outcomes)
            .and(self.observers_need(name));
        needs.add(*form);
        self.prepare(&mut record, needs)?;
        self.publish(&record);

        let outcome = self
            .validators
            .get_mut(&name)
            .into_iter()
            .flatten()
            .try_for_each(|validator| (validator.run)(&record, context));
        let rejection = outcome.err();
        let kind = if rejection.is_some() {
            rejected
        } else {
            validated
        };
        // Queued before anything the resolver does.
        let payload = Payload {
            value: verdict.and_then(|build| build(record.id(), &record, rejection.as_ref())),
            bytes: record.payload().bytes.clone(),
            rejection: rejection.clone().map(Arc::new),
        };
        self.outbox.push(kind, payload, Kind::Event);

        if rejection.is_none()
            && let Some((_, resolve)) = self.resolvers.get_mut(&name)
        {
            resolve(&record, context, &mut self.outbox);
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

    fn listen<F>(
        listeners: &mut Listeners<F>,
        name: RecordName,
        key: (Priority, ReactorId),
        form: Form,
        run: F,
    ) {
        let list = listeners.entry(name).or_default();
        let position = list.partition_point(|other| other.key < key);
        list.insert(position, Listener { key, form, run });
    }

    fn discard<F>(listeners: &mut Listeners<F>, reactor: ReactorId) -> bool {
        listeners.values_mut().any(|list| {
            let before = list.len();
            list.retain(|listener| listener.key.1 != reactor);
            list.len() < before
        })
    }

    fn settle(
        &mut self,
        name: RecordName,
        form: Form,
        resolver: Resolution<C>,
    ) -> Result<(), RegisterError> {
        if self.resolvers.contains_key(&name) {
            return Err(RegisterError::AlreadyResolved { request: name.kind });
        }
        self.resolvers.insert(name, (form, resolver));
        Ok(())
    }

    fn add_codec<T: Send + Sync + 'static>(
        &mut self,
        name: RecordName,
        verdict: Option<Verdict>,
        encode: Encode<T>,
        decode: Decode<T>,
    ) -> Result<(), RegisterError> {
        self.claim_for::<T>(name)?;
        if self.codecs.contains_key(&name) {
            return Err(RegisterError::HasCodec { name: name.kind });
        }
        let codec = Codec {
            verdict,
            encode: Box::new(move |record| record.downcast_ref::<T>().map(encode)),
            decode: Box::new(move |bytes| decode(bytes).map(|value| Arc::new(value) as Value)),
        };
        self.codecs.insert(name, codec);
        Ok(())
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
        let run: Reaction<C> = Box::new(move |record, context, outbox| {
            if let Some(event) = record.downcast_ref::<E>() {
                reactor(event, context, outbox);
            }
        });
        Self::listen(&mut self.reactors, name, (priority, id), Form::Value, run);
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
        let run: Check<C> = Box::new(move |record, context| {
            record
                .downcast_ref::<R>()
                .map_or(Ok(()), |request| validator(request, context).into_verdict())
        });
        Self::listen(&mut self.validators, name, (priority, id), Form::Value, run);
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
        let run: Resolution<C> = Box::new(move |record, context, outbox| {
            if let Some(request) = record.downcast_ref::<R>() {
                resolver(request, context, outbox);
            }
        });
        self.settle(kind, Form::Value, run)
    }

    fn remove_resolver<R: Request>(&mut self) -> bool {
        let name = RecordName::request::<R>();
        self.names.get(&name) == Some(&TypeId::of::<R>()) && self.resolvers.remove(&name).is_some()
    }
}

impl<C: 'static> Named for Bus<C> {
    fn emit_named(&mut self, name: &str, bytes: &[u8]) -> RecordId {
        self.outbox.emit_named(name, bytes)
    }

    fn request_named(&mut self, name: &str, bytes: &[u8]) -> RecordId {
        self.outbox.request_named(name, bytes)
    }

    fn schedule_named_at(&mut self, at: Time, name: &str, bytes: &[u8]) -> TimerId {
        self.outbox.schedule_named_at(at, name, bytes)
    }
}

impl<C: 'static> NamedListeners for Bus<C> {
    fn react_named<F>(&mut self, name: &str, priority: Priority, mut reactor: F) -> ReactorId
    where
        F: FnMut(&Record, &[u8], &C, &mut Outbox<C>) + 'static,
    {
        let id = self.next_reactor_id();
        let run: Reaction<C> = Box::new(move |record, context, outbox| {
            if let Some(bytes) = record.bytes() {
                reactor(record, bytes, context, outbox);
            }
        });
        let name = RecordName::parse(name);
        Self::listen(&mut self.reactors, name, (priority, id), Form::Bytes, run);
        id
    }

    fn validate_named<V, F>(
        &mut self,
        name: &str,
        priority: Priority,
        mut validator: F,
    ) -> ReactorId
    where
        V: IntoVerdict,
        F: FnMut(&Record, &[u8], &C) -> V + 'static,
    {
        let id = self.next_reactor_id();
        let run: Check<C> = Box::new(move |record, context| {
            record.bytes().map_or(Ok(()), |bytes| {
                validator(record, bytes, context).into_verdict()
            })
        });
        let name = RecordName::parse(name);
        Self::listen(&mut self.validators, name, (priority, id), Form::Bytes, run);
        id
    }

    fn resolve_named<F>(&mut self, name: &str, mut resolver: F) -> Result<(), RegisterError>
    where
        F: FnMut(&Record, &[u8], &mut C, &mut Outbox<C>) + 'static,
    {
        let run: Resolution<C> = Box::new(move |record, context, outbox| {
            if let Some(bytes) = record.bytes() {
                resolver(record, bytes, context, outbox);
            }
        });
        self.settle(RecordName::parse(name), Form::Bytes, run)
    }
}

impl<C: 'static> Codecs for Bus<C> {
    fn event_codec<E: Event>(
        &mut self,
        encode: Encode<E>,
        decode: Decode<E>,
    ) -> Result<(), RegisterError> {
        self.add_codec(RecordName::event::<E>(), None, encode, decode)
    }

    fn request_codec<R: Request>(
        &mut self,
        encode: Encode<R>,
        decode: Decode<R>,
    ) -> Result<(), RegisterError> {
        let name = RecordName::request::<R>();
        self.add_codec(name, Some(verdict::<R>), encode, decode)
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
            if let Some(kind) = pending.record.value_type()
                && !self.claim(name, kind)
            {
                return Err(DispatchError::NameTaken { name });
            }
            let result = match pending.kind {
                Kind::Event => self.deliver_event(pending.record, context),
                Kind::Request(verdict) => self.deliver_request(pending.record, verdict, context),
            };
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
