# Web documents — a block's second source

A building block has **two** sources of documentation, and the published feed carries them as one
list:

| Source | Path | Served by |
|---|---|---|
| Guide topics | `content/guides/<block>/<locale>/<topic>.md` | the website, with every console block run against the binary |
| Web documents | `content/docs-blocks/<block>/<locale>/<name>.md` | the website only, with no test behind its samples |

The layout is the same in both — `<locale>/<name>.md`, one file per locale, each opening with an
`# H1` — so there is nothing new to learn here. `assertTopicParity` in
[`../lib/docs.mjs`](../lib/docs.mjs) holds this tree against each block's `documents` list in
`BUILDING_BLOCKS`: a file nobody lists, or a listed name missing in one locale, fails the content
build rather than silently never publishing.

## Why web-only is a PLACE, not a switch

Every `.md` under a **guide** tree is a topic: `assertTopicParity` fails the build on a file the
block does not list, and `crates/nxs/tests/guide.rs` runs every console block of every page it
finds (NXS-466). A document whose commands must not be run therefore needs a tree of its own, not a
flag.

## What lives here

Nothing yet: v2's start page, `nxs/getting-started`, is a guide topic (NXS-466). The block indexes
NXS-414 brings with later blocks go here.

Each non-`nxs` block owes the website an `index` — its own introduction, which the landing renders
at `/open-source/docs/<block>` and stacks onto the docs start page. That is a **convention the
assembler enforces**, not a habit: `buildDocs` throws when a block that publishes pages has no
index, when no `nxs` block carries a `getting-started` (the start page itself), and when a document
here shadows a guide topic of the same block. They are semantic rules, so the JSON schema cannot
express them — the throw is what actually stops a broken feed before it is published.

The authoring rule is sharp, because those introductions are read one after another on that one
page:

> **A block index must not repeat what `nxs/getting-started` has already said** — no installation,
> no `nxs init`, no workspace layout. It introduces ITS block: what the block is for, what the first
> step inside it is, and where to go from there.

Cross-links use the published slug (`[commands](nxs-commands)`), the same as in the guides;
`checkCrossLinks` fails the build on a target the landing could not resolve. Fenced ` ```console `
blocks are **not** executed here — unlike the guide tree, this tree has no test behind it, so keep
samples to what the guides already prove.
