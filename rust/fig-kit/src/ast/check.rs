//! The check every parse's table passes before it becomes an `AST`
//! (`AST::adopt`), and the child links derived on the way, proved with
//! [Verus](https://github.com/verus-lang/verus).
//!
//! A table is a language's to fill, and a language may be a stranger's: one
//! registered at runtime through the C ABI hands over whatever it wrote. So
//! what every reader of an `AST` relies on is decided here, once. What is
//! proved is that a table passed is `proof::rows_ok` and `proof::facts_ok`:
//!
//!   * row 0 is the root, and every other row's parent precedes it;
//!   * a row's links are its first child and its next sibling, exactly: none
//!     is missing, skipped or out of range, and each leads to a later row, so
//!     a walk along them ends;
//!   * a mapping's children are keyvalues and nothing else's are, a keyvalue
//!     has exactly two, and a scalar has none;
//!   * every span and text a row or a side fact names lies in range, and
//!     every side fact names a row.
//!
//! The code that runs is the code that is proved. A function's contract is
//! its `verus_spec` attribute, and the words the contracts are written in are
//! the `proof` module at the end; both are behind `verus_keep_ghost`, a cfg
//! only Verus sets, so an ordinary build sees plain Rust. `cargo xtask
//! proofs` checks it.
//!
//! Not proved: `sort_facts`, which orders the side lists afterwards, and the
//! comment and directive lists, which `AST::decode_lists` checks.

#[cfg(verus_keep_ghost)]
#[allow(unused_imports)]
use vstd::prelude::{View as _, *};

use super::super::table::{self, Kind as K, Row, View, NONE};
use super::{ExtKind, KindTag};
use crate::err;
use crate::Result;

/// The number of `ExtKind`s, and of `KindTag`s: how far past `Kind::EXT` and
/// `TAG_KIND` a byte still names one.
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub const EXT_KINDS: u8 = 9;
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub const KIND_TAGS: u8 = 7;
const _: () = assert!(EXT_KINDS as usize == ExtKind::ALL.len() && KIND_TAGS as usize == KindTag::ALL.len());

