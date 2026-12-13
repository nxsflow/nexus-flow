# Tickets

Ein Ticket ist ein Stück Arbeit: wofür es da ist, was wahr sein muss, wenn es erledigt ist,
worauf es wartet, wer es hält und welcher PR es trägt. Tickets liegen im Space des Repositorys, in
der Datenbank auf deinem Gerät, also liest jeder Befehl lokal, und jede Agenten-Session liest
dieselben Tickets. Diese Seite legt ein paar Tickets an, verknüpft sie, bringt eines davon bis
auf main und zeigt die Befehle, die sie lesen.

Jeder Befehl auf ihr läuft in einem Test gegen `nxs`, und die gezeigte Ausgabe ist die, die `nxs`
dort ausgegeben hat. Zeiten und Objekt-IDs sind auf deinem Gerät andere und stehen hier als
`[..]`.

## Ein Space zum Arbeiten

Tickets brauchen den Space des Repositorys, also beginnt die Seite mit einem:

```console
$ git init -q -b main
$ nxs init --md
...
```

[Erste Schritte](nxs-getting-started) erklärt, was `nxs init` schreibt.

## Ein Ticket anlegen

Ein Ticket hat einen Typ (`epic`, `feature`, `bug`, `chore`, `decision` oder `question`), einen
einzeiligen Titel und eine Beschreibung, die sagt, warum es das Ticket gibt. `--dod` gibt die
Abnahmekriterien an, `--priority` eine Priorität von `P0` bis `P4` und `--label` ein Label, so oft
du willst:

```console
$ nxs ticket create --type feature --title "Show prices in euros" --description "Customers in Germany see prices in dollars and ask what they will pay." --dod "Every price in the shop is shown in euros." --priority P1 --label shop --md
# ka.1 · feature · Show prices in euros

- Status: open
- Priority: P1
- Labels: shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Customers in Germany see prices in dollars and ask what they will pay.

## Completion criterion

Every price in the shop is shown in euros.
```

`ka.1` ist der Schlüssel des Tickets, die ID, die Menschen, Branches und Commits verwenden. Er
besteht aus dem Tag des Mitglieds, das das Ticket angelegt hat, einem Punkt und einer Zahl, die je
Tag hochzählt. `nxs init` hat diesem Gerät seinen Tag gegeben; deines hat einen anderen, etwa
`p7`, und dein erstes Ticket ist `p7.1`. Der Schlüssel wird einmal gesetzt, wenn das Ticket
entsteht, und ändert sich nie. Das Ticket hat außerdem eine Objekt-ID, die Zeile `Id`, und jeder
Befehl nimmt beides.

`-q` gibt nur den neuen Schlüssel aus, was in einem Skript praktisch ist:

```console
$ nxs ticket create --type chore --title "Load the exchange rate daily" --description "Prices in euros need the day's rate." --label shop -q
ka.2
```

## Tickets verknüpfen

Eine Beziehung ändert ein Flag von `nxs ticket update`. `ka.1` kann nicht fertig sein, bevor der
Kurs geladen wird, also hängt es von `ka.2` ab:

```console
$ nxs ticket update ka.1 --add-dep ka.2 --md
# ka.1 · feature · Show prices in euros

- Status: open
- Priority: P1
- Depends on: ka.2 (open)
- Labels: shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Customers in Germany see prices in dollars and ask what they will pay.

## Completion criterion

Every price in the shop is shown in euros.
```

Die anderen Beziehungen funktionieren genauso, jede mit einem Flag `--add-` und einem `--remove-`:

- `--add-dep` und `--remove-dep`: ein Ticket, das dieses blockiert.
- `--add-contributes` und `--remove-contributes`: ein Ticket, zu dem dieses beiträgt, ohne es zu
  blockieren.
- `--add-mention` und `--remove-mention`: ein Ticket, mit dem dieses zusammenhängt.

Ein Epic fasst Tickets zusammen. Ein Ticket nennt sein Epic als Parent, mit `--parent` beim
Anlegen oder später mit `--set parent=<key>`:

