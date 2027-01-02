use borges::{
    domain::Bus,
    error::RegisterError,
    interface::Codecs,
    model::{Event, Request},
};
use serde::{Serialize, de::DeserializeOwned};

fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    rmp_serde::to_vec_named(value).map_err(|error| error.to_string())
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    rmp_serde::from_slice(bytes).map_err(|error| error.to_string())
}

/// Lets other languages send and read a Rust event.
///
/// # Errors
///
/// As [`Codecs::event_codec`].
pub fn event<E, C>(bus: &mut Bus<C>) -> Result<(), RegisterError>
where
    E: Event + Serialize + DeserializeOwned,
    C: 'static,
{
    bus.event_codec::<E>(encode, decode)
}

/// Lets other languages send and read a Rust request.
///
/// # Errors
///
/// As [`Codecs::event_codec`].
pub fn request<R, C>(bus: &mut Bus<C>) -> Result<(), RegisterError>
where
    R: Request + Serialize + DeserializeOwned,
    C: 'static,
{
    bus.request_codec::<R>(encode, decode)
}
