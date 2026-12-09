```fig
title = An inserted flow item does not get a line of its own
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = A flow sequence laid out one item per line takes an item inserted at index 0 on the first item's line, and an empty multi-line one takes its first item right after the opener, after which every append lines up under that; the new item should have a line of its own, laid out as its siblings' are (or, for an empty list, as the brackets are)
```

# An inserted flow item does not get a line of its own

**Status.** Done, in `fix(editor): lay out a flow insert one item per line`. An insert before the first item lays it
out on a line of its own at that item's indent when the item stands alone on
its line (`own_line_indent`); the first item of an empty sequence whose closer
stands on its own line goes on a line before the closer, one `indent_unit`
past it (`first_item_line`), so a comment after the opener stays there. The
shapes, TOML and JSONC, CRLF and tab indents, are in
`rust/fig-core/tests/flow_insert.rs`.

**Where.** `rust/fig-core/src/editor/mod.rs`:

- `insert_flow_item_before`, which `splice_prepend` calls with `laid_out =
  false`: the joint is written as it stands on one line (`, `), so the new
  item and the old first one share a line.
- `insert_flow_item` with `non_empty = false`, and `flow_body_start`: an
  empty sequence's first item is spliced right after the opener, with no
  line or indent, whatever the opener and the closer are laid out as.

Both leave a list that was one item per line with a line holding two items, or
an item against its `[`. Such an item cannot take a trailing comment of its
own: `set_trailing_comment` on it is refused (`InvalidArgument`), since the
line's end belongs to another item or to the list.

## Repro

At 75fe4915, inserting at index 0:

```console
$ printf 'a = [\n  "x",\n  "z",\n]\n' > a.toml
$ fig insert a.toml 'a[0]' y
$ cat a.toml
a = [
  "y", "x",
  "z",
]
```

JSONC does the same (`"y", "x"` on one line).

Appending to an empty list laid out over two lines:

```console
$ printf 'a = [\n]\n' > b.toml
$ fig insert b.toml 'a[-]' y
$ fig insert b.toml 'a[-]' z
$ cat b.toml
a = ["y",
     "z"
]
```

JSONC: `"a": [\n  ]` becomes `"a": ["y"\n  ]`. The second append lines up under
the first item, so the list never gets the one-item-per-line layout of the
lists around it, and its first item can never take a trailing comment.

Inserting at an index between two items already gets a line of its own:
`fig insert a.toml 'a[1]' y` on `[\n  "x",\n]` gives `"x",\n  "y",`.

## Done when

An item inserted before the first item of a sequence whose items stand on
lines of their own goes on a line of its own, at their indent. The first item
of an empty sequence whose closer is on a line of its own goes on a line of its
own, indented one level past the closer (or by the document's indent), and
the appends after it line up as one item per line. A one-line list (`[]`,
`["x"]`) stays on one line. The shapes, in TOML and JSONC, are in a test.