/// Check `rows`, a parse's over `source` and `strings`, and derive their
/// child links in place. `spans_absent` lets a row carry no span, as a
/// print's do.
///
/// Errors: `UnknownKind`, `MalformedTable` (`AST::adopt` says of what).
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    ensures
        r is Ok ==> proof::rows_ok(source@, strings@, final(rows)@, spans_absent),
        r is Ok ==> proof::same_but_links(old(rows)@, final(rows)@),
))]
pub(super) fn check_rows(source: &[u8], strings: &[u8], rows: &mut Vec<Row>, spans_absent: bool) -> Result<()> {
    // The empty document is spelled as one null row by the format; a table
    // with no rows at all is refused as the ambiguity it is. A row is named
    // by a `u32`, of which `NONE` names none.
    let n = rows.len();
    if n == 0 || n >= NONE as usize {
        return Err(err!(MalformedTable));
    }
    #[cfg(verus_keep_ghost)]
    proof_decl! {
        let ghost given = rows@;
    }

    // Rows: kinds, texts, spans, and the parent order — a parent precedes
    // its child (pre-order) and only row 0 has none. Each child is linked
    // after its parent's last, which `last` holds while the parent's
    // subtree is being read.
    let mut last: Vec<u32> = vec![NONE; n];
    let mut i: usize = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            0 < n < NONE,
            n == rows@.len(),
            i <= n,
            last@.len() == n,
            proof::same_but_links(given, rows@),
            forall|k: int| 0 <= k < i ==> #[trigger] proof::row_ok(source@, strings@, rows@, k, spans_absent),
            proof::linked(rows@, last@, i as int),
        decreases n - i,
    ))]
    while i < n {
        let r = rows[i];
        if i == 0 {
            if r.parent != NONE {
                return Err(err!(MalformedTable));
            }
        } else if r.parent == NONE || r.parent as usize >= i {
            return Err(err!(MalformedTable));
        }
        if !(spans_absent && r.start == NONE) {
            check_span(source, r.start, r.end)?;
        }
        if r.flags > table::ROW_OPEN {
            return Err(err!(MalformedTable));
        }
        if r.flags == table::ROW_OPEN && r.kind != K::SEQUENCE {
            return Err(err!(MalformedTable));
        }
        if r.kind == K::INT || r.kind == K::FLOAT || r.kind == K::ALIAS {
            if table::view_text(source, strings, r.text).is_none() {
                return Err(err!(MalformedTable));
            }
        } else if r.kind == K::STRING {
            opt_text(source, strings, r.text)?;
        } else if r.kind > K::ALIAS {
            if r.kind < K::EXT || r.kind - K::EXT >= EXT_KINDS {
                return Err(err!(UnknownKind));
            }
            opt_text(source, strings, r.text)?;
        }
        if i > 0 {
            // A mapping holds keyvalues, and they stand nowhere else.
            let pk = rows[r.parent as usize].kind;
            if !K::is_container(pk) || (pk == K::MAPPING) != (r.kind == K::KEYVALUE) {
                return Err(err!(MalformedTable));
            }
        }
        #[cfg(verus_keep_ghost)]
        proof_decl! {
            let ghost rows0 = rows@;
            let ghost last0 = last@;
        }
        rows[i] = Row { first_child: NONE, next_sibling: NONE, ..r };
        if i > 0 {
            let p = r.parent as usize;
            let before = last[p];
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(proof::last_ok(rows0, last0, p as int, i as int));
            }
            if before != NONE {
                let row = rows[before as usize];
                rows[before as usize] = Row { next_sibling: i as u32, ..row };
            } else {
                let row = rows[p];
                rows[p] = Row { first_child: i as u32, ..row };
            }
            last[p] = i as u32;
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(proof::same_but_links(rows0, rows@));
            assert forall|k: int| 0 < k < i implies (#[trigger] rows0[k]).parent < k by {
                assert(proof::row_ok(source@, strings@, rows0, k, spans_absent));
            }
            assert(i > 0 ==> proof::row_ok(source@, strings@, rows0, 0, spans_absent));
            assert(1u8 << 0 == 1u8) by (bit_vector);
            assert(proof::row_ok(source@, strings@, rows0, i as int, spans_absent));
            proof::lemma_linked_step(rows0, last0, rows@, last@, i as int);
            assert forall|k: int| 0 <= k < i + 1 implies #[trigger] proof::row_ok(source@, strings@, rows@, k, spans_absent) by {
                if k < i {
                    assert(proof::row_ok(source@, strings@, rows0, k, spans_absent));
                }
            }
        }
        i += 1;
    }

    // A keyvalue has exactly two children: its key, then its value.
    let mut i: usize = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            n == rows@.len(),
            i <= n,
            proof::linked(rows@, last@, n as int),
            forall|k: int| 0 <= k < i ==> #[trigger] proof::pair_ok(rows@, k),
        decreases n - i,
    ))]
    while i < n {
        let r = rows[i];
        if r.kind == K::KEYVALUE {
            if r.first_child == NONE {
                return Err(err!(MalformedTable));
            }
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(proof::first_child_ok(rows@, i as int, n as int));
                assert(proof::next_sibling_ok(rows@, r.first_child as int, n as int));
            }
            let v = rows[r.first_child as usize].next_sibling;
            if v == NONE || rows[v as usize].next_sibling != NONE {
                return Err(err!(MalformedTable));
            }
        }
        i += 1;
    }
    Ok(())
}

