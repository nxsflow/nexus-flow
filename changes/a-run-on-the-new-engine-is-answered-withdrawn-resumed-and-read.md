---
type: feature
tickets: [6j6v.y6v7]
facade: breaking
---
A run on the new engine (a channel declaring `engine: v2`, still being built) can now be answered, resumed, withdrawn and read with the commands you already use.

## Problem
A run on the new engine could be commissioned, but `nxc reply`, `nxc resume`, `nxc withdraw` and `nxc status` did not work on it.

## Use
The session the run started for a step answers in that step's thread with `nxc reply`, with or without `--thread`; nobody else can. You answer the run's question on its root thread with `nxc reply --thread <root>`, and `--accept` overrules a verdict only at a ceiling. A reply never restarts a run that is on hold or parked: `nxc resume --thread <root>` does, and before the hold lifts it says not yet unless you add `--force`. `nxc withdraw --thread <root>` takes the run back. Only the person who commissioned the run can do these from the terminal; a session cannot.

`nxc status` lists such a run once, in the shape a watcher already reads (`open`, `needs_decision`, `awaiting_human`, `working_copy`), with the run's own status beside it under `run`; the human form says who attends the run and how long each member has been quiet; and `nxc status --run <id>` prints the run's status whole. The threads of such a run are now readable with `nxc threads show`.

For a host embedding `nexus-chat`: `StatusOperation` gains `run`, `StatusThread::working_copy` becomes `StatusWorkingCopy` (its `fingerprint` is an `Option`), `StatusOperation` and `StatusReport` no longer implement `Eq`, `ResumeReceipt` and `WithdrawReceipt` gain `run`, and `Engine::withdraw`, `Engine::resume_interrupted` and `Engine::status` answer for such a run as the CLI does. The JSON of every existing operation is unchanged.
