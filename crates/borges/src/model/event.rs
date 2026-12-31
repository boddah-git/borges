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
/// impl Event for DoorOpened {
///     const NAME: &'static str = "DoorOpened";
/// }
/// ```
pub trait Event: Any + Send + Sync {
    /// The stable name. The derive uses the type's name, unless told otherwise
    /// with `#[event(name = "...")]`.
    const NAME: &'static str;

    /// The request this event is about. Only verdicts have one.
    const OF: Option<&'static str> = None;
}
