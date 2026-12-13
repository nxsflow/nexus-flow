# Ziele

Ein Ziel ist das, was das Team jetzt verfolgt, etwa „In Deutschland verkaufen". Die Ziele im Fokus
haben eine Reihenfolge, die der Owner festlegt, und die Arbeit für Ziel 1 kommt vor der für Ziel
2, damit jeder Agent der Gruppe das aufnimmt, was am meisten zählt. Ziele ändern weder, was ein
Ticket ist, noch ob es bereit ist: Sie ordnen die bereite Arbeit. Diese Seite legt Ziele an,
bringt sie in eine Reihenfolge, verknüpft Tickets mit ihnen und markiert eines als erreicht.

Jeder Befehl auf ihr läuft in einem Test gegen `nxs`, und die gezeigte Ausgabe ist die, die `nxs`
dort ausgegeben hat. Zeiten und Objekt-IDs sind auf deinem Gerät andere und stehen hier als
`[..]`.

## Ziele liegen im Koordinations-Space

Oft dienen mehrere Repositorys einem Ziel, also liegen Ziele nicht im Space eines Repositorys,
sondern in seinem Koordinations-Space, den sich die Repositorys einer Gruppe teilen. Ein
Repository, das zu keiner Gruppe gehört, legt einen eigenen Koordinations-Space an, für eine
Gruppe aus einem Repository; kommen später andere Repositorys dazu, sind die Ziele schon dort, wo
sie hingehören. Ohne einen lehnt `nxs goal add` ab und nennt den Befehl, der ihn anlegt:

```console
$ git init -q -b main
$ nxs init --md
...
$ nxs space create-coordination --name shop --md
- created the coordination space `[..]` and recorded it in `nexus-flow.toml`; commit the file
- this repository is `shop` in it, its space `[..]`
- this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device
```

`--name` ist der Kurzname des Repositorys in der Gruppe. Ohne ihn nimmt `nxs` den letzten Teil des
Git-Remotes `origin`.

## Ein Ziel anlegen

Ein Ziel hat einen Titel und, wenn du willst, eine Beschreibung und `--reached-when`, eine
Prüfung, mit der ein Mensch sagen kann, dass das Ziel erreicht ist. Ein Ziel, das du anlegst, ist
`later`, außer du bringst es mit `--focus` in den Fokus, wo es ans Ende kommt:

```console
$ nxs goal add --title "Sell in Germany" --reached-when "Ten orders from Germany in one week" --focus --md
# ka.1 · Sell in Germany

- Status: focus, position 1
- Reached when: Ten orders from Germany in one week
- Status set: [..]
- Status set by: [..]
- Created: [..]
- Created by: [..]
- Id: [..]
$ nxs goal add --title "Cut the checkout to one page" --focus --md
...
- Status: focus, position 2
...
$ nxs goal add --title "Offer gift cards" --md
...
- Status: later
...
```

Der Schlüssel eines Ziels hat die Form eines Ticket-Schlüssels: der Tag des Mitglieds, ein Punkt
und eine Zahl. Schlüssel werden je Space gezählt, also sind das Ziel `ka.1` und das Ticket `ka.1`
zwei verschiedene Dinge; jeder Befehl liest Schlüssel in seinem eigenen Space.

## Die Reihenfolge der Ziele im Fokus

`nxs goal list` listet die Ziele im Fokus in ihrer Reihenfolge, dann die vorgeschlagenen und die
späteren:

```console
$ nxs goal list --md
| position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- |
| 1 | ka.1 | Sell in Germany | focus | [..] | 0 |
| 2 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
|  | ka.3 | Offer gift cards | later | [..] | 0 |
```

`nxs goal edit` verschiebt ein Ziel im Fokus mit `--first`, `--last`, `--before <goal>` oder
`--after <goal>`, und `nxs goal status <goal> focus` bringt eines in den Fokus, ans Ende oder
dorthin, wo `--before` oder `--after` es hinsetzt:

```console
$ nxs goal edit ka.2 --first --md
...
- Status: focus, position 1
...
$ nxs goal status ka.3 focus --after ka.2 --md
...
- Status: focus, position 2
...
$ nxs goal list --md
| position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- |
| 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
| 3 | ka.1 | Sell in Germany | focus | [..] | 0 |
```

Ein Verschieben ändert nur das Ziel, das sich bewegt, also machen zwei Menschen, die gleichzeitig
umsortieren, nicht gegenseitig ihren Zug rückgängig. `nxs goal edit` ändert auch Titel,
Beschreibung, `--reached-when` und Owner eines Ziels.