```console
$ nxs ticket create --type epic --title "Euro prices" --description "Everything a customer in Germany needs to pay in euros." -q
ka.3
$ nxs ticket update ka.1 --set parent=ka.3 --md
# ka.1 · feature · Show prices in euros

- Status: open
- Priority: P1
- Parent: ka.3
- Depends on: ka.2 (open)
- Labels: shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Customers in Germany see prices in dollars and ask what they will pay.

## Completion criterion

Every price in the shop is shown in euros.
```

`--set <field>=<value>` ändert jedes Feld, etwa `title`, `priority` oder `due`; ein leerer Wert
leert ein optionales. Mehrere Flags in einem `update` sind eine Änderung.

## Labels

Labels sind die eigenen Wörter des Teams für seine Tickets, etwa `shop` oder `rfc`. `--add-label`
und `--remove-label` ändern sie, und `--label` beschränkt eine Liste auf die Tickets, die eines
tragen:

```console
$ nxs ticket update ka.2 --add-label backend --md
# ka.2 · chore · Load the exchange rate daily

- Status: open
- Labels: backend, shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Prices in euros need the day's rate.
$ nxs ticket list --label backend --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.2 | chore | open | - | Load the exchange rate daily |
```

## Tickets auflisten

`nxs ticket list` listet alle Tickets in der Reihenfolge ihrer Schlüssel:

```console
$ nxs ticket list --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
| ka.2 | chore | open | - | Load the exchange rate daily |
| ka.3 | epic | open | - | Euro prices |
```

Die Liste lässt sich mit `--status`, `--type`, `--label`, `--assignee` und `--in <epic>`
eingrenzen; Letzteres listet die Kinder eines Epics:

```console
$ nxs ticket list --in ka.3 --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
```

Ob ein Ticket beginnen kann, ist kein Status: `nxs` leitet es aus den Abhängigkeiten ab. Ein
Ticket ist bereit (ready), wenn es offen ist und nichts Ungelöstes es blockiert, und blockiert
(blocked), solange eine Abhängigkeit noch offen ist. `nxs ticket ready` und `nxs ticket blocked`
listen sie:

```console
$ nxs ticket ready --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.3 | epic | open | - | Euro prices |
| ka.2 | chore | open | - | Load the exchange rate daily |
$ nxs ticket blocked --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
```

`nxs ticket next` listet die Arbeit, die jetzt dran ist: zuerst die übernommenen Tickets, dann die
bereiten, nach Priorität, Typ, Fälligkeit und Schlüssel, so wie `nxs ticket ready` sie ordnet.
`deferred`, `closed`, `archived` und `recap` sind die anderen Listen, und
`nxs ticket search <text>` findet einen Text in Titeln, Beschreibungen, Abnahmekriterien und
Notizen.

## Ein Ticket anzeigen

`nxs ticket show` zeigt ein Ticket mit seinen Beziehungen, Notizen und Arbeits-Links. Ohne `--md`
gibt es JSON aus, wie jeder Befehl, mit dem abgeleiteten Zustand neben den gespeicherten Feldern:
unter anderem, ob es bereit, blockiert oder erledigt ist, und `on_main`, ob seine Arbeit auf dem
Basis-Branch ist.

```console
$ nxs ticket show ka.3 --md
# ka.3 · epic · Euro prices

- Status: open
- Children: ka.1
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Everything a customer in Germany needs to pay in euros.
```

## An einem Ticket arbeiten

`nxs ticket claim` übernimmt ein Ticket: Von da an ist es `in_progress`, gehalten von dem
Mitglied, das den Befehl ausgeführt hat. `nxs ticket branch` gibt den Branch-Namen dafür aus, den
Schlüssel und eine Kurzform des Titels:

```console
$ nxs ticket claim ka.2 --md
# ka.2 · chore · Load the exchange rate daily

- Status: in_progress
- Assignee: member [..] (owner)
- Labels: backend, shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Prices in euros need the day's rate.
$ nxs ticket branch ka.2 --md
ka.2-load-the-exchange-rate-daily
```

Eine Notiz hält fest, was unterwegs geschah. Eine Notiz wird nie mehr geändert, wenn sie einmal
geschrieben ist:

```console
$ nxs ticket note ka.2 "The rate comes from the central bank's daily feed." --md
### [..]

- Id: [..]

The rate comes from the central bank's daily feed.
```

