# Genesis

`factory/GENESIS.md` beschreibt dein Produkt: was ihr baut und für wen, seine Prinzipien nach
Priorität, was es nie tun darf, was es wofür eintauscht, seine Grenzen und was zu dir
zurückkommen muss, bevor es gemergt wird. Jeder Agent liest die Datei, bevor er ein Ticket
beginnt, und wo ein Ticket ihr widerspricht, gilt die Datei. `nxs` schreibt sie einmal aus einer
Vorlage, und von da an gehört sie deinem Team: Kein Befehl, kein Update und keine Migration von
nexus-flow überschreibt sie je.

Jeder Befehl auf dieser Seite läuft in einem Test gegen `nxs`, und die gezeigte Ausgabe ist die,
die `nxs` dort ausgegeben hat; Commit-IDs und Zeiten sind auf deinem Gerät andere und stehen hier
als `[..]`.

## Sie anlegen

`nxs init` legt die GENESIS mit dem Rest der Factory an: Es führt `nxs genesis create` aus, dessen
Bericht die letzte Zeile seiner Ausgabe ist.

```console
$ git init -q -b main
$ nxs init --md
...
- `nxs genesis create` wrote `factory/GENESIS.md`, `factory/genesis-guide.md`; fill in GENESIS and commit them; there is no CODEOWNERS file, so no rule sends a change of `factory/GENESIS.md` to the owner
```

Es schreibt zwei Dateien: `factory/GENESIS.md`, die Vorlage zum Ausfüllen, und
`factory/genesis-guide.md`, die Anleitung, die jeden Abschnitt erklärt und wie man ihn schreibt.
Beide stecken im Binary, sodass das Anlegen kein Netz braucht. In einem Repository, das seinen
Space schon hat, legt `nxs genesis create` sie allein an.

## Die Vorlage

Die Vorlage hat die Abschnitte, die eine GENESIS braucht, jeden mit einer kursiven Zeile oder
einem Text in eckigen Klammern, den du ersetzt:

```console
$ cat factory/GENESIS.md
# GENESIS.md — [product]

> Fill this file in with `factory/genesis-guide.md` beside you. Replace every text in square brackets and every italic line with your own words, then delete this note.
...
## What has to come back through me

pm decides everything else. The following come to me first, asked for in a ticket:

<!-- nexus-flow: owner-rules -->
- Anything a user sees first: the product's public interface, its names and output, the README, the documentation, default texts, release notes.
- A change to a stored format, or a migration of stored data.
- Anything that cannot be undone: a published package or release, a release tag, deleted data, a deleted branch with work on it.
- Money: a new paid service, or a higher bill from one we use.
- Any change to this file, to CODEOWNERS, to the merge rules, to the workflows that release, sign or deploy, or to the branch rules on the base branch.
```

Wie du den Rest der Datei gliederst, ist deine Sache. nexus-flow liest darin eines: die Regeln,
was zu dir zurückkommt.

## Die Regeln, was zu dir zurückkommt

Die Liste direkt nach der Zeile `<!-- nexus-flow: owner-rules -->` enthält diese Regeln: Jeder
Eintrag der obersten Ebene ist eine Regel, und darunter eingerückte Einträge gehören zu ihr. Das
Merge-Gate prüft jeden Pull Request gegen jede von ihnen. Die Markierung findet die Liste, wie
auch immer du ihren Abschnitt nennst, in jeder Sprache, und sie ist im gerenderten Markdown nicht
zu sehen.

Lass die Liste direkt unter der Markierung stehen, nur mit Leerzeilen dazwischen. Eine GENESIS
ohne die Markierung, mit der Markierung zweimal oder mit etwas anderem als einer Liste danach hat
keine lesbaren Regeln, und dann kommt jeder Pull Request zu dir zurück, bis die Markierung wieder
da ist.

## Noch einmal ausführen

`nxs genesis create` überschreibt nie eine GENESIS, du kannst es also jederzeit ausführen:

```console
$ nxs genesis create --md
- `factory/GENESIS.md`: team: it is there, so nothing was written
- `factory/genesis-guide.md`: current: the current guide, so nothing was done
- CODEOWNERS: there is no CODEOWNERS file, so no rule sends a change of `factory/GENESIS.md` to the owner
```

Für `factory/GENESIS.md` meldet es einen von drei Zuständen:

- `written`: Es gab keine, also hat es die Vorlage geschrieben.
- `team`: Es gibt eine, mit beliebigem Inhalt, die unveränderte Vorlage eingeschlossen, also hat
  es nichts geschrieben. Eine Datei, deren Name sich nur in der Groß- und Kleinschreibung
  unterscheidet, etwa `factory/genesis.md`, zählt ebenso als deine.
