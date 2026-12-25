---
type: fix
tickets: [NXS-632]
introduced: 0.703.0-alpha.10
facade: none
---
`nxs session request-pairing` withdraws its pairing request when it is stopped with Ctrl-C or
SIGTERM while it waits, and a run that cannot post its request fails at once, without printing a
link.

## Symptom
After Ctrl-C on a waiting `nxs session request-pairing`, the next run in the same session printed
a new link to manufakt.io's page and only later failed with `conflict` ("a pairing request or wait
of this database is already open; withdraw it first"). Help named no way to withdraw the request.

## When
A session's `nxs session request-pairing` was stopped with Ctrl-C, SIGTERM, SIGKILL or a crash
while its request waited, and the session asked again before the request lapsed, at most 10
minutes after it was posted.

## Cause
The process ended without withdrawing its request, so it stayed open at the relay, which takes
one open request per session. NoCentralDB keeps a request only in the process that posted it, so
a later run cannot withdraw it, and it learned of it only when the relay refused the new request.

## Fix
Ctrl-C (SIGINT) and SIGTERM while the request waits withdraw it, within 5 seconds, and the run
ends with `pairing_expired`, whose message says the request was withdrawn; a new run can ask at
once. A request left open by a process that could not withdraw it, such as one killed with
SIGKILL, is recorded in the session's folder: until it lapses, a new run fails at once with
`conflict`, prints no link, and says when to ask again. On Windows, Ctrl-C still ends the run
without withdrawing.
