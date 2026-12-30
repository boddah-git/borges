use super::Observer;

/// Something that can be observed.
pub trait Observable {
    type Observer: Observer;

    /// An observer of the records dispatched from now on.
    fn observe(&self) -> Self::Observer;
}
