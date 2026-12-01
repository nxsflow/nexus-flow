# 2026-11-30 · NXS-160 · A request to a repository that left is conflict, and an unknown request not_found

- Decided by: coder on NXS-160
- Why: RFC 0009 names only `request_transition_not_allowed` and `repository_name_ambiguous`. A repository that left refuses a new request by its record's state, which `nxs` reports as `conflict`, as it does a pm that is paired already; a repository name no record holds is `not_found`, as the coordination commands already report it; a request key or id the copy does not hold is `not_found`, v1's code for "what the command names does not exist", since `key_not_found` names tickets; a goal is RFC 0005's `goal_not_found`.
- Instead of: `validation` for a repository that left, which names a malformed argument; or `key_not_found` for a request.
- Topics: requests, errors, cli, v2
