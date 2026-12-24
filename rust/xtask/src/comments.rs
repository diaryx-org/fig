//! `comments-check`: hold every source path a comment names to being a file
//! of the repository, so that moving or deleting a file fails until the
//! comments that send a reader to it are changed too.
//!
//! What is read is a line that is a comment from its first character (`//`,
//! `/*`, `*`, and `#` in a shell or figl file), in the files git tracks or
//! would. What counts as a path is a word with a `/` in it and a source
//! file's ending: `fig-kit/src/xml.rs`, `../types.ts`. It exists when some
//! file's path is it or ends with it. A bare file name (`printer.rs`) is not
//! looked at, since an example's `config.toml` reads the same.
//!
//! The names of Rust items are rustdoc's to hold: the same job in
//! `.config/ship.figl` builds the docs with broken links an error.

use std::path::Path;

/// The endings of the files read.
const READ: &[&str] = &["rs", "ts", "js", "mjs", "c", "h", "cpp", "sh", "figl"];

/// The endings of the paths looked up.
const NAMED: &[&str] = &["rs", "ts", "js", "mjs", "c", "h", "cpp", "sh", "figl", "zig", "toml", "md", "json", "yml", "nu"];

/// Paths a comment may name that are no file here, each with why.
const ELSEWHERE: &[(&str, &str)] = &[
    ("lib/std/zig/Parse.zig", "Zig's standard library"),
    ("lib/std/zig/tokenizer.zig", "Zig's standard library"),
    ("lib/std/zig/string_literal.zig", "Zig's standard library"),
    ("docs/adapters.md", "fig-conformance"),
    ("lib/impl/fig.mjs", "fig-conformance"),
    ("lib/edits.mjs", "fig-conformance"),
    ("kit/rules-bytes.js", "built by scripts/build-wasm.mjs"),
    ("rules-bytes.js", "built by scripts/build-wasm.mjs"),
    ("src/wasm-bytes.ts", "built by scripts/build-wasm.mjs"),
    ("dist/wasm-bytes.js", "built by the TypeScript package"),
    ("dist/wire.js", "built by the TypeScript package"),
    ("my-dotenv.mjs", "an example's file"),
    (".fig/languages.figl", "a user's configuration"),
    ("x.md", "an example's file"),
];

pub fn run() -> crate::Result {
    let root = crate::root();
    let files = files(&root)?;
    let mut named = 0;
    let mut missing = Vec::new();
    for file in files.iter().filter(|f| read(f)) {
        let text = std::fs::read_to_string(root.join(file)).map_err(|e| format!("cannot read {file}: {e}"))?;
        let hash = file.ends_with(".sh") || file.ends_with(".figl");
        for (n, line) in text.lines().enumerate() {
            for path in paths(line, hash) {
                named += 1;
                if !exists(path, &files) {
                    missing.push(format!("{file}:{}: {path}", n + 1));
                }
            }
        }
    }
    if named == 0 {
        return Err("found no path in any comment, so it checked nothing".into());
    }
    if !missing.is_empty() {
        return Err(format!(
            "{} comment(s) name a file that does not exist:\n  {}\nName the file it is now, or list one that is \
             somewhere else in ELSEWHERE (rust/xtask/src/comments.rs).",
            missing.len(),
            missing.join("\n  ")
        ));
    }
    eprintln!("comments-check: {named} paths in comments, all there");
    Ok(())
}

/// The files git tracks, and those it would, that are on disk.
fn files(root: &Path) -> crate::Result<Vec<String>> {
    let out = std::process::Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard", "-z"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!("`git ls-files` failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let names = String::from_utf8_lossy(&out.stdout);
    Ok(names.split('\0').filter(|f| !f.is_empty() && root.join(f).is_file()).map(String::from).collect())
}

fn ending(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, e)| e)
}

/// Whether `file`'s comments are read: ours, and neither test data nor what
/// the tree-sitter CLI generates.
fn read(file: &str) -> bool {
    let generated = file.starts_with("editors/") && (file.ends_with("src/parser.c") || file.contains("/src/tree_sitter/"));
    READ.contains(&ending(file)) && !generated && !file.contains("/fixtures/") && !file.contains("/vectors/")
}

/// The paths a line names, if the line is a comment.
fn paths(line: &str, hash: bool) -> Vec<&str> {
    let line = line.trim_start();
    if !(line.starts_with("//") || line.starts_with("/*") || line.starts_with('*') || (hash && line.starts_with('#'))) {
        return Vec::new();
    }
    // `:` and the characters of a placeholder stay in a word, so a URL,
    // `languages/<name>/x.rs` and `*/x.rs` are each one word, left out below.
    line.split(|c: char| !(c.is_ascii_alphanumeric() || "_-./:~@<>$*{}".contains(c)))
        .filter_map(|word| {
            // `src/lib.rs:12`, `src/lib.rs::name`, and a sentence's own end.
            let bare = |c: char| c.is_ascii_digit() || ".:-".contains(c);
            let path = word.split_once("::").map_or(word, |(p, _)| p).trim_end_matches(bare);
            let (stem, end) = path.rsplit_once('.')?;
            let named = stem.contains('/')
                && !stem.ends_with('/')
                && !path.contains([':', '~', '@', '<', '>', '$', '*', '{', '}'])
                && !path.contains("//")
                && !path.contains("...")
                && NAMED.contains(&end);
            named.then_some(path)
        })
        .collect()
}

/// Whether `path` names a file: one of `files` is it or ends with it, from
/// whichever directory the comment counts, or it is known to be elsewhere.
fn exists(path: &str, files: &[String]) -> bool {
    let mut tail = path;
    while let Some(rest) = tail.strip_prefix("../").or_else(|| tail.strip_prefix("./")).or_else(|| tail.strip_prefix('/')) {
        tail = rest;
    }
    ELSEWHERE.iter().any(|(p, _)| *p == tail)
        || files.iter().any(|f| f.strip_suffix(tail).is_some_and(|head| head.is_empty() || head.ends_with('/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comment_names_the_paths_with_a_directory_in_them() {
        assert_eq!(paths("//! See `fig-kit/src/xml.rs`, and ../a/b.ts:12.", false), ["fig-kit/src/xml.rs", "../a/b.ts"]);
        assert_eq!(paths(" * in kit/rules.js.", false), ["kit/rules.js"]);
        assert_eq!(paths("// `src/lib.rs::name`", false), ["src/lib.rs"]);
        assert_eq!(paths("# tools/x.sh runs it", true), ["tools/x.sh"]);
    }

    #[test]
    fn what_is_not_a_path_here_is_left_alone() {
        for line in [
            "let p = \"src/gone.rs\"; // code first",
            "# src/gone.rs",
            "// https://example.com/a/b.html/x.rs",
            "// languages/<name>/rust/lib.rs, */lib.rs, ~/.config/x.toml, $PWD/x.sh",
            "// printer.rs, and/or, 1/2.",
        ] {
            assert!(paths(line, false).is_empty(), "{line}");
        }
    }

    #[test]
    fn a_path_exists_by_its_whole_tail() {
        let files = ["rust/fig-kit/src/xml.rs".to_string()];
        assert!(exists("rust/fig-kit/src/xml.rs", &files));
        assert!(exists("../src/xml.rs", &files));
        assert!(!exists("it/src/xml.rs", &files));
        assert!(!exists("src/ml.rs", &files));
        assert!(exists("lib/std/zig/Parse.zig", &files));
    }
}
