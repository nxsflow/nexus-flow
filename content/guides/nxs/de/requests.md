# Requests über Repositories hinweg

Ein Produkt erstreckt sich oft über mehrere Repositories: eine App, die Infrastruktur, auf der sie
läuft, eine Komponentenbibliothek. Braucht der pm der App Arbeit von der Infrastruktur, legt er dort
kein Ticket an: Er kann den Space dieses Repositorys nicht beschreiben, und er soll es auch nicht. Er
schickt einen **Request**. Die Repositories einer Gruppe teilen sich einen **Koordinations-Space**,
der ihre Requests hält; ihre Tickets behält jedes Repository in seinem eigenen Space. Ein Request
richtet sich an ein Repository, nie an eine Person, und überdauert so den pm, der ihn liest.

Diese Seite führt beide Seiten auf einem Gerät aus, in zwei Checkouts: `~/project`, die App, und
`~/infra`, die Infrastruktur. Ein Befehl handelt für das Repository, in dessen Checkout er läuft. Auf
deinen Geräten ist es genauso: Wer `nxs` in einem Checkout ausführt, handelt für dieses Repository.
IDs, Keys und Zeiten sind auf deinem Gerät andere und stehen hier als `[..]`. Wo die Seite einen
davon wieder braucht, benennt die Ausgabe ihn, etwa als `[$space]`, und ein späterer Befehl nutzt
ihn unter diesem Namen, als `$space`.

## Die Gruppe anlegen

Gib beiden Repositories ihren Space, wie [Erste Schritte](nxs-getting-started) es zeigt:

```console
$ git init -q
$ nxs init --md
...
$ git init -q ../infra
$ cd ../infra
$ nxs init --md
...
```

Lege in einem Checkout der Gruppe den Koordinations-Space an. `--name` ist der Name des Repositorys
in der Gruppe; ohne die Option ist es das letzte Segment des Git-Remotes `origin`:

```console
$ nxs space create-coordination --name central-infra --md
- created the coordination space `[$space]` and recorded it in `nexus-flow.toml`; commit the file
- this repository is `central-infra` in it, its space `[..]`
- this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device
```

Die ID steht neben dem eigenen Space des Repositorys:

```console
$ cat nexus-flow.toml
# nexus-flow.toml, committed. Holds no secret: a space id grants nothing.
format = 1

[space]
repository = "[..]"
coordination = "[$space]"

[git]
base = "main"
```

Jedes weitere Repository tritt mit dieser ID bei, aus seinem eigenen Checkout:

```console
$ cd ../project
$ nxs space join-coordination $space --name app --md
- joined the coordination space `[$space]` and recorded it in `nexus-flow.toml`; commit the file if it changed
- this repository is `app` in it, its space `[..]`
$ nxs repository list --md
| name | space | left |
| --- | --- | --- |
| app | `[..]` | false |
| central-infra | `[..]` | false |
```

Ein Repository gehört zu höchstens einer Gruppe: `nxs space create-coordination` lehnt in einem
Checkout ab, dessen `nexus-flow.toml` schon einen Koordinations-Space nennt. `nxs space
leave-coordination` nimmt ein Repository wieder heraus; sein Eintrag bleibt, damit die Requests an
es und von ihm lesbar bleiben.

## Um Arbeit bitten

Die App bittet die Infrastruktur um einen Endpunkt. `--to` nimmt den Namen des Repositorys, wie
`nxs repository list` ihn zeigt; `--body-file` liest einen längeren Text aus einer Datei, und
`--goal` nennt das Ziel, dem der Request dient:

```console
$ nxs request create --to central-infra --title "A webhook endpoint for the billing provider" --body "The billing provider posts payment events." --md
# [$request] · A webhook endpoint for the billing provider

- Status: open
- From: app
- To: central-infra
- Direction: outgoing
- Opened: [..] by [..]
- Status set: [..]
- Comments: 0
- Id: [..]

The billing provider posts payment events.

## Thread

None.

## Tickets

None.
```

Der Key des Requests, in seiner ersten Zeile, entsteht wie der eines Tickets. Ein Request-Key wird
im Koordinations-Space gelesen und ein Ticket-Key im Space des Repositorys, so verwechseln sich die
beiden nie.

Das Ticket der App kann erst beginnen, wenn es den Endpunkt gibt. Verknüpfe es mit dem Request,
dann **wartet** es auf ihn: Es bleibt blockiert, bis der Request erledigt ist.

```console
$ nxs ticket create --type feature --title "Take payments" --description "Customers pay in the app." -q
[$waiting]
$ nxs request link $request $waiting --md
...
$ nxs ticket blocked --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| [$waiting] | feature | open | - | Take payments |
```

Das JSON des Tickets sagt, warum: Sein `request` nennt den Request mit `"relation": "waits"` und
dessen Status, und seine `flags` enthalten `waits_for_request`.

## Einen Request übernehmen

Auf der anderen Seite listet der pm der Infrastruktur, was an ihn gerichtet ist. `nxs request list`
zeigt die offenen und angenommenen Requests des Repositorys, eingehende und ausgehende, zuerst die,
die einem Ziel im Fokus dienen, dann die ältesten zuerst; `--incoming`, `--outgoing`, `--status`
und `--all` engen die Liste ein oder erweitern sie:

```console
$ cd ../infra
$ nxs request list --incoming --md
| key | title | direction | status | from | to | goal | opened |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [$request] | A webhook endpoint for the billing provider | incoming | open | app | central-infra |  | [..] |
```

