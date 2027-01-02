//! The data the library passes around. None of it has behavior of its own.

mod event;
mod id;
mod limits;
mod name;
mod record;
mod request;
mod time;
mod verdict;

#[cfg(feature = "macros")]
pub use borges_macros::{Event, Request};
pub use event::Event;
pub use id::{ReactorId, RecordId, TimerId};
pub use limits::{ChainLimits, Limit};
pub use name::RecordName;
pub use record::Record;
pub(crate) use record::{Payload, Value};
pub use request::Request;
pub use time::{Priority, Time};
pub use verdict::{IntoVerdict, Rejected, Rejection, Validated};
