# Ziele

Ein Ziel ist das, was das Team jetzt verfolgt, etwa „In Deutschland verkaufen". Die Ziele im Fokus
haben eine Reihenfolge, die der Owner festlegt, und die Arbeit für Ziel 1 kommt vor der für Ziel
2, damit jeder Agent das aufnimmt, was am meisten zählt. Ziele ändern weder, was ein Ticket ist,
noch ob es bereit ist: Sie ordnen die bereite Arbeit. Diese Seite legt Ziele an, bringt sie in
eine Reihenfolge, verknüpft Tickets mit ihnen, markiert eines als erreicht und legt ein Ziel einer
Gruppe von Repositorys an.

Jeder Befehl auf ihr läuft in einem Test gegen `nxs`, und die gezeigte Ausgabe ist die, die `nxs`
dort ausgegeben hat. Zeiten und Objekt-IDs sind auf deinem Gerät andere und stehen hier als
`[..]`.

## Wo Ziele liegen

Ein Ziel, das dieses Repository allein erreicht, liegt in seinem Repository-Space, neben seinen
Tickets. Ein Ziel, dem mehrere Repositorys dienen, liegt im Koordinations-Space, den sich ihre
Gruppe teilt, und nennt das Repository, dem es dient; der letzte Abschnitt legt eines an. Für
seine eigenen Ziele braucht ein Repository keine Gruppe:

```console
$ git init -q -b main
$ nxs init --md
...
```

## Ein Ziel anlegen

Ein Ziel hat einen Titel und, wenn du willst, eine Beschreibung und `--reached-when`, eine
Prüfung, mit der ein Mensch sagen kann, dass das Ziel erreicht ist. Ein Ziel, das du anlegst, ist
`later`, außer du bringst es mit `--focus` in den Fokus, wo es ans Ende kommt:

```console
$ nxs goal add --title "Sell in Germany" --reached-when "Ten orders from Germany in one week" --focus --md
# ka.1 · Sell in Germany

- Status: focus, position 1
- Space: repository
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
und eine Zahl. Im Repository-Space zählen Ziele und Tickets gemeinsam, also ist das nächste Ticket
hier `ka.4`.

## Die Reihenfolge der Ziele im Fokus

`nxs goal list` listet die Ziele im Fokus in ihrer Reihenfolge, dann die vorgeschlagenen und die
späteren:

```console
$ nxs goal list --md
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.1 | Sell in Germany | focus | [..] | 0 |
| repository | 2 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| repository |  | ka.3 | Offer gift cards | later | [..] | 0 |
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
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| repository | 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
| repository | 3 | ka.1 | Sell in Germany | focus | [..] | 0 |
```

Ein Verschieben ändert nur das Ziel, das sich bewegt, also machen zwei Menschen, die gleichzeitig
umsortieren, nicht gegenseitig ihren Zug rückgängig. `nxs goal edit` ändert auch Titel,
Beschreibung, `--reached-when` und Owner eines Ziels.

Nur ein Mensch ändert den Status eines Ziels oder seinen Platz in der Reihenfolge: Was im Fokus
ist, entscheidet, was jeder Agent als Nächstes aufnimmt, also ist es der Hebel des Owners. Ein
Ziel, das ein Agent anlegt, ist `proposed`, und `nxs` lehnt einen Agenten ab, der ein Ziel in den
Fokus bringen, verschieben oder den Text eines Ziels ändern will, das nicht mehr vorgeschlagen
ist. Dieses Gerät gehört einem Menschen, also darf es das.

## Tickets, die einem Ziel dienen

Ein Ticket nennt das Ziel, dem es dient, mit `nxs ticket ref --serves`. `nxs` schreibt Schlüssel
und Titel des Ziels neben die Referenz, für einen Leser, der den Space des Ziels nicht sieht:

```console
$ nxs ticket create --type feature --title "Show prices in euros" --description "Customers in Germany see prices in dollars." -q
ka.4
$ nxs ticket create --type chore --title "Load the exchange rate daily" --description "Prices in euros need the day's rate." -q
ka.5
$ nxs ticket create --type feature --title "Print the order as a PDF" --description "Customers ask for an invoice to keep." -q
ka.6
$ nxs ticket update ka.4 --add-dep ka.5 --md
...
$ nxs ticket ref ka.4 --serves ka.1 --md
# ka.4 · feature · Show prices in euros

- Status: open
- Depends on: ka.5 (open)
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
- Space: repository
- Reached when: Ten orders from Germany in one week
...

## Tickets

- ka.4 · Show prices in euros · open

## Requests

