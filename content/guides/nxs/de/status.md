# Tägliche Statusnotizen

Wer ein Repository verantwortet, soll nicht das Transkript jedes Agenten lesen müssen, um zu wissen,
wo die Arbeit steht. Stattdessen schreibt pm einmal am Tag eine **Statusnotiz**: eine Überschrift,
ein paar Absätze und Zeilen von fünf Arten, nämlich was sich geändert hat, was jetzt funktioniert,
was auf den Owner wartet, was ohne den Owner entschieden wurde und was kaputt oder blockiert ist.
Eine Notiz liegt im Space des Repositorys, neben den Tickets, so liest jedes Mitglied und jedes
Gerät dieselben Notizen aus seiner lokalen Kopie.

`nxs status` hat fünf Verben: `draft` sammelt die Fakten, `write` speichert eine Notiz, `list` und
`show` lesen Notizen, und `waiting` sagt, was jetzt auf den Owner wartet. IDs und Keys sind auf
deinem Gerät andere und stehen hier als `[..]`. Wo die Seite einen davon wieder braucht, benennt die
Ausgabe ihn, etwa als `[$question]`, und ein späterer Befehl oder eine Datei nutzt ihn unter diesem
Namen, als `$question`.

## Die Vorlage

`nxs init` schreibt `factory/status-note.md`, die Vorlage, nach der pm jede Notiz schreibt: was in
die Überschrift gehört, die Reihenfolge des Textes und was nie in eine Notiz gehört. Ab dann gehört
sie deinem Team; ändere sie also zu der Notiz, die du lesen willst.

```console
$ git init -q
$ nxs init --md
...
$ ls factory
CONFIG.md
FACTORY.md
GENESIS.md
genesis-guide.md
merge-gate
roles
status-note.md
```

## Die Fakten sammeln

Eine Frage an den Owner ist ein Ticket vom Typ `question`; es bleibt in der Warteschlange des
Owners, bis es geschlossen ist. Hier ist eine, und ein Feature, dessen Pull Request auf das Review
des Owners wartet:

```console
$ nxs ticket create --type question --title "Which billing provider?" --description "Two offers are on the table." -q
[$question]
$ nxs ticket create --type feature --title "Sign in with email" --description "Customers sign in without a password." -q
[$feature]
$ nxs ticket work $feature --pr https://github.com/acme/app/pull/12 --md
...
```

`nxs status draft` sammelt, woraus eine Notiz geschrieben wird, allein aus der lokalen Kopie: den
Zeitraum, die Gesundheit, die die Regel aus den Zielen im Fokus berechnet, und die Zeilen, die sie
ohne Urteil sammeln kann. Der Zeitraum reicht vom Ende der letzten Notiz, oder 24 Stunden zurück;
`--date`, `--time-zone`, `--since` und `--now` setzen ihn von Hand, wie hier, damit der Entwurf
jedes Mal gleich ausgegeben wird:

```console
$ nxs status draft --date 2026-12-08 --time-zone Europe/Berlin --since 2026-12-07T05:00:00Z --now 2026-12-08T05:00:00Z --md
# - · 2026-12-08 (draft)

2026-12-07T05:00:00Z to 2026-12-08T05:00:00Z (Europe/Berlin)

Health: no_coordination_space

## What waits for the owner

- Which billing provider? ([$question])

Template: factory/status-note.md (exists)
```

Die Gesundheit kommt aus den Zielen im Fokus, und Ziele liegen im Koordinations-Space einer Gruppe
von Repositories (siehe [Requests über Repositories hinweg](nxs-requests)). Dieses Repository gehört
zu keiner Gruppe, also berechnet die Regel keine Gesundheit und sagt, warum: `no_coordination_space`;
`no_goal_in_focus` und `no_work_for_goals` sind die anderen Gründe. Ohne `--md` ist der Entwurf JSON
in der Form, die `nxs status write` liest, mit leerem `headline` und `body`.

## Die Notiz schreiben

pm füllt den Entwurf aus: die Überschrift, den Text, die Gesundheit, wenn pm etwas sieht, das kein
Ticket zeigt, und die Zeilen, die der Entwurf nicht sammeln kann, etwa den Pull Request, der auf
ein Review wartet. Eine Zeile zeigt auf ein Ticket, eine Entscheidung, einen Pull Request, einen
Request oder ein Ziel, oder auf nichts:

```json file=note.json
{
  "date": "2026-12-08",
  "time_zone": "Europe/Berlin",
  "since": "2026-12-07T05:00:00Z",
  "until": "2026-12-08T05:00:00Z",
  "headline": "Payments wait for the choice of a billing provider",
  "body": "No goal is in focus yet, so the note sets no health.",
  "items": [
    { "kind": "works", "text": "Customers can sign in with their email" },
    { "kind": "waits", "text": "Which billing provider?", "target": { "kind": "ticket", "label": "$question" } },
    { "kind": "waits", "text": "The sign-in pull request waits for your review", "target": { "kind": "pr", "url": "https://github.com/acme/app/pull/12" } },
    { "kind": "decided", "text": "Sessions expire after 30 days" }
  ]
}
```

`nxs status write` speichert sie, aus einer Datei oder mit `-` von stdin, und gibt die Notiz aus,
wie sie gespeichert ist. Eine Notiz wird nie bearbeitet:

