# Releasing nexus-flow

How a beta and a stable of nexus-flow are released, step by step, and who takes each step. The
design behind it is `docs/specs/release-management.md` §5.5; the decisions are NXS-350 and NXS-360
(`cargo xtask decisions --topic release`).

## The rings

| Ring   | Tag                | Comes from    | Who tags                                        | Published as                                                                      |
| ------ | ------------------ | ------------- | ----------------------------------------------- | --------------------------------------------------------------------------------- |
| alpha  | `vX.Y.Z-alpha.N`   | `main`        | `alpha.yml`, after each merge that ships        | a GitHub prerelease with the archives; no S3 channel, so `nxs self-update` never offers it |
| beta   | `vX.Y.Z-beta.N`    | `release/X.Y` | `tag-beta.yml`, which pm dispatches after the owner approved the beta's package | S3 channel `beta`, a GitHub prerelease, and `@nexus-flow/browser` on npm under `beta` |
| stable | `vX.Y.Z`           | `release/X.Y` | the owner (admins only), after confirming the stable's notes | S3 channel `stable`, the latest GitHub release, and `@nexus-flow/browser` on npm under `latest` |

`main` keeps producing alphas. A minor line `X.Y` is stabilised on its branch `release/X.Y`, so a
stable holds exactly the product code of its last beta. Every beta and stable is built from its
own tag by `release.yml`; there is no promotion copy.

The notes of a version are one file, `release-notes/X.Y.Z.md`, from its first beta to its stable
(`release-notes/README.md`). It is the GitHub release body of each beta and of the stable.

## The first beta of a minor line, `X.Y.0-beta.1`

1. **pm drafts the notes.** On a branch from `main`, `cargo xtask draft-notes X.Y.0` writes the
   skeleton of `release-notes/X.Y.0.md` from the fragments under `changes/`. pm curates it and
   opens the notes PR against `main`, with the label `skip-changes`.
2. **pm proves the build.** `gh workflow run release.yml --ref main` is a dry run (NXS-413): it
   builds, signs with a throwaway key and self-verifies the four archives, and publishes nothing.
3. **pm prepares the approval package**, a needs-owner ticket that holds:
   - the scope: what the beta carries since the last release, by feature, and its known issues;
   - the notes PR;
   - the dry run, its link and result;
   - pm's recommendation.
4. **The owner approves** ("Freigabe") on the ticket, or says what to change.
5. **pm merges the notes PR** once its checks are green (NXS-350: after the owner's approval of the
   package, pm merges the notes).
6. **pm cuts the branch:** `cargo xtask cut X.Y.0 --from <merge commit of the notes PR> --push`. It
   creates `release/X.Y` at that commit, sets the workspace version to `X.Y.0` there, pushes the
   branch, and prints the next steps.
7. **pm raises `main`** to `X.(Y+1).0` in a PR with the label `skip-changes`, as the cut prints it,
   so the alphas on `main` sort above the line. The PR changes `Cargo.toml` and `Cargo.lock`, so the
   owner merges it.
8. **pm sets the beta tag** through the workflow `tag-beta.yml` (NXS-443), on the head of
   `release/X.Y`:

   ```bash
   gh workflow run tag-beta.yml --ref main \
     -f version=X.Y.0-beta.1 -f commit="$(git rev-parse origin/release/X.Y)"
   ```

   It runs only from `main`, with a full commit sha. It refuses, and creates nothing, unless the
   tag is new, `cargo xtask verify-tag` passes for it on the commit (the workspace version, the
   commit on `release/X.Y`, the notes file) and the `ci.yml` run for the commit is green; it waits
   up to 40 minutes for a run still going. Then it mints a token of the dedicated release-tag
   GitHub App (NXS-444) and creates the annotated tag with it, and that tag push starts
   `release.yml`. The job runs in the environment `release-tag`, which holds the App's id and key
   and admits `main` only. Only the team `release-agents` and that App can create a beta tag, and
   nobody can move or delete one (NXS-433): a beta that fails is followed by the next number,
   never re-tagged.
