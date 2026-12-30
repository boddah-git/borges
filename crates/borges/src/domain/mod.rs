//! The implementations of the [interfaces](crate::interface).

mod bus;
mod outbox;

pub use bus::Bus;
pub use outbox::Outbox;
