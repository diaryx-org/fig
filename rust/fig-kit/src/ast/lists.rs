//! The side lists of an `AST` — anchors, tags, comments and the rest — put in
//! the order the lookups search, and the comments grouped by node, proved with
//! [Verus](https://github.com/verus-lang/verus). What is proved:
//!
//!   * `keep_last` leaves one fact a node, in node order: the last the
//!     language stated for it. `table::fact_of` then finds exactly that one
//!     (`proof::lemma_a_lookup_finds_the_last_stated`).
//!   * `group_comments` puts every comment in one run, in order, with the
//!     others of its node and slot; a run of trailing comments is of one; and
//!     every text lies in range.
//!   * `first_run` finds where a node's runs begin.
//!   * `check_directives` passes only texts in range.
//!
//! The code that runs is the code that is proved, as in `check.rs`.
//!
//! One thing is taken on trust: that std's sort is a sort, and stable
//! (`sort_by_node`).

#[cfg(verus_keep_ghost)]
#[allow(unused_imports)]
use vstd::prelude::{View as _, *};

use super::super::table::{self, NONE};
use super::check::opt_text;
use super::{CommentRun, DecodedComment, Style};
use crate::err;
use crate::Result;

/// Stable-sort `items` by `lt`, unless it is sorted already.
#[cfg_attr(verus_keep_ghost, verus_verify(external))]
pub(super) fn sort_by<T>(items: &mut [T], lt: impl Fn(&T, &T) -> bool) {
    let sorted = items.windows(2).all(|w| !lt(&w[1], &w[0]));
    if !sorted {
        items.sort_by(|a, b| {
            if lt(a, b) {
                std::cmp::Ordering::Less
            } else if lt(b, a) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
    }
}

#[cfg_attr(verus_keep_ghost, verus_verify(external_body))]
#[cfg_attr(verus_keep_ghost, verus_spec(
    ensures
        table::proof::in_order(final(list)@),
        final(list)@.to_multiset() == old(list)@.to_multiset(),
        forall|node: u32| #[trigger] proof::last_of(final(list)@, node) == proof::last_of(old(list)@, node),
))]
fn sort_by_node<T: table::Fact>(list: &mut Vec<T>) {
    sort_by(list, |x, y| x.node() < y.node());
}

/// Sort a single-valued fact list by node, keeping the last fact stated
/// for each node.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(
    ensures
        proof::one_each(final(list)@),
        forall|node: u32| #[trigger] proof::last_of(final(list)@, node) == proof::last_of(old(list)@, node),
))]
pub(super) fn keep_last<T: table::Fact>(list: &mut Vec<T>) {
    sort_by_node(list);
    #[cfg(verus_keep_ghost)]
    proof_decl! {
        let ghost all = list@;
    }
    let mut w: usize = 0;
    let mut i: usize = 0;
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(list@.take(0) =~= all.take(0));
    }
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            w <= i <= list@.len(),
            list@.len() == all.len(),
            table::proof::in_order(all),
            forall|j: int| i <= j < all.len() ==> #[trigger] list@[j] == all[j],
            proof::one_each(list@.take(w as int)),
            // What is kept is of nodes that are done with.
            forall|j: int, k: int| 0 <= j < w && i <= k < all.len() ==> (#[trigger] list@[j]).of() < (#[trigger] all[k]).of(),
            // And it is the last of each, but for the node still being read.
            forall|node: u32| (i < all.len() ==> node != all[i as int].of()) ==>
                #[trigger] proof::last_of(list@.take(w as int), node) == proof::last_of(all.take(i as int), node),
        decreases list@.len() - i,
    ))]
    while i < list.len() {
        let f = list[i];
        #[cfg(verus_keep_ghost)]
        proof_decl! {
            let ghost kept = list@.take(w as int);
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(f == all[i as int]);
            assert(all.take(i + 1) =~= all.take(i as int).push(f));
            assert forall|node: u32| #[trigger] proof::last_of(all.take(i + 1), node)
                == (if f.of() == node { Some(f) } else { proof::last_of(all.take(i as int), node) }) by
            {
                proof::lemma_last_of_push(all.take(i as int), f, node);
            }
        }
        if i + 1 < list.len() && list[i + 1].node() == f.node() {
            i += 1;
            continue;
        }
        list[w] = f;
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(list@.take(w + 1) =~= kept.push(f));
            assert forall|node: u32| #[trigger] proof::last_of(list@.take(w + 1), node)
                == (if f.of() == node { Some(f) } else { proof::last_of(kept, node) }) by
            {
                proof::lemma_last_of_push(kept, f, node);
            }
            assert forall|k: int| i + 1 <= k < all.len() implies f.of() < (#[trigger] all[k]).of() by {
                assert(all[i + 1].of() <= all[k].of());
                assert(all[i as int].of() <= all[i + 1].of());
            }
        }
        w += 1;
        i += 1;
    }
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(all.take(i as int) =~= all);
    }
    list.truncate(w);
}

