use std::any::Any;

/// Something asked for but not done yet. Exactly one resolver carries it out.
///
/// Derive it with `#[derive(Request)]` (the `macros` feature, on by default),
/// or implement it:
///
/// ```
/// use borges::model::Request;
///
/// struct OpenDoor;
/// impl Request for OpenDoor {}
/// ```
pub trait Request: Any + Send + Sync {}
