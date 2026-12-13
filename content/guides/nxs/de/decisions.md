# Entscheidungen

Eine Entscheidung ist eine Regel, die dein Team getroffen hat, aufgeschrieben mit ihrem Grund und
der Option, gegen die sie gewählt wurde. `nxs prime` gibt zu Beginn jeder Session jede geltende
Entscheidung aus, sodass ein Agent seine Arbeit mit den Regeln im Kopf beginnt. Entscheidungen
liegen im Space des Repositorys, neben seinen Tickets, nicht als Dateien im Repository. Keine
Entscheidung wird je geändert oder gelöscht: Eine Regel, die sich ändert, ist eine neue
Entscheidung, die die alte ersetzt, und die alte bleibt lesbar.

Jeder Befehl auf dieser Seite läuft in einem Test gegen `nxs`, und die gezeigte Ausgabe ist die,
die `nxs` dort ausgegeben hat; IDs sind auf deinem Gerät andere und stehen hier als `[..]`.

## Ein Repository zum Arbeiten

Die Beispiele laufen in einem neuen Repository, dessen Branch `main` heißt, der Basis-Branch, den
`nexus-flow.toml` nennt, denn ob eine Entscheidung auf main ist, liest `nxs` aus diesem Branch:

```console
$ git init -q -b main
$ nxs init --md
...
```

## Eine Entscheidung festhalten

`nxs decision add` schreibt eine Entscheidung in einem Schritt. Es gibt die Entscheidung
vollständig aus, standardmäßig als JSON und mit `--md` als Markdown:

```console
$ nxs decision add --md --title "Prices are stored in cents, as integers" --why "floats round, and a sum of prices must be exact" --instead-of "floats; decimal strings" --topic money --topic storage --ticket NXS-12 --decided-by Dana --date 2026-12-01 --slug prices-in-cents
# 2026-12-01 · NXS-12 · Prices are stored in cents, as integers

- Decided by: Dana
- Why: floats round, and a sum of prices must be exact
- Instead of: floats; decimal strings
- Topics: money, storage
```

- `--title` nennt die Regel selbst, in einer Zeile von höchstens 200 Zeichen: `nxs prime` gibt
  jeden geltenden Titel an jede Session aus, also muss der Titel die Regel sagen, nicht sie
  ankündigen.
- `--why` und `--instead-of` sind Pflicht, ebenso mindestens ein `--topic`, ein Tag in
  Kleinbuchstaben.
- `--ticket` nennt, worum es in der Entscheidung geht: einen Ticket-Schlüssel wie `ka.42`, einen
  Bereich wie `ka.13..ka.23` oder die ID eines Tickets in einem anderen Tracker wie `NXS-12`, die
  so bleibt, wie sie geschrieben ist. Gib es für mehrere Tickets mehrmals an; das erste ist das
  auslösende Ticket der Entscheidung. Ohne `--ticket` hat die Entscheidung `no ticket`.
- `--decided-by` sagt, wer entschieden hat. In einer Agenten-Session ist der Standard die Rolle
  der Session, etwa `pm` oder `coder on ka.42`. Auf deinem eigenen Gerät gibt es keine Rolle als
  Standard, also lehnt `nxs` die Entscheidung ab, bis du nennst, wer entschieden hat: Ein Eintrag
  darf das nie raten.
- `--date` ist der Tag der Entscheidung, ohne Angabe der heutige in UTC, sodass eine Entscheidung
  aus einem Meeting der letzten Woche den Tag dieses Meetings trägt.
- `--body` oder `--body-file` fügt unter den Feldern Markdown an, für die Gründe, die nicht in
  eine Zeile passen.

Mit ihrem Handle nennst du die Entscheidung von da an: `YYYY-MM-DD-<ticket>-<slug>`, hier
`2026-12-01-NXS-12-prices-in-cents`. Der Slug sind die Wörter des Titels, nach 60 Zeichen
abgeschnitten, sofern `--slug` keinen eigenen gibt; eine Entscheidung ohne Ticket hat `no-ticket`
im Handle.

## Entscheidungen lesen

`nxs decision list` gibt den Index aus: eine Zeile je Entscheidung, die älteste zuerst, und jede
endet mit ihrem Handle:

```console
$ nxs decision list --md
2026-12-01 · NXS-12 · Prices are stored in cents, as integers · 2026-12-01-NXS-12-prices-in-cents
```

`nxs decision show` gibt eine Entscheidung vollständig aus, über ihr Handle oder ihre Objekt-ID:

