# Runbook: a vulnerability in a dependency

nexus-flow ships software that links other people's code: the Rust crates in `Cargo.lock`, and
the npm packages bundled into the agent sidecar, which is compiled into every `nxs` binary. When
an advisory is published against one of them, this runbook says who learns of it, how fast it is
answered, how a decision not to fix it yet is recorded, and what is kept as evidence
(6j6v.2dn0, part B-2 of the product liability epic 6j6v.t8we).

**The rule in one line: every advisory against a shipped dependency is either fixed or recorded
as a dated exception. Nothing is silenced in bulk, and nothing is silenced for good.**

## What the gate checks

The gate is one command, `cargo xtask deps audit` (`xtask/src/deps.rs`), and it runs in two
places:

- as `ci.yml`'s `dependency-audit` job, on every push, pull request and dispatch;
- in `.github/workflows/dependency-audit.yml`, **daily at 05:23 UTC**, because an advisory is
  published without anybody touching the tree.

It runs every check below, even after one has failed, and is red when any of them fails:

| Check | What it refuses |
|---|---|
| `cargo deny check` (config: `deny.toml`) | A RustSec advisory (vulnerability, unsound, unmaintained) or a yanked version, against any crate a shipped artifact links, under every feature. Dev-dependencies are excluded: they build tests, not artifacts. Also: a license outside the allow-list, `openssl-sys` in the graph, a crate from an unknown registry or git source. |
| deny.toml exceptions (`cargo xtask deps exceptions` on its own) | An ignore entry in `deny.toml` whose reason does not start with `expires YYYY-MM-DD:`, names no board item, or whose date has passed. Also a `deny.toml` that does not set `unmaintained = "all"` and `unsound = "all"` under `[advisories]`: cargo-deny's own default for both checks only the workspace's direct dependencies. |
| npm audit, for each npm package that ships (`cargo xtask deps npm-audit <dir>` on its own) | A runtime dependency without a lockfile to audit, or, once there is one, any `npm audit --omit=dev` advisory that the package's `npm-audit.toml` does not record, or an invalid or expired entry there. An audit that could not reach the registry is red too. No npm package ships today: the `@nexus-flow/mcp` runner shim left with the MCP server (NXS-368). |

Both workflows install one exact cargo-deny version (`tool: cargo-deny@<x.y.z>`), and a test in
`xtask/src/deps.rs` keeps it that way. A new cargo-deny release can change what the gate checks:
0.22.0 narrowed the `unmaintained` default to direct dependencies, which hid five recorded
advisories and one unrecorded one from 2026-11-24 until NEX-266. Moving the pin is a change of its
own: read the release's changelog for a changed default before you move it.

Out of scope, with the reason: `content/` (the website's content provider, never shipped to a
user) and the npm dev-dependencies (esbuild builds the bundle but is not in it).

Because `require-green-ci.sh` refuses to tag a commit whose `ci.yml` run is not green, **an open
advisory also blocks a release** until it is fixed or recorded. That is intended: a release never
ships an advisory nobody decided on.

Run the same gate locally from the repository root (it needs `cargo-deny` and `npm`):

```bash
cargo xtask deps audit       # brew install cargo-deny, or cargo install cargo-deny
```

## Who is notified

> **Proposed, owner to confirm.**

1. **The owner**, through GitHub. A failed scheduled run notifies the account that last edited the
   `cron:` line of `dependency-audit.yml`; a failed `ci.yml` run notifies whoever pushed. The
   owner's GitHub notification setting for Actions must be "failed workflows only" or wider, by
   e-mail, so the daily run reaches a person and not only a tab.
2. **The PM** of this repository, by the owner or by whoever reads the red run first. The PM
   opens the board item (below) and assigns the work.

CI does not open a GitHub issue by itself. The repository is public, and an issue that says "the
shipped binary is affected by X" before the fixing release exists would announce the hole.
Discussion of an advisory that affects users goes into a private GitHub security advisory on the
repository until the fixing release is out.

## Response time per severity

> **Owner-confirmed (2026-10-24).** The clock starts when the gate first goes red on the advisory
> (the run's timestamp is the evidence).

| Severity | Response |
|---|---|
| **Critical** | Within **72 hours**: a fixed release, or a documented mitigation (what is affected, why users are not exposed, or what they must do) recorded on the board and in the exception. |
| **High** | Within **14 days**: a fixed release. |
| **Medium** | With the **next regular release**. |
| **Low** | **Recorded**, no deadline: fixed when convenient, or a dated exception. |

The severity is the advisory's own (GHSA severity for npm, the CVSS score of a RustSec
advisory). A RustSec **unmaintained** or **unsound** notice without a CVSS score counts as
**low** unless the reading below finds the unsound path reachable in our use; then it is
raised. Severity may be **raised** for our use, never lowered, and the reason goes on the item.

