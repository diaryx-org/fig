//! The `edit` target: a few edits to a document, each held to what the editor
//! promises of it.
//!
//! The editor reads every splice back and rolls back one that changed a value
//! it was not asked to change. What it does not read back is what no value
//! shows: a comment that went with another entry's lines, or bytes elsewhere
//! that came out different. So those are what is asserted here:
//!
//!   * a refused edit leaves the source as it was;
//!   * the document held after an edit is the one its source parses to,
//!     comments included;
//!   * a comment's text is lost only with what it is on or in: a delete takes
//!     the deleted entry's, a value replaced takes those inside it, and nothing
//!     else takes any. None is written twice;
//!   * a scalar replaced leaves every byte before and after it, but blanks;
//!   * an insert keeps every byte there was, in order, but for blanks; and a
//!     move or reorder keeps each as many times, but for the separators.
//!
//! An input is one byte that picks the dialect, one that says how many edits
//! follow, three for each (`Edit`), and then the document.

use fig_core::editor::{splice, Editor};
use fig_core::kit::ast::{Builder, NodeId, NodeKind, PathSegment, SerializeOptions, AST};
use fig_core::kit::document::Document;
use fig_core::kit::span::Span;
use fig_core::registry::{self, Entry};
use fig_core::Error;

/// The most edits one input makes: enough for one to meet what another left.
const MAX_EDITS: usize = 4;

/// One edit: what to do, and two numbers that pick where.
#[derive(Debug, Clone, Copy)]
struct Edit {
    op: u8,
    at: u8,
    to: u8,
}

/// The number of operations `make` knows.
pub(crate) const OPS: u8 = 15;

/// A path the editor takes, owned.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Key(Vec<u8>),
    Index(usize),
}

fn borrowed(path: &[Step]) -> Vec<PathSegment<'_>> {
    path.iter()
        .map(|s| match s {
            Step::Key(k) => PathSegment::Key(k),
            Step::Index(i) => PathSegment::Index(*i),
        })
        .collect()
}

/// What an edit that was made must have kept.
#[derive(Debug, Default)]
struct Kept {
    /// The node whose comments may go, with every node under it.
    gone: Option<NodeId>,
    /// The parts of the source whose comments may go.
    cut: Vec<Span>,
    /// The scalar replaced.
    replaced: Option<Span>,
    /// Where the line of the entry it is the value of begins.
    entry: usize,
    /// The string written, which may hold a comment's text.
    wrote: Vec<u8>,
    bytes: Bytes,
}

#[derive(Debug, Default, PartialEq, Eq)]
enum Bytes {
    /// Not looked at: an edit that may respell what is around it.
    #[default]
    Any,
    /// All of them, in order.
    InOrder,
    /// All of them.
    Counted,
}

pub fn edit(input: &[u8]) {
    let (reg, dialects) = super::bundle();
    let [dialect, count, rest @ ..] = input else { return };
    let Some(entry) = reg.entry_by_name(dialects[*dialect as usize % dialects.len()]) else { return };
    if !entry.caps().edit {
        return;
    }
    let count = 1 + *count as usize % MAX_EDITS;
    if rest.len() < 3 * count {
        return;
    }
    let (edits, source) = rest.split_at(3 * count);
    let mut ed = Editor::new(entry.lang(), entry.dialect);
    if ed.init(source).is_err() {
        return;
    }
    for e in edits.chunks_exact(3) {
        let e = Edit { op: e[0] % OPS, at: e[1], to: e[2] };
        let before = ed.source().to_vec();
        let Ok(doc) = ed.get_parsed().cloned() else { return };
        let Some((what, made, kept)) = make(&mut ed, &entry, &doc, e) else { continue };
        let context = |problem: &str| {
            format!(
                "{}: {what}: {problem}\n--- before\n{}\n--- after\n{}\n---",
                entry.name,
                String::from_utf8_lossy(&before),
                String::from_utf8_lossy(ed.source())
            )
        };
        if let Err(e) = made {
            assert!(before == ed.source(), "{}", context(&format!("refused with {e:?}, but the source changed")));
            continue;
        }
        check(&ed, &entry, &before, &doc, &kept).unwrap_or_else(|problem| panic!("{}", context(&problem)));
    }
}

