---
type: fix
tickets: [NXS-514]
introduced: 0.700.0-beta.1
---
`nxs` reaches manufakt.io, its sign-in broker and the release origin through the proxy the environment names, and trusts the proxy's own certificate authority.

## Symptom
`nxs sign-in`, `nxs sign-in --device`, the sync's renewal of its relay token and `nxs self-update` failed with "the sign-in broker cannot be reached: … Dns Failed" (or an HTTP error naming the release origin) on a machine that reaches the network only through a proxy, such as a Claude Code cloud session, while `curl` reached the same URL.

## When
On every machine whose connections out must go through the proxy in `HTTPS_PROXY`, above all one whose proxy re-terminates TLS with a certificate authority named in `SSL_CERT_FILE`.

## Cause
These calls went out directly: they ignored `HTTPS_PROXY`, resolved the host name themselves, and trusted only the certificate authorities built into `nxs`.

## Fix
They go through the proxy in `HTTPS_PROXY` (or `HTTP_PROXY` for an `http` URL, then `ALL_PROXY`), except to the hosts `NO_PROXY` names and to loopback hosts, and they trust the certificates in `SSL_CERT_FILE` (or the platform's store) besides the built-in ones.