```console
$ nxs status write note.json
{"id":"[$note]"[..]
```

## Notizen lesen

`nxs status show` gibt eine Notiz vollständig aus: standardmäßig die neueste, oder die Notiz eines
Datums, oder eine Notiz über ihre ID. `nxs status list` gibt die Notizen aus, den neuesten Tag
zuerst, und mit `--index` eine Zeile je Notiz:

```console
$ nxs status show 2026-12-08 --md
# - · 2026-12-08

Health: no_coordination_space

Payments wait for the choice of a billing provider

No goal is in focus yet, so the note sets no health.

## What works now

- Customers can sign in with their email

## What waits for the owner

- Which billing provider? ([$question])
- The sign-in pull request waits for your review (#12)

## What was decided

- Sessions expire after 30 days
$ nxs status list --index --md
2026-12-08 · - · none · Payments wait for the choice of a billing provider · 2 waiting
```

Der erste Teil der Überschrift ist der Name des Repositorys in seiner Gruppe, und `-`, solange es
keinen hat. `--since`, `--until` und `--limit` engen die Liste ein, und `--all-spaces` listet die
Notizen jedes Space, den das Gerät hält.

## Was auf den Owner wartet

`nxs status waiting` beantwortet die Frage des Owners "Was brauchst du von mir?": die Zeilen der
neuesten Notiz, die noch warten, und jedes Ticket aus der Warteschlange des Owners, das keine solche
Zeile nennt.

```console
$ nxs status waiting --md
- Which billing provider? ([$question]) · 2026-12-08
- The sign-in pull request waits for your review (#12) · 2026-12-08
```

Eine Zeile wartet, solange offen ist, worauf sie zeigt, gelesen jetzt und nicht beim Schreiben der
Notiz. Der Zustand eines Pull Requests ist der, den der Work-Link eines Tickets für seine URL
festhält; eine Zeile zu einem Pull Request, den kein Ticket festhält, wartet also nie. Sobald der
Owner geantwortet hat und die Frage geschlossen ist, wartet ihre Zeile nicht mehr, und `show`
markiert sie als beantwortet:

```console
$ nxs ticket work $question --artifact https://docs.example.com/billing-provider --md
...
$ nxs ticket close $question --reason "Stripe, as the owner decided." --md
...
$ nxs status waiting --md
- The sign-in pull request waits for your review (#12) · 2026-12-08
$ nxs status show --md
...
## What waits for the owner

- Which billing provider? ([$question]) (answered)
- The sign-in pull request waits for your review (#12)
...
```

## Eine Notiz korrigieren

Eine Notiz wird nie bearbeitet und von `nxs` nie gelöscht. Um eine zu korrigieren, schreibe eine
neue Notiz desselben Tages, die sie in `corrects` nennt, über die ID, die `write` ausgegeben hat:

```json file=correction.json
{
  "date": "2026-12-08",
  "time_zone": "Europe/Berlin",
  "since": "2026-12-07T05:00:00Z",
  "until": "2026-12-08T05:00:00Z",
  "headline": "Payments use Stripe",
  "body": "The owner chose Stripe the same morning.",
  "items": [
    { "kind": "decided", "text": "Sessions expire after 30 days" }
  ],
  "corrects": "$note"
}
```

```console
$ nxs status write correction.json --md
# - · 2026-12-08

Health: no_coordination_space

Payments use Stripe

The owner chose Stripe the same morning.

## What was decided

- Sessions expire after 30 days
```

Ab dann ist die Korrektur die Notiz des Tages; `--all` listet auch die korrigierte Notiz:

```console
$ nxs status list --index --md
2026-12-08 · - · none · Payments use Stripe · 0 waiting
$ nxs status list --all --index --md
2026-12-08 · - · none · [..] · [..] waiting
2026-12-08 · - · none · [..] · [..] waiting
```

Eine zweite Notiz eines Tages, die nichts korrigiert, bleibt neben der ersten erhalten, und
`write` warnt auf stderr. `nxs status show 2026-12-08` lehnt dann mit `ambiguous_note` ab und listet
beide IDs, damit du die nennst, die du meinst.

## Eine Zeile einer Art, die diese Version nicht kennt

Eine spätere Version von `nxs` kann eine Art von Zeile hinzufügen. Diese Version liest eine solche
Zeile, wie sie geschrieben wurde, mit Position, Text und Ziel, kann aber den Namen der Art nicht
kennen; ihr JSON trägt daher `"kind": null` und `"open": null`:

```json
{ "kind": null, "position": 1, "text": "Shipped 0.7", "target": null, "open": null }
```

`show` und `list` geben solche Zeilen nach den fünf Arten aus, die diese Version kennt; in Markdown
stehen sie zuletzt, unter einer eigenen Überschrift:

```markdown
## Of a kind this version does not know

- Shipped 0.7
- Shipped the relay (#7)
```

Eine solche Zeile wartet nie auf den Owner; `nxs status waiting` und `list --index` zählen sie also
nie, und `nxs status write` lehnt eine Art, die es nicht kennt, mit `validation` ab. Sobald
NoCentralDB den Namen einer Option behält, die es nicht kennt, wird die Art ausgegeben, wie sie
geschrieben wurde.