/// The comments of a parse over `source` and `strings` and of `n` rows, each
/// decoded, and the runs they fall in. They must be sorted by node, and within
/// a node by slot, keeping source order within a slot.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    ensures r is Ok ==> proof::grouped(source@, strings@, n as int, comments@, r->Ok_0.0@, r->Ok_0.1@),
))]
pub(super) fn group_comments(
    source: &[u8],
    strings: &[u8],
    n: usize,
    comments: &[table::Comment],
) -> Result<(Vec<DecodedComment>, Vec<CommentRun>)> {
    // A run says where it starts as a `u32`.
    if comments.len() >= NONE as usize {
        return Err(err!(MalformedTable));
    }
    let mut list: Vec<DecodedComment> = Vec::with_capacity(comments.len());
    let mut runs: Vec<CommentRun> = Vec::new();
    let mut i: usize = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            i <= comments@.len() < NONE,
            proof::grouped(source@, strings@, n as int, comments@.take(i as int), list@, runs@),
        decreases comments@.len() - i,
    ))]
    while i < comments.len() {
        let c = comments[i];
        if c.node as usize >= n || c.slot > table::COMMENT_DANGLING {
            return Err(err!(MalformedTable));
        }
        opt_text(source, strings, c.text)?;
        let style = if c.style == table::COMMENT_LINE {
            Style::Line
        } else if c.style == table::COMMENT_BLOCK {
            Style::Block
        } else {
            return Err(err!(MalformedTable));
        };
        #[cfg(verus_keep_ghost)]
        proof_decl! {
            let ghost done = comments@.take(i as int);
            let ghost runs0 = runs@;
        }
        list.push(DecodedComment { text: c.text, style });
        let r = runs.len();
        if r > 0 && runs[r - 1].node == c.node && runs[r - 1].slot == c.slot {
            // At most one trailing comment per node.
            if c.slot == table::COMMENT_TRAILING {
                return Err(err!(MalformedTable));
            }
            let last = runs[r - 1];
            runs[r - 1] = CommentRun { len: last.len + 1, ..last };
        } else {
            if r > 0 {
                let last = runs[r - 1];
                if last.node > c.node || (last.node == c.node && last.slot > c.slot) {
                    return Err(err!(MalformedTable));
                }
            }
            runs.push(CommentRun { node: c.node, slot: c.slot, start: i as u32, len: 1 });
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(comments@.take(i + 1) =~= done.push(c));
            assert forall|k: int| 0 <= k < runs@.len() implies #[trigger] proof::run_ok(comments@.take(i + 1), runs@, k) by {
                if k < runs0.len() {
                    assert(proof::run_ok(done, runs0, k));
                }
                if k > 0 {
                    assert(proof::run_ok(done, runs0, k - 1));
                }
            }
        }
        i += 1;
    }
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(comments@.take(i as int) =~= comments@);
    }
    Ok((list, runs))
}