9. **pm watches the run** (below) and reports the result on the package's ticket.
10. **pm merges the commit-back PR** (below).
11. **The owner approves the browser package on npm** (below).
12. **Dogfood.** `nxs self-update --channel beta`.

## A later beta, `X.Y.Z-beta.N`

- **A fix for the line** lands on `main` first, like any change, with its fragment. pm then has it
  cherry-picked onto `release/X.Y` (`git cherry-pick -x <sha>`) in a PR against the branch, which
  takes the fragment with it.
- **The notes.** On a branch from `release/X.Y`, `cargo xtask draft-notes X.Y.Z` keeps the curated
  file and writes *Changes since beta N-1*. pm curates it and opens the notes PR against
  `release/X.Y`.
- **The package, the approval and the tag** follow steps 3 to 10 above, without a cut and without
  the raise of `main`; the dry run runs on `release/X.Y`.

`release/*` is protected like `main` (NXS-433): every change reaches it through a pull request
with the same required checks, and a PR against `release/X.Y` waits for the owner like a PR against
`main`; only the notes PR of an approved beta is pm's to merge. The cut creates the branch itself,
since the required checks are not enforced when a branch is created.

## A patch line, `X.Y.Z` with `Z > 0`

`cargo xtask cut X.Y.Z` sets the version on the head of the existing `release/X.Y`, which must
equal `origin`'s, in a commit on the local branch; `main` needs no raise. `release/*` takes every
change through a pull request, like `main` (NXS-433), so pm pushes that commit to a branch of its
own and opens a PR against `release/X.Y`, which changes `Cargo.toml` and `Cargo.lock`, so the owner
merges it:

```bash
cargo xtask cut X.Y.Z
git push origin release/X.Y:refs/heads/set-version-X.Y.Z
# open the PR set-version-X.Y.Z → release/X.Y; once it is merged, reset the local branch:
git fetch origin && git branch -f release/X.Y origin/release/X.Y
```
 Its betas and its stable then follow this runbook. A
security backport to an older line is `docs/specs/maintenance-and-backports.md`.

## The stable, `X.Y.Z`

1. **pm drafts the stable notes** on a branch from `release/X.Y`: `cargo xtask draft-notes X.Y.Z
   --stable` redrafts *Fixed bugs* for the stable ring and drops *Changes since beta*. pm also
   deletes every fragment under `changes/` (not `changes/README.md`): a stable tag on a branch that
   still holds one is refused.
2. **pm publishes the notes as an artifact** for the owner, who revises and confirms them there.
   pm writes the confirmed text into the notes PR against `release/X.Y`.
3. **pm runs the promotion check**, once the latest beta's GitHub release is at least 7 days old:

   ```bash
   cargo xtask promotion-check X.Y.Z
   ```

   It prints the five conditions as a table: the soak of the latest beta, no open regression
   (manual, on the tracker), the same product code on `origin/release/X.Y` as that beta, the audit
   (`cargo deny check advisories` on the branch head), and the notes approved (manual, with the
   check that every breaking fragment's ticket is in the notes). It fails when a mechanical
   condition fails. The notes PR changes only `release-notes/` and `changes/`, so the table stays
   true once it is merged.
4. **pm proposes the stable** in a needs-owner ticket: the promotion-check table with the manual
   conditions filled in, the notes artifact, the notes PR, and pm's recommendation.
5. **The owner merges the notes PR and sets the stable tag** on the branch head:

   ```bash
   git fetch origin && git tag vX.Y.Z origin/release/X.Y && git push origin vX.Y.Z
   ```

6. **pm watches the run** and reports on the ticket.
7. **The owner merges the commit-back PR.**
8. **The owner approves the browser package on npm** (below).

## What `release.yml` does with a tag

1. **`meta`** runs `cargo xtask verify-tag --tag <tag> --commit <sha>` before anything is built.
   The tag must be `vX.Y.Z` or `vX.Y.Z-beta.N` (V1), with `X.Y.Z` the workspace version at the
   commit (V2), on `origin/release/X.Y` (V3). A stable needs a beta before it (V4), sits at the
   branch head (V5), has only `release-notes/` and `changes/` changed since that beta (V6) and no
   fragment left in `changes/` (V7). `release-notes/X.Y.Z.md` exists (V8). The answer decides the
   channel.
2. **`ci-green`** demands a green `ci.yml` run for the commit.
3. **`build`** builds the four targets, signs them with the release key and self-verifies them.
4. **`publish`** uploads to the tag's S3 channel (`download/<channel>/<version>/`,
   `manifests/<channel>.json`), then creates the GitHub release: a prerelease for a beta, the
   latest release for a stable, with `release-notes/X.Y.Z.md` as its body.
