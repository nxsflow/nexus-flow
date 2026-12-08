---
type: changed
---
[en]
`nxs member add` for a role session now also creates the session's own ad-hoc space, adds the session there as a reader and writes its role record there. `nxs prime` reads a session's role and ticket only from that record, so a session cannot change its role by writing to the repository space. `nxs member remove` removes the session from its ad-hoc space too.
[de]
`nxs member add` legt für eine Rollen-Session jetzt auch ihren eigenen Ad-hoc-Space an, fügt die Session dort als Leserin hinzu und schreibt ihren Rolleneintrag dorthin. `nxs prime` liest Rolle und Ticket einer Session nur noch aus diesem Eintrag, sodass eine Session ihre Rolle nicht durch Schreiben in den Repository-Space ändern kann. `nxs member remove` entfernt die Session auch aus ihrem Ad-hoc-Space.