/// The first of `runs`, which are in node order, that is of node `node` or a
/// later one.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    requires forall|i: int, j: int| 0 <= i <= j < runs@.len() ==> (#[trigger] runs@[i]).node <= (#[trigger] runs@[j]).node,
    ensures
        r <= runs@.len(),
        forall|i: int| 0 <= i < r ==> (#[trigger] runs@[i]).node < node,
        forall|i: int| r <= i < runs@.len() ==> (#[trigger] runs@[i]).node >= node,
))]
pub(super) fn first_run(runs: &[CommentRun], node: u32) -> usize {
    let mut lo: usize = 0;
    let mut hi: usize = runs.len();
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            lo <= hi <= runs@.len(),
            forall|i: int, j: int| 0 <= i <= j < runs@.len() ==> (#[trigger] runs@[i]).node <= (#[trigger] runs@[j]).node,
            forall|i: int| 0 <= i < lo ==> (#[trigger] runs@[i]).node < node,
            forall|i: int| hi <= i < runs@.len() ==> (#[trigger] runs@[i]).node >= node,
        decreases hi - lo,
    ))]
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if runs[mid].node < node {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Check that each of `directives` names texts of `source` or `strings`.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    ensures r is Ok ==> forall|i: int| 0 <= i < directives@.len() ==>
        #[trigger] proof::directive_ok(source@, strings@, directives@[i]),
))]
pub(super) fn check_directives(source: &[u8], strings: &[u8], directives: &[table::Directive]) -> Result<()> {
    let mut i: usize = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            i <= directives@.len(),
            forall|k: int| 0 <= k < i ==> #[trigger] proof::directive_ok(source@, strings@, directives@[k]),
        decreases directives@.len() - i,
    ))]
    while i < directives.len() {
        let d = directives[i];
        if table::view_text(source, strings, d.handle).is_none() || table::view_text(source, strings, d.prefix).is_none() {
            return Err(err!(MalformedTable));
        }
        i += 1;
    }
    Ok(())
}

/// What the contracts above say, and the laws that follow from it. Compiled
/// only by Verus.
#[cfg(verus_keep_ghost)]
pub mod proof {
    #[allow(unused_imports)]
    use super::super::super::table::proof::{text_in, Named};
    use super::super::super::table::{self, Fact};
    use super::super::{CommentRun, DecodedComment, Style};
    use vstd::prelude::{View as _, *};