## What to do when the gate is red

1. **Open a board item**, one per advisory (or per crate when several advisories land on one
   crate at once): `nxf create --type bug --title "<advisory id>: <crate> <what it allows>"
   --priority <P0 critical, P1 high, P2 medium, P3 low>`. Paste the advisory id, its URL and the
   red run's URL into the description.
2. **Read whether we are exposed.** Which artifact links the crate, under which feature
   (`cargo tree -i <crate> --all-features -e features`), and whether our code reaches the affected
   path. Write the answer as a note on the item.
3. **Fix it, if a fixed version exists.** In this order of preference:
   - `cargo update -p <crate>@<version>` (stays inside the declared semver range; no manifest
     change);
   - a manifest change that drops the path (for example a feature that pulls in a legacy stack:
     2dn0 removed rustls 0.21 and h2 0.3 by turning off `aws-sdk-dynamodb`'s deprecated `rustls`
     feature);
   - a version bump of the direct dependency, with its tests;
   - for npm: `npm audit fix` (in-range only, never `--force` without reading what it bumps),
     then `npm run build` and the bundle smoke step of `ci.yml`.
   The fix goes through the normal chain like any other ticket. A fix for a critical or high
   advisory ships as a release marked as a security release (6j6v.qs7j).
4. **Otherwise, record an exception.** Only when no fixed version exists, or the fix needs work
   that cannot land within the response time. See the next section.

## How an exception is recorded

An exception is one entry, in the file the gate reads, in this exact shape:

```toml
# deny.toml, under [advisories]
ignore = [
    { id = "RUSTSEC-2024-0449", reason = "expires 2027-01-31: <why it is accepted, and whether we are exposed> (6j6v.xxxx)" },
]
```

```toml
# <npm package>/npm-audit.toml (create it when the first npm exception is needed)
ignore = [
    { id = "GHSA-xxxx-xxxx-xxxx", reason = "expires 2026-12-31: <why> (6j6v.xxxx)" },
]
```

- **`id`**: the advisory id exactly as the gate prints it (`RUSTSEC-…` or `GHSA-…`).
- **`reason`** starts with **`expires YYYY-MM-DD:`**. The gate is red again on the day after that
  date, without anybody touching the tree, so the decision gets taken again rather than
  forgotten. Pick the date by severity: no further out than the response time for critical and
  high, the next regular release for medium, at most three months for low.
- The reason **names the board item** that carries the decision, standing alone: a Linear ticket
  id such as `NEX-214` (uppercase team key, a dash, digits), which is where v2's tickets live
  until they move into v2 (RFC 0002), or a v1 board id such as `6j6v.xxxx`. The item holds the
  reading of whether we are exposed, and the follow-up that removes the exception. An advisory
  id such as `RUSTSEC-2024-0449` or `CVE-2024-1234` is not taken for a ticket id.
- One entry per advisory, never a pattern, never a whole crate.
- A bare id without a reason is refused, and so is any entry without an expiry or a board item.
- An exception whose advisory no longer fires is reported. For npm, `deps npm-audit` warns; for
  Rust, `cargo deny` warns `advisory-not-detected`. Remove it in the next change.

Renewing an exception is a new decision: change the date and add a note to the board item saying
why it is still accepted.

## What evidence is kept

For every advisory the gate has gone red on:

