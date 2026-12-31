use std::{cell::RefCell, rc::Rc};

use super::Bus;
use crate::error::RegisterError;

/// A value whose methods listen to a bus. `#[listener]` implements it.
pub trait Listener<C>: Sized {
    /// Registers every marked method. They all share this one value, which is
    /// returned so its state can be read.
    ///
    /// # Errors
    ///
    /// `AlreadyResolved` if a request it resolves already has a resolver, or
    /// `NameTaken` if one of its types shares a name with another.
    fn register(self, bus: &mut Bus<C>) -> Result<Rc<RefCell<Self>>, RegisterError>;
}

impl<C: 'static> Bus<C> {
    /// Registers a [`Listener`].
    ///
    /// # Errors
    ///
    /// As [`Listener::register`].
    pub fn add<L: Listener<C>>(&mut self, listener: L) -> Result<Rc<RefCell<L>>, RegisterError> {
        listener.register(self)
    }
}