Nur ein Mensch ändert den Status eines Ziels oder seinen Platz in der Reihenfolge: Was im Fokus
ist, entscheidet, was jeder Agent als Nächstes aufnimmt, also ist es der Hebel des Owners. Ein
Ziel, das ein Agent anlegt, ist `proposed`, und `nxs` lehnt einen Agenten ab, der ein Ziel in den
Fokus bringen oder verschieben will. Dieses Gerät gehört einem Menschen, also darf es das.

## Tickets, die einem Ziel dienen

Ein Ticket nennt das Ziel, dem es dient, mit `nxs ticket ref --serves`. `nxs` schreibt Schlüssel
und Titel des Ziels neben die Referenz, für einen Leser, der den Koordinations-Space nicht sieht:

```console
$ nxs ticket create --type feature --title "Show prices in euros" --description "Customers in Germany see prices in dollars." -q
ka.1
$ nxs ticket create --type chore --title "Load the exchange rate daily" --description "Prices in euros need the day's rate." -q
ka.2
$ nxs ticket create --type feature --title "Print the order as a PDF" --description "Customers ask for an invoice to keep." -q
ka.3
$ nxs ticket update ka.1 --add-dep ka.2 --md
...
$ nxs ticket ref ka.1 --serves ka.1 --md
# ka.1 · feature · Show prices in euros

- Status: open
- Depends on: ka.2 (open)
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Customers in Germany see prices in dollars.

## References

- serves ka.1 Sell in Germany (ok, focus)
```

`nxs goal show` zeigt ein Ziel zusammen mit den Tickets dieses Repositorys, die ihm dienen, und
`nxs ticket list --goal` listet sie:

```console
$ nxs goal show ka.1 --md
# ka.1 · Sell in Germany

- Status: focus, position 3
- Reached when: Ten orders from Germany in one week
...

## Tickets

- ka.1 · Show prices in euros · open

## Requests

None.
$ nxs ticket list --goal ka.1 --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | - | Show prices in euros |
```

Ein Ticket ist im Fokus eines Ziels, wenn es dem Ziel direkt dient, und auch, wenn sein Epic es
tut oder wenn es eine Abhängigkeit eines solchen Tickets ist: `ka.2` dient keinem Ziel, aber
`ka.1` wartet darauf, also dient seine Arbeit dem Ziel auch. `nxs ticket list --focus` listet die
Tickets im Fokus, in der Reihenfolge ihrer Ziele:

```console
$ nxs ticket list --focus --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | - | Show prices in euros |
| ka.2 | chore | open | - | Load the exchange rate daily |
```

`nxs ticket next` ordnet die bereite Arbeit nach derselben Regel: zuerst die übernommenen Tickets,
dann die bereiten Tickets von Ziel 1, von Ziel 2 und so weiter, dann die Tickets, die keinem Ziel
im Fokus dienen, jede Gruppe nach Priorität. `ka.1` ist blockiert, also kommt `ka.2`, das ihm im
Weg steht, vor `ka.3`, das keinem Ziel dient:

```console
$ nxs ticket next --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.2 | chore | open | - | Load the exchange rate daily |
| ka.3 | feature | open | - | Print the order as a PDF |
```

`nxs ticket ref` mit `--remove` nimmt eine Referenz wieder weg.

## Ein Ziel erreichen oder fallen lassen

Ein Ziel wird nie gelöscht. Eines, das erreicht ist, ist `reached`, eines, das das Team nicht mehr
verfolgt, ist `dropped`, und `--comment` sagt, warum. Tickets, die ihm gedient haben, behalten
ihre Referenzen:

```console
$ nxs goal status ka.1 reached --comment "Twelve orders in the first week of December." --md
# ka.1 · Sell in Germany

- Status: reached
- Reached when: Ten orders from Germany in one week
- Status set: [..]
- Status set by: [..]
- Status comment: Twelve orders in the first week of December.
...
```

`nxs goal list` lässt erreichte und fallen gelassene Ziele weg; `--all` nimmt sie dazu, und
`--status` listet nur die Ziele eines Status:

```console
$ nxs goal list --all --md
| position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- |
| 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
|  | ka.1 | Sell in Germany | reached | [..] | 1 |
```

Die Spalte `tickets` zählt die Tickets dieses Repositorys, die dem Ziel dienen. Ohne `--md` gibt
`nxs goal list` dasselbe als JSON aus, mit `position`, `status_by` und den anderen Feldern jedes
Ziels.
