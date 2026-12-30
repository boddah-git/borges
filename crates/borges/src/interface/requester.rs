use crate::model::{RecordId, Request};

/// Asks for something to be done.
pub trait Requester {
    /// Queues a request behind whatever is already waiting. It isn't resolved
    /// yet.
    fn request<R: Request>(&mut self, request: R) -> RecordId;
}