Jeder Request hat einen Thread, in den beide Seiten und jedes andere Mitglied des
Koordinations-Space schreiben können. Ein Eintrag im Thread wird nie geändert:

```console
$ nxs request comment $request --body "Which events must it accept?" --md
# [$request] · A webhook endpoint for the billing provider
...
## Thread

- [..] · [..] · comment

  Which events must it accept?

## Tickets

None.
```

Dann nimmt die empfangende Seite den Request an, oder sie lehnt ihn mit einer Begründung ab. Jeder
Statuswechsel schreibt einen Eintrag in den Thread, mit dem Kommentar oder der Begründung:

```console
$ nxs request accept $request --comment "We take it." --md
# [$request] · A webhook endpoint for the billing provider

- Status: accepted
...
- [..] · [..] · status: accepted

  We take it.

## Tickets

None.
```

Die Arbeit selbst sind Tickets im eigenen Space der Infrastruktur. Verknüpfe jedes mit dem Request,
dann **dient** es ihm:

```console
$ nxs ticket create --type feature --title "Billing webhook endpoint" --description "For the app's request." -q
[$serving]
$ nxs request link $request $serving --md
...
```

Ist die Arbeit geliefert, markiert die empfangende Seite den Request als erledigt. Wann das ist,
entscheidet sie; `nxs request show` listet ihre Tickets für den Request mit ihren Zuständen "done"
und "on main", so fällt die Entscheidung mit ihnen im Blick:

```console
$ nxs request done $request --md
# [$request] · A webhook endpoint for the billing provider

- Status: done
...
- [..] · [..] · status: done

## Tickets

- `[..]` · Billing webhook endpoint · serves · done: false · on main: false
```

## Das wartende Ticket ist bereit

Zurück in der App ist das Ticket, das gewartet hat, nicht mehr blockiert:

```console
$ cd ../project
$ nxs ticket ready --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| [$waiting] | feature | open | - | Take payments |
```

## Wieder öffnen, ablehnen, lösen

Ein Request bewegt sich nach einer Regel, und `nxs` lehnt einen Schritt außerhalb davon mit
`request_transition_not_allowed` ab:

| Von | Nach | Wer | Mit |
| --- | --- | --- | --- |
| (neu) | open | die bittende Seite | `nxs request create` |
| open | accepted | die empfangende Seite | `nxs request accept` |
| open oder accepted | declined | die empfangende Seite | `nxs request decline --reason <text>` |
| accepted | done | die empfangende Seite | `nxs request done` |
| declined oder done | open | die bittende Seite | `nxs request reopen --reason <text>` |

Die App merkt, dass der Endpunkt Erstattungen verliert, und öffnet den Request wieder; die
Begründung kommt in den Thread, und ihr wartendes Ticket ist wieder blockiert:

```console
$ nxs request reopen $request --reason "It drops refunds." --md
# [$request] · A webhook endpoint for the billing provider

- Status: open
...
- [..] · [..] · status: open

  It drops refunds.

## Tickets

- `[..]` · Take payments · waits · done: false · on main: false
```

Diesmal lehnt die Infrastruktur ab, mit einer Begründung, und löst die Verknüpfung ihres Tickets:

```console
$ cd ../infra
$ nxs request decline $request --reason "Refunds go through support." --md
# [$request] · A webhook endpoint for the billing provider

- Status: declined
...
- [..] · [..] · status: declined

  Refunds go through support.

## Tickets

- `[..]` · Billing webhook endpoint · serves · done: false · on main: false
$ nxs request unlink $serving --md
...
```

Ein abgelehnter Request blockiert das Ticket, das auf ihn wartet, weiterhin. Der pm der App löst
dieses Ticket mit `nxs request unlink`, sobald er die Arbeit auf anderem Weg erledigt, oder er
öffnet den Request wieder.

`nxs request list --all` zeigt jeden Request der Gruppe, nicht nur die dieses Repositorys:

```console
$ nxs request list --all --status declined --md
| key | title | direction | status | from | to | goal | opened |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [$request] | A webhook endpoint for the billing provider | incoming | declined | app | central-infra |  | [..] |
```

## Von einem Request erfahren

Jedes Lesen antwortet aus der lokalen Kopie des Geräts; kein Lesen geht ins Netz. Ein Request
erreicht das andere Repository, sobald dessen Kopie ihn synchronisiert hat; `nxs request list` und
`show` sagen also, was die lokale Kopie hält, nicht, was die andere Seite seither entschieden hat.

Um von einem Request zu erfahren, ohne immer wieder nachzufragen, lässt ein pm `nxs request watch`
im Hintergrund laufen. Es hält die Datenbank offen und synchronisiert, gibt eine JSON-Zeile je
offenem oder angenommenem Request aus (`"change": "snapshot"`) und dann eine Zeile je Änderung an
den Requests des Repositorys und ihren Threads, sobald sie ankommt. Mit `--once` endet es nach der
ersten Änderung, die ein anderes Mitglied gemacht hat; ein Agenten-Framework, das eine Session
weckt, wenn ein Hintergrundbefehl endet, weckt den pm so.

Rollen-Sessions, etwa die eines Coders, schreiben keine Requests: Jeder `nxs request`-Befehl lehnt
sie mit `forbidden` ab. Den Request, auf den ihr Ticket wartet, sehen sie über eine Kopie, die pm
für sie pflegt.
