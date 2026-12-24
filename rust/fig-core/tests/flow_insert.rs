//! An item inserted into a flow sequence laid out one item per line goes on
//! a line of its own, and takes no comment of another item's: an append
//! after a last item whose line ends in a comment goes after that comment,
//! an insert before the first item goes on a line above it, and the first
//! item of an empty sequence whose closer stands on a line of its own goes
//! on a line before the closer. A sequence on one line stays on one line.
//! Each case runs on a real language, since the separator and the comment
//! markers are the format's.

use fig_core::editor::Editor;
use fig_core::kit::ast::PathSegment;
use fig_core::kit::language::Language;

fn editor<'l>(lang: &'l dyn Language, dialect: &str, source: &str) -> Editor<'l> {
    let info = lang
        .dialects()
        .iter()
        .find(|d| d.name == dialect)
        .unwrap_or_else(|| panic!("no dialect {dialect}"));
    let mut ed = Editor::new(lang, info.dialect);
    ed.init(source.as_bytes()).unwrap();
    ed
}

fn toml() -> (&'static dyn Language, &'static str) {
    (&fig_toml::LANGUAGE, "toml")
}

fn jsonc() -> (&'static dyn Language, &'static str) {
    (&fig_json::LANGUAGE, "jsonc")
}

fn json5() -> (&'static dyn Language, &'static str) {
    (&fig_json::LANGUAGE, "json5")
}

