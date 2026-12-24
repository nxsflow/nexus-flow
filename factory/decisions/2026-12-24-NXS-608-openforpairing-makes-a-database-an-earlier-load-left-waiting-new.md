# 2026-12-24 · NXS-608 · openForPairing makes a database an earlier load left waiting new

- Decided by: coder on NXS-608, as proposed to pm
- Why: RFC 0012 deletes a browser's pairing database at the next load while it still waits, and lets a new request replace the old one. NoCentralDB keeps a request in the process that posted it, so a later load cannot withdraw it, and the relay refuses a second open request from the same member until the first lapses. So `openForPairing(name)` asks what the name holds (`Engine::browser_database`), deletes a `"waiting"` database, and makes a new one with a new member, which may post at once. A `"paired"` database is still reopened as it is, an account database still refused with `not-for-pairing`, and `openPersistent(name)` reopens either pairing kind as it is (NXS-579, NXS-586), so a page that needs the old member keeps it.
- Instead of: the page calling `openPersistent(name)` and `discardPairing` before `openForPairing` again, three calls for every load; reopening the waiting database as it is, whose request the relay refuses until the old one lapses.
- Topics: browser, pairing, storage