None.
$ nxs ticket list --goal ka.1 --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.4 | feature | open | - | Show prices in euros |
```

Ein Ticket ist im Fokus eines Ziels, wenn es dem Ziel direkt dient, und auch, wenn sein Epic es
tut oder wenn es eine Abhängigkeit eines solchen Tickets ist: `ka.5` dient keinem Ziel, aber
`ka.4` wartet darauf, also dient seine Arbeit dem Ziel auch. `nxs ticket list --focus` listet die
Tickets im Fokus, in der Reihenfolge ihrer Ziele:

```console
$ nxs ticket list --focus --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.4 | feature | open | - | Show prices in euros |
| ka.5 | chore | open | - | Load the exchange rate daily |
```

`nxs ticket next` ordnet die bereite Arbeit nach derselben Regel: zuerst die übernommenen Tickets,
dann die bereiten Tickets von Ziel 1, von Ziel 2 und so weiter, dann die Tickets, die keinem Ziel
im Fokus dienen, jede Gruppe nach Priorität. `ka.4` ist blockiert, also kommt `ka.5`, das ihm im
Weg steht, vor `ka.6`, das keinem Ziel dient:

```console
$ nxs ticket next --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.5 | chore | open | - | Load the exchange rate daily |
| ka.6 | feature | open | - | Print the order as a PDF |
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
- Space: repository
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
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| repository | 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
| repository |  | ka.1 | Sell in Germany | reached | [..] | 1 |
```

Die Spalte `tickets` zählt die Tickets dieses Repositorys, die dem Ziel dienen. Ohne `--md` gibt
`nxs goal list` dasselbe als JSON aus, mit `space`, `consumer`, `position`, `status_by` und den
anderen Feldern jedes Ziels.

## Ziele der Gruppe

Oft dienen mehrere Repositorys einem Ziel. Ein solches Ziel liegt im Koordinations-Space, den sich
die Repositorys einer Gruppe teilen, damit jedes von ihnen es sieht und seine Arbeit danach ordnet.
Ein Repository, das zu keiner Gruppe gehört, legt einen eigenen Koordinations-Space an, für eine
Gruppe aus einem Repository; kommen später andere Repositorys dazu, sind die Ziele der Gruppe
schon dort, wo sie hingehören:

```console
$ nxs space create-coordination --name shop --md
- created the coordination space `[..]` and recorded it in `nexus-flow.toml`; commit the file
- this repository is `shop` in it, its space `[..]`
- this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device
```

`--name` ist der Kurzname des Repositorys in der Gruppe. Ohne ihn nimmt `nxs` den letzten Teil des
Git-Remotes `origin`.

`nxs goal add --coordination` legt ein Ziel im Koordinations-Space an. `--consumer` nennt das
Repository, dem das Ziel dient, mit seinem Namen in der Gruppe, wie `nxs repository list` ihn
zeigt; ein Ziel der Gruppe braucht eines:

```console
$ nxs goal add --coordination --consumer shop --title "One sign-in for every shop" --focus --md
# ka.1 · One sign-in for every shop

- Status: focus, position 1
- Space: coordination
- Consumer: shop
...
$ nxs goal list --md
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| repository | 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
| coordination | 1 | ka.1 | One sign-in for every shop | focus | [..] | 0 |
```

`nxs goal list` listet zuerst die Ziele des Repositorys, dann die der Gruppe, jede in ihrer
eigenen Reihenfolge, und `nxs ticket next` ordnet die Arbeit nach den Zielen des Repositorys im
Fokus, dann nach denen der Gruppe. `--coordination` listet nur die der Gruppe.

Schlüssel werden je Space gezählt, also ist auch das erste Ziel der Gruppe `ka.1`. Ein Schlüssel,
der in jedem Space ein Ziel nennt, ist mehrdeutig: `nxs goal show ka.1` lehnt ab und nennt beide
Ziele. `--coordination` nennt das Ziel der Gruppe, und eine Objekt-ID nennt genau eines:

```console
$ nxs goal show ka.1 --coordination --md
# ka.1 · One sign-in for every shop
...
```

Eine Anfrage an ein anderes Repository der Gruppe kann einem Ziel der Gruppe dienen, nie einem
eigenen Ziel eines Repositorys.

## Ein Ziel in die Gruppe verschieben

Ein Ziel, das in einem Repository beginnt, braucht manchmal weitere. `nxs goal move` verschiebt es
in den Coordination-Space: Es legt das Ziel dort mit demselben Titel, derselben Beschreibung,
demselben "erreicht, wenn", Status und Rang an, für das Repository, das `--consumer` nennt, und
setzt das Ziel des Repositorys auf `moved`. Ein Ziel im Fokus kommt unter den Zielen der Gruppe im
Fokus an, nach seinem Rang eingereiht, und eine Person kann es danach in der Reihenfolge
verschieben:

```console
$ nxs goal move ka.3 --consumer shop --md
# ka.2 · Offer gift cards

- Status: focus, position 1
- Space: coordination
- Consumer: shop
- Moved from: shop ka.3
...
$ nxs goal list --md
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| coordination | 1 | ka.2 | Offer gift cards | focus | [..] | 0 |
| coordination | 2 | ka.1 | One sign-in for every shop | focus | [..] | 0 |
```


Die Tickets, die dem Ziel des Repositorys dienten, dienen nun dem der Gruppe, ohne dass sie
geändert werden: `nxs goal show` listet sie unter dem Ziel der Gruppe, und `nxs ticket next` ordnet
sie danach. `nxs goal list --all` zeigt auch das verschobene Ziel, mit dem Status `moved`. Ein Ziel
wird nur in eine Richtung verschoben: Ein Ziel der Gruppe kehrt nie in ein Repository zurück und
bleibt in der Gruppe, auch wenn sich ein Repository als genug erweist.

`--contributor <repository>`, bei `nxs goal move` oder `nxs goal add --coordination`, nennt ein
Repository, das wahrscheinlich zu einem Ziel der Gruppe beiträgt; für mehrere wiederholt man es.
`nxs goal contributor add` fügt später eines hinzu, und keines wird entfernt. Es sucht das Ziel
zuerst im Coordination-Space, also ist `ka.1` hier das Ziel der Gruppe:

```console
$ nxs goal contributor add ka.1 shop --md
# ka.1 · One sign-in for every shop

- Status: focus, position 2
- Space: coordination
- Consumer: shop
- Contributors: shop
...
```
