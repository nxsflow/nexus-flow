# 2026-11-29 · NEX-231 · `member list` prints `parent: null` until NoCentralDB exposes a sub-agent's signer

- Decided by: Carsten
- Why: RFC 0001 has `nxs member list` print `parent`, the member that signed a sub-agent's certificate, but NoCentralDB 0.1.0-beta.1 does not expose it: `MemberInfo` carries no parent, and no public call returns a member's certificate. Until a beta carries `parent: Option<MemberId>` on `MemberInfo` (R17), `parent` is `null` on every row, which is correct for devices and agents and a named, temporary gap for sub-agents. The request goes to NoCentralDB under NEX-211, with a ticket to remove the stop-gap. RFC 0001 says so.
- Instead of: (b) refusing `member list` when a sub-agent row would print; (c) storing the adder in nexus-flow's `spaceMember` record.
- Topics: members, nocentraldb, v2
