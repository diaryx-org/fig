//! fig's errors. An error is a name, and the names are part of fig's
//! contract: the C ABI maps them to statuses (`rust/fig-core/src/api.rs`),
//! and tests expect them by name. `err!(CannotDeleteSection)` is the error of
//! that name. A module documents the names it returns where it returns them.

use core::fmt;

#[cfg(verus_keep_ghost)]
#[allow(unused_imports)]
use vstd::prelude::*;

#[cfg_attr(verus_keep_ghost, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error(pub &'static str);

impl Error {
    /// The error's name.
    pub const fn name(self) -> &'static str {
        self.0
    }

    pub fn is(self, name: &str) -> bool {
        self.0 == name
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "error.{}", self.0)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = core::result::Result<T, Error>;

/// `err!(Name)` is the error named `Name`.
#[macro_export]
macro_rules! err {
    ($name:ident) => {
        $crate::error::Error(stringify!($name))
    };
}
