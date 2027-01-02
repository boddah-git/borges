use crate::model::RecordId;

/// Emits and requests by name, with an encoded payload. This is how types that
/// Rust doesn't know travel.
pub trait Named {
    fn emit_named(&mut self, name: &str, bytes: &[u8]) -> RecordId;

    fn request_named(&mut self, name: &str, bytes: &[u8]) -> RecordId;
}
