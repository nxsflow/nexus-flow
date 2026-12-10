# 2026-12-10 · NXS-368 · nexus-flow has no MCP server and no npm package

- Decided by: Carsten (card nxs-225-stable, 2026-12-07); carried out by coder on NXS-368
- Why: the owner decided that nexus-flow does not use its MCP server, and that it goes once v2's move onto `main` no longer needs it. `nxs mcp` left v2 with v1's crates (NXS-354). This removes what was left: the `@nexus-flow/mcp` runner shim in `npm/`, its workflow `npm-mcp-ci.yml`, `release.yml`'s `publish-npm` job, the shim's places in `cargo xtask channels check`, `platforms check` and `deps audit` (which now audits no npm package), and its exemption in the `changes` check. The staged `@nexus-flow/mcp@0.225.0` stays unapproved, so it never goes live.
- Instead of: keeping the shim and its staged release path for a server nexus-flow no longer ships; publishing the staged 0.225.0.
- Topics: release, mcp, npm