```console
$ nxs decision show 2026-12-01-NXS-12-prices-in-cents --md
# 2026-12-01 · NXS-12 · Prices are stored in cents, as integers

- Decided by: Dana
- Why: floats round, and a sum of prices must be exact
- Instead of: floats; decimal strings
- Topics: money, storage
```

Zwei Entscheidungen, die zur selben Zeit mit demselben Datum, Ticket und Titel geschrieben werden,
teilen sich ein Handle. `nxs` warnt, wenn du eine davon schreibst, `show` lehnt das geteilte
Handle ab und listet die Objekt-IDs auf, und die Indexzeilen beider enden stattdessen mit ihrer
Objekt-ID, die `show` annimmt.

## Eine Entscheidung ersetzen

Eine Regel, die sich ändert, bekommt eine neue Entscheidung, die die alte mit `--supersedes`
nennt. `--pr` verknüpft den Pull Request, dessen Code die Entscheidung beschreibt:

```console
$ nxs decision add --md --title "Prices are stored in the minor unit of their currency" --why "the yen has no cents" --instead-of "cents for every currency" --topic money --ticket NXS-20 --supersedes 2026-12-01-NXS-12-prices-in-cents --pr https://github.com/acme/shop/pull/7 --decided-by Dana --date 2026-12-05 --slug minor-units
# 2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency

- Decided by: Dana
- Why: the yen has no cents
- Instead of: cents for every currency
- Topics: money
- Supersedes: 2026-12-01-NXS-12-prices-in-cents

> Not yet on main (https://github.com/acme/shop/pull/7)
```

Die alte Entscheidung gilt nicht mehr, sobald die neue geschrieben ist, auch solange die neue
noch nicht auf main ist. Der Index sagt beides:

```console
$ nxs decision list --md
2026-12-01 · NXS-12 · Prices are stored in cents, as integers · superseded by 2026-12-05-NXS-20-minor-units · 2026-12-01-NXS-12-prices-in-cents
2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · not yet on main · 2026-12-05-NXS-20-minor-units
```

`--current` lässt jede ersetzte Entscheidung weg, sodass die geltenden Regeln bleiben:

```console
$ nxs decision list --md --current
2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · not yet on main · 2026-12-05-NXS-20-minor-units
```

Die alte Entscheidung bleibt, wie sie geschrieben wurde, und sagt, was sie ersetzt hat:

```console
$ nxs decision show 2026-12-01-NXS-12-prices-in-cents --md
# 2026-12-01 · NXS-12 · Prices are stored in cents, as integers

- Decided by: Dana
- Why: floats round, and a sum of prices must be exact
- Instead of: floats; decimal strings
- Topics: money, storage

> Superseded by 2026-12-05-NXS-20-minor-units
```

Eine Entscheidung kann mehrere Entscheidungen ersetzen: Gib `--supersedes` für jede einmal an.
Sie kann weder sich selbst ersetzen noch eine Entscheidung mit einem späteren Datum.

## Wann eine Entscheidung auf main ist

Eine Entscheidung ohne `--pr` wartet auf keinen Code, also ist sie auf main, sobald sie getroffen
ist. Eine Entscheidung mit `--pr` ist auf main, sobald der Basis-Branch den Commit des Pull
Requests enthält: einen, dessen Titel auf `(#7)` endet, wie ihn ein Squash-Merge auf GitHub
schreibt, oder mit `Merge pull request #7` beginnt. Gibt es keinen solchen Commit, ist die
Entscheidung auf main, sobald ihr auslösendes Ticket es ist. Hier ist der Pull Request gemergt:

```console
$ git commit -q --allow-empty -m "Store prices in the minor unit of their currency (#7)"
$ nxs decision list --md --current
2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · 2026-12-05-NXS-20-minor-units
```

`nxs` liest das aus dem lokalen Git und holt nie etwas, also ist es so aktuell wie dein letztes
`git fetch`.

## Eine Entscheidung zurücknehmen

Eine Regel, die nicht mehr gilt und an deren Stelle nichts tritt, wird auf dieselbe Weise
zurückgenommen: durch eine Entscheidung, die sie ersetzt und das in ihrem Titel sagt.