5. **`browser-package`** builds `nexus-flow-browser` for wasm32 as ci.yml's wasm32 job does and
   assembles the npm package `@nexus-flow/browser` at the release's version, with `SHA256SUMS` over
   its code (`.github/scripts/browser-package.sh`, NXS-496). **`publish-npm`**, after `publish`,
   stages it on npm under the version's dist-tag (`beta` for a beta, `latest` for a stable)
   through npm trusted publishing. The staged version is live only once a maintainer approves it
   (below). A dry run and a staging run check the tarball and print the command instead.
6. **`commit-back`** runs `cargo xtask commit-back --tag <tag> --date <day>` in a checkout of
   `main`: the tag's entry in `release-notes/index.json`, with the relay it needs read from the
   tag's `Cargo.lock` (NXS-445), `release-notes/X.Y.Z.md` as tagged (a
   beta writes it only when `main`'s copy differs), and for a stable the removal of the fragments
   it shipped. It pushes `release-notes/commit-back-<tag>` and opens a PR against `main` with the
   label `skip-changes`.

`release.yml` publishes no website content: the changelog is assembled from `release-notes/` on
`main`, which holds the release only once its commit-back PR is merged. That merge is a push to
`main` touching `release-notes/`, and `publish-content.yml` then publishes staging (the beta ring)
and prod (the stable ring) (NXS-437).

Watching the run means following it to the end (`gh run watch`), and checking the GitHub release,
the channel (`nxs self-update --channel <channel> --check`) and the commit-back PR. When a job
fails, its log says why; the fix goes to the line in a PR and ships as the next beta, and a stable
skips a broken version.

## The commit-back PR

The commit-back PR is opened with `GITHUB_TOKEN`, and a PR opened that way starts no workflows. pm
starts its checks by adding the label `ci` (NXS-691):

```bash
gh api repos/nxsflow/nexus-flow/issues/<number>/labels -f 'labels[]=ci'
```

The button "Approve workflows" on the PR's page starts them too, for whoever has the PR open.

- **After a beta,** pm checks that the PR changes only files in `release-notes/`, waits until every
  check is green, and squash-merges it at that head.
- **After a stable,** pm hands the PR to the coordinator as a merge card once its checks are green,
  and the owner merges it.

The merge publishes the website changelog on staging and prod; until then the website does not
list the release.

When the `commit-back` job fails, pm runs the same command by hand in a fresh checkout of `main`
and opens the PR itself.

## Owner step: approve the browser package on npm

`publish-npm` stages `@nexus-flow/browser` and does not publish it: npm makes a staged version live
only on a maintainer's approval with 2FA. After every beta and stable, the owner approves it on
npmjs.com (the package's staged versions), or:

```bash
npm stage list @nexus-flow/browser
npm stage approve <stage-id>
```

The run's summary names the version, its dist-tag and the package's `SHA256SUMS`. Publishing needs,
once: the trusted publisher on `@nexus-flow/browser` (this repository, workflow `release.yml`) and
the repository variable `NXF_NPM_PUBLISH_ENABLED=true`. Without them `publish-npm` fails and says
so; the archives and the GitHub release have shipped by then, and `commit-back` does not wait for it.

## When a release is broken

Set `"enabled": false` in the channel's manifest (the kill switch, immediate), and fix forward as
the next beta (spec §11). `nxs self-update` never downgrades.

## Rehearsing a change to the release chain

A dispatch of `release.yml` is a dry run unless it says `-f dry_run=false`. The staging rehearsal,
which publishes to the staging bucket with no GitHub release, takes two dispatches on a feature
branch: the full `ci.yml` gate first, then `release.yml` (spec §10.1).
