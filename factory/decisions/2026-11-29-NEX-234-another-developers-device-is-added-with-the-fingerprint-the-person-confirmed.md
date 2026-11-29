# 2026-11-29 · NEX-234 · Another developer's device is added with the fingerprint the person confirmed

- Decided by: Carsten
- Why: NoCentralDB adds a device of an account this device has never seen only once a person has compared that account's fingerprint, and RFC 0001 gave `nxs member add` no way to confirm it, so another developer could not join a space. A flag `--fingerprint <fingerprint>` keeps the human comparison without a prompt, which agents cannot answer: the person gets the fingerprint by a second channel, and `nxs` adds the device only when it matches the one it computes from the invitation. `Engine::member_add` takes it as an option. RFC 0001, "Adding another developer's device", says so.
- Instead of: (b) an interactive prompt that shows the fingerprint and asks for a yes; (c) leaving devices of other accounts out of v2 for now.
- Topics: members, spaces, v2
