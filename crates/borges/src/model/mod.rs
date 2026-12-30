//! The data the library passes around. None of it has behavior of its own.

// The bus, which creates most of these, doesn't exist yet.
#![allow(dead_code)]

mod event;
mod id;
mod time;

#[cfg(feature = "macros")]
pub use borges_macros::Event;
pub use event::{Event, EventRecord};
pub use id::{EventId, ReactorId, TimerId};
pub use time::{Priority, Time};
