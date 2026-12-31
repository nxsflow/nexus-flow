# Maintenance lines & security backports — runbook

> Implements the security-backport policy of `release-management.md` §4.5 (N-2, grace ~6 weeks)
> and the consumer patch lane of §4.4. This is the operational mechanics; the policy and the
> SemVer contract it rests on live in `release-management.md` §4.3–§4.5. The release of a beta and
> a stable itself, with who takes each step, is `docs/runbooks/release.md`.

## 1. What this enables

Every minor line `X.Y` has its branch `release/X.Y` from its first beta on (NXS-350, NXS-360):
`cargo xtask cut X.Y.0` creates it, and its betas and stables are tagged there. A consumer who pins
a minor and wants "security daily, no unplanned minor jumps" (§4.4 patch lane) needs security fixes
as patches on that line. A security fix therefore ships as a **patch `X.Y.Z+1` on `release/X.Y`**,
so a pinned consumer adopts it on the patch lane without a breaking minor jump.

## 2. Active lines (N-2) and the grace window

- **N-2:** the **current + 2 previous** minor lines are security-supported — up to **3 active
  lines** at once (§4.5).
- **Grace window: ~6 weeks, calendar-based** after a successor minor's stable. When `X.(Y+1).0` is
  released as stable, line `X.(Y-2)` falls out of the N-2 window; keep it security-supported for ~6
  more weeks, then **retire** it (§5 below). No open-ended LTS in 0.x.

Example with current `0.702`: active lines are `0.702` (current), `0.701`, `0.700`. When
`0.703.0` is released as stable, `0.700` enters its ~6-week grace, then retires;
`0.703`/`0.702`/`0.701` become the N-2 set.

## 3. The line's branch

The branch exists already: the cut of the line's first beta created it. **Its name is
load-bearing: exactly `release/<major>.<minor>`, digits only.** `ci.yml` and `pr-checks.yml`
trigger on `release/[0-9]+.[0-9]+`, and `verify-tag` holds every beta and stable tag to
`origin/release/X.Y` (V3), so a typo (`release/v0.700`, `release/0.700.0`) is a branch the gates
ignore and a tag the release refuses. The ruleset "release branches" protects every `release/*`
like `main` (NXS-433): no deletion, no force-push, every change through a pull request with the
code owners' review, and the required checks, which are not enforced when the cut creates the
branch.

Every push to a line runs the same gates as `main`, both test profiles included: the `(release)`
test steps are skipped on the pull-request event only (6j6v.6e0e). That push run is what the
release's `ci-green` gate reads when the line is tagged (spec §9).

## 4. Backporting a security fix to all active lines

For each active line `X.Y` (current first, then the previous ones):

1. **Land the fix on `main`** first: a normal PR with a fragment of type `security`, and
   `facade:` if it touches a consumed surface (`changes/README.md`). `main` is always fixed
   forward.
2. **Set the patch version on the line.** `cargo xtask cut X.Y.Z+1` sets the workspace version on
   the head of `release/X.Y`, which must equal `origin`'s, in a worktree of its own. `release/*`
   takes every change through a pull request (NXS-433), so the version commit goes to the line in
   a PR, as `docs/runbooks/release.md` shows. `main` needs no raise for a patch.
3. **Carry the fix to the line.** Branch off `release/X.Y`, cherry-pick the fix with its fragment
   (`git cherry-pick -x <sha>`), resolve any drift, and open a PR **targeting `release/X.Y`**. The
   line's gates run on the PR. A backport is a patch, so the facade must not break: the
   `cargo-semver-checks` gate is fail-closed on a patch (§6).
4. **Release it.** The patch goes through a beta and a stable on its line exactly as
   `docs/runbooks/release.md` describes: its notes (`cargo xtask draft-notes X.Y.Z+1`), the owner's
   approval of the beta package, the beta tag `vX.Y.Z+1-beta.N`, the promotion check, the stable
   notes and the owner's stable tag `vX.Y.Z+1`. `release.yml` builds each tag from its own commit
   and publishes it to its channel.
5. **The commit back to `main`.** After each beta and stable, `release.yml`'s `commit-back` job
   opens a PR against `main` with the release's entry in `release-notes/index.json`, and for the
   stable its notes and the removal of the fragments it shipped (only where `main`'s copy has the
   content that shipped). The PR starts no checks by itself: pm adds the
   label `ci`, merges a beta's PR once they are green, and hands a stable's to the owner. The index on `main` thereby lists the releases
   of every line.

Repeat 2–5 for each active line that is exposed to the vulnerability.

## 5. Retiring a line (grace-window expiry)

~6 weeks after a line leaves the N-2 window (§2), retire it:

- Stop backporting to it; announce the line as end-of-life in the release notes.
- Leave `release/X.Y` in place (immutable history) but expect no further tags on it.
- Already-published artifacts stay available (immutable, versioned, §11); only **new** security
  fixes stop landing on the retired line. A consumer still pinned there must move to an active
  minor (the human-gated minor lane, §4.4).

## 6. Design decisions

| Question | Decision |
|---|---|
| **When the branch is cut** | At the line's first beta (NXS-350): `cargo xtask cut X.Y.0` creates `release/X.Y` at the merge commit of the notes PR, and every beta, stable and patch of the line is tagged there. |
| **The release index with parallel lines** | `release-notes/index.json` on `main` lists every published beta and stable of every line; each release's `commit-back` PR adds its entry. `next-version` takes the highest `release` entry as the last release. |
| **`cargo-semver-checks` gate on backport patches** | Works per line: on `release/X.Y` the baseline is the highest release tag at or below the line version, the line's predecessor (newer-line tags are above it and ignored). A backport is a patch, so the gate is **fail-closed**: the facade may not break on a backport. |
| **GHCR image per line** | No container image is built (spec §5.6). When one is, a line's tags produce its tags, and a non-current line's stable does not move `:latest`. |

Rehearse a change to the release chain with a `release.yml` dispatch before the first real
backport: a dispatch is a dry run unless it says `-f dry_run=false`, and the staging rehearsal
takes two dispatches on a feature branch (spec §10.1).
