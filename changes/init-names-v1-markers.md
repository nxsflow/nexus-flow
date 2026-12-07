---
type: added
---
[en]
`nxs init` recognises a repository that used v1 even when its checkout has no `.nxs/`, as in a fresh clone or a cloud session. It lists, as `v1_markers`, the files only v1 writes into the tree: `NEXUS_MEMORY.md` with v1's generated header, `.nxs-personas/`, and v1's managed block in `AGENTS.md` or `CLAUDE.md`. `v1_workspace` still says only whether `.nxs/` is there. With `--md`, a checkout with markers but no `.nxs/` is told to run `nxs migrate` where `.nxs/` is.
[de]
`nxs init` erkennt ein Repository, das v1 genutzt hat, auch wenn sein Checkout kein `.nxs/` enthält, etwa in einem frischen Klon oder einer Cloud-Sitzung. Es nennt als `v1_markers` die Dateien, die nur v1 in den Baum schreibt: `NEXUS_MEMORY.md` mit dem generierten Kopf von v1, `.nxs-personas/` und den verwalteten Block von v1 in `AGENTS.md` oder `CLAUDE.md`. `v1_workspace` sagt weiterhin nur, ob `.nxs/` da ist. Mit `--md` erfährt ein Checkout mit Markern, aber ohne `.nxs/`, dass `nxs migrate` dort laufen muss, wo `.nxs/` liegt.
