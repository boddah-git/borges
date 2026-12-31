use std::fmt::{Display, Formatter, Result};

use super::{Event, Request};

/// What a record is, in a form that stays the same across builds and can cross
/// into other languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RecordName {
    /// The name of the event or request.
    pub kind: &'static str,
    /// The request a verdict is about, such as `CastSpell` in
    /// `Validated<CastSpell>`.
    pub of: Option<&'static str>,
}

impl RecordName {
    pub(crate) fn event<E: Event>() -> Self {
        Self {
            kind: E::NAME,
            of: E::OF,
        }
    }

    pub(crate) fn request<R: Request>() -> Self {
        Self {
            kind: R::NAME,
            of: None,
        }
    }
}

impl Display for RecordName {
    fn fmt(&self, f: &mut Formatter) -> Result {
        f.write_str(self.kind)?;
        match self.of {
            Some(of) => write!(f, "<{of}>"),
            None => Ok(()),
        }
    }
}
