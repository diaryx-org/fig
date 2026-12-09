```fig
title = A flow item inserted mid-list goes between a comment and its item
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = An item inserted at an index of a flow sequence laid out one per line is spliced right before the item there, below the comment lines above that item, so the comment now describes the new item; a block sequence's insert goes above the item's comment block
```

# A flow item inserted mid-list goes between a comment and its item

**Status.** Done, in `fix(editor): insert a flow item above the comment
block of the item it precedes`. `line_above_comments` puts the new item on a
line of its own above the block. The shapes are in
`rust/fig-core/tests/flow_insert.rs`.

**Where.** `insert_flow_item_before` in `rust/fig-core/src/editor/mod.rs`,
which `splice_item` calls with `laid_out = true`: it splices at the start of
the item now at the index, after the comment block above it.

## Repro

At 5ca3a9a:

```console
$ printf 'a = [\n  1,\n  # about two\n  2,\n]\n' > a.toml
$ fig insert a.toml 'a[1]' 9
$ cat a.toml
a = [
  1,
  # about two
  9,
  2,
]
```

JSONC does the same. YAML's block sequence goes above the comment, as
`insert_item`'s doc promises ("above the item at `index` and the comment block
that item owns, which stays with it"):

```console
$ printf 'a:\n  - 1\n  # about two\n  - 2\n' > a.yaml
$ fig insert a.yaml 'a[1]' 9
$ cat a.yaml
a:
  - 1
  - 9
  # about two
  - 2
```

## Done when

An item inserted before a flow item that stands on its own line under a
comment block goes on a line of its own above that block; a comment parted
from the item by a blank line is not the item's. The shapes are in a test.
