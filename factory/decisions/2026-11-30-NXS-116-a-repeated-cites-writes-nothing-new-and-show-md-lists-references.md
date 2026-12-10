# 2026-11-30 · NXS-116 · A repeated cites writes nothing new, and show --md lists the references

- Decided by: pm, on NXS-116
- Why: the owner left these two choices to pm on NXS-116. Citing the same target again writes no second reference object. The stored label stays unless a new `--label` replaces it, so running `ref` twice never yields two references to one ticket. `show --md` lists the references under `## References`, after the work links, one line each: `- <kind> <label> (<state>)`, with `<space id>/<object id>` in place of a missing label. The `## References` section follows the layout the owner set for `show --md` in NEX-251: a title line, a field list, then the body.
- Instead of: a second object per call, which `--remove` would then have to clean up; or leaving references out of `show --md`.
- Topics: tickets, references, nxs, v2
