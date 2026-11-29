# 2026-11-29 · NEX-144 · The coordination space's keys count the goals until requests are declared

- Decided by: coder on NEX-144; provisional until pm or the owner says otherwise
- Why: NEX-144 asks for one numbering per tag across goals and requests, but `requestsRequest` is declared by NEX-159, which NEX-144 does not depend on. The store's `coordination_keys::KEYED` lists the keyed collections of the coordination space, and minting and resolving read every collection in it; it holds `goalsGoal` alone, and NEX-159 adds `requestsRequest` to it, with a way to read every request's key, and a test of a goal and a request with one key.
- Instead of: declaring `requestsRequest` here, which is NEX-159's model change; or waiting for NEX-159, which holds up NEX-145's goals.
- Topics: goals, requests, coordination, store, v2
