# 2026-12-13 · NXS-466 · v2's guide tree is content/guides/nxs, published through content/ and held by a golden test

- Decided by: coder on NXS-466 (the place in the repository and the publishing through `content/` were pm's call on the ticket)
- Why: under `content/` the `content/**` trigger of `content-ci.yml` and `publish-content.yml` already covers the tree, so no workflow changes; content/ is not docs-only, so a guide edit also runs `crates/nxs/tests/guide.rs`, which runs every console block of every page. The pages are the `nxs` block's guide topics (`source: "guide"`), and `nxs-getting-started` is now the first of them, so the placeholder web document goes. Later guide pages are a file per locale, a line in `order` and a line in `summaries` (content/guides/README.md).
- Instead of: a tree under `crates/nxs/docs/guide`, as v1 had, which needs a new trigger line in both content workflows; or keeping the pages as web documents in `content/docs-blocks/nxs`, whose samples no test runs.
- Topics: docs, content, v2
- Supersedes: 2026-12-09-NXS-412-the-docs-feed-is-the-nxs-placeholder-alone-until-v2-has-guides.md
