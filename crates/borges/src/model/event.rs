use std::any::Any;

/// A fact that already happened. Any number of reactors can listen to it.
///
/// Derive it with `#[derive(Event)]` (the `macros` feature, on by default), or
/// implement it:
///
/// ```
/// use borges::model::Event;
///
/// struct DoorOpened;
/// impl Event for DoorOpened {}
/// ```
pub trait Event: Any + Send + Sync {}