/// Check the side facts of `v`, whose rows `check_rows` passed: each names a
/// row, and its spans and texts lie in range.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    ensures r is Ok ==> proof::facts_ok(*v),
))]
pub(super) fn check_facts(v: &View<'_>) -> Result<()> {
    let (source, strings, rows) = (v.source, v.strings, v.rows);
    let n = rows.len();
    let mut i: usize = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            source@ == v.source@, strings@ == v.strings@, n == v.rows@.len(),
            i <= v.anchors@.len(),
            forall|k: int| 0 <= k < i ==> #[trigger] proof::anchor_ok(*v, v.anchors@[k]),
        decreases v.anchors@.len() - i,
    ))]
    while i < v.anchors.len() {
        let f = v.anchors[i];
        if f.node as usize >= n || table::view_text(source, strings, f.name).is_none() {
            return Err(err!(MalformedTable));
        }
        opt_span(source, f.start, f.end)?;
        i += 1;
    }
    let mut i: usize = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            source@ == v.source@, strings@ == v.strings@, n == v.rows@.len(),
            i <= v.tags@.len(),
            forall|k: int| 0 <= k < i ==> #[trigger] proof::tag_ok(*v, v.tags@[k]),
        decreases v.tags@.len() - i,
    ))]
    while i < v.tags.len() {
        let f = v.tags[i];
        if f.node as usize >= n {
            return Err(err!(MalformedTable));
        }
        if f.resolved >= table::TAG_KIND {
            if f.resolved - table::TAG_KIND >= KIND_TAGS {
                return Err(err!(MalformedTable));
            }
        } else if table::view_text(source, strings, f.text).is_none() {
            return Err(err!(MalformedTable));
        }
        opt_span(source, f.start, f.end)?;
        i += 1;
    }
    check_span_facts(source, n, v.markers)?;
    check_span_facts(source, n, v.seps)?;
    let mut i: usize = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            source@ == v.source@, strings@ == v.strings@, rows@ == v.rows@, n == v.rows@.len(),
            i <= v.item_seps@.len(),
            forall|k: int| 0 <= k < i ==> #[trigger] proof::item_sep_ok(*v, v.item_seps@[k]),
        decreases v.item_seps@.len() - i,
    ))]
    while i < v.item_seps.len() {
        let f = v.item_seps[i];
        if f.node as usize >= n || rows[f.node as usize].kind != K::SEQUENCE {
            return Err(err!(MalformedTable));
        }
        opt_text(source, strings, f.text)?;
        i += 1;
    }
    check_span_facts(source, n, v.regions)?;
    let mut i: usize = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            source@ == v.source@, n == v.rows@.len(),
            i <= v.mentions@.len(),
            forall|k: int| 0 <= k < i ==> #[trigger] proof::mention_ok(*v, v.mentions@[k]),
        decreases v.mentions@.len() - i,
    ))]
    while i < v.mentions.len() {
        let f = v.mentions[i];
        if f.node as usize >= n || f.kind > table::MENTION_APPEND {
            return Err(err!(MalformedTable));
        }
        check_span(source, f.start, f.end)?;
        i += 1;
    }
    Ok(())
}

/// Each of `facts` names one of `n` rows, and a span of `source`.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    ensures r is Ok ==> proof::span_facts_ok(source@, n as int, facts@),
))]
fn check_span_facts(source: &[u8], n: usize, facts: &[table::SpanFact]) -> Result<()> {
    let mut i: usize = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            i <= facts@.len(),
            proof::span_facts_ok(source@, n as int, facts@.take(i as int)),
        decreases facts@.len() - i,
    ))]
    while i < facts.len() {
        let f = facts[i];
        if f.node as usize >= n {
            return Err(err!(MalformedTable));
        }
        check_span(source, f.start, f.end)?;
        i += 1;
    }
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(facts@.take(i as int) =~= facts@);
    }
    Ok(())
}

/// `[start, end)` within `source`, required.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    ensures r is Ok ==> proof::span_in(source@, start, end),
))]
fn check_span(source: &[u8], start: u32, end: u32) -> Result<()> {
    if start == NONE || end == NONE || start > end || end as usize > source.len() {
        return Err(err!(MalformedTable));
    }
    Ok(())
}

