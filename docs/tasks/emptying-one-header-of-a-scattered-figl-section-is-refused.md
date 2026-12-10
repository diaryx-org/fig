```fig
title = Emptying one header of a scattered figl section is refused
part_of = [Tasks](/docs/tasks/tasks.md)
status = open
created = 2026-12-09
updated = 2026-12-09
description = A figl section written under two headers (`database` over `> x = 1`, then `database` again over `> y = 2`) loses the only entry under one of them and is left with that header bare, which figl reads as FigEmptyContainer, so the delete is refused as unparseable though the section keeps entries elsewhere
```

# Emptying one header of a scattered figl section is refused

**Where.** `splice_out_entry` in `rust/fig-core/src/editor/mod.rs`: it deletes
the entry's lines, and the header line above them, which re-opens a section
whose other entries stand under another header, is left with nothing under
it. The mapping is not emptied, so neither `emptied_section` nor
`NoEmptyItemMapping` applies.

## Repro

At 89dd0b2, each is refused as unparseable:

```console
$ printf 'database\n> x = 1\nother = 1\ndatabase\n> y = 2\n' > a.figl
$ fig delete a.figl database.x
$ printf 'ys[0]\n> k = 1\nys[1]\n> k = 2\nys[0]\n> j = 3\n' > b.figl
$ fig delete b.figl 'ys[0].k'
$ printf 'a\n> x = 1\nb\n> y = 2\na.c\n> z = 3\n' > c.figl
$ fig delete c.figl a.x
```

A delete-every-path sweep of the edit fixtures' sources found 19 such cases,
the last figl refusals it reports as parse failures.

## The choice

The bare header could go with the entry. When it is a later header, that
changes nothing else. When it is the section's first (its creating line), the
section then begins at its next header: in the first repro `database` would
move after `other`, a reorder `keep_others` refuses today, as it does for
TOML's `p = { a.b = 1, c = 2, a.d = 3 }` minus `p.a.b`. Either the header goes
and such a reorder is allowed for a section written in more than one place,
or the delete is refused by name.

## Done when

Each case above either takes its emptied header with it or is refused with a
named error, the choice is in `languages/figl/DESIGN.md`, and the fixtures
hold it.