const A: [PathSegment<'static>; 1] = [PathSegment::Key(b"a")];

fn at(i: usize) -> [PathSegment<'static>; 2] {
    [PathSegment::Key(b"a"), PathSegment::Index(i)]
}

/// Appending each of `values` to the sequence at `a` turns `source` into
/// `want`.
fn appends(lang: (&'static dyn Language, &str), source: &str, values: &[&str], want: &str) -> Editor<'static> {
    let (lang, dialect) = lang;
    let mut ed = editor(lang, dialect, source);
    for v in values {
        ed.append_to_seq(&A, v.as_bytes())
            .unwrap_or_else(|e| panic!("{dialect}: append {v} to {source:?}: {e:?}"));
    }
    assert_eq!(want, String::from_utf8_lossy(ed.source()), "{dialect}: append {values:?} to {source:?}");
    ed
}

/// Prepending `value` to the sequence at `a` turns `source` into `want`.
fn prepends(lang: (&'static dyn Language, &str), source: &str, value: &str, want: &str) -> Editor<'static> {
    let (lang, dialect) = lang;
    let mut ed = editor(lang, dialect, source);
    ed.insert_item(&A, 0, value.as_bytes())
        .unwrap_or_else(|e| panic!("{dialect}: insert {value} at 0 of {source:?}: {e:?}"));
    assert_eq!(want, String::from_utf8_lossy(ed.source()), "{dialect}: insert {value} at 0 of {source:?}");
    ed
}

fn comment(ed: &Editor<'_>, i: usize) -> Option<String> {
    ed.get_trailing_comment(&at(i)).unwrap().map(|c| String::from_utf8(c).unwrap())
}

#[test]
fn an_append_goes_after_the_last_items_comment() {
    let ed = appends(
        toml(),
        "a = [\n  \"w\",\n  \"x\", # about x\n]\n",
        &["\"y\""],
        "a = [\n  \"w\",\n  \"x\", # about x\n  \"y\",\n]\n",
    );
    assert_eq!(comment(&ed, 1).as_deref(), Some("about x"));
    assert_eq!(comment(&ed, 2), None);

    let ed = appends(
        toml(),
        "a = [\n  \"x\" # about x\n]\n",
        &["\"y\""],
        "a = [\n  \"x\", # about x\n  \"y\"\n]\n",
    );
    assert_eq!(comment(&ed, 0).as_deref(), Some("about x"));
    assert_eq!(comment(&ed, 1), None);

    let ed = appends(
        jsonc(),
        "{\n  \"a\": [\n    \"x\" // about x\n  ]\n}\n",
        &["\"y\""],
        "{\n  \"a\": [\n    \"x\", // about x\n    \"y\"\n  ]\n}\n",
    );
    assert_eq!(comment(&ed, 0).as_deref(), Some("about x"));
    assert_eq!(comment(&ed, 1), None);

    let ed = appends(
        json5(),
        "{\n  a: [\n    'x', // about x\n  ],\n}\n",
        &["'y'"],
        "{\n  a: [\n    'x', // about x\n    'y',\n  ],\n}\n",
    );
    assert_eq!(comment(&ed, 0).as_deref(), Some("about x"));
    assert_eq!(comment(&ed, 1), None);

    appends(
        json5(),
        "{\n  a: [\n    'x' // about x\n  ],\n}\n",
        &["'y'"],
        "{\n  a: [\n    'x', // about x\n    'y'\n  ],\n}\n",
    );
}

#[test]
fn the_appended_item_takes_a_comment_of_its_own() {
    let mut ed = appends(
        toml(),
        "a = [\n  \"x\", # about x\n]\n",
        &["\"y\""],
        "a = [\n  \"x\", # about x\n  \"y\",\n]\n",
    );
    ed.set_trailing_comment(&at(1), b"about y").unwrap();
    assert_eq!(comment(&ed, 0).as_deref(), Some("about x"));
    assert_eq!(comment(&ed, 1).as_deref(), Some("about y"));
}

#[test]
fn an_insert_before_the_first_item_gets_a_line_of_its_own() {
    let ed = prepends(toml(), "a = [\n  \"x\",\n  \"z\",\n]\n", "\"y\"", "a = [\n  \"y\",\n  \"x\",\n  \"z\",\n]\n");
    assert_eq!(comment(&ed, 0), None);
    prepends(toml(), "a = [\n  \"x\"\n]\n", "\"y\"", "a = [\n  \"y\",\n  \"x\"\n]\n");
    prepends(
        jsonc(),
        "{\n  \"a\": [\n    \"x\",\n    \"z\"\n  ]\n}\n",
        "\"y\"",
        "{\n  \"a\": [\n    \"y\",\n    \"x\",\n    \"z\"\n  ]\n}\n",
    );
    // A tab-indented list keeps its tabs.
    prepends(jsonc(), "{\n\t\"a\": [\n\t\t1\n\t]\n}\n", "0", "{\n\t\"a\": [\n\t\t0,\n\t\t1\n\t]\n}\n");

    let mut ed = prepends(toml(), "a = [\n  \"x\", # about x\n]\n", "\"y\"", "a = [\n  \"y\",\n  \"x\", # about x\n]\n");
    ed.set_trailing_comment(&at(0), b"about y").unwrap();
    assert_eq!(comment(&ed, 0).as_deref(), Some("about y"));
    assert_eq!(comment(&ed, 1).as_deref(), Some("about x"));
}

#[test]
fn the_first_item_of_an_empty_multi_line_list_gets_a_line_of_its_own() {
    let mut ed = appends(toml(), "a = [\n]\n", &["\"y\"", "\"z\""], "a = [\n  \"y\",\n  \"z\"\n]\n");
    ed.set_trailing_comment(&at(0), b"about y").unwrap();
    assert_eq!(comment(&ed, 0).as_deref(), Some("about y"));

    appends(
        jsonc(),
        "{\n  \"a\": [\n  ]\n}\n",
        &["\"y\"", "\"z\""],
        "{\n  \"a\": [\n    \"y\",\n    \"z\"\n  ]\n}\n",
    );
    prepends(toml(), "a = [\n]\n", "\"y\"", "a = [\n  \"y\"\n]\n");
    // A comment inside the empty list stays where it was, above the item.
    appends(toml(), "a = [ # none yet\n]\n", &["\"y\""], "a = [ # none yet\n  \"y\"\n]\n");
}

#[test]
fn a_one_line_list_stays_on_one_line() {
    appends(toml(), "a = []\n", &["\"y\"", "\"z\""], "a = [\"y\", \"z\"]\n");
    prepends(toml(), "a = [\"x\"]\n", "\"y\"", "a = [\"y\", \"x\"]\n");
    prepends(toml(), "a = [\"x\", \"z\"]\n", "\"y\"", "a = [\"y\", \"x\", \"z\"]\n");
    appends(jsonc(), "{\"a\": []}\n", &["1"], "{\"a\": [1]}\n");
    prepends(jsonc(), "{\"a\": [1]}\n", "0", "{\"a\": [0, 1]}\n");
    // Items packed several to a line are not one item per line.
    prepends(toml(), "a = [\n  \"x\", \"z\",\n]\n", "\"y\"", "a = [\n  \"y\", \"x\", \"z\",\n]\n");
}

#[test]
fn a_crlf_file_stays_crlf() {
    prepends(toml(), "a = [\r\n  \"x\",\r\n]\r\n", "\"y\"", "a = [\r\n  \"y\",\r\n  \"x\",\r\n]\r\n");
    appends(toml(), "a = [\r\n]\r\n", &["\"y\""], "a = [\r\n  \"y\"\r\n]\r\n");
    appends(
        toml(),
        "a = [\r\n  \"x\", # about x\r\n]\r\n",
        &["\"y\""],
        "a = [\r\n  \"x\", # about x\r\n  \"y\",\r\n]\r\n",
    );
}

/// Inserting the key `key` with `value` into the mapping at `path` turns
/// `source` into `want`.
fn inserts(
    lang: (&'static dyn Language, &str),
    path: &[PathSegment<'_>],
    source: &str,
    key: &str,
    value: &str,
    want: &str,
) -> Editor<'static> {
    let (lang, dialect) = lang;
    let mut ed = editor(lang, dialect, source);
    ed.insert_key(path, key.as_bytes(), value.as_bytes())
        .unwrap_or_else(|e| panic!("{dialect}: insert {key} into {source:?}: {e:?}"));
    assert_eq!(want, String::from_utf8_lossy(ed.source()), "{dialect}: insert {key} into {source:?}");
    ed
}

fn yaml() -> (&'static dyn Language, &'static str) {
    (&fig_yaml::LANGUAGE, "yaml")
}

fn zon() -> (&'static dyn Language, &'static str) {
    (&fig_zon::LANGUAGE, "zon")
}

fn key_comment(ed: &Editor<'_>, path: &[PathSegment<'_>]) -> Option<String> {
    ed.get_trailing_comment(path).unwrap().map(|c| String::from_utf8(c).unwrap())
}

#[test]
fn an_entry_goes_after_the_last_entrys_comment() {
    let ed = inserts(jsonc(), &[], "{\n  \"a\": 1 // about a\n}\n", "\"c\"", "3", "{\n  \"a\": 1, // about a\n  \"c\": 3\n}\n");
    assert_eq!(key_comment(&ed, &[PathSegment::Key(b"a")]).as_deref(), Some("about a"));
    assert_eq!(key_comment(&ed, &[PathSegment::Key(b"c")]), None);
    inserts(
        jsonc(),
        &[],
        "{\n  \"a\": 1, // about a\n  \"b\": 2 // about b\n}\n",
        "\"c\"",
        "3",
        "{\n  \"a\": 1, // about a\n  \"b\": 2, // about b\n  \"c\": 3\n}\n",
    );
    inserts(json5(), &[], "{\n  a: 1, // about a\n}\n", "b", "2", "{\n  a: 1, // about a\n  b: 2,\n}\n");
    inserts(yaml(), &A, "a: {\n  x: 1, # about x\n}\n", "y", "2", "a: {\n  x: 1, # about x\n  y: 2,\n}\n");
    inserts(
        zon(),
        &[],
        ".{\n    .a = 1, // about a\n}\n",
        ".b",
        "2",
        ".{\n    .a = 1, // about a\n    .b = 2,\n}\n",
    );
}

#[test]
fn the_first_entry_of_an_empty_multi_line_mapping_gets_a_line_of_its_own() {
    inserts(jsonc(), &[], "{\n}\n", "\"x\"", "1", "{\n  \"x\": 1\n}\n");
    let mut ed = inserts(jsonc(), &A, "{\n  \"a\": {\n  }\n}\n", "\"x\"", "1", "{\n  \"a\": {\n    \"x\": 1\n  }\n}\n");
    ed.insert_key(&A, b"\"y\"", b"2").unwrap();
    assert_eq!("{\n  \"a\": {\n    \"x\": 1,\n    \"y\": 2\n  }\n}\n", String::from_utf8_lossy(ed.source()));
    // One line stays one line.
    inserts(jsonc(), &[], "{}\n", "\"x\"", "1", "{\"x\": 1}\n");
    inserts(toml(), &A, "a = {}\n", "x", "1", "a = { x = 1 }\n");
}

#[test]
fn a_new_level_is_indented_as_the_document_indents() {
    appends(jsonc(), "{\n\t\"a\": [\n\t]\n}\n", &["1", "2"], "{\n\t\"a\": [\n\t\t1,\n\t\t2\n\t]\n}\n");
    inserts(
        jsonc(),
        &A,
        "{\n    \"a\": {\n    }\n}\n",
        "\"x\"",
        "1",
        "{\n    \"a\": {\n        \"x\": 1\n    }\n}\n",
    );
    // A plist's empty array, expanded under a tab-indented key.
    appends(
        (&fig_plist::LANGUAGE, "plist"),
        "<plist version=\"1.0\">\n<dict>\n\t<key>a</key>\n\t<array/>\n</dict>\n</plist>\n",
        &["1"],
        "<plist version=\"1.0\">\n<dict>\n\t<key>a</key>\n\t<array>\n\t\t<integer>1</integer>\n\t</array>\n</dict>\n</plist>\n",
    );
}

/// Inserting `value` at `index` of the sequence at `a` turns `source` into
/// `want`.
fn inserts_at(lang: (&'static dyn Language, &str), index: usize, source: &str, value: &str, want: &str) {
    let (lang, dialect) = lang;
    let mut ed = editor(lang, dialect, source);
    ed.insert_item(&A, index, value.as_bytes())
        .unwrap_or_else(|e| panic!("{dialect}: insert {value} at {index} of {source:?}: {e:?}"));
    assert_eq!(want, String::from_utf8_lossy(ed.source()), "{dialect}: insert {value} at {index} of {source:?}");
}

#[test]
fn an_item_inserted_before_a_commented_item_goes_above_the_comment() {
    inserts_at(
        jsonc(),
        1,
        "{\n  \"a\": [\n    1,\n    // about two\n    2\n  ]\n}\n",
        "9",
        "{\n  \"a\": [\n    1,\n    9,\n    // about two\n    2\n  ]\n}\n",
    );
    inserts_at(
        toml(),
        1,
        "a = [\n  1,\n  # about two\n  # and more\n  2,\n]\n",
        "9",
        "a = [\n  1,\n  9,\n  # about two\n  # and more\n  2,\n]\n",
    );
    // A blank line parts the comment from the item, so it is not the item's.
    inserts_at(toml(), 1, "a = [\n  1,\n  # list note\n\n  2,\n]\n", "9", "a = [\n  1,\n  # list note\n\n  9,\n  2,\n]\n");
    // With no comment, on a line of its own above the item.
    inserts_at(toml(), 1, "a = [\n  1,\n  2,\n]\n", "9", "a = [\n  1,\n  9,\n  2,\n]\n");
}
