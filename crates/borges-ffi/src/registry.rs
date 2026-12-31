use borges::{
    domain::Bus,
    interface::{Emitter, Requester},
    model::{Event, Record, RecordId, RecordName, Rejected, Request, Validated},
};
use rustc_hash::FxHashMap;
use serde::{Serialize, de::DeserializeOwned};

use crate::CodecError;

type Incoming<C> = fn(&mut Bus<C>, &[u8]) -> Result<RecordId, CodecError>;
type Outgoing = fn(&Record) -> Result<Vec<u8>, CodecError>;

/// The payload of `Validated<R>` and `Rejected<R>`.
#[derive(Serialize)]
struct Verdict<'a, R> {
    request_id: u64,
    request: &'a R,
    /// Only set when a rejection gave one.
    reason: Option<&'a str>,
}

/// The events and requests other languages can send and read.
pub struct Registry<C> {
    /// How to decode and queue what comes in.
    incoming: FxHashMap<&'static str, Incoming<C>>,
    /// How to encode what goes out.
    outgoing: FxHashMap<RecordName, Outgoing>,
}

impl<C: 'static> Default for Registry<C> {
    fn default() -> Self {
        Self {
            incoming: FxHashMap::default(),
            outgoing: FxHashMap::default(),
        }
    }
}

impl<C: 'static> Registry<C> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// # Errors
    ///
    /// `NameTaken` if something is already registered under the event's name.
    pub fn event<E>(&mut self) -> Result<(), CodecError>
    where
        E: Event + Serialize + DeserializeOwned,
    {
        self.claim(E::NAME, |bus, bytes| {
            Ok(bus.emit(rmp_serde::from_slice::<E>(bytes)?))
        })?;
        let name = RecordName {
            kind: E::NAME,
            of: E::OF,
        };
        self.outgoing
            .insert(name, |record| encode(payload::<E>(record)?));
        Ok(())
    }

    /// Registers a request, along with its two verdicts.
    ///
    /// # Errors
    ///
    /// `NameTaken` if something is already registered under the request's name.
    pub fn request<R>(&mut self) -> Result<(), CodecError>
    where
        R: Request + Serialize + DeserializeOwned,
    {
        self.claim(R::NAME, |bus, bytes| {
            Ok(bus.request(rmp_serde::from_slice::<R>(bytes)?))
        })?;
        let name = |kind, of| RecordName { kind, of };
        self.outgoing
            .insert(name(R::NAME, None), |record| encode(payload::<R>(record)?));
        self.outgoing
            .insert(name(Validated::<R>::NAME, Some(R::NAME)), |record| {
                let verdict = payload::<Validated<R>>(record)?;
                encode(&Verdict {
                    request_id: verdict.request_id.get(),
                    request: &*verdict.request,
                    reason: None,
                })
            });
        self.outgoing
            .insert(name(Rejected::<R>::NAME, Some(R::NAME)), |record| {
                let verdict = payload::<Rejected<R>>(record)?;
                encode(&Verdict {
                    request_id: verdict.request_id.get(),
                    request: &*verdict.request,
                    reason: verdict.rejection.reason.as_deref(),
                })
            });
        Ok(())
    }

    /// Decodes the event or request called `name` and queues it on the bus.
    ///
    /// # Errors
    ///
    /// `UnknownName` if nothing has that name, or `Decode` if the bytes don't
    /// fit its type. Nothing is queued in either case.
    pub fn send(&self, bus: &mut Bus<C>, name: &str, bytes: &[u8]) -> Result<RecordId, CodecError> {
        let send = self
            .incoming
            .get(name)
            .ok_or_else(|| CodecError::UnknownName { name: name.into() })?;
        send(bus, bytes)
    }

    /// The payload of a record, ready to hand across the boundary.
    ///
    /// # Errors
    ///
    /// `UnknownRecord` if its type isn't registered, or `Encode`.
    pub fn encode(&self, record: &Record) -> Result<Vec<u8>, CodecError> {
        let name = record.name();
        let encode = self
            .outgoing
            .get(&name)
            .ok_or(CodecError::UnknownRecord { name })?;
        encode(record)
    }

    fn claim(&mut self, name: &'static str, send: Incoming<C>) -> Result<(), CodecError> {
        if self.incoming.contains_key(name) {
            return Err(CodecError::NameTaken { name });
        }
        self.incoming.insert(name, send);
        Ok(())
    }
}

/// Another type can share a registered name, so this can fail.
fn payload<T: 'static>(record: &Record) -> Result<&T, CodecError> {
    record.downcast_ref().ok_or(CodecError::UnknownRecord {
        name: record.name(),
    })
}

fn encode<T: Serialize>(payload: &T) -> Result<Vec<u8>, CodecError> {
    Ok(rmp_serde::to_vec_named(payload)?)
}