```console
$ nxs decision add --md --title "Search results are cached for 60 seconds" --why "the search index is slow under load" --instead-of "no cache" --topic search --decided-by Dana --date 2026-12-06 --slug search-cache
# 2026-12-06 · no ticket · Search results are cached for 60 seconds

- Decided by: Dana
- Why: the search index is slow under load
- Instead of: no cache
- Topics: search
$ nxs decision add --md --title "Search results are not cached: the 60-second cache is withdrawn" --why "the new index answers in time, and a cached result can be stale" --instead-of "a shorter cache" --topic search --supersedes 2026-12-06-no-ticket-search-cache --decided-by Dana --date 2026-12-08 --slug no-search-cache
# 2026-12-08 · no ticket · Search results are not cached: the 60-second cache is withdrawn

- Decided by: Dana
- Why: the new index answers in time, and a cached result can be stale
- Instead of: a shorter cache
- Topics: search
- Supersedes: 2026-12-06-no-ticket-search-cache
```

## Das Log filtern

Die Filter lassen sich kombinieren, miteinander und mit `--full`, das jede ausgewählte
Entscheidung vollständig ausgibt statt ihrer Indexzeile:

- `--topic <tag>`: nur die Entscheidungen mit diesem Thema.
- `--ticket <label>`: nur die Entscheidungen zu diesem Ticket.
- `--since <YYYY-MM-DD>`: nur die Entscheidungen ab diesem Tag.
- `--current`: nur die geltenden Entscheidungen.

```console
$ nxs decision list --md --topic search
2026-12-06 · no ticket · Search results are cached for 60 seconds · superseded by 2026-12-08-no-ticket-no-search-cache · 2026-12-06-no-ticket-search-cache
2026-12-08 · no ticket · Search results are not cached: the 60-second cache is withdrawn · 2026-12-08-no-ticket-no-search-cache
$ nxs decision list --md --ticket NXS-12
2026-12-01 · NXS-12 · Prices are stored in cents, as integers · superseded by 2026-12-05-NXS-20-minor-units · 2026-12-01-NXS-12-prices-in-cents
$ nxs decision list --md --current --since 2026-12-02
2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · 2026-12-05-NXS-20-minor-units
2026-12-08 · no ticket · Search results are not cached: the 60-second cache is withdrawn · 2026-12-08-no-ticket-no-search-cache
```

Lies zuerst den Index und dann den vollen Text der wenigen Entscheidungen, die deine Arbeit
berührt: Das ganze Log vollständig kostet eine Session Zehntausende Tokens.

## Die geltenden Regeln, bei jedem Start

`nxs prime` endet mit den geltenden Entscheidungen, als Indexzeilen:

```console
$ nxs prime --md
# Using nxs
...
# Decisions in force

2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · 2026-12-05-NXS-20-minor-units
2026-12-08 · no ticket · Search results are not cached: the 60-second cache is withdrawn · 2026-12-08-no-ticket-no-search-cache
```

Eine Rollendatei kann das mit `topics` in ihrem `prime`-Block auf die Themen beschränken, an
denen die Rolle arbeitet. Eine Entscheidung mit dem Thema `all` bekommt jede Rolle, gleich welche
Themen ihre Rollendatei nennt; gib `all` also einer Regel, die alle kennen müssen.

## Nie geändert, nie gelöscht

`nxs` hat keinen Befehl, der eine Entscheidung ändert oder löscht, und nichts, das über
nexus-flow schreibt, kann es: Eine Entscheidung wird durch eine neue korrigiert, die sie ersetzt.
Das gilt für jedes `nxs` und jede App, die auf nexus-flow aufbaut, aber nicht gegen jemanden, der
mit NoCentralDBs eigenen Werkzeugen in den Space schreibt.

Weil sich nichts mehr aus einer Entscheidung entfernen lässt, schreib nie Geheimnisse oder
personenbezogene Daten hinein. Eine Person bei ihrem Namen oder ihrer Identität zu nennen, wie
`--decided-by` es tut, ist in Ordnung.

## Entscheidungen aus Dateien

Ein Repository, das seine Entscheidungen als Markdown-Dateien in `factory/decisions/` geführt hat,
eine Datei je Entscheidung, bringt sie mit `nxs migrate` in seinen Space. Jede Datei wird eine
Entscheidung: Ihr Name ohne `.md` wird das Handle, ihre Überschrift Datum, Tickets und Titel,
ihre Felder die Felder, und jede `Supersedes:`-Zeile eine Ersetzung. Die Dateien werden vom
Basis-Branch gelesen, und ein zweiter Lauf bringt nur die Dateien hinüber, die seitdem gemergt
wurden. Nach dem Umzug liest `nxs decision` sie, und `nxs decision show` gibt jede so aus, wie
ihre Datei sich las.