`nxs ticket work` verknüpft die Arbeit mit dem Ticket: einen PR, einen Branch oder, für eine
Rolle, die außerhalb des Repositorys arbeitet, ein Artefakt, etwa einen veröffentlichten Text.
`nxs` liest kein Netzwerk, also erfährt es den Zustand eines PRs von dem, der ihn festhält: vom
Coder, wenn er den PR öffnet, von pm, wenn pm ihn merged.

```console
$ nxs ticket work ka.2 --pr https://github.com/acme/shop/pull/7 --branch ka.2-load-the-exchange-rate-daily --md
...
## Work

- pr https://github.com/acme/shop/pull/7 (open, branch ka.2-load-the-exchange-rate-daily)
...
$ nxs ticket work ka.2 --pr https://github.com/acme/shop/pull/7 --state merged --md
...
## Work

- pr https://github.com/acme/shop/pull/7 (merged, branch ka.2-load-the-exchange-rate-daily)
...
```

## Ein Ticket schließen

`nxs ticket close` nimmt einen Grund, den das Ticket als Abschlusskommentar behält. Ein Ticket
schließt standardmäßig als `done`, und nur mit einem Arbeits-Link: Ein Ticket ohne einen solchen
Link lehnt `nxs` ab, als erledigt zu schließen.

```console
$ nxs ticket close ka.2 --reason "The rate loads every morning." --md
# ka.2 · chore · Load the exchange rate daily

- Status: closed
- Resolution: done
- Assignee: member [..] (owner)
- Labels: backend, shop
- Closed: [..]
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Prices in euros need the day's rate.

## Closing comment

The rate loads every morning.

## Work

- pr https://github.com/acme/shop/pull/7 (merged, branch ka.2-load-the-exchange-rate-daily)

## Notes

### [..]

- Id: [..]

The rate comes from the central bank's daily feed.
```

Erledigt heißt noch nicht auf main. Während Agenten nebeneinander arbeiten, kann ein Ticket
geschlossen sein, bevor sein Code den Basis-Branch erreicht, und das Ticket, das davon abhängt,
wartet weiter:

```console
$ nxs ticket blocked --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
```

`nxs` sieht ein Ticket auf main, wenn ein Commit auf dem Basis-Branch seinen Schlüssel im Titel
nennt, wie es ein Squash-Merge des PRs tut. Sobald dieser Commit auf dem lokalen Basis-Branch ist,
ist `ka.1` bereit:

```console
$ git commit -q --allow-empty -m "ka.2: Load the exchange rate daily (#7)"
$ nxs ticket ready --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
| ka.3 | epic | open | - | Euro prices |
```

Der Basis-Branch ist der, den `nexus-flow.toml` nennt, und „auf main" ist so aktuell wie dein
letztes `git fetch` davon.

Zwei andere Abschlüsse brauchen keinen Arbeits-Link. `--as canceled` schließt ein Ticket, das
niemand machen wird, und `--as replaced --replaced-by <key>` eines, dessen Arbeit in einem anderen
Ticket weitergeht, etwa ein Duplikat:

```console
$ nxs ticket create --type bug --title "Prices round to the wrong cent" --description "A price of 9.995 shows as 9.99." -q
ka.4
$ nxs ticket close ka.4 --as replaced --replaced-by ka.1 --reason "Rounding is part of showing prices in euros." --md
# ka.4 · bug · Prices round to the wrong cent

- Status: closed
- Resolution: replaced
- Replaced by: ka.1
- Closed: [..]
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

A price of 9.995 shows as 9.99.

## Closing comment

Rounding is part of showing prices in euros.
```

`nxs ticket reopen <key> --reason <text>` öffnet ein geschlossenes Ticket wieder, mit dem Grund
als Notiz; seine Arbeits-Links bleiben. `nxs ticket archive` blendet geschlossene Tickets aus den
Listen aus, jedes mit seinem ganzen Teilbaum und nur, wenn alles darin geschlossen ist, und
`nxs ticket unarchive` holt sie zurück.

Ein Ticket kann auch einem Ziel dienen, das die bereite Arbeit danach ordnet, was das Team
verfolgt; davon handelt die Seite über [Ziele](nxs-goals).
