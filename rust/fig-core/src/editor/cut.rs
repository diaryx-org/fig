//! Cutting line-regions out of a source: the byte arithmetic under the
//! whole-container ops in `regions.rs`, proved with
//! [Verus](https://github.com/verus-lang/verus).
//!
//! What is proved is the editor's promise that the bytes an edit does not
//! name stay as they are:
//!
//!   * `normalize` leaves its regions in order and apart, and covering
//!     exactly the positions they covered before.
//!   * `without` is the bytes no region covers, each once and in order.
//!   * `relocated` is those bytes with the covered ones, together and in
//!     order, at the destination: nothing is lost and nothing written twice
//!     but the newlines that make a blank line.
//!
//! The code that runs is the code that is proved. A function's contract is
//! its `verus_spec` attribute, and the words the contracts are written in are
//! the `proof` module at the end; both are behind `verus_keep_ghost`, a cfg
//! only Verus sets, so an ordinary build sees plain Rust. `cargo xtask
//! proofs` hands Verus this file alone, as a crate, so it names nothing of
//! fig's.
//!
//! One thing is taken on trust: that `sort_by_key` sorts (`sort_by_start`).

#![cfg_attr(verus_keep_ghost, feature(proc_macro_hygiene, cfg_eval))]

#[cfg(verus_keep_ghost)]
#[allow(unused_imports)]
use vstd::prelude::*;

/// A source range `[start, end)`; line-aligned, and belonging to one logical
/// container's subtree, as `regions.rs` makes them. A range that ends at or
/// before its start covers nothing.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub start: usize,
    pub end: usize,
}

#[cfg_attr(verus_keep_ghost, verus_verify(external_body))]
#[cfg_attr(verus_keep_ghost, verus_spec(
    ensures
        final(regions)@.to_multiset() == old(regions)@.to_multiset(),
        proof::sorted(final(regions)@),
))]
fn sort_by_start(regions: &mut Vec<Region>) {
    regions.sort_by_key(|r| r.start);
}

/// Sort `regions` by start and coalesce them, in place, into a disjoint,
/// ascending set.
///
/// `merge_touching` decides whether two regions that meet exactly — one's
/// `end` is the next's `start` — become one. False keeps each region's own
/// start, for a caller that addresses it; a merged region hides it. A splice
/// is insensitive to the choice, because a zero-width gap between touching
/// regions copies nothing.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(
    ensures
        proof::sorted(final(regions)@),
        proof::apart(final(regions)@, merge_touching),
        forall|p: int| proof::covered(final(regions)@, p) == proof::covered(old(regions)@, p),
))]
pub fn normalize(regions: &mut Vec<Region>, merge_touching: bool) {
    #[cfg(verus_keep_ghost)]
    proof_decl! {
        let ghost given = regions@;
    }
    sort_by_start(regions);
    #[cfg(verus_keep_ghost)]
    proof! {
        proof::lemma_same_regions_cover_the_same(given, regions@);
    }
    if regions.is_empty() {
        return;
    }
    #[cfg(verus_keep_ghost)]
    proof_decl! {
        let ghost all = regions@;
    }
    #[cfg(verus_keep_ghost)]
    proof! {
        assert forall|p: int| proof::covered(all.take(1), p) == #[trigger] proof::covered(regions@.take(1), p) by {}
    }
    let mut w: usize = 0;
    let mut i: usize = 1;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            w < i <= regions@.len(),
            regions@.len() == all.len(),
            proof::sorted(all),
            forall|j: int| i <= j < all.len() ==> #[trigger] regions@[j] == all[j],
            regions@[w as int].start <= all[i - 1].start,
            proof::sorted(regions@.take(w + 1)),
            proof::apart(regions@.take(w + 1), merge_touching),
            forall|p: int| proof::covered(regions@.take(w + 1), p) == #[trigger] proof::covered(all.take(i as int), p),
        decreases regions@.len() - i,
    ))]
    while i < regions.len() {
        #[cfg(verus_keep_ghost)]
        proof_decl! {
            let ghost before = regions@.take(w + 1);
        }
        let r = regions[i];
        let last = regions[w];
        let overlaps = if merge_touching { r.start <= last.end } else { r.start < last.end };
        if overlaps {
            let end = if r.end > last.end { r.end } else { last.end };
            regions[w] = Region { start: last.start, end };
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(r == all[i as int] && all[i - 1].start <= all[i as int].start);
                assert(before.last() == last);
                proof::lemma_coalesced(before, r, regions@[w as int], merge_touching);
                assert(regions@.take(w + 1) =~= before.drop_last().push(regions@[w as int]));
                assert forall|p: int| #[trigger] proof::covered(regions@.take(w + 1), p) == (proof::covered(before, p) || proof::holds(r, p)) by {}
            }
        } else {
            w += 1;
            regions[w] = r;
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(regions@.take(w + 1) =~= before.push(r));
                proof::lemma_covered_push(before, r);
                assert forall|p: int| #[trigger] proof::covered(regions@.take(w + 1), p) == (proof::covered(before, p) || proof::holds(r, p)) by {}
            }
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(all.take(i + 1) =~= all.take(i as int).push(r));
            proof::lemma_covered_push(all.take(i as int), r);
            assert forall|p: int| proof::covered(regions@.take(w + 1), p) == #[trigger] proof::covered(all.take(i + 1), p) by {
                assert(proof::covered(before, p) == proof::covered(all.take(i as int), p));
                assert(proof::covered(regions@.take(w + 1), p) == (proof::covered(before, p) || proof::holds(r, p)));
            }
        }
        i += 1;
    }
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(all.take(i as int) =~= all);
    }
    regions.truncate(w + 1);
}

