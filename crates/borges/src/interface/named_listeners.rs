use super::Reactors;
use crate::{
    error::RegisterError,
    model::{IntoVerdict, Priority, ReactorId, Record},
};

/// Listens by name, receiving the encoded payload. Named and typed listeners
/// hear the same records and share one running order.
pub trait NamedListeners: Reactors {
    /// `name` may be a verdict, such as `Rejected<CastSpell>`, whose bytes are
    /// the request's.
    fn react_named<F>(&mut self, name: &str, priority: Priority, reactor: F) -> ReactorId
    where
        F: FnMut(&Record, &[u8], &Self::Context, &mut Self::Outbox) + 'static;

    fn validate_named<V, F>(&mut self, name: &str, priority: Priority, validator: F) -> ReactorId
    where
        V: IntoVerdict,
        F: FnMut(&Record, &[u8], &Self::Context) -> V + 'static;

    /// # Errors
    ///
    /// `AlreadyResolved` if the request has a resolver.
    fn resolve_named<F>(&mut self, name: &str, resolver: F) -> Result<(), RegisterError>
    where
        F: FnMut(&Record, &[u8], &mut Self::Context, &mut Self::Outbox) + 'static;
}