- `tracked`: Die Datei fehlt im Arbeitsverzeichnis, ist aber in Git erfasst, im Index, in `HEAD`
  oder auf dem Basis-Branch. Es schreibt nichts und endet mit einem Fehler, der sagt, die Datei
  aus Git wiederherzustellen, denn die Vorlage würde deinen Text im nächsten Commit ersetzen.

Die Anleitung ist der Text von nexus-flow, also kann ein neueres `nxs` eine neuere mitbringen.
`--update` ersetzt die Anleitung, wenn sie eine frühere Version ist, die nexus-flow ausgeliefert
hat, und meldet `updated`; eine Anleitung, die du geändert hast, wird als `team` gemeldet und
bleibt, wie sie ist. `--update` berührt `factory/GENESIS.md` nie.

## Wer eine Änderung prüft

GENESIS ändert sich nur über einen Pull Request, wie Code, und nichts in nexus-flow committet sie.
Die Prüfung durch den Owner kommt von den Code Owners deiner Forge: Stell `factory/GENESIS.md`
unter CODEOWNERS, mit dem Owner als Code Owner, zum Beispiel in `.github/CODEOWNERS`:

```text
/factory/GENESIS.md @your-name
```

`nxs genesis create` liest CODEOWNERS dort, wo GitHub danach sucht, und meldet, ob eine Regel
`factory/GENESIS.md` abdeckt. Es schreibt die Datei nie: Auch CODEOWNERS gehört deinem Team.

## Wie Agenten sie lesen

Ein Agent liest `factory/GENESIS.md` aus seinem Arbeitsverzeichnis, mit seinen eigenen
Dateiwerkzeugen, so wie er Code liest. Ein Branch kann deshalb eine Änderung an GENESIS entwerfen
und unter ihr arbeiten, bevor sie gemergt ist. `nxs` hat keinen Befehl, der die Datei ausgibt,
aber `nxs prime` kann es: Der `prime`-Block oben in einer Rollendatei sagt, ob die Session sie
vollständig bekommt oder eine Zeile, die sie nennt:

```yaml
---
prime:
  genesis: full
---
```

`genesis: pointer` gibt statt der Datei die Zeile aus, und ohne den Schlüssel gibt `nxs prime`
keins von beiden aus.

## GENESIS im Space des Repositorys

nexus-flow hält die GENESIS auch im Space des Repositorys, für Leser ohne Checkout wie
manufakt.io. `nxs genesis copy` schreibt die `factory/GENESIS.md` des Basis-Branches in den Space,
nie die des Arbeitsverzeichnisses. Sobald die Vorlage committet ist:

```console
$ git add -A
$ git commit -q -m "Set up nexus-flow"
$ nxs genesis copy --md
- factory/GENESIS.md in the space: written, from `[..]` (Set up nexus-flow)
```

Die erste Kopie schreibt die ganze Datei; jede spätere schreibt nur die Blöcke, die ein Commit
geändert hat, und nichts, wenn der Space die GENESIS des Basis-Branches schon enthält:

```console
$ nxs genesis copy --md
- factory/GENESIS.md in the space: current, from `[..]` (Set up nexus-flow)
```

Es geht auch in die andere Richtung: Eine Änderung, die im Space an der GENESIS gemacht wurde,
wird in die Datei im Arbeitsverzeichnis geschrieben, was der Bericht sagt, und erreicht den
Basis-Branch nur über deinen Pull Request. Ein Block, der sowohl im Arbeitsverzeichnis als auch im
Space geändert wurde, bleibt, wie das Arbeitsverzeichnis ihn hat.

Der Basis-Branch ist der, den `nexus-flow.toml` nennt, so wie dein letztes `git fetch` ihn
gebracht hat; der lokale Branch zählt nur, wenn kein Remote einen hat. Außer `written` und
`current` kann der Bericht `behind` sagen (dein Basis-Branch ist älter als das, was der Space
hält, also wird in keine Richtung kopiert), `missing` (kein Basis-Branch oder keine GENESIS
darauf), `unsupported` (Markdown, das der Space nicht halten kann, etwa ein Bild) und
`not_writer`. Nur ein Mitglied kopiert aus Git in den Space: der pm des Repositorys, oder die
Geräte des Owners, wenn es keinen pm gibt. Alle anderen bekommen `not_writer` und erhalten
trotzdem die Änderungen, die im Space gemacht wurden.

`nxs sync` führt denselben Schritt aus, nachdem es die Schreibvorgänge der anderen geholt hat, und
gibt seinen Bericht unter `genesis` aus. Das JSON nennt jedes Feld:

```console
$ nxs genesis copy
{"space":"current","file":"current","path":"factory/GENESIS.md","genesis":{"commit":"[..]","committed_at":"[..]","subject":"Set up nexus-flow","base":"main","copied_at":"[..]","author":"[..]"}}
```
