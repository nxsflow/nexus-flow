---
type: internal
tickets: [NXS-368]
---
The `@nexus-flow/mcp` npm package leaves the repository with its CI workflow, and the release workflow no longer stages it on npm. nexus-flow does not use its MCP server; the package was staged for 0.225.0 but never approved, so no user ever received it.
