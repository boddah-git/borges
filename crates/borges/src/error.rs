use thiserror::Error;

use crate::model::EventId;

#[derive(Debug, Error)]
pub enum DispatchError {
    #[error("the chain started by event {root:?} exceeded its limit")]
    ChainLimit { root: EventId },
}

#[derive(Debug, Error)]
pub enum ReadError {
    #[error("the observer fell behind and missed {missed} event(s)")]
    Gap { missed: u64 },
    #[error("the bus is gone and everything has been read")]
    Closed,
}
