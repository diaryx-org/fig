//! `proofs`: [Verus](https://github.com/verus-lang/verus) over the code that
//! carries proofs — the check a table passes and its side lists, in `fig-kit`,
//! and the byte arithmetic of the editor's region splices, in `fig-core`.
//!
//! The specifications sit beside the code they are of, behind
//! `verus_keep_ghost`, a cfg only Verus sets, so an ordinary build compiles
//! the same functions with none of it and gains no dependency. Neither root
//! has a dependency either, so `verus` is run on each directly, as `rustc`
//! would be; it brings its own verified standard library.
//!
//! The `verus` run is `$VERUS`, or the one on PATH. Without one it skips with
//! a note and succeeds, so a contributor with Rust alone still gets a useful
//! `ship ci`.

use std::process::Command;

use crate::{have, root};

/// The Verus release the proofs were last checked with. Another may refuse
/// what this one accepts, when its triggers or standard library differ.
const CHECKED_WITH: &str = "0.2026.11.29.f823b28";

/// What Verus is run on, each as a crate root of its own.
const ROOTS: &[&str] = &["rust/fig-kit/src/lib.rs", "rust/fig-core/src/editor/cut.rs"];

/// The workspace's edition.
const EDITION: &str = "2024";

pub fn run() -> crate::Result {
    let verus = match std::env::var("VERUS") {
        Ok(given) => given,
        Err(_) if have("verus") => "verus".into(),
        Err(_) => {
            eprintln!("proofs: verus not found — skipping (install Verus {CHECKED_WITH}, or set VERUS, to run them).");
            return Ok(());
        }
    };
    for path in ROOTS {
        let edition = format!("--edition={EDITION}");
        eprintln!("· {verus} --crate-type=lib {edition} {path}");
        let out = Command::new(&verus)
            .args(["--crate-type=lib", &edition, path])
            .current_dir(root())
            .output()
            .map_err(|e| format!("cannot run {verus}: {e}"))?;
        let said = String::from_utf8_lossy(&out.stdout);
        eprint!("{said}{}", String::from_utf8_lossy(&out.stderr));
        if !out.status.success() {
            return Err(format!("{path} is not proved (its proofs were last checked with Verus {CHECKED_WITH})"));
        }
        // A root whose attributes went missing passes with nothing proved.
        if !said.contains("verification results::") || said.contains(":: 0 verified") {
            return Err(format!("Verus found nothing to prove in {path}"));
        }
    }
    Ok(())
}
