```fig
title = Emptying a figl list item's mapping is refused
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = Deleting the only entry of a mapping that is a figl list item leaves its header bare, which figl reads as FigEmptyContainer, so the edit is refused; a keyed mapping is now left `key = {}`, but an item's empty spelling depends on how the item is written, and an append header (`r[]`, `+`) has none
```

# Emptying a figl list item's mapping is refused

**Status.** Done, in `fix(editor): refuse emptying a list item's mapping by
name`. The decision is to refuse: such a delete fails with `NoEmptyItemMapping`
(`UnsupportedOperation`) rather than as a parse error, and the CLI says to
delete the item instead. `languages/figl/DESIGN.md` and the edit fixtures say
so.

**Where.** `splice_out_entry` in `rust/fig-core/src/editor/mod.rs`. The keyed
case, [Deleting the only entry of a figl block mapping is
refused](/docs/tasks/deleting-the-only-entry-of-a-figl-block-mapping-is-refused.md),
goes through `emptied_section`, which needs the mapping to be a key's value;
a list item is not.

## Repro

At 4ae9ffa, each of these is refused as unparseable:

```console
$ printf 'servers\n> *\n>> host = a.com\n' > a.figl
$ fig delete a.figl 'servers[0].host'
$ printf 'ys[0]\n> k = 1\nys[1]\n> k = 2\n' > b.figl
$ fig delete b.figl 'ys[1].k'
$ printf 'r[]\n> f = 1\n+\n> f = 2\n' > c.figl
$ fig delete c.figl 'r[1].f'
```

37 of the fixture sources a delete-every-path sweep tried hold a case of it.

## What each spelling allows

- A `*` item: `> * {}` reads as an empty mapping item. (`> * = {}` reads as the
  string `={}`.)
- An indexed item: `ys[1] = {}` reads as one.
- An append header (`r[]`, `+`): `r[] = {}` and `+ = {}` do not parse; the
  only spelling is the index (`r[1] = {}`), which changes how the item is
  addressed and what the next `+` repeats (`following_edits`).

## Done when

Either each kind of item is left an empty mapping in its own spelling, with
the append header's case decided (rewritten to an index, or refused with a
named error rather than a parse failure), or the refusal is documented as the
behaviour, in the figl design doc and the fixtures.
