```fig
title = An entry added to a flow mapping takes the last entry's comment
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = The flow-mapping twin of the two flow-sequence insert tasks: an entry added to a one-entry-per-line flow mapping is spliced before the last entry's trailing comment, which moves to the new entry, and the first entry of an empty mapping laid out over two lines goes right after its opener
```

# An entry added to a flow mapping takes the last entry's comment

**Status.** Done, in `fix(editor): keep a flow mapping entry's comment
when another is added`. `append_past_comment` now takes a column, a token and
the text to write, so `insert_flow_map_entry`'s multi-line branch asks it as
the sequence append does; `insert_flow_entry` asks `first_item_line`. The
shapes, in JSONC, JSON5, YAML and ZON, are in
`rust/fig-core/tests/flow_insert.rs`.

**Where.** `rust/fig-core/src/editor/mod.rs`: `insert_flow_map_entry`, whose
multi-line branch splices the joint and the new entry at the end of the last
entry's value, before whatever follows it on its line; and
`insert_flow_entry`, which puts the first entry of an empty mapping right
after its opener whatever the closer's layout. The sequence side of both is
[Appending after a commented last item moves its
comment](/docs/tasks/appending-after-a-commented-last-item-moves-its-comment.md)
and [An inserted flow item does not get a line of its
own](/docs/tasks/an-inserted-flow-item-does-not-get-a-line-of-its-own.md).

This is the shape of most hand-written JSONC (a `tsconfig.json`, an editor's
settings): adding a setting under one with a note moves the note.

## Repro

At 34c973e:

```console
$ printf '{\n  "a": 1 // about a\n}\n' > a.jsonc
$ fig set a.jsonc c 3
$ cat a.jsonc
{
  "a": 1,
  "c": 3 // about a
}
```

JSON5 (`a: 1, // about a` gives `a: 1,` then `"c": 3, // about a`), YAML's flow
mappings and ZON do the same.

```console
$ printf '{\n}\n' > b.jsonc
$ fig set b.jsonc x 1
$ cat b.jsonc
{"x": 1
}
```

## Done when

An entry added after a last entry whose line ends in a trailing comment goes
on a line of its own after that comment, and the old entry keeps it. The first
entry of an empty mapping whose closer stands on a line of its own goes on a
line of its own, one level in. A one-line mapping stays on one line. The shapes
are in a test.