/// Append to `out` the bytes of `source[from..to]` that `regions` cover, when
/// `inside`, or else the ones they do not. `regions` are in order of their
/// starts; they may overlap, or reach past the range.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(
    requires
        from <= to <= source@.len(),
        proof::sorted(regions@),
    ensures
        final(out)@ == old(out)@ + proof::select(source@, regions@, from as int, to as int, inside),
))]
pub fn select_into(out: &mut Vec<u8>, source: &[u8], regions: &[Region], from: usize, to: usize, inside: bool) {
    #[cfg(verus_keep_ghost)]
    proof_decl! {
        let ghost given = out@;
    }
    let mut pos = from;
    let mut i: usize = 0;
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(given + proof::select(source@, regions@, from as int, from as int, inside) =~= given);
    }
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            from <= pos <= to <= source@.len(),
            i <= regions@.len(),
            proof::sorted(regions@),
            pos == to || forall|j: int| 0 <= j < i ==> (#[trigger] regions@[j]).end <= pos,
            out@ == given + proof::select(source@, regions@, from as int, pos as int, inside),
        decreases regions@.len() - i,
    ))]
    while i < regions.len() {
        let r = regions[i];
        // Up to the region's start, nothing covers the source.
        let start = if r.start < to { r.start } else { to };
        if start > pos {
            if !inside {
                out.extend_from_slice(&source[pos..start]);
            }
            #[cfg(verus_keep_ghost)]
            proof! {
                proof::lemma_select_run(source@, regions@, from as int, pos as int, start as int, inside, false);
            }
            pos = start;
        }
        // From there to its end, the region does.
        let end = if r.end < to { r.end } else { to };
        if end > pos {
            if inside {
                out.extend_from_slice(&source[pos..end]);
            }
            #[cfg(verus_keep_ghost)]
            proof! {
                assert forall|p: int| pos <= p < end implies proof::covered(regions@, p) by {
                    assert(proof::holds(regions@[i as int], p));
                }
                proof::lemma_select_run(source@, regions@, from as int, pos as int, end as int, inside, true);
            }
            pos = end;
        }
        i += 1;
    }
    if !inside {
        out.extend_from_slice(&source[pos..to]);
    }
    #[cfg(verus_keep_ghost)]
    proof! {
        proof::lemma_select_run(source@, regions@, from as int, pos as int, to as int, inside, false);
    }
}

