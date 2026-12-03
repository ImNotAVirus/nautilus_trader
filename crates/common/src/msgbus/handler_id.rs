use std::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    rc::Rc,
};

use ustr::Ustr;

/// Callback identity, whose lifetime is bounded by the handler and its subscriptions.
#[derive(Clone, Debug)]
pub enum HandlerId {
    Named(Ustr),
    Transient(Rc<str>),
}

impl HandlerId {
    #[must_use]
    pub fn transient(name: impl AsRef<str>) -> Self {
        Self::Transient(Rc::from(name.as_ref()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Named(name) => name.as_str(),
            Self::Transient(name) => name,
        }
    }
}

impl From<Ustr> for HandlerId {
    fn from(name: Ustr) -> Self {
        Self::Named(name)
    }
}

impl fmt::Display for HandlerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(f)
    }
}

impl PartialEq for HandlerId {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for HandlerId {}

impl Ord for HandlerId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl PartialOrd for HandlerId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for HandlerId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}
