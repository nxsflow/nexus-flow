# 2026-11-29 · NEX-112 · A key two tickets hold links neither, and a ticket never mentions itself

- Decided by: coder on NEX-112
- Why: RFC 0002 resolves a cited key through `byKey` and leaves a key it cannot resolve as text, but does not say what a key two tickets hold (RFC 0002, "Two members with one tag") does. A bare key names neither of them for certain, as an argument naming it is `ambiguous_key`, so the parser links neither and the key stays text; a later write links it once one ticket holds it, and `--add-mention` with the `~` form links either by hand. A ticket's own key in its text is skipped, since `--add-mention` refuses a ticket mentioning itself. A key links only when a member's record carries its tag, a removed member's included, as the RFC's "holds or held" reads.
- Instead of: linking every ticket that holds the key, which adds a false mention for each shared key; or refusing the write, which would make a description fail on a key a sync made shared.
- Topics: tickets, mentions, v2
