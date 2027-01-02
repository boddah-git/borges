use thiserror::Error;

use crate::model::{Limit, RecordId, RecordName};

#[derive(Debug, Error)]
pub enum DispatchError {
    #[error("{name} has to be converted, and has no codec for it")]
    NoCodec { name: RecordName },
    #[error("could not convert {name}: {message}")]
    Codec { name: RecordName, message: String },
    #[error("two types are both named {name}")]
    NameTaken { name: RecordName },
    #[error("the chain started by {root:?} exceeded its {limit:?} limit")]
    ChainLimit { root: RecordId, limit: Limit },
    #[error("nothing resolves the request {request}")]
    Unresolved { request: &'static str },
}

#[derive(Debug, Error)]
pub enum RegisterError {
    #[error("{name} already has a codec")]
    HasCodec { name: &'static str },
    #[error("another type is already named {name}")]
    NameTaken { name: RecordName },
    #[error("the request {request} already has a resolver")]
    AlreadyResolved { request: &'static str },
}

#[derive(Debug, Error)]
pub enum ReadError {
    #[error("the observer fell behind and missed {missed} event(s)")]
    Gap { missed: u64 },
    #[error("the bus is gone and everything has been read")]
    Closed,
}
