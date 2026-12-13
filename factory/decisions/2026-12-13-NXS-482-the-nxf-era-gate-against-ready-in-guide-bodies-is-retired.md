# 2026-12-13 · NXS-482 · The nxf-era gate against `ready` in guide bodies is retired

- Decided by: coder on NXS-482
- Why: the content test "no published guide body prints `ready`" held nxf's rule of 2026-09-02 (6j6v.4dvc): there was no `nxf ready`, so `ready` in code font taught a lane nobody could type. In v2 `nxs ticket ready` is a verb (RFC 0002, "Derived state"), so the same test fails on a correct line such as "`nxs ticket` reads the lanes `next`, `ready` and `blocked`". Narrowing it to the nxf guide tree would guard nothing: the docs registry publishes the `nxs` block alone (NXS-412, NXS-466), and no nxf page is published any more. What keeps a v2 guide page honest about its commands is `crates/nxs/tests/guide.rs`, which runs every console block against the binary.
- Instead of: narrowing the test to the nxf guide tree, which is no longer published, so the test would pass on an empty set; or keeping it and wording the v2 pages around it, as NXS-467 had to.
- Topics: docs, content, v2, testing
