# Writing a change fragment (`changes/`)

Every PR that changes what a user gets adds one **new** fragment here: `changes/<slug>.md`, in
English. The release notes are drafted from the fragments, so a fragment is written for the person
who reads them: what changed, why it matters to them, and what they do with it.

## When a PR needs one

The `changes` check runs on every PR (the `pr-checks` job, `.github/workflows/pr-checks.yml`,
which calls `cargo xtask changes check`). It fails when the PR touches a product path and adds no
new fragment.
Editing an existing fragment does not count as a new one.

No fragment is needed when every path the PR touches is on the allowlist: docs, the factory
(`factory/`), tests, CI, the repository's tooling (`xtask/`) and its own prose (`README.md`,
`AGENTS.md`, …). The list is `NO_PRODUCT_IMPACT` in `xtask/src/changes.rs`, each entry with its
reason. It is an allowlist: the guide pages under `crates/*/docs/`, the diagrams in
`docs/architecture/`, every workflow that can publish, the files that define this check, and
everything else that reaches a user still need a fragment.

For a change outside the allowlist that has no product impact, a maintainer applies the
`skip-changes` label. The label waives the new fragment; it never waives the schema: every
fragment under `changes/` must parse on every PR.

Check locally before you push (the check reads commits, so commit the fragment first):

```bash
git fetch origin main
cargo xtask changes check origin/main
cargo xtask changes validate          # only the schema of every fragment
```

## The format

```markdown
---
type: feature
tickets: [NXS-357]
---
Fragments are written in English, with the sections their type requires.

## Problem
What a user could not do, or what went wrong for them, before this change.

## Use
How they use it now: the command, the flag, the file, with an example.
```

The frontmatter:

- **`type`** (required): one of `breaking`, `feature`, `fix`, `deprecation`, `security`,
  `internal`.
- **`tickets`** (required): the tickets the change belongs to, as a list with at least one entry,
  such as `[NXS-357]` or `[NXS-357, NXS-359]`. Older fragments name `NEX-<n>` tickets or nxf ids;
  they keep them as written.
- **`introduced`** (required for a `fix`, forbidden for every other type): whether a release
  carried the bug. `cycle` when no release carried it (it came and went in the current cycle).
  Otherwise the newest beta or stable that had the bug, such as `0.703.0-beta.2` or `0.224.0`;
  an alpha, such as `0.704.0-alpha.2`, only when no beta or stable had it. The release notes read
  it to tell whom the fix is news to: a beta's notes list every fix whose `introduced` names a
  release, a stable's only those whose `introduced` names a stable, or any version of a line no
  newer than the previous stable (`cargo xtask draft-notes`). A fix that names an alpha of the
  current line although a beta of the previous line had the bug drops out of the stable's notes,
  while every reader of the previous stable had it.
- **`facade`** (see below): `none`, `changed` or `breaking`.

No other key is accepted.

The body starts with the **summary**: the text before the first section, one or two sentences on
what changed. Then come the sections the type requires, as `## <Section>` headings, each with text.
A type has exactly its required sections; any other heading is refused.

| `type` | When | Sections |
| --- | --- | --- |
| `feature` | Something new a user can do, or an existing thing that does more. | `## Problem`, `## Use` |
| `breaking` | A change after which something a user did before stops working, or works differently. | `## Problem`, `## Use`, `## Migration` |
| `fix` | A bug is gone. | `## Symptom`, `## When`, `## Cause`, `## Fix` |
| `deprecation` | Something still works but will go; say what replaces it. | summary only |
| `security` | A security fix or upgrade, such as a dependency with an advisory. | summary only |
| `internal` | A change a user does not see but the PR needs a fragment for. | summary only |

What goes into the sections:

- **Problem**: what was missing or hard before, from the user's side.
- **Use**: how to use the change now. Name the commands, flags and files.
- **Migration**: what a user has to do on upgrade, and what happens by itself.
- **Symptom**: what the user saw: the error, the wrong output, the hang.
- **When**: the conditions under which it happened.
- **Cause**: why it happened, in a sentence or two.
- **Fix**: what the product does now.

A fix example:

```markdown
---
type: fix
tickets: [NXS-317]
introduced: cycle
---
`nxs sync` no longer times out with changes counted as unconfirmed that the relay has already
confirmed.

## Symptom
`nxs sync` timed out and reported changes as unconfirmed.

## When
Another command still had the same database open, and its push was answered while `nxs sync`
opened it.

## Cause
The database kept counting the changes the other connection had already confirmed.

## Fix
`nxs sync` opens the database again once it has stayed connected with nothing behind and the same
changes unconfirmed for two seconds, and then finishes.
```

## The facade verdict (`facade:`)

One crate is a consumed library surface: an embedding consumer pins it by git tag and compiles
against its `pub` API (`CONSUMED_SURFACES` in `xtask/src/facade.rs`).

| Surface | Directory |
| --- | --- |
| `nexus-flow-facade` | `crates/facade/` |

Plus one contract-critical crate: `crates/foundation/`, v1's substrate, which the move reads v1 with.

**When your PR touches any of those, every fragment it adds or modifies must carry `facade:`.**
That includes deleting a file there, or moving one out. The `changes` check is fail-closed on it.

- **`facade: none`**: checked; the consumed contract does not move.
- **`facade: changed`**: the API moved and stayed backward-compatible.
- **`facade: breaking`**: a backward-incompatible change, including a behavioural one: an input
  that was accepted and now errors is a break even though every signature is the same.

`cargo-semver-checks` sees the API's shape, not its behaviour, so this verdict is the only place a
behavioural break is stated. The `skip-changes` label waives it along with the new fragment.
