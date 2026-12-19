# 2026-12-18 · NXS-572 · The browser engine holds the recovery code it gave until close, and the page's object reaches it weakly

- Decided by: coder on NXS-572
- Why: the SDK's `RecoveryCode` holds the database open, so a code the page kept would keep the database, and on OPFS its lock, after `engine.close()`. The engine keeps every code `recoveryCode()` gave and drops them at `close()`; the page's `RecoveryCode` reaches its code weakly, reads empty after `close()`, and its `confirm` rejects with `other`. Its shape mirrors the SDK's TypeScript `account.recoveryCode`: `words`, `challenge`, and `confirm([word, word])` in the order of `challenge`.
- Instead of: handing the SDK's code to the page's object, which kept the database open after `close()` (the smoke test's node did not exit); or giving only the words, which leaves the page no way to make the database forget the code.
- Topics: browser, recovery
