# 2026-12-19 · NXS-576 · A key store failure names a refusal by whether the keychain holds the item

- Decided by: coder on NXS-576
- Why: the macOS keychain reports a refused refresh-token item with varying platform errors, such as "An internal error has occurred." So nxs calls a failed read, write or removal of the item `key_store_access_denied` when the keychain, searched by the item's attributes alone after the failure, holds it; any other failure stays `no_key_store`. Off macOS it never searches, since the Secret Service shows the items of a locked collection, which is no refusal. The `no_key_store` hint does not guess whether nxs runs in a container: it gives the keychain's advice first and names a container as one case, so the message and its golden stay the same bytes on every machine.
- Instead of: matching the keychain's error codes, as NoCentralDB does for the device keys, which misses the code the owner saw; or detecting a container from files such as /.dockerenv, which would make the message differ between CI, a cloud session and a desktop.
- Topics: keychain, errors, sign-in
