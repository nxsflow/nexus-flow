# 2026-12-01 · NXS-161 · `request_transition_not_allowed` names the status and the transition in its message, and in the seam's error

- Decided by: coder on NXS-161
- Why: RFC 0009 gives the error "with the request's `status` and the transition asked for", and `nxs` prints v1's error object, `{kind, msg}` (NEX-97), as it does for `repository_name_ambiguous`, whose matching repositories are in its message. So the CLI's message names the request's key, its status and the transition, and the seam's `RequestError::TransitionNotAllowed` carries `status` and `transition` as fields for manufakt.io. A transition by the side the table does not name, or by a repository that is neither side, is refused with the same code: the table's "Who" column is part of `nxs`'s rule, and the message names the side that may take it (`by_side`). The pair is checked before the side, so a move no side may take names the pair.
- Instead of: extra keys in the error object, which would make v2's object differ from v1's; or `forbidden` for the wrong side, a code RFC 0009 does not name for the rule.
- Topics: requests, errors, cli, seam, v2
