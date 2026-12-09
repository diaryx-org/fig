```fig
title = Deleting the only child of a one-line plist container is refused
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = A plist dict or array written on one line loses its tags with its only child, since a block delete takes the child's whole line, so the edit is refused as unparseable; the same container over several lines is emptied as it should be
```

# Deleting the only child of a one-line plist container is refused

**Status.** Done, in `fix(editor): empty a one-line plist container instead of
deleting its line`. `inside_closed_line` takes only the child's span when the
container's tags share its line; four cases join
`languages/plist/tests/edits.json`.

**Where.** `splice_out_entry` and `splice_out_item` in
`rust/fig-core/src/editor/mod.rs`. A block entry or item with no sibling on its
line is deleted with its whole line (`comment_block_start` to `line_end_after`).
In a format whose containers close themselves, that line can hold the
container's own `<dict>` and `</dict>`, which go too.

## Repro

At edad22b:

```console
$ printf '<dict><key>a</key><string>x</string></dict>' > a.plist
$ fig delete a.plist a
error: the edit at `a` in a.plist was refused: the file would not parse after it
```

The same for a nested `<dict><key>a</key>…</dict>` on its key's line, and for
`<array><string>x</string></array>` and `fig delete a.plist '[0]'`. Over
several lines, `<dict>\n\t<key>a</key>\n\t<string>x</string>\n</dict>` is left
`<dict>\n</dict>`, as it should be. Found by a sweep that deleted every path of
every edit fixture's source.

## Done when

Deleting the only child of a closed container whose tags share the child's
line leaves the empty container (`<dict></dict>`, `<array></array>`), and the
edit fixtures hold it.