/// `source` with `regions`, in order of their starts, cut out.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    requires proof::sorted(regions@),
    ensures r@ == proof::kept(source@, regions@),
))]
pub fn without(source: &[u8], regions: &[Region]) -> Vec<u8> {
    let mut out = Vec::with_capacity(source.len());
    select_into(&mut out, source, regions, 0, source.len(), false);
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(out@ =~= proof::kept(source@, regions@));
    }
    out
}

/// The bytes of `source` that `regions`, in order of their starts, cover:
/// what `without` leaves out.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    requires proof::sorted(regions@),
    ensures r@ == proof::taken(source@, regions@),
))]
pub fn within(source: &[u8], regions: &[Region]) -> Vec<u8> {
    let mut out = Vec::new();
    select_into(&mut out, source, regions, 0, source.len(), true);
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(out@ =~= proof::taken(source@, regions@));
    }
    out
}

/// Append `block` to `out` separated from any preceding content by a blank
/// line: two newlines, of which `out` may already end in one or both. `block`
/// is appended verbatim (it already ends in a newline). Used when relocating
/// a container so it reads as its own section at the destination.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(
    ensures final(out)@ == old(out)@ + proof::blank_between(old(out)@, block@) + block@,
))]
pub fn append_with_blank_before(out: &mut Vec<u8>, block: &[u8]) {
    #[cfg(verus_keep_ghost)]
    proof_decl! {
        let ghost given = out@;
    }
    if block.len() == 0 {
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(given + proof::blank_between(given, block@) + block@ =~= given);
        }
        return;
    }
    let n = out.len();
    if n > 0 {
        if out[n - 1] != b'\n' {
            out.push(b'\n');
            out.push(b'\n');
        } else if n < 2 || out[n - 2] != b'\n' {
            out.push(b'\n');
        }
    }
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(out@ =~= given + proof::blank_between(given, block@));
    }
    out.extend_from_slice(block);
}

/// `source` with the bytes `used` covers — a container's regions, in order of
/// their starts — taken from where they are and written together at `dest_at`,
/// set off from what precedes them by a blank line. What lies between the
/// regions stays put.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r =>
    requires
        dest_at <= source@.len(),
        proof::sorted(used@),
    ensures
        r@ == proof::moved(source@, used@, dest_at as int),
))]
pub fn relocated(source: &[u8], used: &[Region], dest_at: usize) -> Vec<u8> {
    let block = within(source, used);
    let mut out = Vec::with_capacity(source.len());
    select_into(&mut out, source, used, 0, dest_at, false);
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(out@ =~= proof::select(source@, used@, 0, dest_at as int, false));
    }
    append_with_blank_before(&mut out, &block);
    select_into(&mut out, source, used, dest_at, source.len(), false);
    out
}

/// What the contracts above say, and the laws that follow from it. Compiled
/// only by Verus.
#[cfg(verus_keep_ghost)]
pub mod proof {
    use super::Region;
    use vstd::prelude::*;