/// `[start, end)` within `source`, or both `NONE`.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    ensures r is Ok ==> proof::opt_span_in(source@, start, end),
))]
fn opt_span(source: &[u8], start: u32, end: u32) -> Result<()> {
    if start == NONE && end == NONE {
        return Ok(());
    }
    check_span(source, start, end)
}

/// A text that may be absent, but that names bytes in range if present.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    ensures r is Ok ==> t.len == NONE || table::proof::text_in(source@, strings@, t),
))]
fn opt_text(source: &[u8], strings: &[u8], t: table::Text) -> Result<()> {
    if t.is_absent() || table::view_text(source, strings, t).is_some() {
        return Ok(());
    }
    Err(err!(MalformedTable))
}

/// What the contracts above say, and the laws that follow from it. Compiled
/// only by Verus.
#[cfg(verus_keep_ghost)]
pub mod proof {
    use super::super::super::table::proof::text_in;
    use super::super::super::table::{self, Kind as K, Row, View, NONE};
    use super::{EXT_KINDS, KIND_TAGS};
    use vstd::prelude::{View as _, *};

    verus! {

    /// `[start, end)` is a range of `source`.
    pub open spec fn span_in(source: Seq<u8>, start: u32, end: u32) -> bool {
        start != NONE && end != NONE && start <= end <= source.len()
    }

    /// `[start, end)` is a range of `source`, or is stated to be absent.
    pub open spec fn opt_span_in(source: Seq<u8>, start: u32, end: u32) -> bool {
        (start == NONE && end == NONE) || span_in(source, start, end)
    }

    /// Row `i`, links aside: its place under its parent, span, flags, kind
    /// and text.
    pub open spec fn row_ok(source: Seq<u8>, strings: Seq<u8>, rows: Seq<Row>, i: int, spans_absent: bool) -> bool {
        let r = rows[i];
        &&& if i == 0 { r.parent == NONE } else {
            &&& r.parent != NONE
            &&& r.parent < i
            &&& rows[r.parent as int].kind == K::SEQUENCE || rows[r.parent as int].kind == K::MAPPING
                || rows[r.parent as int].kind == K::KEYVALUE
            &&& rows[r.parent as int].kind == K::MAPPING <==> r.kind == K::KEYVALUE
        }
        &&& (spans_absent && r.start == NONE) || span_in(source, r.start, r.end)
        &&& r.flags == 0 || (r.flags == table::ROW_OPEN && r.kind == K::SEQUENCE)
        &&& r.kind <= K::ALIAS || K::EXT <= r.kind < K::EXT + EXT_KINDS
        &&& r.kind == K::INT || r.kind == K::FLOAT || r.kind == K::ALIAS ==> text_in(source, strings, r.text)
        &&& r.kind == K::STRING || r.kind >= K::EXT ==> r.text.len == NONE || text_in(source, strings, r.text)
    }

    /// Row `j` is a child of row `p`.
    pub open spec fn child(rows: Seq<Row>, p: int, j: int) -> bool {
        j > 0 && rows[j].parent == p
    }

    /// Row `i`'s `first_child` is the first of its children among the first
    /// `n` rows, or `NONE` if it has none there.
    pub open spec fn first_child_ok(rows: Seq<Row>, i: int, n: int) -> bool {
        let c = rows[i].first_child;
        if c == NONE {
            forall|j: int| 0 <= j < n ==> !#[trigger] child(rows, i, j)
        } else {
            &&& i < c < n
            &&& child(rows, i, c as int)
            &&& forall|j: int| 0 <= j < c ==> !#[trigger] child(rows, i, j)
        }
    }

    /// Row `i`'s `next_sibling` is the next child of its parent among the
    /// first `n` rows, or `NONE` if no more follow there.
    pub open spec fn next_sibling_ok(rows: Seq<Row>, i: int, n: int) -> bool {
        let s = rows[i].next_sibling;
        let p = rows[i].parent as int;
        if s == NONE {
            forall|j: int| i < j < n ==> !#[trigger] child(rows, p, j)
        } else {
            &&& i < s < n
            &&& child(rows, p, s as int)
            &&& forall|j: int| i < j < s ==> !#[trigger] child(rows, p, j)
        }
    }

    /// Row `i`, if a keyvalue, has two children and no more.
    pub open spec fn pair_ok(rows: Seq<Row>, i: int) -> bool {
        rows[i].kind == K::KEYVALUE ==> {
            let key = rows[i].first_child;
            let value = rows[key as int].next_sibling;
            key != NONE && value != NONE && rows[value as int].next_sibling == NONE
        }
    }

    /// The rows of a table that passed: what every reader of one relies on.
    pub open spec fn rows_ok(source: Seq<u8>, strings: Seq<u8>, rows: Seq<Row>, spans_absent: bool) -> bool {
        let n = rows.len() as int;
        &&& 0 < n < NONE
        &&& forall|i: int| 0 <= i < n ==> #[trigger] row_ok(source, strings, rows, i, spans_absent)
        &&& forall|i: int| 0 <= i < n ==> #[trigger] first_child_ok(rows, i, n)
        &&& forall|i: int| 0 <= i < n ==> #[trigger] next_sibling_ok(rows, i, n)
        &&& forall|i: int| 0 <= i < n ==> #[trigger] pair_ok(rows, i)
    }

    /// `b` is `a` but for the child links, which are fig's to fill.
    pub open spec fn same_but_links(a: Seq<Row>, b: Seq<Row>) -> bool {
        &&& a.len() == b.len()
        &&& forall|i: int| 0 <= i < a.len() ==> #[trigger] b[i]
            == (Row { first_child: b[i].first_child, next_sibling: b[i].next_sibling, ..a[i] })
    }

    pub open spec fn anchor_ok(v: View<'_>, f: table::Anchor) -> bool {
        f.node < v.rows@.len() && text_in(v.source@, v.strings@, f.name) && opt_span_in(v.source@, f.start, f.end)
    }

    pub open spec fn tag_ok(v: View<'_>, f: table::Tag) -> bool {
        &&& f.node < v.rows@.len()
        &&& if f.resolved >= table::TAG_KIND { f.resolved < table::TAG_KIND + KIND_TAGS } else { text_in(v.source@, v.strings@, f.text) }
        &&& opt_span_in(v.source@, f.start, f.end)
    }

    pub open spec fn item_sep_ok(v: View<'_>, f: table::ItemSep) -> bool {
        &&& f.node < v.rows@.len()
        &&& v.rows@[f.node as int].kind == K::SEQUENCE
        &&& f.text.len == NONE || text_in(v.source@, v.strings@, f.text)
    }

    pub open spec fn mention_ok(v: View<'_>, f: table::Mention) -> bool {
        f.node < v.rows@.len() && f.kind <= table::MENTION_APPEND && span_in(v.source@, f.start, f.end)
    }

    pub open spec fn span_facts_ok(source: Seq<u8>, n: int, facts: Seq<table::SpanFact>) -> bool {
        forall|k: int| 0 <= k < facts.len() ==>
            (#[trigger] facts[k]).node < n && span_in(source, facts[k].start, facts[k].end)
    }

    /// The side facts of a table that passed.
    pub open spec fn facts_ok(v: View<'_>) -> bool {
        &&& forall|k: int| 0 <= k < v.anchors@.len() ==> #[trigger] anchor_ok(v, v.anchors@[k])
        &&& forall|k: int| 0 <= k < v.tags@.len() ==> #[trigger] tag_ok(v, v.tags@[k])
        &&& span_facts_ok(v.source@, v.rows@.len() as int, v.markers@)
        &&& span_facts_ok(v.source@, v.rows@.len() as int, v.seps@)
        &&& forall|k: int| 0 <= k < v.item_seps@.len() ==> #[trigger] item_sep_ok(v, v.item_seps@[k])
        &&& span_facts_ok(v.source@, v.rows@.len() as int, v.regions@)
        &&& forall|k: int| 0 <= k < v.mentions@.len() ==> #[trigger] mention_ok(v, v.mentions@[k])
    }

    // ── Laws ────────────────────────────────────────────────────────────────

    /// **A walk down or along ends.** Every link leads to a later row, of
    /// which there are finitely many: there is no cycle to follow.
    pub proof fn lemma_links_lead_onward(source: Seq<u8>, strings: Seq<u8>, rows: Seq<Row>, spans_absent: bool, i: int)
        requires
            rows_ok(source, strings, rows, spans_absent),
            0 <= i < rows.len(),
        ensures
            rows[i].first_child != NONE ==> i < rows[i].first_child < rows.len(),
            rows[i].next_sibling != NONE ==> i < rows[i].next_sibling < rows.len(),
    {
        assert(first_child_ok(rows, i, rows.len() as int));
        assert(next_sibling_ok(rows, i, rows.len() as int));
    }

    /// **A scalar has no children.**
    pub proof fn lemma_a_scalar_has_no_children(source: Seq<u8>, strings: Seq<u8>, rows: Seq<Row>, spans_absent: bool, i: int)
        requires
            rows_ok(source, strings, rows, spans_absent),
            0 <= i < rows.len(),
            rows[i].kind != K::SEQUENCE && rows[i].kind != K::MAPPING && rows[i].kind != K::KEYVALUE,
        ensures rows[i].first_child == NONE,
    {
        assert(first_child_ok(rows, i, rows.len() as int));
        if rows[i].first_child != NONE {
            assert(row_ok(source, strings, rows, rows[i].first_child as int, spans_absent));
        }
    }

    /// **No row is lost.** Every row but the root is reached from its parent:
    /// it is the first child, or the next sibling of an earlier one.
    pub proof fn lemma_every_row_is_reached(source: Seq<u8>, strings: Seq<u8>, rows: Seq<Row>, spans_absent: bool, j: int)
        requires
            rows_ok(source, strings, rows, spans_absent),
            0 < j < rows.len(),
        ensures
            rows[rows[j].parent as int].first_child == j
                || exists|i: int| 0 < i < j && rows[i].parent == rows[j].parent && #[trigger] rows[i].next_sibling == j,
    {
        let n = rows.len() as int;
        let p = rows[j].parent as int;
        assert(row_ok(source, strings, rows, j, spans_absent));
        assert(child(rows, p, j));
        assert(first_child_ok(rows, p, n));
        if rows[p].first_child != j {
            lemma_reached_from(rows, p, rows[p].first_child as int, j);
        }
    }

    /// Following siblings from `i`, a child of `p` before `j`, comes to `j`.
    proof fn lemma_reached_from(rows: Seq<Row>, p: int, i: int, j: int)
        requires
            0 < i < j < rows.len(),
            child(rows, p, i),
            child(rows, p, j),
            forall|k: int| 0 <= k < rows.len() ==> #[trigger] next_sibling_ok(rows, k, rows.len() as int),
        ensures exists|k: int| 0 < k < j && rows[k].parent == rows[j].parent && #[trigger] rows[k].next_sibling == j,
        decreases j - i,
    {
        assert(next_sibling_ok(rows, i, rows.len() as int));
        let s = rows[i].next_sibling as int;
        if s != j {
            lemma_reached_from(rows, p, s, j);
        }
    }

    // ── Steps ───────────────────────────────────────────────────────────────

    /// The first `n` rows are linked, and `last` holds each one's last child
    /// among them.
    pub open spec fn linked(rows: Seq<Row>, last: Seq<u32>, n: int) -> bool {
        &&& forall|k: int| 0 <= k < n ==> #[trigger] first_child_ok(rows, k, n)
        &&& forall|k: int| 0 <= k < n ==> #[trigger] next_sibling_ok(rows, k, n)
        &&& forall|k: int| 0 <= k < n ==> #[trigger] last_ok(rows, last, k, n)
        &&& forall|k: int| n <= k < last.len() ==> #[trigger] last[k] == NONE
    }

    pub open spec fn last_ok(rows: Seq<Row>, last: Seq<u32>, p: int, n: int) -> bool {
        let c = last[p];
        if c == NONE {
            rows[p].first_child == NONE
        } else {
            &&& p < c < n
            &&& child(rows, p, c as int)
            &&& rows[p].first_child != NONE
            &&& rows[c as int].next_sibling == NONE
        }
    }

    /// Linking row `i` after its parent's last child, or as its first, keeps
    /// the rows up to it linked.
    pub proof fn lemma_linked_step(rows: Seq<Row>, last: Seq<u32>, rows2: Seq<Row>, last2: Seq<u32>, i: int)
        requires
            0 <= i < rows.len() < NONE,
            rows.len() == last.len(),
            linked(rows, last, i),
            rows[0].parent == NONE,
            i > 0 ==> rows[i].parent < i,
            forall|k: int| 0 < k < i ==> (#[trigger] rows[k]).parent < k,
            ({
                let p = rows[i].parent as int;
                let fresh = rows.update(i, Row { first_child: NONE, next_sibling: NONE, ..rows[i] });
                if i == 0 {
                    rows2 == fresh && last2 == last
                } else {
                    &&& last2 == last.update(p, i as u32)
                    &&& if last[p] != NONE {
                        let b = last[p] as int;
                        rows2 == fresh.update(b, Row { next_sibling: i as u32, ..fresh[b] })
                    } else {
                        rows2 == fresh.update(p, Row { first_child: i as u32, ..fresh[p] })
                    }
                }
            }),
        ensures linked(rows2, last2, i + 1),
    {
        let p = rows[i].parent as int;
        if i > 0 {
            assert(last_ok(rows, last, p, i));
            assert(first_child_ok(rows, p, i));
        }
        assert(rows2.len() == rows.len());
        assert forall|k: int| 0 <= k < rows.len() implies (#[trigger] rows2[k]).parent == rows[k].parent by {}
        assert forall|q: int, j: int| 0 <= j < rows.len() implies #[trigger] child(rows2, q, j) == child(rows, q, j) by {}
        assert forall|k: int| 0 <= k < i + 1 implies #[trigger] first_child_ok(rows2, k, i + 1) by {
            if k < i {
                assert(first_child_ok(rows, k, i));
            }
        }
        assert forall|k: int| 0 <= k < i + 1 implies #[trigger] next_sibling_ok(rows2, k, i + 1) by {
            if k < i {
                assert(next_sibling_ok(rows, k, i));
                let q = rows[k].parent as int;
                assert(rows2[k].parent == q);
                assert(child(rows2, q, i) == (i > 0 && q == p));
                if q == p && k != last[p] {
                    // Something follows it already, or the last would be it.
                    assert(child(rows, p, k));
                    assert(last[p] != NONE);
                    assert(next_sibling_ok(rows, last[p] as int, i));
                    assert(child(rows, p, last[p] as int));
                    assert(rows[k].next_sibling != NONE);
                }
                if rows2[k].next_sibling == NONE {
                    assert forall|j: int| k < j < i + 1 implies !#[trigger] child(rows2, q, j) by {
                        assert(child(rows2, q, j) == child(rows, q, j));
                    }
                } else {
                    let s = rows2[k].next_sibling as int;
                    assert(child(rows2, q, s) == child(rows, q, s));
                    assert forall|j: int| k < j < s implies !#[trigger] child(rows2, q, j) by {
                        assert(child(rows2, q, j) == child(rows, q, j));
                    }
                }
            }
        }
        assert forall|k: int| 0 <= k < i + 1 implies #[trigger] last_ok(rows2, last2, k, i + 1) by {
            if k < i {
                assert(last_ok(rows, last, k, i));
            }
        }
    }

    }
}
