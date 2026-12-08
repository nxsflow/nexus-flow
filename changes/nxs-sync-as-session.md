---
type: feature
tickets: [NXS-230]
---
A session's member has a relay of its own, and `nxs sync` with `NXS_SESSION` set runs as that session.

## Problem
A session had no relay setting, so a cloud session paired as pm could not sync.

## Use
`NXS_SESSION=<session> nxs sync --relay <url>` sets the relay of that session's member, in its session folder, and syncs it; `nxs sync` and `nxs sync --status` with `NXS_SESSION` set run as the session and never open or create the device's database. A session without a relay of its own still refuses `nxs sync`, naming `--relay`, and a session that is not running is named in the error. The library offers `set_session_relay` and `set_relay_from_env`, and `Engine::sync_status` now reads `NXS_SESSION`, as `Engine::open` does.