    verus! {

    /// The last of `list` that names `node`: the fact stated for it, as a
    /// later statement replaces an earlier.
    pub open spec fn last_of<T: Fact>(list: Seq<T>, node: u32) -> Option<T>
        decreases list.len(),
    {
        if list.len() == 0 {
            None
        } else if list.last().of() == node {
            Some(list.last())
        } else {
            last_of(list.drop_last(), node)
        }
    }

    /// In node order, with no node twice.
    pub open spec fn one_each<T: Fact>(list: Seq<T>) -> bool {
        forall|i: int, j: int| 0 <= i < j < list.len() ==> (#[trigger] list[i]).of() < (#[trigger] list[j]).of()
    }

    pub open spec fn directive_ok(source: Seq<u8>, strings: Seq<u8>, d: table::Directive) -> bool {
        text_in(source, strings, d.handle) && text_in(source, strings, d.prefix)
    }

    /// `d` is `c` decoded, and its text is in range or stated to be absent.
    pub(in super::super) open spec fn comment_ok(source: Seq<u8>, strings: Seq<u8>, n: int, c: table::Comment, d: DecodedComment) -> bool {
        &&& c.node < n
        &&& c.slot <= table::COMMENT_DANGLING
        &&& d.text == c.text
        &&& d.text.len == table::NONE || text_in(source, strings, d.text)
        &&& c.style == table::COMMENT_LINE || c.style == table::COMMENT_BLOCK
        &&& d.style == if c.style == table::COMMENT_LINE { Style::Line } else { Style::Block }
    }

    /// Run `k` begins where the one before it ends, comes after it by node and
    /// slot, and is of comments all of its node and slot: of one, if trailing.
    pub open spec fn run_ok(comments: Seq<table::Comment>, runs: Seq<CommentRun>, k: int) -> bool {
        let r = runs[k];
        &&& 0 < r.len
        &&& r.start + r.len <= comments.len()
        &&& if k == 0 { r.start == 0 } else {
            let b = runs[k - 1];
            r.start == b.start + b.len && (b.node < r.node || (b.node == r.node && b.slot < r.slot))
        }
        &&& r.slot == table::COMMENT_TRAILING ==> r.len == 1
        &&& forall|i: int| r.start <= i < r.start + r.len ==> (#[trigger] comments[i]).node == r.node && comments[i].slot == r.slot
    }

    /// `list` is `comments` decoded, and `runs` divides it, end to end.
    pub(in super::super) open spec fn grouped(
        source: Seq<u8>, strings: Seq<u8>, n: int, comments: Seq<table::Comment>, list: Seq<DecodedComment>, runs: Seq<CommentRun>,
    ) -> bool {
        &&& list.len() == comments.len()
        &&& forall|i: int| 0 <= i < list.len() ==> #[trigger] comment_ok(source, strings, n, comments[i], list[i])
        &&& forall|k: int| 0 <= k < runs.len() ==> #[trigger] run_ok(comments, runs, k)
        &&& if runs.len() == 0 { list.len() == 0 } else { runs.last().start + runs.last().len == list.len() }
    }

    // ── Laws ────────────────────────────────────────────────────────────────

    /// **A lookup finds the last fact stated.** `found` is what `fact_of`
    /// promises of a search for `node` in `kept`, and `kept` is what
    /// `keep_last` leaves of `stated`.
    pub proof fn lemma_a_lookup_finds_the_last_stated<T: Fact>(stated: Seq<T>, kept: Seq<T>, node: u32, found: Option<T>)
        requires
            one_each(kept),
            last_of(kept, node) == last_of(stated, node),
            table::proof::first_of(kept, node, found),
        ensures found == last_of(stated, node),
    {
        lemma_last_is_only(kept, node, found);
    }

    /// **The runs are in node order**, as `first_run` needs them.
    pub proof fn lemma_runs_are_in_order(comments: Seq<table::Comment>, runs: Seq<CommentRun>, i: int, j: int)
        requires
            0 <= i <= j < runs.len(),
            forall|k: int| 0 <= k < runs.len() ==> #[trigger] run_ok(comments, runs, k),
        ensures runs[i].node <= runs[j].node,
        decreases j - i,
    {
        if i < j {
            assert(run_ok(comments, runs, j));
            lemma_runs_are_in_order(comments, runs, i, j - 1);
        }
    }

    // ── Steps ───────────────────────────────────────────────────────────────

    pub proof fn lemma_last_of_push<T: Fact>(list: Seq<T>, f: T, node: u32)
        ensures last_of(list.push(f), node) == if f.of() == node { Some(f) } else { last_of(list, node) },
    {
        assert(list.push(f).drop_last() =~= list);
        assert(list.push(f).last() == f);
    }

    proof fn lemma_last_is_only<T: Fact>(list: Seq<T>, node: u32, found: Option<T>)
        requires one_each(list), table::proof::first_of(list, node, found),
        ensures found == last_of(list, node),
        decreases list.len(),
    {
        if list.len() > 0 {
            let rest = list.drop_last();
            if list.last().of() == node {
                assert(found is Some);
                let i = choose|i: int| 0 <= i < list.len() && #[trigger] list[i] == found->0 && list[i].of() == node;
                assert(i == list.len() - 1);
            } else {
                if found is Some {
                    let i = choose|i: int| 0 <= i < list.len() && #[trigger] list[i] == found->0 && list[i].of() == node;
                    assert(rest[i] == found->0);
                } else {
                    assert forall|i: int| 0 <= i < rest.len() implies (#[trigger] rest[i]).of() != node by {
                        assert(rest[i] == list[i]);
                    }
                }
                lemma_last_is_only(rest, node, found);
            }
        }
    }

    }
}