fn check(ed: &Editor<'_>, entry: &Entry, before: &[u8], doc: &Document, kept: &Kept) -> Result<(), String> {
    let after = ed.source();
    let held = ed.get_parsed().map_err(|e| format!("no document after it: {e:?}"))?;
    let fresh = entry.parse(after).map_err(|e| format!("the result does not parse: {e:?}"))?;
    if !held.ast.eql(&fresh.ast) || !held.ast.comments_eql(&fresh.ast) {
        return Err("the document held is not the one the source parses to".into());
    }

    // A comment is lost when both the parse and the source have fewer of it: a
    // parse leaves some unbound (one beside an entry a later one shadows, say),
    // and a source may hold a comment's text where it is no comment.
    let is = dense(after);
    let (was_lines, is_lines) = (dense_lines(before), dense_lines(after));
    let (bound_was, bound_is) = (comments(&doc.ast, None), comments(&fresh.ast, None));
    let bound_gone = kept.gone.map(|n| comments(&doc.ast, Some(n))).unwrap_or_default();
    for c in bound_was.iter().filter(|c| !c.is_empty()) {
        let bound = |of: &[Vec<u8>]| of.iter().filter(|b| *b == c).count();
        let cut: usize = kept.cut.iter().map(|s| times(&dense_lines(&before[s.start..s.end]), c)).sum();
        let may_go = cut.max(bound(&bound_gone));
        let (had, has) = (times(&was_lines, c), times(&is_lines, c));
        if has + may_go < had && bound(&bound_is) + may_go < bound(&bound_was) {
            return Err(format!("the comment {:?} is lost", String::from_utf8_lossy(c)));
        }
        if has > had + times(&dense_lines(&kept.wrote), c) && bound(&bound_is) > bound(&bound_was) {
            return Err(format!("the comment {:?} is written twice", String::from_utf8_lossy(c)));
        }
    }

    if let Some(s) = kept.replaced {
        // Up to the entry's line, that is, and from the end of the scalar: a
        // comment inside the old value may now stand above the entry.
        let line = splice::line_start_before(before, s.start);
        // It may also end the line, past what closes there (`{a: &x # c` over
        // `v}` leaves `{a: 7} # c`).
        let (closing, rest) = before[s.end..].split_at(splice::line_end_after(before, s.end) - s.end);
        let rest = dense(rest);
        let ends = is.ends_with(&dense(&before[s.end..]))
            || is.strip_suffix(&rest[..]).is_some_and(|is| {
                bound_was.iter().any(|c| {
                    let marker = entry.syntax_or_default().comments.trailing.map_or(&b""[..], |m| m.open);
                    is.ends_with(&[&dense(closing)[..], marker, &dense(c)[..]].concat())
                })
            });
        if !is.starts_with(&dense(&before[..kept.entry.min(line)])) || !ends {
            return Err("bytes outside the scalar changed".into());
        }
    }
    match kept.bytes {
        Bytes::Any => {}
        Bytes::InOrder => {
            let mut rest = after.iter();
            if let Some(b) = before.iter().filter(|b| !blank(**b)).find(|b| !rest.any(|a| a == *b)) {
                return Err(format!("bytes were lost, or changed places, by a {:?}", *b as char));
            }
        }
        Bytes::Counted => {
            for b in 0..=u8::MAX {
                let n = |s: &[u8]| s.iter().filter(|x| **x == b).count();
                if !blank(b) && b != b',' && b != b';' && n(before) != n(after) {
                    return Err(format!("{:?} was written {} times, and is now {}", b as char, n(before), n(after)));
                }
            }
        }
    }
    Ok(())
}

fn blank(b: u8) -> bool {
    b.is_ascii_whitespace()
}

