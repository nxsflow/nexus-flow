# 2026-11-30 · NXS-225 · A wrong-kind write is refused with one code per required kind, and space_kind_unknown

- Decided by: Carsten (on NXS-225, 2026-11-30)
- Why: the two codes that exist name the kind a write needs; `not_a_coordination_space` keeps that pattern for goals and requests; a decision, which needs a repository space (RFC 0003), is refused with `not_a_repository_space`; and `space_kind_unknown` names the case where the store cannot read the kind.
- Instead of: one generic `wrong_space_kind` with the required kind as a field; a message without a code.
- Topics: spaces, error-codes, store
- Supersedes: 2026-11-23-NEX-95-a-wrong-kind-refusal-carries-a-code-only-where-a-module-rfc-names-one.md
