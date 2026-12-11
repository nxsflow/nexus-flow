# content provider — federated `/open-source` content

Successor of the retired `site/` renderer (nxsflow.com migration, spec
`docs/specs/nxsflow-com-migration.md` §4, item `6j6v.0a6p`).

This repo no longer hosts a landing site. It delivers **data**: the
[`nxsflow-landing-page`](https://github.com/nxsflow/nxsflow-landing-page) shell owns layout,
design, and components, and renders the suite story on the `nxsflow.com` homepage (it was the
`/open-source` page until 2026-09) from the federated content this provider assembles.

## Outputs

`node assemble.mjs` writes an upload-ready tree under `dist/`:

| File | Uploaded to | Served at |
|---|---|---|
| `dist/content.json` | `s3://nxs-<env>-artifacts/content.json` | `/nxs/content.json` |
| `dist/docs.json` | `s3://nxs-<env>-artifacts/docs.json` | `/nxs/docs.json` |
| `dist/docs/<locale>/<slug>.md` | `s3://nxs-<env>-artifacts/docs/<locale>/<slug>.md` | `/nxs/docs/<locale>/<slug>.md` |

- **`content.json`** — the suite story as a versioned, discriminated **section union** (hero,
  terminal-demo, feature-grid, changelog, powered-by, download-cta), per locale. The wire shape is
  the landing's **content-contract v1**; it is validated against the published JSON schema in CI
  (fail-closed at the source — a contract break stops here, not at the consumer).
- **`docs.json`** — a navigation tree + **per-URL** page refs, grouped into the suite's three
  **building blocks** (`groups`, added additively by the landing as cyb7.93q6 and filled here by
  6j6v.9e3r — `contract` stays `"1"`, and a renderer without group support renders flat). The page
  bodies are uploaded as **separate** markdown objects under `docs/*` (no monolith); the landing
  renders each behind its markdown sanitizer.

## Sources (canonical, never hand-copied)

- Story copy: [`data/story.mjs`](data/story.mjs) (EN + DE), grounded in the repo `README.md`.
- Terminal demo: [`data/terminal-demo.json`](data/terminal-demo.json) — real `nxf` output, frozen:
  the test that generated it and held it to the binary left the repository with v1's crates
  (NXS-194), so nothing regenerates or checks it now. NXS-414 regenerates it from v2's `nxs`.
- Changelog entries: the repo-root `release-notes.json` (prod embeds the stable ring, staging the
  beta ring), plus `feed: /nxs/release-notes.json`. The file is frozen at 0.225.0: nothing has
  written it since the fragments stopped folding into it (NXS-357). A release's notes are now
  `release-notes/X.Y.Z.md`, listed in `release-notes/index.json` (NXS-359, NXS-360).
- Docs: `lib/docs.mjs`'s `BUILDING_BLOCKS` is the one list that drives them. A block reads up to
  two trees: its guide tree (`crates/<crate>/docs/guide/{en,de}/*.md`, the topics its binary's
  `guide` command serves) and its web documents (below). v2 ships no guide yet: v1's guide trees left
  with the crates that carried them, so the registry is the `nxs` block alone, with a placeholder
  start page saying v2's docs are coming (NXS-412). NXS-414 writes v2's guides and brings their
  blocks back. A block with no pages at all contributes no group (the contract rejects an empty
  one).
- Web documents: [`docs-blocks/<block>/{en,de}/*.md`](docs-blocks/README.md) — a block's **second**
  source (`6j6v.1pxs`), published before its guide topics. Website-only: it carries each non-`nxs`
  block's `index`, and pages no binary serves. Web-only is a PLACE, not a switch — a `.md` under a
  guide tree that the binary does not know is a failing build. Each nav entry says which source it
  came from (`source: "guide" | "web"`); the list itself is source-blind.

- Page summaries: `BUILDING_BLOCKS[].summaries` in [`lib/docs.mjs`](lib/docs.mjs) — one line per
  page per locale, which becomes that page's `<meta description>` (`6j6v.5cxr`). Mandatory: a page
  without one fails the build.

  Published slugs are **`<block>-<topic>`** (`nxs-getting-started`): blocks share one document, so
  bare topic names would collide, and docs.json slugs are duplicate-free by contract. Cross-links
  between pages use that slug, and `checkCrossLinks` fails the build on any target the landing's
  `docsHref` could not resolve — an un-carried cross-reference degrades to plain text with no error
  otherwise.

## Commands

```bash
npm ci                 # locked install (ajv, the only dep)
npm test               # node --test — the provider unit tests
node assemble.mjs [--out dir] [--channel stable|beta] [--base-path /nxs]
node validate.mjs [--content dist/content.json] [--schema <url|path>]
```

## CI

- **`content-ci.yml`** (PR gate, replaces `site-ci.yml`): locked install → unit tests → assemble →
  validate against the vendored contract mirror.
- **`publish-content.yml`** (deploy, replaces `site.yml`): assemble → validate (vendored **and**, when
  configured, the landing-published schema) → OIDC upload to the `nxs-<env>-content-publish` role's
  content prefix → `content-updated` `repository_dispatch` to the landing (prod).

## Owner configuration

Two coordination handles (no account ids / URLs are committed — this repo goes public):

- **`vars.CONTENT_CONTRACT_SCHEMA_URL`** (repo *variable*): the landing-**published** content-contract
  schema URL. Until the apex go-live, set it to the landing **prod-distribution** URL
  (`https://<prod-distribution>/schema/content-contract-v1.json`); after go-live,
  `https://nxsflow.com/schema/content-contract-v1.json`. When unset, `publish-content.yml` validates
  only against the vendored mirror and emits a warning (drift at the source is then not caught).
- **`secrets.LANDING_DISPATCH_TOKEN`** (repo *secret*): a cross-repo token (fine-grained PAT or App
  installation token) allowed to `POST /repos/nxsflow/nxsflow-landing-page/dispatches`. Enables the
  prod `content-updated` dispatch; when unset the dispatch is skipped and the landing's staleness
  backstop picks the content up.

`schema/content-contract-v1.json` is a **vendored mirror** of the landing-published schema, kept for
offline/dev + the test-suite gate. `NXS_<ENV>_ACCOUNT_ID` (shared with the release dual-publish
window) resolves the target account/bucket.
