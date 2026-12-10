---
type: feature
tickets: [NXS-135]
---
`nxs genesis create` writes the GENESIS template and the genesis guide in place of their placeholders.

## Problem
`nxs genesis create` wrote placeholders, so a team had no template for its product description and no guide on how to write it.

## Use
The template has a section for each part of a product description (what we build, who it is for, principles, no-gos, trade-offs, limits, architecture) and five default rules on what comes back to the owner under the `<!-- nexus-flow: owner-rules -->` mark, which `nxs merge-gate rules` reads. The guide says how to write each section and how to keep the rules readable for the merge gate. A repository that installed the placeholder guide sees it as `older_default`, and `nxs genesis create --update` replaces it; a GENESIS already written stays as it is.
