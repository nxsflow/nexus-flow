---
type: changed
---
[en]
The store refuses a write into a space of the wrong kind with a code that names the kind the write needs: `not_a_ticket_space` for a ticket, `not_a_repository_space` for a status note, a decision or a record of the move from v1, and `not_a_coordination_space` for a goal or a request. A write into a space whose kind the store cannot read is refused with `space_kind_unknown`, whatever it writes. The ad-hoc space pm gives a role session now takes the session's `spaceMember` record besides copies of requests.
[de]
Der Speicher lehnt einen Schreibvorgang in einen Space der falschen Art mit einem Code ab, der die Art nennt, die der Schreibvorgang braucht: `not_a_ticket_space` für ein Ticket, `not_a_repository_space` für eine Statusnotiz, eine Entscheidung oder einen Eintrag des Umzugs von v1, und `not_a_coordination_space` für ein Ziel oder eine Anfrage. Ein Schreibvorgang in einen Space, dessen Art der Speicher nicht lesen kann, wird mit `space_kind_unknown` abgelehnt, gleich was er schreibt. Der Ad-hoc-Space, den pm einer Rollen-Session gibt, nimmt jetzt neben Kopien von Anfragen auch den `spaceMember`-Eintrag der Session auf.
