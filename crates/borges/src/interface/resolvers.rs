use super::Reactors;
use crate::{error::RegisterError, model::Request};

/// Registers the functions that carry out requests. Only they can change the
/// context.
pub trait Resolvers: Reactors {
    /// Makes `resolver` the one that carries out requests of type `R`, once
    /// they pass validation.
    ///
    /// # Errors
    ///
    /// `AlreadyResolved` if `R` has a resolver.
    fn resolve<R, F>(&mut self, resolver: F) -> Result<(), RegisterError>
    where
        R: Request,
        F: FnMut(&R, &mut Self::Context, &mut Self::Outbox) + 'static;

    /// Returns `false` if `R` had no resolver.
    fn remove_resolver<R: Request>(&mut self) -> bool;
}
