```fig
title = Deleting the last flow member under a commented line is refused
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = Deleting the last member of a one-per-line flow container whose previous line ends in a trailing comment keeps that line's separator, so JSONC, which reads no trailing comma, refuses the edit, and JSON5, YAML and ZON gain a trailing separator the file did not have
```

# Deleting the last flow member under a commented line is refused

**Status.** Done, in `fix(editor): take the separator before a comment when
deleting the last flow member`. `sep_before_line_comment` finds the
separator before the previous line's comment when the backward scan stops
there. The shapes are in `rust/fig-core/tests/flow_delete.rs`.

**Where.** `remove_flow_item` in `rust/fig-core/src/editor/mod.rs`, the branch
for a member that is not first. It scans back from the member over whitespace
for the separator before it; a trailing comment ending the previous line stops
the scan, so no separator is taken and the previous member keeps its own.

## Repro

At b1229fb:

```console
$ printf '{\n  "a": 1, // about a\n  "b": 2\n}\n' > a.jsonc
$ fig delete a.jsonc b
error: the edit at `b` in a.jsonc was refused: the file would not parse after it
```

The same in a JSONC array (`[\n  1, // one\n  2\n]`, deleting `[1]`). JSON5,
YAML flow mappings and ZON take the edit but leave `a: 1, // about a`, a
trailing separator the file did not have. The one-line case, `{"a": 1, "b":
2}`, already takes the separator before `b`.

## Done when

Deleting the last member takes the separator before the previous line's
comment and leaves the comment (`"a": 1 // about a`) in JSONC, JSON5, YAML and
ZON; a trailing separator after the deleted member still leaves one trailing.
The shapes are in a test.
