//! The part of `abi-check` that holds the lists and numbers written by hand
//! on more than one side of the C ABI to each other, read from source:
//!   * fig.h's `FigStatus`, `FigNodeKind`, `FigWarningCode` and
//!     `FigWarningCause` against the Rust enum behind each and the TypeScript
//!     object of it, by name and value, and its `FIG_CAP_*` bits against the
//!     constants fig-core, fig-capi and fig-lang-export each state;
//!   * a printer's refusal codes: fig-core's `PRINT_REFUSALS`, whose order
//!     they are, against fig-capi's and fig-lang-export's matches and the
//!     TypeScript `Refusal`;
//!   * `FIG_XML_ERR_*` against the names fig-kit-capi numbers;
//!   * `FIG_KIT_ANSWER_ROOM` against fig-kit's and the JavaScript kit's;
//!   * the sizes of a table's lists on wasm32, which the TypeScript binding
//!     copies by, against those fig-lang-export asserts of its structs.
//!
//! Names are compared without their case and underscores, since each language
//! spells them its own way (`KeyValue`, `KEYVALUE`).

use std::path::Path;

use crate::abi::{Fail, enumerators, read};
use crate::semver::macro_int;

/// Names, each with its value.
type Members = Vec<(String, i64)>;

/// Where one side of a list is stated, and what it states.
type Side = (String, Members);

pub(crate) fn check(root: &Path, header: &str, fail: &mut Fail) -> crate::Result {
    // The enums: fig.h's name and its members' prefix, then the Rust and the
    // TypeScript. The Rust declarations start a line, which a mention of one
    // in a module's documentation does not.
    for (c, prefix, rust, rust_decl, ts, ts_decl) in [
        ("FigStatus", "FIG_STATUS_", "rust/fig-abi/src/lib.rs", "\npub enum FigStatus", "bindings/typescript/src/ffi.ts", "Status"),
        ("FigNodeKind", "FIG_NODE_", "rust/fig-core/src/api.rs", "\npub enum FigNodeKind", TS_TYPES, "NodeKind"),
        ("FigWarningCode", "FIG_WARNING_", "rust/fig-core/src/diagnostics.rs", "\npub enum Code", TS_TYPES, "WarningCode"),
        ("FigWarningCause", "FIG_WARNING_CAUSE_", "rust/fig-core/src/diagnostics.rs", "\npub enum Cause", TS_TYPES, "WarningCause"),
    ] {
        let want = (format!("fig.h's {c}"), members(header, &format!("typedef enum {c}"), prefix)?);
        let ts_text = read(root, ts)?;
        for side in [
            (format!("{rust}'s `{}`", rust_decl.trim_start()), members(&read(root, rust)?, rust_decl, "")?),
            (format!("{ts}'s `{ts_decl}`"), members(&ts_text, &format!("export const {ts_decl} = {{"), "")?),
        ] {
            compare(fail, &want, &side);
        }
    }

    // The capability bits.
    let want = ("fig.h's FIG_CAP_*".to_string(), shifts(header, "FIG_CAP_", "1u <<")?);
    for file in ["rust/fig-core/src/api.rs", "rust/fig-capi/src/language.rs", "rust/fig-lang-export/src/c.rs"] {
        let side = (format!("{file}'s CAP_*"), shifts(&read(root, file)?, "const CAP_", "1 <<")?);
        compare(fail, &want, &side);
    }

    // A printer's refusals.
    let core = numbered(&between(root, "rust/fig-core/src/registry.rs", "const PRINT_REFUSALS: [Error; 9] = [", "];")?, &["err!(", ")"]);
    let want = ("fig-core's PRINT_REFUSALS".to_string(), core);
    let capi = arms(&between(root, "rust/fig-capi/src/language.rs", "\nfn refusal(", "\n}")?, |code, name| {
        Some((name.strip_prefix("err!(")?.strip_suffix(')')?.to_string(), code.parse().ok()?))
    });
    let export = arms(&between(root, "rust/fig-lang-export/src/lang.rs", "\nfn refusal_code(", "\n}")?, |name, code| {
        Some((name.strip_prefix('"')?.strip_suffix('"')?.to_string(), code.parse().ok()?))
    });
    let ts = members(&read(root, "bindings/typescript/src/wire.ts")?, "export const Refusal = {", "")?;
    for side in [
        ("fig-capi's `refusal`".to_string(), capi),
        ("fig-lang-export's `refusal_code`".to_string(), export),
        ("the TypeScript `Refusal`".to_string(), ts),
    ] {
        compare(fail, &want, &side);
    }

    // The XML tokenizer's errors.
    let macros = header
        .lines()
        .filter_map(|l| l.strip_prefix("#define FIG_XML_ERR_")?.split_whitespace().next())
        .filter_map(|n| Some((squash(n), macro_int(header, &format!("FIG_XML_ERR_{n}"))?.into())))
        .collect();
    let names = numbered(&between(root, "rust/fig-kit-capi/src/lib.rs", "const NAMES: [&str; 8] = [", "];")?, &["\"", "\""]);
    compare(fail, &("fig.h's FIG_XML_ERR_*".to_string(), macros), &("fig-kit-capi's `xml_error_code`".to_string(), names));

    // Numbers.
    let room = macro_int(header, "FIG_KIT_ANSWER_ROOM").ok_or("fig.h has no FIG_KIT_ANSWER_ROOM macro")?.to_string();
    let sizes = between(root, "rust/fig-lang-export/src/wasm.rs", "let want = [", "];")?;
    let view = between(root, "rust/fig-lang-export/src/wasm.rs", "size_of::<FigTableView>() == ", ",")?;
    for (what, want, file, start) in [
        ("FIG_KIT_ANSWER_ROOM", &room, "rust/fig-kit/src/number.rs", "pub const ANSWER_ROOM: usize = "),
        ("FIG_KIT_ANSWER_ROOM", &room, "bindings/typescript/kit/rules.js", "const ANSWER_ROOM = "),
        ("the table lists' sizes", &sizes, "bindings/typescript/src/native.ts", "const LIST_SIZES: readonly number[] = ["),
        ("FigTableView's size", &view, "bindings/typescript/src/native.ts", "const VIEW_SIZE = "),
    ] {
        let end = if start.ends_with('[') { "];" } else { ";" };
        let got = between(root, file, start, end)?;
        if got != *want {
            fail.line(format!("{what} drift: it is {want}, but {file} states {got}"));
        }
    }
    Ok(())
}

