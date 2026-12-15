# 2026-12-15 · NXS-514 · nxs reaches manufakt.io and the release origin through the environment's proxy

- Decided by: coder on NXS-514
- Why: a Claude Code cloud session reaches the network only through the CONNECT proxy in `HTTPS_PROXY`, so every call `nxs` makes with ureq (the broker, the backend, self-update) goes through one shared client in `nxs::http` that takes the proxy of the URL's scheme from `HTTPS_PROXY`/`HTTP_PROXY` (either case, then `ALL_PROXY`) and reaches a host `NO_PROXY` names, or a loopback host, directly; ureq 2 neither honours `NO_PROXY` nor tells an https from an http proxy, so `nxs` picks the agent per URL itself
- Instead of: ureq's `try_proxy_from_env(true)`, which would send the loopback fakes of the tests and every `NO_PROXY` host through the proxy
- Topics: manufaktio, self-update, network
