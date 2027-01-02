use crate::{
    error::RegisterError,
    model::{Event, Request},
};

/// Turns a value into bytes.
pub type Encode<T> = fn(&T) -> Result<Vec<u8>, String>;
/// Turns bytes back into a value.
pub type Decode<T> = fn(&[u8]) -> Result<T, String>;

/// Lets Rust types be read and written by code that only knows their names.
/// The bus doesn't care which format is used.
pub trait Codecs {
    /// # Errors
    ///
    /// `HasCodec` if it has one, or `NameTaken` if another type has the name.
    fn event_codec<E: Event>(
        &mut self,
        encode: Encode<E>,
        decode: Decode<E>,
    ) -> Result<(), RegisterError>;

    /// # Errors
    ///
    /// As [`Codecs::event_codec`].
    fn request_codec<R: Request>(
        &mut self,
        encode: Encode<R>,
        decode: Decode<R>,
    ) -> Result<(), RegisterError>;
}
