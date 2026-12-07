# 2026-12-05 · NXS-327 · nxs init does not report a relay refusal

- Decided by: the owner, on NXS-327 ("Option a", comment of 2026-12-05 12:21:39 UTC); written into RFC 0001 in NXS-312
- Why: `nxs init` stays offline and prints only `sync: relay|island`, as the code on v2 does. A relay's refusal of the space's creator already has one place where it is reported: the first `nxs sync` fails with `refused`, and `nxs sync --status` names the space in its `refused` field (NXS-228). RFC 0001, "Creating and finding a space", now says so instead of promising that init reports the refusal.
- Instead of: `nxs init` contacting the relay and reporting the refusal itself, which needs a code change and adds a network round trip to `init`.
- Topics: sync, relay, nxs, rfc
