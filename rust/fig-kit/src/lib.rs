//! What fig's languages share — the node table, the AST, `Document`, the
//! `Language` trait and the shared rules — and fig's error type ([`Error`],
//! [`Result`], [`err!`]). fig's core (`fig-core`, which re-exports this crate
//! as `fig_core::kit`) and each language crate (`fig-json`, …) build on it;
//! it depends on nothing.
//!
//! The check a parse's table passes (`ast/check.rs`) is proved with
//! [Verus](https://github.com/verus-lang/verus), `cargo xtask proofs`; all of
//! that is behind `verus_keep_ghost`, a cfg only Verus sets.

#![cfg_attr(verus_keep_ghost, feature(proc_macro_hygiene, cfg_eval))]

#[cfg(verus_keep_ghost)]
#[allow(unused_imports)]
use vstd::prelude::*;

pub mod error;

pub use error::{Error, Result};

pub mod span;
pub mod token;
pub mod table;
pub mod document;
pub mod row_writer;
pub mod child_index;
pub mod flat_map;
pub mod convert;
pub mod manifest;
pub mod language;
pub mod literal;
pub mod lines;
pub mod parse_diagnostic;
pub mod xml;
pub mod unicode;
pub mod json_string;
pub mod ascii;
pub mod scanner;
pub mod writer;
pub mod grammar;
pub mod datetime;
pub mod width;
pub mod number;
pub mod yaml_schema;
pub mod describe_json;
pub mod ast;

/// Slices of equal length with equal elements, by the element type's own
/// equality.
pub fn eql<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    a == b
}

/// True when byte slice `s` exactly equals one of `options`. The shared
/// form of the keyword-set matching the format parsers do (null/bool
/// spellings, the `inf`/`nan` floats, etc.).
pub fn eql_any(s: &[u8], options: &[&[u8]]) -> bool {
    options.iter().any(|o| *o == s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn util_eql() {
        assert!(eql(b"hello, world!", b"hello, world!"));
    }

    #[test]
    fn util_eql_any() {
        assert!(eql_any(b"yes", &[b"y", b"yes", b"true"]));
        assert!(!eql_any(b"maybe", &[b"y", b"yes", b"true"]));
    }
}
