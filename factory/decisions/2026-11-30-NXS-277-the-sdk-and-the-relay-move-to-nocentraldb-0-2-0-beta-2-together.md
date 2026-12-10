# 2026-11-30 · NXS-277 · The SDK and the relay move to NoCentralDB 0.2.0-beta.2 together

- Decided by: Carsten, in the pm session, 2026-11-30
- Why: a relay is built from the same NoCentralDB tag as the SDK that talks to it; a 0.1 SDK against a 0.2 relay is unverified, and 0.2 widened the keys request (NOC-658). 0.2 also documents running the relay in a team's own stack, and the move from v1 needs it anyway (RFC 0008, "The run's own relay"). So NXS-277 pins `nocentraldb` to 0.2.0-beta.2, and the first real trial, in nxsflow/watch-bundestag, deploys NoCentralDB's relay from that tag.
- Instead of: staying on 0.1.0-beta.1 for SDK and relay, which works now but has no guide for a team's own stack and would move again; or pinning 0.2.0-beta.1, which the next beta supersedes.
- Topics: nocentraldb, sync, relay, release