const TS_TYPES: &str = "bindings/typescript/src/types.ts";

fn squash(name: &str) -> String {
    name.chars().filter(|c| *c != '_').map(|c| c.to_ascii_lowercase()).collect()
}

/// The members of an enum, less `prefix`: a value where one is written, else
/// one past the previous, from 0.
fn members(text: &str, decl: &str, prefix: &str) -> crate::Result<Members> {
    let mut next = 0;
    enumerators(text, decl)?
        .into_iter()
        .map(|(name, value)| {
            let value = value.unwrap_or(next);
            next = value + 1;
            let name = name.strip_prefix(prefix).ok_or_else(|| format!("`{decl}`: {name} does not start with {prefix}"))?;
            Ok((squash(name), value))
        })
        .collect()
}

/// The lines `<prefix>NAME … = <one><bit>`, as NAME and its bit.
fn shifts(text: &str, prefix: &str, one: &str) -> crate::Result<Members> {
    let found: Members = text
        .lines()
        .filter_map(|line| {
            let rest = line.trim_start().trim_start_matches("pub ").strip_prefix(prefix)?;
            let (name, value) = rest.split_once('=')?;
            let bit = value.trim_start().strip_prefix(one)?.trim_start();
            let end = bit.find(|c: char| !c.is_ascii_digit()).unwrap_or(bit.len());
            Some((squash(name.split([':', ' ']).next()?), bit[..end].parse().ok()?))
        })
        .collect();
    if found.is_empty() { Err(format!("found no `{prefix}*`")) } else { Ok(found) }
}

/// What `file` has from past `start` to the next `end`.
fn between(root: &Path, file: &str, start: &str, end: &str) -> crate::Result<String> {
    let text = read(root, file)?;
    let missing = || format!("{file} has no `{}`", start.trim_start());
    let rest = &text[text.find(start).ok_or_else(missing)? + start.len()..];
    Ok(rest[..rest.find(end).ok_or_else(missing)?].trim().to_string())
}

/// A list's names, each between the two halves of `around`, numbered from 1.
fn numbered(list: &str, around: &[&str; 2]) -> Members {
    list.split(',')
        .filter_map(|item| item.trim().strip_prefix(around[0])?.strip_suffix(around[1]))
        .enumerate()
        .map(|(i, name)| (squash(name), i as i64 + 1))
        .collect()
}

/// A match's arms that `of` reads as a name and its code.
fn arms(body: &str, of: impl Fn(&str, &str) -> Option<(String, i64)>) -> Members {
    body.lines()
        .filter_map(|line| {
            let (from, to) = line.trim().trim_end_matches(',').split_once(" => ")?;
            of(from, to).map(|(name, code)| (squash(&name), code))
        })
        .collect()
}

/// The two sides state the same members with the same values.
fn compare(fail: &mut Fail, want: &Side, got: &Side) {
    for (a, b) in [(want, got), (got, want)] {
        for (name, value) in &a.1 {
            match b.1.iter().find(|(n, _)| n == name) {
                None => fail.line(format!("{} has `{name}` ({value}), which {} does not", a.0, b.0)),
                Some((_, v)) if v != value && std::ptr::eq(a, want) => {
                    fail.line(format!("`{name}` is {value} in {} but {v} in {}", a.0, b.0));
                }
                Some(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_side_is_read_as_names_and_values() {
        let want = vec![("keyvalue".to_string(), 0), ("alias".to_string(), 4)];
        assert_eq!(members("enum K {\n A_KEYVALUE = 0, // k\n A_ALIAS = 4,\n}", "enum K", "A_").unwrap(), want);
        assert_eq!(members("x\npub enum K {\n KeyValue,\n Alias = 4 }", "\npub enum K", "").unwrap(), want);
        assert_eq!(shifts("pub const CAP_READ: u32 = 1 << 3;", "const CAP_", "1 <<").unwrap(), [("read".to_string(), 3)]);
        assert_eq!(numbered("err!(A), err!(B)", &["err!(", ")"]), [("a".to_string(), 1), ("b".to_string(), 2)]);
    }

    #[test]
    fn a_missing_member_an_extra_one_and_a_wrong_value_each_fail() {
        let side = |m: &[(&str, i64)]| ("s".to_string(), m.iter().map(|(n, v)| (n.to_string(), *v)).collect());
        let want = side(&[("a", 1), ("b", 2)]);
        for (got, fails) in [
            (side(&[("b", 2), ("a", 1)]), false),
            (side(&[("a", 1)]), true),
            (side(&[("a", 1), ("b", 2), ("c", 3)]), true),
            (side(&[("a", 1), ("b", 3)]), true),
        ] {
            let mut fail = Fail::default();
            compare(&mut fail, &want, &got);
            assert_eq!(fail.failed, fails);
        }
    }
}
