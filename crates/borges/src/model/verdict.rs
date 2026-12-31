use std::sync::Arc;

use super::{Event, RecordId, Request};

/// Every validator accepted a request. Its resolver runs right after this is
/// recorded, with nothing in between. Reactors to this event run later.
#[derive(Debug)]
pub struct Validated<R> {
    pub request_id: RecordId,
    pub request: Arc<R>,
}

/// A validator refused a request, so it won't be resolved.
#[derive(Debug)]
pub struct Rejected<R> {
    pub request_id: RecordId,
    pub request: Arc<R>,
    pub rejection: Rejection,
}

impl<R: Request> Event for Validated<R> {
    const NAME: &'static str = "Validated";
    const OF: Option<&'static str> = Some(R::NAME);
}
impl<R: Request> Event for Rejected<R> {
    const NAME: &'static str = "Rejected";
    const OF: Option<&'static str> = Some(R::NAME);
}

/// Why a request was refused.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rejection {
    pub reason: Option<String>,
}

/// What a validator may return: a `bool`, or a `Result` whose error says why.
pub trait IntoVerdict {
    /// # Errors
    ///
    /// The [`Rejection`], if the request was refused.
    fn into_verdict(self) -> Result<(), Rejection>;
}

impl IntoVerdict for bool {
    fn into_verdict(self) -> Result<(), Rejection> {
        if self {
            Ok(())
        } else {
            Err(Rejection::default())
        }
    }
}

impl<E: ToString> IntoVerdict for Result<(), E> {
    fn into_verdict(self) -> Result<(), Rejection> {
        self.map_err(|error| Rejection {
            reason: Some(error.to_string()),
        })
    }
}
