//! The data the library passes around. None of it has behavior of its own.

// The bus, which creates most of these, doesn't exist yet.
#![allow(dead_code)]

mod event;
mod id;
mod limits;
mod record;
mod request;
mod time;
mod verdict;

#[cfg(feature = "macros")]
pub use borges_macros::{Event, Request};
pub use event::Event;
pub use id::{ReactorId, RecordId, TimerId};
pub use limits::{ChainLimits, Limit};
pub use record::Record;
pub use request::Request;
pub use time::{Priority, Time};
pub use verdict::{IntoVerdict, Rejected, Rejection, Validated};
