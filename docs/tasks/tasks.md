```fig
title = Tasks
description = Deferred work with a done state — a bug is a task with a repro
author = adammharris
created = 2026-09-04
updated = 2026-10-26
part_of = [docs](/docs/docs.md)
contents
> * [Closed tasks](/docs/tasks/closed/closed.md)
> * [Four deletes are refused because their splice takes another value](/docs/tasks/delete-splices-taking-other-values.md)
> * [The JavaScript YAML twin misreads compact sequences two deep](/docs/tasks/yaml-twin-deep-compact-sequences.md)
> * [Renaming a figl container written over several lines renames only its first line](/docs/tasks/figl-rename-multi-line-container.md)
> * [Renaming a YAML flow key written against its colon makes another key](/docs/tasks/yaml-rename-flow-key-against-colon.md)
> * [A leading BOM hides a YAML document's first key from the editor](/docs/tasks/yaml-bom-first-key.md)
> * [Deleting or renaming a duplicated key leaves the key readable](/docs/tasks/duplicate-key-delete-and-rename.md)
> * [The bindings and the JavaScript twins keep a replaced string's quote style](/docs/tasks/bindings-keep-quote-style.md)
> * [check-figl runs a fig that cargo did not build](/docs/tasks/check-figl-ignores-cargo-target-dir.md)
> * [A block comment after the root's closing bracket moves inside it](/docs/tasks/canonical-root-block-comment-moves-inside.md)
> * [ship ci builds fig-wasi without the wasm32-wasip1 target](/docs/tasks/xtask-ci-builds-fig-wasi-without-its-target.md)
> * [An inserted line ends in LF in a CRLF file](/docs/tasks/an-inserted-line-ends-in-lf-in-a-crlf-file.md)
> * [Deleting the first flow entry leaves its comment](/docs/tasks/deleting-the-first-flow-entry-leaves-its-comment.md)
> * [A block comment after a one-line container moves inside it](/docs/tasks/a-block-comment-after-a-one-line-container-moves-inside-it.md)
> * [A flow insert copies a separator from a nested rule](/docs/tasks/a-flow-insert-copies-a-separator-from-a-nested-rule.md)
> * [A comment in an empty container used as a key is dropped](/docs/tasks/a-comment-in-an-empty-key-container-is-dropped.md)
> * [The lossless envelope's placeholders read as HTML on docs.rs](/docs/tasks/lossless-envelope-placeholders-read-as-html.md)
> * [Appending after a commented last item moves its comment](/docs/tasks/appending-after-a-commented-last-item-moves-its-comment.md)
> * [An inserted flow item does not get a line of its own](/docs/tasks/an-inserted-flow-item-does-not-get-a-line-of-its-own.md)
> * [An entry added to a flow mapping takes the last entry's comment](/docs/tasks/an-entry-added-to-a-flow-mapping-takes-the-last-entrys-comment.md)
> * [Deleting the last flow member under a commented line is refused](/docs/tasks/deleting-the-last-flow-member-under-a-commented-line-is-refused.md)
> * [A new line in a tab-indented file is indented with spaces](/docs/tasks/a-new-line-in-a-tab-indented-file-is-indented-with-spaces.md)
> * [A flow item inserted mid-list goes between a comment and its item](/docs/tasks/a-flow-item-inserted-mid-list-goes-between-a-comment-and-its-item.md)
> * [Deleting the only child of a one-line plist container is refused](/docs/tasks/deleting-the-only-child-of-a-one-line-plist-container-is-refused.md)
> * [Deleting the only entry of a figl block mapping is refused](/docs/tasks/deleting-the-only-entry-of-a-figl-block-mapping-is-refused.md)
> * [A dotted key in a figl flow object cannot be deleted](/docs/tasks/a-dotted-key-in-a-figl-flow-object-cannot-be-deleted.md)
> * [Emptying a figl list item's mapping is refused](/docs/tasks/emptying-a-figl-list-items-mapping-is-refused.md)
> * [Emptying one header of a scattered figl section is refused](/docs/tasks/emptying-one-header-of-a-scattered-figl-section-is-refused.md)
```

# Tasks

Deferred work, one file per item, each with a `status` of `open`,
`in-progress`, `done` or `dropped`. `contents` above lists every task, open
and closed — the index is the spine, and what is open is a view of it (`org
tasks`); closing a task is setting its status and naming the commit that
resolved it, not deleting the file and not delisting it. A bug is a task with a repro. Arguments for a change
that may lose are [proposals](/docs/proposals/proposals.md), not tasks.
