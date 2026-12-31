use super::Reactors;
use crate::error::RegisterError;
use crate::model::{IntoVerdict, Priority, ReactorId, Request};

/// Registers the checks a request must pass before it is resolved.
pub trait Validators: Reactors {
    /// Checks every request of type `R`, in the same order as reactors. The
    /// first refusal wins, and later validators don't run.
    ///
    /// The bus then records [`Validated`](crate::model::Validated) or
    /// [`Rejected`](crate::model::Rejected), once per request.
    ///
    /// Remove a validator with [`Reactors::remove`].
    ///
    /// # Errors
    ///
    /// `NameTaken` if another type already has this name.
    fn validate<R, V, F>(
        &mut self,
        priority: Priority,
        validator: F,
    ) -> Result<ReactorId, RegisterError>
    where
        R: Request,
        V: IntoVerdict,
        F: FnMut(&R, &Self::Context) -> V + 'static;
}
