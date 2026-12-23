# 2026-12-23 · NXS-606 · A session asks for its signed account every two seconds, and waits out a backend it cannot reach

- Decided by: coder on NXS-606
- Why: RFC 0012 has `nxs session request-pairing` poll `sessionAccountApi.take({ id })` until the device code or the request ends, and names no interval. Two seconds keeps the wait after the person's click short and costs the backend one small call per session every two seconds, only while a link is open. A 404, a 5xx and a backend that cannot be reached all mean "not yet", so a short outage does not cost the person a new link. Any other answer from the backend ends the run, and so does a refused sign-in (`sign_in_required`). An answer whose `sig` does not hold is ignored, as the RFC asks, and the session keeps asking until its deadline.
- Instead of: the device code's own interval of five seconds, which adds up to five seconds after the click for no gain; ending the run on the first 5xx, which makes the person start over after a blip.
- Topics: pairing, sessions, manufaktio
