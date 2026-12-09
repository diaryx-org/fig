```fig
title = Deleting the only entry of a figl block mapping is refused
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = Deleting the last entry of a figl mapping under a header line, or the last container under an ancestor header, leaves the header with nothing under it, which figl reads as FigEmptyContainer, so the edit is refused; an emptied figl list is left `key = []`, and the mapping's twin is `key = {}`
```

# Deleting the only entry of a figl block mapping is refused

**Status.** Done, in ``fix(editor): leave an emptied figl mapping `key = {}` ``.
`emptied_section` writes `empty_map_literal` after the key for the only entry
of a mapping whose key ends its line (`header_stands_alone`); the figl docs and
edit fixtures say so.

**Where.** `splice_out_entry` and `delete_section` in
`rust/fig-core/src/editor/mod.rs`. They delete the entry's lines and leave its
mapping's header bare; figl reads a bare header as `FigEmptyContainer`, so the
reparse rolls the edit back. The list twin was [Deleting the only element of a
figl list removes the key](/docs/tasks/closed/figl-list-emptied-removes-key.md),
which `emptied_section_seq` answers with `key = []`.

`languages/figl/DESIGN.md` and the module doc of `languages/figl/rust/edit.rs`
listed the `deleteContainer` case as a residual edge that fails safe, and an
edit fixture pinned the refusal.

## Repro

At 609353a:

```console
$ printf 'server\n> port = 8080\n' > a.figl
$ fig delete a.figl server.port
error: the edit at `server.port` in a.figl was refused: the file would not parse after it
$ printf 'database\n> pool\n> > size = 10\n' > b.figl
$ fig delete b.figl database.pool
error: the edit at `database.pool` in b.figl was refused: the file would not parse after it
```

Found by a sweep that deleted every path of every edit fixture's source: 60
of its 110 refusals were this.

YAML empties a block mapping to a bare `key:` (null) on purpose
(`Syntax::empty_map_literal`), which this task leaves as it is.

## Done when

Deleting the only entry of a figl mapping that has a header line of its own
leaves `key = {}`, keeping the key's line prefix and comments; a mapping made
only by a dotted key still goes with its last entry; the fixtures and the
figl docs say so.
