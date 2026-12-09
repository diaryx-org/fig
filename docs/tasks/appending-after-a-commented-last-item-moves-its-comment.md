```fig
title = Appending after a commented last item moves its comment
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = Appending to a one-item-per-line flow sequence splices the new item right after the last item's value, before that item's separator and trailing comment, so the comment ends up on the new item's line; TOML, JSONC and JSON5 all do it, YAML's block sequences do not
```

# Appending after a commented last item moves its comment

**Status.** Done, in `fix(editor): lay out a flow insert one item per line`. `insert_flow_item` asks
`append_past_comment` first: when a trailing comment ends the last item's
line, the new item goes on a line of its own after it, at the first item's
column, and the old item takes the separator before its comment if it had
none. A trailing separator stays trailing (the new item takes one). The shapes
are in `rust/fig-core/tests/flow_insert.rs`, for TOML, JSONC and JSON5; JSONC
here reads no trailing comma, so its case is the one without.

**Where.** `insert_flow_item` in `rust/fig-core/src/editor/mod.rs`, the
`non_empty` branch: it splices the joint and the new value at the end of the
last item's span. Whatever follows that span on its line (the separator, if
any, and a trailing comment) stays after the splice, so it follows the new
item instead.

In a list laid out one item per line, a trailing comment belongs to the item
on its line. After an append, the comment that described the old last item
sits beside the new one, and the old item has none. Nothing fails and the
document still parses, so the comment silently changes meaning. A program that
appends and then sets the new item's own comment (`set_trailing_comment` at
the new index) overwrites the moved one, losing the old item's note entirely.

## Repro

At 75fe4915:

```console
$ printf 'a = [\n  "w",\n  "x", # about x\n]\n' > a.toml
$ fig insert a.toml 'a[-]' y
$ cat a.toml
a = [
  "w",
  "x",
  "y", # about x
]
```

Without a trailing comma, the same:

```console
$ printf 'a = [\n  "x" # about x\n]\n' > b.toml
$ fig insert b.toml 'a[-]' y
$ cat b.toml
a = [
  "x",
  "y" # about x
]
```

JSONC (`"x" // about x` → `"x",` then `"y" // about x`) and JSON5 (with a
trailing comma) do the same. YAML's block sequence is unaffected: `- x # about
x` keeps its comment and `- y` goes on a line of its own.

The Rust editor does it too (fig 7.0.0): after `Editor::append_value` on the
first file's `a`, `trailing_comment` at `a[1]` is `None` and at `a[2]` is
`Some("about x")`.

## Done when

An append to a flow sequence whose last item is followed on its line by a
trailing comment puts the new item after that comment (on its own line, laid
out as the others are), the old item keeps its comment, and the new item has
none. The shapes, with and without a trailing separator, in TOML, JSONC and
JSON5, are in a test.
