---
type: fixed
facade: none
---
[en]
On the new engine, a run parked while its service crashed no longer leaves two park branches. When the crash fell after git had created the run's `nxs/park/run-<run>/…` branch and before it had switched to it, the restarted service made a second branch and committed the work there, leaving an empty one beside it. The restarted park now takes the branch the interrupted one left, so the work stays on one branch.
[de]
Auf der neuen Engine hinterlässt ein Lauf, der geparkt wurde, während sein Dienst abstürzte, nicht mehr zwei Park-Zweige. Fiel der Absturz in den Moment, nachdem git den Zweig `nxs/park/run-<run>/…` des Laufs angelegt und bevor es zu ihm gewechselt hatte, legte der neu gestartete Dienst einen zweiten Zweig an und committete die Arbeit dort, mit einem leeren daneben. Das Parken nach dem Neustart nimmt jetzt den Zweig, den das unterbrochene hinterlassen hat, und die Arbeit bleibt auf einem Zweig.
