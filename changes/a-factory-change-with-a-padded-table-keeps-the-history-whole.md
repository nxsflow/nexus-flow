---
type: fix
tickets: [NXS-674]
introduced: 0.703.0-beta.1
facade: none
---
An edit or accepted proposal whose text holds a padded Markdown table now keeps the part's history whole, and an earlier version of a history that was already broken this way shows again.

## Symptom
After `nxs factory edit` or `nxs factory accept` with a text that holds a table with padded cells, `nxs factory show <part> --at <version>` failed with `factory_history_broken` for the versions before that change, and `nxs factory history` showed the text as edited after its newest change.

## When
The text written held a Markdown table whose cells were padded with spaces, as many editors write them.

## Cause
The change recorded the version of the text as the file had it, while the factory space stores the table without its padding, so the history no longer led back from the text as it stands.

## Fix
A change records the text as the factory space stores it. Nothing has to be run after the update: a history written by 0.703.0-beta.1 or beta.2 shows its earlier versions again with `nxs factory show <part> --at <version>`, and the version such a change recorded shows the padded text as it was written. `nxs factory history` still lists that change with a gap after it and the text as edited after it, since it lists the records as they were written.
