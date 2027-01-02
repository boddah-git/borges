//! What bindings for other languages are built on.
//!
//! Payloads cross the boundary as MessagePack maps keyed by field name, so the
//! other side doesn't depend on the order of the fields.

pub mod abi;
mod msgpack;

pub use msgpack::{event, request};
