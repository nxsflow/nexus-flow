---
type: added
---
[en]
`nxs ticket show` derives `done` and `on_main` for the ticket, each work link and each dependency from the repository's local git: a done ticket is on main once a commit on the base branch names its key in its title, a range such as `ka.13..ka.23` included, or when all its work is artifacts. Nothing is fetched; without a checkout the values are `null`.
[de]
`nxs ticket show` leitet `done` und `on_main` für das Ticket, jeden Work-Link und jede Abhängigkeit aus dem lokalen Git des Repositorys ab: Ein erledigtes Ticket ist auf main, sobald ein Commit auf dem Basis-Branch seinen Schlüssel im Titel nennt, auch in einem Bereich wie `ka.13..ka.23`, oder wenn seine Arbeit nur aus Artefakten besteht. Es wird nichts geholt; ohne Checkout sind die Werte `null`.
