```fig
title = A new line in a tab-indented file is indented with spaces
part_of = [Tasks](/docs/tasks/tasks.md)
status = done
created = 2026-12-09
updated = 2026-12-09
description = A flow item or entry added on a line of its own is indented by its sibling's column in spaces, and a container opened where nothing shows its children's indent (an empty plist array, an empty flow list) takes the dialect's two-space indent_unit, so tab-indented and four-space files get lines indented unlike the rest of them
```

# A new line in a tab-indented file is indented with spaces

**Status.** Done, in `fix(editor): indent a new line as the document does`.
`indent_to` copies a sibling's indent bytes and `indent_step` reads one level
from the document. The shapes are in `rust/fig-core/tests/flow_insert.rs`.

**Where.** `rust/fig-core/src/editor/mod.rs`: `write_joint` and the
multi-line branch of `insert_flow_map_entry` indent the new line with
`column_of` the first sibling, written as spaces; `expand_empty_container`,
its callers, and `first_item_line` add `Syntax.indent_unit` to the line's
indent whatever the document uses.

## Repro

At db7e716:

```console
$ printf '{\n\t"a": [\n\t\t1\n\t]\n}\n' > a.jsonc
$ fig insert a.jsonc 'a[-]' 2
$ cat -A a.jsonc
{$
^I"a": [$
^I^I1,$
  2$
^I]$
}$
```

A plist's `<array/>` under a tab-indented `<key>`, given its first item:

```console
$ fig insert a.plist 'a[-]' 1
...
	<array>
	  <integer>1</integer>
	</array>
```

A four-space JSONC file's empty `{\n    }` takes its first entry at six spaces.

## Done when

A line the editor writes beside a sibling copies the sibling's indent bytes,
and a new level of indent is the document's own (the first line indented
under an unindented one), falling back to `indent_unit`. Tabs, four spaces and
a plist are in a test.
