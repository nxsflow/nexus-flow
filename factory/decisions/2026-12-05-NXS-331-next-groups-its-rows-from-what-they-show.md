# 2026-12-05 · NXS-331 · `nxs ticket next` in a terminal groups its rows from what the rows show

- Decided by: coder on NXS-331
- Why: the lane's rows carry no tier, and the seam and its JSON stay as they are (F4), so the screen reads the tiers back from the rows: a claimed ticket is a started epic when it is an epic or an open row names it as its parent, its open children stand under it, the other claimed tickets can close, and the open rest is ready. Under the default sort this is the order the store tiers them in; under `--sort id` the screen still shows the three groups
- Instead of: adding the tier to the seam's `NextPage` or to the row's JSON, which F4 rules out, or printing `next` as a plain list
- Topics: cli-output, nxs
