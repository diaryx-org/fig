//! The canonical form: a total, 1:1 text encoding of the AST.
//!
//! This is the AST's own oracle serialization, NOT the human-facing figl
//! authoring dialect — that is a separate, ergonomic surface over the same
//! AST, specified in `languages/figl/DESIGN.md`.
//!
//! It is a bijection with `NodeKind` plus the YAML reference layer, so any
//! document round-trips through it unchanged. Two roles:
//!   * default/debug representation (`printer::print`), available without any
//!     format-specific codec;
//!   * comparison oracle: serialize two documents to canonical text and compare.
//!
//! Unlike JSON, it can represent every AST variant (int/float distinction,
//! extended scalars, non-string keys, anchors/tags/aliases), so test fixtures
//! use `parse_abstract` as an AST-literal syntax.
//!
//! It is not a registry entry: `serialize::Target::Canonical` names it as an
//! output (`Target::named("canonical")`), and the CLI reads it as an input
//! with `parse`.

pub mod parser;
pub mod printer;

/// Parse canonical text into an owned AST.
pub use parser::parse_abstract;
/// Parse canonical text into a Document.
pub use parser::parse;
/// Print an AST as canonical text (trailing newline).
pub use printer::print;
/// Print a subtree (no trailing newline).
pub use printer::print_node;