/// `s` without its blanks, which an edit may indent or align a line by.
fn dense(s: &[u8]) -> Vec<u8> {
    s.iter().copied().filter(|b| !blank(*b)).collect()
}

/// `dense`, but for one `\n` where lines end: a comment's text is not found in
/// two lines that only read as it when they are joined.
fn dense_lines(s: &[u8]) -> Vec<u8> {
    let lines: Vec<Vec<u8>> = s.split(|b| matches!(b, b'\n' | b'\r')).map(dense).filter(|l| !l.is_empty()).collect();
    lines.join(&b'\n')
}

/// How many times `one` stands in `all`, no two of them sharing a byte.
fn times(all: &[u8], one: &[u8]) -> usize {
    let (mut i, mut n) = (0, 0);
    while i + one.len() <= all.len() {
        if all[i..].starts_with(one) {
            n += 1;
            i += one.len();
        } else {
            i += 1;
        }
    }
    n
}

/// Every comment of `ast`, or of the nodes at and under `top`: its text, less
/// its blanks.
fn comments(ast: &AST, top: Option<NodeId>) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for id in 0..ast.node_count() as NodeId {
        if top.is_some_and(|t| !within(ast, id, t)) {
            continue;
        }
        let c = ast.comments(id);
        for c in c.leading.iter().chain(c.trailing.iter()).chain(c.dangling.iter()) {
            out.push(dense_lines(c.text));
        }
    }
    out
}

fn within(ast: &AST, id: NodeId, top: NodeId) -> bool {
    let mut cur = Some(id);
    while let Some(c) = cur {
        if c == top {
            return true;
        }
        cur = ast.parent_of(c);
    }
    false
}

fn children(ast: &AST, id: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut cur = ast.child(&ast.node(id)).ok().flatten();
    while let Some(c) = cur {
        out.push(c.id);
        cur = ast.next(&c);
    }
    out
}

/// The path to the entry, item or root `id`, when names and indices reach it:
/// not under a key that is no string, nor a second entry of one name.
fn path_to(ast: &AST, id: NodeId) -> Option<Vec<Step>> {
    let mut path = Vec::new();
    let mut cur = id;
    while let Some(p) = ast.parent_of(cur) {
        match (ast.kind_of(p), ast.kind_of(cur)) {
            (NodeKind::Mapping(_), NodeKind::KeyValue(kv)) => match ast.kind_of(kv.key) {
                NodeKind::String(k) => path.push(Step::Key(k.to_vec())),
                _ => return None,
            },
            (NodeKind::Sequence(_), _) => path.push(Step::Index(children(ast, p).iter().position(|c| *c == cur)?)),
            _ => {}
        }
        cur = p;
    }
    path.reverse();
    let reached = ast.get_node_by_path(&borrowed(&path)).ok()?;
    (reached.id == id).then_some(path)
}

/// The value of an entry, or the node itself.
fn value_of(ast: &AST, id: NodeId) -> NodeId {
    match ast.kind_of(id) {
        NodeKind::KeyValue(kv) => kv.value,
        _ => id,
    }
}

/// What may go with `id` when it is deleted: `id`, or the farthest node above
/// it that holds nothing else, which a format may only imply (TOML's `a.b = 1`
/// is all that makes `a`).
fn alone_under(ast: &AST, id: NodeId) -> NodeId {
    let mut top = id;
    while let Some(p) = ast.parent_of(top) {
        let only = match ast.kind_of(p) {
            NodeKind::KeyValue(_) => true,
            _ => children(ast, p).len() == 1,
        };
        if !only {
            break;
        }
        top = p;
    }
    top
}

/// A value as the dialect spells one written into a document.
fn spelled(entry: &Entry, build: impl FnOnce(&mut Builder) -> Result<NodeId, Error>) -> Option<Vec<u8>> {
    let mut b = Builder::init();
    let root = build(&mut b).ok()?;
    let ast = b.finish(root).ok()?;
    let options = SerializeOptions { splice: true, flow: true, ..SerializeOptions::default() };
    let mut out = Vec::new();
    registry::print_node_with(entry, &ast, root, &options, &mut out).ok()?;
    if out.last() == Some(&b'\n') {
        out.pop();
    }
    Some(out)
}