| Evidence | Where it is kept |
|---|---|
| **The advisory**: id, URL, severity, affected crate and versions | The board item's description. |
| **The first red run** (the clock's start) and the run that went green again | Their URLs, as notes on the board item. |
| **The decision**: fixed, or accepted until when and why | The board item's notes, plus the exception entry in git (`git log -p deny.toml` shows who recorded it and when). |
| **The fixing release** | The board item's close reason names the version and the commit or PR. |
| **The audit result of each release** | The `dependency-audit` job of the `ci.yml` run on the tagged commit. It goes into each release's evidence record (B-4, 6j6v.tqd9), which keeps it for 10 years. |

Until B-4 archives the run logs, GitHub keeps them for 90 days only. The board item, the git
history and the release notes are what lasts until then.

## Current exceptions

Recorded by 2dn0 on 2026-10-24, when the gate was introduced:

| Advisory | Crate | Kind | Expires | Item |
|---|---|---|---|---|
| RUSTSEC-2024-0449 | unsafe-libyaml 0.2.11, via serde_yaml 0.9 (nexus-chat) | unmaintained | 2027-01-31 | 6j6v.spqq |
| RUSTSEC-2026-0543 | chrono 0.4.45, via rmcp 3.9 and schemars 1.2 (nxs) | unmaintained | 2027-02-28 | 6j6v.n2wj |

Every other advisory found on that day was fixed in the same change. The list is in the
session report on 6j6v.2dn0.

Recorded on 2026-11-18, when RUSTSEC-2026-0543 turned `dependency-audit` red: no safe upgrade
exists, and rmcp 3.11.0 still requires chrono.

Recorded on 2026-11-21 by NEX-88, when the NoCentralDB SDK brought in zbus 5:

| Advisory | Crate | Kind | Expires | Item |
|---|---|---|---|---|
| RUSTSEC-2026-0370 | zvariant 5.15.1, via nxs's own keyring store (zbus-secret-service-keyring-store → secret-service → zbus 5.19) (nxs) | unmaintained | 2027-02-21 | NXS-658 |
| RUSTSEC-2026-0371 | zbus_names 4.3.5, via the same path (nxs) | unmaintained | 2027-02-21 | NXS-658 |
| RUSTSEC-2026-0372 | zvariant_derive 5.15.1, via the same path (nxs) | unmaintained | 2027-02-21 | NXS-658 |

The three crates were merged into zbus 6, and reach us only through nxs's own Linux keyring
store, which pins zbus 5; no safe upgrade exists. NXS-658 drops all three when our keyring store
moves to zbus 6.

Recorded on 2026-11-30 by NXS-277, when the NoCentralDB pin moved to 0.2.0-beta.2:

| Advisory | Crate | Kind | Expires | Item |
|---|---|---|---|---|
| RUSTSEC-2026-0215 | smallstr 0.3.1, via nocentraldb (ncdb-core → yrs 0.28.2) (nxs) | unmaintained | 2027-02-28 | NXS-293 |

No fixed version exists, and only NoCentralDB or yrs can drop it. The same pin move took
ed25519-dalek and curve25519-dalek 4.1.3 out of the graph, so the exception for RUSTSEC-2026-0620
(NEX-264) is gone.

Recorded on 2026-12-07 by NXS-349:

| Advisory | Crate | Kind | Expires | Item |
|---|---|---|---|---|
| RUSTSEC-2026-0649 | serde_json 1.0.154 | exposure reading on NXS-349; dropped at the NoCentralDB pin move | 2026-12-21 | NXS-349 |
| RUSTSEC-2026-0650 | serde_json 1.0.154 | exposure reading on NXS-349; dropped at the NoCentralDB pin move | 2026-12-21 | NXS-349 |

Recorded on 2026-12-28 by NXS-648, when RUSTSEC-2026-0724 (zbus 5.19.0) turned `dependency-audit`
red; gone on 2026-12-29 (NXS-636), when the lockfile moved zbus to 5.19.1, which is patched.

Recorded on 2026-12-29 by NXS-666, when RUSTSEC-2026-0740 (zbus 5 and 6) and RUSTSEC-2026-0741
(zvariant up to 5.15.1) turned `dependency-audit` red; gone on 2026-12-30 (NXS-666), when the
NoCentralDB pin moved to 0.7.0-beta.4, which takes zbus 6.10.0:

| Advisory | Crate | Kind | Expires | Item |
|---|---|---|---|---|
| RUSTSEC-2026-0740 | zbus 6.9.0, via nocentraldb (nocentraldb → zbus 6.9.0; → secret-service 6 → zbus) (nxs) | vulnerability, medium | 2027-01-12 | NXS-666, NOC-1079 |

A lockfile update moved nxs's own zbus 5 to 5.19.2 and zvariant to 5.15.2, which clears both
advisories on the 5.x line and RUSTSEC-2026-0741 everywhere. nocentraldb 0.7.0-beta.3 pins zbus
=6.9.0, so the exception goes with the pin of 0.7.0-beta.4, which takes zbus 6.10.

Found on 2026-11-29 by NEX-266, once `unsound = "all"` was restored: RUSTSEC-2026-0486 (unsound,
rustix 1.1.4's xattr functions, via xattr → tar → nexus-flow-cli). Fixed in the same change by
moving rustix to 1.1.6; no exception was recorded.
