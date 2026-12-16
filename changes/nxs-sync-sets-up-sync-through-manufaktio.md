---
type: breaking
tickets: [NXS-536]
facade: changed
---
`nxs sync` sets up sync through manufakt.io in a terminal when nothing is set up yet: it offers
the stages your build of nxs offers, opens manufakt.io's connect page, signs you in there, and
pairs the browser and this machine into your one account, with nothing copied between screens.

## Problem
Setting up sync through manufakt.io took several commands, a sign-in of its own with
`nxs sign-in` whose stage you had to know, and an invitation and a fingerprint copied from
manufakt.io's page into `nxs member add`; nothing told a repository's members which stage the team
uses.

## Use
Run `nxs init`, then `nxs sync` in a terminal. A menu shows staging.manufakt.io on an alpha or a
beta and manufakt.io on a stable release, with the stage the repository's `nexus-flow.toml` names
preselected; "Your own URL" is shown but not supported in this flow yet (`nxs sync --relay <url>`
sets a relay without sign-in). Press Enter to open manufakt.io's connect page, or copy the URL it
prints. Once you confirmed there, the browser and nxs pair each other through the relay: on the
machine that holds your account, the browser joins with one click on "Hand over to nxs"; on a
further machine, once the browser is paired, nxs joins your account with no further click. Then
`nxs sync` records the stage in `nexus-flow.toml` as

```toml
[sync]
stage = "staging"
```

when the file names none, syncs, and adds a `setup` object to its JSON. `nxs sync --stage
<stage>` skips the menu. When the sign-in to manufakt.io lapsed, `nxs sync` in a terminal offers
to sign in again. A session's `nxs sign-in --device` signs in to the stage `nexus-flow.toml`
names.

## Migration
`nxs sign-in` without `--stage` now signs in to the stage of your build's ring, staging on an
alpha or a beta and prod on a stable release, instead of prod, and opens manufakt.io's connect
page instead of the sign-in broker. A stage the build does not offer is refused with
`validation`. `nxs sync` on a device signed in to another stage than `nexus-flow.toml` names fails
with `conflict`. A `nexus-flow.toml` with a `[sync]` table is read only by this version and later;
an older nxs refuses it as a key it does not know.