    verus! {

    /// Whether `r` covers position `p`.
    pub open spec fn holds(r: Region, p: int) -> bool {
        r.start <= p < r.end
    }

    /// Whether any of `regions` covers position `p`.
    pub open spec fn covered(regions: Seq<Region>, p: int) -> bool {
        exists|i: int| 0 <= i < regions.len() && holds(#[trigger] regions[i], p)
    }

    /// In order of their starts.
    pub open spec fn sorted(regions: Seq<Region>) -> bool {
        forall|i: int, j: int| 0 <= i <= j < regions.len() ==> (#[trigger] regions[i]).start <= (#[trigger] regions[j]).start
    }

    /// Each ends by the start of every later one — before it, where touching
    /// regions were merged.
    pub open spec fn apart(regions: Seq<Region>, merge_touching: bool) -> bool {
        forall|i: int, j: int| 0 <= i < j < regions.len() ==>
            (#[trigger] regions[i]).end <= (#[trigger] regions[j]).start - (if merge_touching { 1int } else { 0 })
    }

    /// The bytes of `s[from..to]` at covered positions, when `inside`, or
    /// else at uncovered ones: each once, in order.
    pub open spec fn select(s: Seq<u8>, regions: Seq<Region>, from: int, to: int, inside: bool) -> Seq<u8>
        decreases to - from,
    {
        if to <= from {
            Seq::empty()
        } else {
            let rest = select(s, regions, from, to - 1, inside);
            if covered(regions, to - 1) == inside { rest.push(s[to - 1]) } else { rest }
        }
    }

    /// The bytes of `s` no region covers.
    pub open spec fn kept(s: Seq<u8>, regions: Seq<Region>) -> Seq<u8> {
        select(s, regions, 0, s.len() as int, false)
    }

    /// The bytes of `s` some region covers.
    pub open spec fn taken(s: Seq<u8>, regions: Seq<Region>) -> Seq<u8> {
        select(s, regions, 0, s.len() as int, true)
    }

    /// The newlines that must follow `before` for `block` to stand after a
    /// blank line: none at the start of the file, nor before nothing.
    pub open spec fn blank_between(before: Seq<u8>, block: Seq<u8>) -> Seq<u8> {
        let n = before.len();
        if block.len() == 0 || n == 0 {
            seq![]
        } else if before[n - 1] != 10u8 {
            seq![10u8, 10u8]
        } else if n < 2 || before[n - 2] != 10u8 {
            seq![10u8]
        } else {
            seq![]
        }
    }

    /// `s` with the covered bytes moved to `dest`, after a blank line.
    pub open spec fn moved(s: Seq<u8>, regions: Seq<Region>, dest: int) -> Seq<u8> {
        let before = select(s, regions, 0, dest, false);
        let block = taken(s, regions);
        before + blank_between(before, block) + block + select(s, regions, dest, s.len() as int, false)
    }

    // ── Laws ────────────────────────────────────────────────────────────────

    /// **Nothing is lost and nothing is doubled.** The bytes kept and the
    /// bytes taken are together the bytes there were.
    pub proof fn lemma_kept_and_taken_are_all(s: Seq<u8>, regions: Seq<Region>)
        ensures kept(s, regions).to_multiset().add(taken(s, regions).to_multiset()) == s.to_multiset(),
    {
        lemma_partition(s, regions, s.len() as int);
        assert(s.take(s.len() as int) =~= s);
    }

    /// **A move loses nothing.** A relocated source is the bytes there were,
    /// and at most the two newlines of a blank line.
    pub proof fn lemma_a_move_loses_nothing(s: Seq<u8>, regions: Seq<Region>, dest: int)
        requires 0 <= dest <= s.len(),
        ensures ({
            let blank = blank_between(select(s, regions, 0, dest, false), taken(s, regions));
            &&& blank.len() <= 2
            &&& forall|i: int| 0 <= i < blank.len() ==> blank[i] == 10u8
            &&& moved(s, regions, dest).to_multiset() == s.to_multiset().add(blank.to_multiset())
        }),
    {
        let before = select(s, regions, 0, dest, false);
        let after = select(s, regions, dest, s.len() as int, false);
        let block = taken(s, regions);
        let blank = blank_between(before, block);
        lemma_select_split(s, regions, 0, dest, s.len() as int, false);
        lemma_kept_and_taken_are_all(s, regions);
        vstd::seq_lib::lemma_multiset_commutative(before, after);
        vstd::seq_lib::lemma_multiset_commutative(before, blank);
        vstd::seq_lib::lemma_multiset_commutative(before + blank, block);
        vstd::seq_lib::lemma_multiset_commutative(before + blank + block, after);
        assert(moved(s, regions, dest).to_multiset() =~= s.to_multiset().add(blank.to_multiset()));
    }

    /// **Normalizing does not change a splice.** Regions that cover the same
    /// positions select the same bytes, however they are cut up.
    pub proof fn lemma_only_coverage_matters(s: Seq<u8>, a: Seq<Region>, b: Seq<Region>, from: int, to: int, inside: bool)
        requires forall|p: int| covered(a, p) == covered(b, p),
        ensures select(s, a, from, to, inside) == select(s, b, from, to, inside),
        decreases to - from,
    {
        if to > from {
            lemma_only_coverage_matters(s, a, b, from, to - 1, inside);
        }
    }

    // ── Steps ───────────────────────────────────────────────────────────────

    proof fn lemma_partition(s: Seq<u8>, regions: Seq<Region>, to: int)
        requires 0 <= to <= s.len(),
        ensures
            select(s, regions, 0, to, false).to_multiset().add(select(s, regions, 0, to, true).to_multiset())
                == s.take(to).to_multiset(),
        decreases to,
    {
        broadcast use vstd::seq_lib::group_to_multiset_ensures;
        if to > 0 {
            lemma_partition(s, regions, to - 1);
            assert(s.take(to) =~= s.take(to - 1).push(s[to - 1]));
            assert(select(s, regions, 0, to, false).to_multiset().add(select(s, regions, 0, to, true).to_multiset())
                =~= s.take(to).to_multiset());
        } else {
            assert(s.take(to) =~= Seq::<u8>::empty());
            assert(select(s, regions, 0, to, false).to_multiset().add(select(s, regions, 0, to, true).to_multiset())
                =~= s.take(to).to_multiset());
        }
    }

    pub proof fn lemma_select_split(s: Seq<u8>, regions: Seq<Region>, from: int, mid: int, to: int, inside: bool)
        requires from <= mid <= to,
        ensures select(s, regions, from, to, inside)
            == select(s, regions, from, mid, inside) + select(s, regions, mid, to, inside),
        decreases to - mid,
    {
        if to > mid {
            lemma_select_split(s, regions, from, mid, to - 1, inside);
        }
        assert(select(s, regions, from, to, inside)
            =~= select(s, regions, from, mid, inside) + select(s, regions, mid, to, inside));
    }

    /// A run `[pos, to)` covered throughout, or nowhere, is selected whole or
    /// not at all.
    pub proof fn lemma_select_run(s: Seq<u8>, regions: Seq<Region>, from: int, pos: int, to: int, inside: bool, cover: bool)
        requires
            0 <= from <= pos <= to <= s.len(),
            forall|p: int| pos <= p < to ==> #[trigger] covered(regions, p) == cover,
        ensures
            select(s, regions, from, to, inside) == select(s, regions, from, pos, inside)
                + if cover == inside { s.subrange(pos, to) } else { Seq::empty() },
        decreases to - pos,
    {
        if to > pos {
            lemma_select_run(s, regions, from, pos, to - 1, inside, cover);
            assert(covered(regions, to - 1) == cover);
        }
        assert(select(s, regions, from, to, inside) =~= select(s, regions, from, pos, inside)
            + if cover == inside { s.subrange(pos, to) } else { Seq::empty() });
    }

    /// The same regions in another order cover the same positions.
    pub proof fn lemma_same_regions_cover_the_same(a: Seq<Region>, b: Seq<Region>)
        requires a.to_multiset() == b.to_multiset(),
        ensures forall|p: int| covered(a, p) == covered(b, p),
    {
        broadcast use vstd::seq_lib::group_to_multiset_ensures;
        assert forall|p: int| covered(a, p) == covered(b, p) by {
            if covered(a, p) {
                let i = choose|i: int| 0 <= i < a.len() && holds(#[trigger] a[i], p);
                a.to_multiset_ensures();
                b.to_multiset_ensures();
                assert(a.contains(a[i]));
                assert(a.to_multiset().count(a[i]) > 0);
                assert(b.contains(a[i]));
            }
            if covered(b, p) {
                let i = choose|i: int| 0 <= i < b.len() && holds(#[trigger] b[i], p);
                a.to_multiset_ensures();
                b.to_multiset_ensures();
                assert(b.contains(b[i]));
                assert(b.to_multiset().count(b[i]) > 0);
                assert(a.contains(b[i]));
            }
        }
    }

    pub proof fn lemma_covered_push(regions: Seq<Region>, r: Region)
        ensures forall|p: int| #[trigger] covered(regions.push(r), p) == (covered(regions, p) || holds(r, p)),
    {
        assert forall|p: int| #[trigger] covered(regions.push(r), p) == (covered(regions, p) || holds(r, p)) by {
            let more = regions.push(r);
            if covered(regions, p) {
                let i = choose|i: int| 0 <= i < regions.len() && holds(#[trigger] regions[i], p);
                assert(more[i] == regions[i]);
            }
            if holds(r, p) {
                assert(more[regions.len() as int] == r);
            }
            if covered(more, p) {
                let i = choose|i: int| 0 <= i < more.len() && holds(#[trigger] more[i], p);
                if i < regions.len() {
                    assert(regions[i] == more[i]);
                }
            }
        }
    }

    /// Growing the last region over `r`, which starts within it or at its
    /// end, covers what the two did, and leaves the regions in order.
    pub proof fn lemma_coalesced(regions: Seq<Region>, r: Region, grown: Region, merge_touching: bool)
        requires
            regions.len() > 0,
            sorted(regions),
            apart(regions, merge_touching),
            regions.last().start <= r.start <= regions.last().end,
            grown.start == regions.last().start,
            grown.end == if r.end > regions.last().end { r.end } else { regions.last().end },
        ensures
            sorted(regions.drop_last().push(grown)),
            apart(regions.drop_last().push(grown), merge_touching),
            forall|p: int| #[trigger] covered(regions.drop_last().push(grown), p) == (covered(regions, p) || holds(r, p)),
    {
        let rest = regions.drop_last();
        let last = regions.last();
        assert(regions =~= rest.push(last));
        lemma_covered_push(rest, last);
        lemma_covered_push(rest, grown);
        assert forall|p: int| #[trigger] covered(rest.push(grown), p) == (covered(regions, p) || holds(r, p)) by {
            assert(covered(rest.push(last), p) == (covered(rest, p) || holds(last, p)));
        }
    }

    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(start: usize, end: usize) -> Region {
        Region { start, end }
    }

    #[test]
    fn normalize_sorts_and_coalesces() {
        let mut rs = vec![r(10, 20), r(0, 5), r(5, 8), r(15, 25)];
        normalize(&mut rs, true);
        assert_eq!([r(0, 8), r(10, 25)], &rs[..]);
        let mut rs = vec![r(5, 8), r(0, 5)];
        normalize(&mut rs, false);
        assert_eq!([r(0, 5), r(5, 8)], &rs[..]);
        let mut rs = vec![];
        normalize(&mut rs, true);
        assert!(rs.is_empty());
    }

    #[test]
    fn a_cut_splits_a_source_into_what_stays_and_what_goes() {
        let used = [r(1, 3), r(5, 6)];
        assert_eq!(b"0346789", &without(b"0123456789", &used)[..]);
        assert_eq!(b"125", &within(b"0123456789", &used)[..]);
    }

    #[test]
    fn a_relocated_block_stands_after_one_blank_line() {
        let used = [r(0, 2), r(4, 6)];
        assert_eq!(b"b\nd\n\na\nc\n", &relocated(b"a\nb\nc\nd\n", &used, 8)[..]);
        assert_eq!(b"a\nc\nb\nd\n", &relocated(b"a\nb\nc\nd\n", &used, 0)[..]);
        assert_eq!(b"b\n\na\nc\nd\n", &relocated(b"a\nb\nc\nd\n", &used, 4)[..]);
    }

    #[test]
    fn append_with_blank_before_leaves_exactly_one_blank_line() {
        for before in [&b"a"[..], b"a\n", b"a\n\n"] {
            let mut out = before.to_vec();
            append_with_blank_before(&mut out, b"b\n");
            assert_eq!(b"a\n\nb\n", &out[..]);
        }
    }
}
