# 2026-12-23 · NXS-605 · A device that holds the person's account finds or creates the space before the browser joins

- Decided by: coder on NXS-605, the safer of the orders the engine allows; put to pm to confirm
- Why: RFC 0012 runs the find step after leg 2. Where nxs holds the person's account (`created`, `kept`, `same`) and the checkout's `nexus-flow.toml` names no space, the account holds nothing yet that the relay could serve the browser's wait from, so the browser's wait is never posted and the setup ends in `timeout`. The device is already in the person's account there, so the space it finds or creates before leg 2 is the same one it would after, and the browser is added to it as admin when it pairs, as for every space the device administers. Where nxs joins the person's account (`pair`), the step runs after leg 2 as the RFC has it, once the account's spaces are caught up.
- Instead of: running the step after leg 2 on every path, which ends the first machine's setup in `timeout`; syncing the account space alone before the hand-off, which the store's open does not offer.
- Topics: sync, pairing, spaces
