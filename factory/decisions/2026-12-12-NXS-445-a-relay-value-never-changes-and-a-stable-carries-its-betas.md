# 2026-12-12 · NXS-445 · A release's relay never changes, a stable carries its last beta's, and 0.700.0-beta.1 got its value once

- Decided by: coder on NXS-445
- Why: manufakt.io reads the value to check its relay pin, so it holds for a version from its first entry on. commit-back writes every entry back as it is, refuses an entry for the version with another relay, and refuses a stable whose lock pins another relay than its last beta's entry names. 0.700.0-beta.1 was indexed before commit-back wrote the field; it got the value its tag's `Cargo.lock` pins (ncdb-relay 0.5.0-beta.1, protocol 1) in this change, and a test holds that every committed entry names a checked relay, so the ticket's "for any released version" holds from the first release.
- Instead of: leaving 0.700.0-beta.1 without a relay, which would leave the one released version a consumer cannot check; or copying the beta's value into a stable whose lock differs, which would publish a relay the stable was not tested with.
- Topics: release, relay, release-notes
