```fig
title = A dotted key in a figl flow object cannot be deleted
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = Deleting a dotted entry of a figl flow object (`p = {a.b=1 a.d=3}`, `p.a.d`) is refused as unparseable or as changing other values, where TOML's inline tables take the same delete; figl's parser records no mention of a table a flow object's dotted key makes, so the editor cannot find where the entry begins
```

# A dotted key in a figl flow object cannot be deleted

**Status.** Done, in `fix(figl): delete a dotted key of a flow object as its
entry`. The parser and its JavaScript twin record a region and an `Entry`
mention for each table a flow object's dotted key makes or re-opens, as TOML's
does; `splice_out_entry` asks `dotted_in_flow` first. The edit fixtures and a
twin fixture, `flow-dotted.figl`, hold it. Deleting `p.a.b` of `{a.b=1 c=2
a.d=3}` is still refused, in TOML too: `a` would move after `c`, and the
delete guard refuses a reorder.

**Where.** The figl parser's flow-object path
(`languages/figl/rust/parser.rs`, the `get_or_create_map_container(target,
seg, true, None)` call) records no mention of the tables a dotted key makes,
and does not make them sections. The editor's `dotted_in_flow` and
`dotted_entry_span` (`rust/fig-core/src/editor/mod.rs`) find such an entry by
those mentions, as TOML's parser records them (`navigate_dotted_path`, an
`Entry` mention per segment). Without them, `splice_out_entry` treats the
table `a` as a flow mapping of its own, whose entry `d=3` starts at `d`, and
leaves `a.` behind.

## Repro

At 609353a:

```console
$ printf 'p = {a.b=1 c=2 a.d=3}\n' > a.figl
$ fig delete a.figl p.a.d
error: the edit at `p.a.d` in a.figl was refused: the file would not parse after it
$ printf 'p = {a.b=1 a.d=3}\n' > b.figl
$ fig delete b.figl p.a.b
error: deleting that would change other values in the document, so it was not done
```

TOML: `p = { a.b = 1, c = 2, a.d = 3 }` minus `p.a.d` is `p = { a.b = 1, c = 2
}`, and minus `p.a.b` of `{ a.b = 1, a.d = 3 }` is `{ a.d = 3 }`.

## Notes

The JavaScript twin (`bindings/typescript/js/figl.js`,
`getOrCreateMapContainer`) writes mention for mention what the Rust parser
does, so recording the mentions is a change to both, held by the twin tests.
Reading the path back from the key in the editor alone is not enough:
`dotted_in_flow` also needs the table to be a section with `Entry` mentions.

## Done when

Deleting any dotted entry of a figl flow object takes the entry `a.d=3` and one
separator, as TOML's does, and a test holds it.