/// What a delete of `id` may take: the entry, from the comment block on the
/// lines above it through its last line, or up to a neighbour on that line.
fn deleted(ed: &Editor<'_>, entry: &Entry, doc: &Document, id: NodeId) -> Kept {
    let ast = &doc.ast;
    let source = ed.source();
    let top = alone_under(ast, id);
    let mut cut = Vec::new();
    for id in [id, top] {
        let node = ast.node(id);
        let span = doc.span_of(id);
        let own = doc.marker_span(&node).map_or(span.start, |m| m.start.min(span.start));
        let line = splice::line_start_before(source, own);
        let start = splice::comment_block_start(source, line, &entry.syntax_or_default()).min(own);
        let last = span.end.saturating_sub(1).max(span.start);
        let mut end = splice::line_end_after(source, past_block_comments(source, last, span.end, entry));
        if let Some(next) = ast.next(&node) {
            let next = doc.marker_span(&next).unwrap_or(doc.span_of(next.id));
            end = end.min(next.start.max(span.end));
        }
        cut.push(Span::new(start, end));
        let value = ast.node(value_of(ast, id));
        if doc.is_section(&value) {
            cut.extend(ed.gather_regions(doc, value, true).iter().map(|r| Span::new(r.start, r.end)));
        }
    }
    Kept { gone: Some(top), cut, ..Kept::default() }
}

/// Where the block comments after the entry that ends at `end` end, with its
/// separator, or `last` when there are none: they may end on a later line.
fn past_block_comments(source: &[u8], last: usize, end: usize, entry: &Entry) -> usize {
    let Some(block) = entry.syntax_or_default().comments.block.filter(|b| !b.close.is_empty()) else { return last };
    let (mut at, mut i) = (last, end);
    while i < source.len() {
        if matches!(source[i], b' ' | b'\t' | b',') {
            i += 1;
        } else if source[i..].starts_with(block.open) {
            let text = i + block.open.len();
            let Some(close) = source[text..].windows(block.close.len()).position(|w| w == block.close) else { break };
            i = text + close + block.close.len();
            at = i - 1;
        } else {
            break;
        }
    }
    at
}

type Made = (String, Result<(), Error>, Kept);

