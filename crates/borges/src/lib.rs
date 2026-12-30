//! A deterministic reaction layer for games.

// Lets the derive, which names `::borges`, work inside this crate's own tests.
#[cfg(test)]
extern crate self as borges;

pub mod domain;
pub mod error;
pub mod interface;
pub mod model;
