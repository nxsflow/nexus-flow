---
type: fix
tickets: [6j6v.yw6x]
introduced: cycle
facade: none
---
A send to a channel on the new engine is now refused when one of its steps would start a persona the declarations do not hold, instead of failing later when that step is due to start.

## Symptom
Such a send was accepted, and the run could only fail when the step was due to start.

## When
A step target was neither a persona nor a channel the flow fans out to, or a member of a nested channel was one that no persona declaration resolves.

## Cause
The send compiled the channel into a flow and stored it without checking that every target the flow would start resolves to a declared persona.

## Fix
The send now looks up every target the flow would start before anything is written. When one does not resolve, the refusal names the step and the target, says `declarations.persona` refused, and nothing is written: no run is opened and no flow is stored.
