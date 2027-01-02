use std::{
    fmt::{Display, Formatter, Result},
    sync::{Mutex, OnceLock, PoisonError},
};

use rustc_hash::FxHashSet;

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

/// Keeps one copy of each name received at run time, for as long as the program
/// runs. Names are meant to be a fixed set, not built from data.
fn intern(name: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<FxHashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = names.get(name) {
        return known;
    }
    let kept: &'static str = Box::leak(name.into());
    names.insert(kept);
    kept
}

impl RecordName {
    /// Reads a name such as `Damaged` or `Rejected<CastSpell>`.
    #[must_use]
    pub fn parse(name: &str) -> Self {
        match name.strip_suffix('>').and_then(|rest| rest.split_once('<')) {
            Some((kind, of)) => Self {
                kind: intern(kind),
                of: Some(intern(of)),
            },
            None => Self {
                kind: intern(name),
                of: None,
            },
        }
    }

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