/// Make `e`, on whatever in `doc` its numbers pick; `None` when they pick
/// nothing it can be made on.
fn make(ed: &mut Editor<'_>, entry: &Entry, doc: &Document, e: Edit) -> Option<Made> {
    let ast = &doc.ast;
    let (at, to) = (e.at as usize, e.to as usize);
    // figl writes an item's place in the lines of the items after it, and a
    // name in every header under it.
    let respells = entry.name.starts_with("figl");
    let strict = |b: Bytes| if respells { Bytes::Any } else { b };
    // Entries, items and the root: what a path can name.
    let named: Vec<NodeId> = (0..ast.node_count() as NodeId)
        .filter(|id| match ast.parent_of(*id) {
            None => *id == ast.root,
            Some(p) => !matches!(ast.kind_of(p), NodeKind::KeyValue(_)),
        })
        .collect();
    let pick = |n: usize, want: &dyn Fn(NodeId) -> bool| {
        let of: Vec<NodeId> = named.iter().copied().filter(|id| want(*id)).collect();
        if of.is_empty() { None } else { Some(of[n % of.len()]) }
    };
    let is_map = |id: NodeId| matches!(ast.kind_of(value_of(ast, id)), NodeKind::Mapping(_));
    let is_seq = |id: NodeId| matches!(ast.kind_of(value_of(ast, id)), NodeKind::Sequence(_));
    let is_entry = |id: NodeId| matches!(ast.kind_of(id), NodeKind::KeyValue(_));
    let is_section = |id: NodeId| doc.is_section(&ast.node(value_of(ast, id)));
    let one = spelled(entry, |b| b.add_int(7)).or_else(|| spelled(entry, |b| b.add_string(b"7")));
    let show = |p: &[Step]| {
        p.iter().fold(String::from("$"), |s, x| match x {
            Step::Key(k) => format!("{s}.{:?}", String::from_utf8_lossy(k)),
            Step::Index(i) => format!("{s}[{i}]"),
        })
    };
    let new_name: &[u8] = b"zz";
    // An empty container may be written another way once it holds something.
    let grows = |id: NodeId| if children(ast, value_of(ast, id)).is_empty() { Bytes::Any } else { strict(Bytes::InOrder) };

    Some(match e.op {
        0 | 1 => {
            let id = pick(at, &|id| id != ast.root)?;
            let p = path_to(ast, id)?;
            let v = value_of(ast, id);
            let scalar = !is_map(id) && !is_seq(id) && !matches!(ast.kind_of(v), NodeKind::Alias(_));
            let span = doc.span_of(v);
            let source = ed.source().to_vec();
            let string: &[u8] = [&b"s"[..], b"a b", b"#x: y", b"", b"true", b"two\nlines"][to % 6];
            let made = if e.op == 0 {
                let text = spelled(entry, |b| b.add_string(string))?;
                ed.set_string(&borrowed(&p), &text, string)
            } else {
                ed.set(&borrowed(&p), &one?)
            };
            let kept = Kept {
                gone: (!scalar).then_some(v),
                // A block scalar may carry a comment on its opening line, which
                // is the entry's.
                cut: if scalar { vec![] } else { vec![span] },
                replaced: (scalar && span.end > span.start).then_some(span),
                entry: splice::line_start_before(&source, doc.span_of(id).start),
                wrote: if e.op == 0 { string.to_vec() } else { vec![] },
                ..Kept::default()
            };
            (format!("set {} ({})", show(&p), if e.op == 1 { "7".into() } else { format!("{string:?}") }), made, kept)
        }
        2 => {
            let id = pick(at, &is_map)?;
            let p = path_to(ast, id)?;
            let made = ed.insert_named_key(&borrowed(&p), new_name, &one?);
            (format!("insert a key in {}", show(&p)), made, Kept { bytes: grows(id), ..Kept::default() })
        }
        3 => {
            let id = pick(at, &is_entry)?;
            let p = path_to(ast, id)?;
            let kept = deleted(ed, entry, doc, id);
            (format!("delete {}", show(&p)), ed.delete_key(&borrowed(&p)), kept)
        }
        4 | 5 => {
            let id = pick(at, &is_seq)?;
            let p = path_to(ast, id)?;
            let n = children(ast, value_of(ast, id)).len();
            let made = if e.op == 4 {
                ed.append_to_seq(&borrowed(&p), &one?)
            } else {
                ed.insert_item(&borrowed(&p), to % (n + 1), &one?)
            };
            (format!("add an item to {} ({to})", show(&p)), made, Kept { bytes: grows(id), ..Kept::default() })
        }
        6 => {
            let id = pick(at, &is_seq)?;
            let p = path_to(ast, id)?;
            let items = children(ast, value_of(ast, id));
            let i = to % items.len().max(1);
            let kept = deleted(ed, entry, doc, *items.get(i)?);
            (format!("delete item {i} of {}", show(&p)), ed.remove_seq_item(&borrowed(&p), i), kept)
        }
        7 | 8 => {
            let id = pick(at, &|id| if e.op == 7 { is_seq(id) } else { is_map(id) })?;
            let p = path_to(ast, id)?;
            let kids = children(ast, value_of(ast, id));
            if kids.len() < 2 {
                return None;
            }
            // Turned round by some places, so that every child moves.
            let turn = 1 + to % (kids.len() - 1);
            let order: Vec<usize> = (0..kids.len()).map(|i| (i + turn) % kids.len()).collect();
            let kept = Kept { bytes: strict(Bytes::Counted), ..Kept::default() };
            let made = if e.op == 7 {
                ed.reorder_items(&borrowed(&p), &order)
            } else {
                let names = names(ast, &kids)?;
                let order: Vec<&[u8]> = order.iter().map(|i| &names[*i][..]).collect();
                ed.reorder_keys(&borrowed(&p), &order)
            };
            (format!("turn {} by {turn}", show(&p)), made, kept)
        }
        9 => {
            let id = pick(at, &is_seq)?;
            let p = path_to(ast, id)?;
            let n = children(ast, value_of(ast, id)).len().max(1);
            let (from, to) = (to % n, (to / n) % n);
            let made = ed.move_item(&borrowed(&p), from, to);
            (format!("move item {from} of {} to {to}", show(&p)), made, Kept { bytes: strict(Bytes::Counted), ..Kept::default() })
        }
        10 => {
            let id = pick(at, &is_entry)?;
            let p = path_to(ast, id)?;
            let NodeKind::KeyValue(kv) = ast.kind_of(id) else { return None };
            // A key of several lines (NestedText's) may have comments between them.
            let kept = Kept { cut: vec![doc.span_of(kv.key)], ..Kept::default() };
            (format!("rename {}", show(&p)), ed.replace_named_key(&borrowed(&p), new_name), kept)
        }
        11 => {
            let id = pick(at, &is_entry)?;
            let p = path_to(ast, id)?;
            let into = pick(to, &is_map)?;
            let mut dest = path_to(ast, into)?;
            dest.push(p.last()?.clone());
            let made = ed.move_key(&borrowed(&p), &borrowed(&dest));
            // The mapping left empty is written as the format writes one.
            (format!("move {} to {}", show(&p), show(&dest)), made, Kept::default())
        }
        12 => {
            let id = pick(at, &|id| id != ast.root && is_section(id))?;
            let p = path_to(ast, id)?;
            let kept = deleted(ed, entry, doc, id);
            (format!("delete the container {}", show(&p)), ed.delete_container(&borrowed(&p)), kept)
        }
        13 => {
            let id = pick(at, &|id| id != ast.root && is_section(id))?;
            let p = path_to(ast, id)?;
            let dest = pick(to, &|other| other != ast.root && is_section(other))?;
            let d = path_to(ast, dest)?;
            let d = (to % 5 != 0).then_some(d);
            let dest = d.as_ref().map(|d| borrowed(d));
            let made = ed.move_container(&borrowed(&p), dest.as_deref());
            let place = d.as_ref().map_or("the end".into(), |d| show(d));
            (format!("move the container {} to {place}", show(&p)), made, Kept { bytes: Bytes::Counted, ..Kept::default() })
        }
        _ => {
            let kids: Vec<NodeId> = children(ast, ast.root).into_iter().filter(|id| is_entry(*id) && is_section(*id)).collect();
            if kids.len() < 2 {
                return None;
            }
            let mut names = names(ast, &kids)?;
            names.rotate_left(1 + at % (kids.len() - 1));
            names.truncate(2 + to % (kids.len() - 1));
            let order: Vec<&[u8]> = names.iter().map(|n| &n[..]).collect();
            let made = ed.reorder_containers(&order);
            let shown: Vec<_> = names.iter().map(|n| String::from_utf8_lossy(n)).collect();
            (format!("reorder the containers {shown:?}"), made, Kept { bytes: Bytes::Counted, ..Kept::default() })
        }
    })
}

/// The names of `entries`, when each is a string and none is repeated.
fn names(ast: &AST, entries: &[NodeId]) -> Option<Vec<Vec<u8>>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for id in entries {
        let NodeKind::KeyValue(kv) = ast.kind_of(*id) else { return None };
        let NodeKind::String(k) = ast.kind_of(kv.key) else { return None };
        if out.iter().any(|n| n == k) {
            return None;
        }
        out.push(k.to_vec());
    }
    Some(out)
}
