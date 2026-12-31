# Erste Schritte

nexus-flow ist ein Binary, `nxs`. Du installierst es auf deinem eigenen Gerät, gibst einem
Repository seinen Space, und von da an beginnt jede Agenten-Session in diesem Repository mit
`nxs prime`. Diese Seite führt durch diese Schritte. Jeder Befehl auf ihr läuft in
einem Test gegen `nxs`, und die gezeigte Ausgabe ist die, die `nxs` dort ausgegeben hat; IDs und
Versionen sind auf deinem Gerät andere und stehen hier als `[..]`.

## Installieren

v2 ist in der Beta, installiere also aus dem Beta-Kanal. Das Skript legt `nxs` ohne sudo in
`~/.local/bin` ab und prüft den Download, bevor es ihn installiert:

```sh
curl -fsSL https://nxsflow.com/nxs/install.sh | NXF_CHANNEL=beta sh
```

Prüfe, ob deine Shell es findet:

```console
$ nxs --version
nxs [..]
```

`nxs self-update` aktualisiert es später auf das neueste geprüfte Release seines Kanals.

## Einem Repository seinen Space geben

Synchronisiert dein Repository über manufakt.io, gibt ihm `nxs sync` in seinem Wurzelordner seinen
Space: Sobald dein Gerät in deinem Konto ist, tritt es dem Space deines Kontos für das
`origin`-Remote des Repositorys bei, oder legt den Space dort an, wenn dein Konto keinen hat, und
schreibt `nexus-flow.toml`. `nxs init` gibt dem Repository seinen Space nur auf diesem Gerät, ohne
Netz, für den Inselmodus oder bevor du dich anmeldest. Diese Seite nutzt `nxs init`, weil ihre
Befehle ohne Browser laufen.

Führe `nxs init` im Wurzelordner eines Git-Repositorys aus. Es funktioniert in einem neuen
Repository genauso wie in einem, das du schon hast:

```console
$ git init -q
$ nxs init --md
- created the repository space `[..]` and recorded it in `nexus-flow.toml`; commit the file
- no relay is set, so the space stays on this device in island mode; `nxs sync --relay <url>` connects it
- the account's identity is `[..]`; a relay's allowlist admits the account by it
- added the line asking for `nxs prime` to `AGENTS.md`; commit it
- created `CLAUDE.md` with `@AGENTS.md`, so Claude Code reads `AGENTS.md`; commit it
- this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device
- `nxs factory install` wrote `config`, `factory`, `merge-gate-prompt`, `merge-gate-rules`, `merge-gate-schema`, `role:coder`, `role:pm`, `status-note` into the factory space, and `.github/workflows/merge-gate.yml`; commit it
- `nxs factory install` wrote `factory/CONFIG.md`, `factory/FACTORY.md`, `factory/merge-gate/gate.toml`, `factory/merge-gate/github-workflow.yml`, `factory/merge-gate/prompt.md`, `factory/merge-gate/verdict.schema.json`, `factory/roles/coder.md`, `factory/roles/pm.md`, `factory/status-note.md`; commit them; there is no CODEOWNERS file, so no code owner reviews a change to the factory's files
- `nxs genesis create` wrote `factory/GENESIS.md`, `factory/genesis-guide.md`; fill in GENESIS and commit them; there is no CODEOWNERS file, so no rule sends a change of `factory/GENESIS.md` to the owner
```

`nxs` gibt standardmäßig JSON aus, weil Agenten es lesen; `--md` gibt Markdown aus, auch in einem
Terminal. Ein zweites `nxs init` ändert nichts: Es nennt den Space, den die Datei schon enthält.

`nxs init` läuft auf deinem eigenen Gerät, nie in einem Container wie einer Cloud-Session: Das
Gerät hält seine Schlüssel im Schlüsselspeicher des Systems, und ein Container hat keinen. Eine
Session tritt dem Space stattdessen über das Gerät bei.

## Was im Repository landet

```console
$ ls -A
.git
.github
AGENTS.md
CLAUDE.md
factory
nexus-flow.toml
```

`nexus-flow.toml` nennt den Space des Repositorys und den Basis-Branch. Die Datei enthält kein
Geheimnis, denn eine Space-ID gewährt nichts, und wird deshalb committet:

```console
$ cat nexus-flow.toml
# nexus-flow.toml, committed. Holds no secret: a space id grants nothing.
format = 1

[space]
repository = "[..]"

[git]
base = "main"
```

`AGENTS.md` bekommt eine Zeile, die jede Session bittet, `nxs prime` auszuführen. Gab es schon ein
`AGENTS.md`, wird die Zeile angehängt. `CLAUDE.md` verweist Claude Code auf `AGENTS.md`.

```console
$ cat AGENTS.md
Run `nxs prime` at the start of every session and after every context compaction, and read its whole output.
```

Die Arbeitsweise wird in den Factory-Space des Repositorys installiert, einen Space neben dem des
Repositorys selbst: wie Arbeit sich bewegt (`factory`), die Werte des Repositorys (`config`), die
Rollen pm und coder, die Regeln des Merge-Gates, sein Prompt und das Format seines Urteils, und die
tägliche Statusnotiz. `nxs factory show <part>` gibt einen davon aus, und eine Änderung daran geht
über `nxs factory propose` (siehe [Factory](nxs-factory)). `.github/workflows/merge-gate.yml` ist
die eine Datei, die die Installation schreibt, weil die Forge nur Dateien ausführt: der Workflow,
der die Entscheidung des [Merge-Gates](nxs-merge-gate) meldet.

`factory/` enthält dieselben Vorgaben als Dateien, die `nxs prime` liest, bis es den Factory-Space
liest, und die Produktbeschreibung `GENESIS.md` mit einer Anleitung zum Ausfüllen. Das sind die
Vorgaben; ab jetzt gehören sie deinem Team, und ein Update von `nxs` überschreibt nie, was du
geändert hast.

```console
$ ls factory
CONFIG.md
FACTORY.md
GENESIS.md
genesis-guide.md
merge-gate
roles
status-note.md
```

Committe alles:

```console
$ git add -A
$ git commit -q -m "Set up nexus-flow"
```

## Was auf dem Gerät landet

Tickets, Entscheidungen, Ziele und Statusnotizen sind keine Dateien im Repository: Sie liegen in
einer Datenbank auf dem Gerät, außerhalb jedes Arbeitsverzeichnisses. Unter Linux liegt sie in
`~/.local/share/nexus-flow`, unter macOS in `~/Library/Application Support/nexus-flow` und unter
Windows in `%LOCALAPPDATA%\nexus-flow`. `NXS_DATA_DIR` verlegt sie auf jeder Plattform.

```console
$ ls -A ~/.local/share/nexus-flow
device
$ ls -A ~/.local/share/nexus-flow/device
nocentraldb.sqlite
nocentraldb.sqlite-files.lock
```

Die Schlüssel des Geräts liegen nicht in diesem Ordner, sondern im Schlüsselspeicher des Systems:
im Schlüsselbund unter macOS und im Secret Service unter Linux.

## Anmelden

Solange er kein Relay hat, bleibt der Space auf diesem Gerät. `nxs sign-in` meldet das Gerät bei
manufakt.io an, dessen Relay den Space mit deinen anderen Geräten und den Sessions deiner Agenten
synchronisiert. Es meldet sich bei der Stage an, die dein Build von nxs anbietet,
staging.manufakt.io bei einer Alpha oder Beta und manufakt.io bei einem stabilen Release, und
öffnet die Verbinden-Seite von manufakt.io im Browser des Systems; sobald du dort bestätigt hast,
gibt es aus:

```console
$ nxs sign-in --md
- signed in to manufakt.io's staging stage
- the account this device holds becomes your manufakt.io account at the first sync
```

Das nächste `nxs sync` schickt den Space an das Relay. `nxs sign-out` meldet das Gerät wieder ab;
sein Konto und seine Datenbank bleiben, wie sie sind.

## Jede Session mit nxs prime beginnen

`nxs prime` gibt aus, was eine Session liest, bevor sie beginnt: wie man `nxs` benutzt, und die
geltenden Entscheidungen. Die Zeile in `AGENTS.md` lässt jeden Agenten es ausführen, zu Beginn und
nach jeder Kompaktierung des Kontexts. In einem neuen Space gibt es noch keine Entscheidungen:

```console
$ nxs prime --md
# Using nxs

## nxs

    nxs sync                               # send your writes and fetch the others'; no read touches the network
    nxs sync --status                      # what is not confirmed yet, and when you last synced
    nxs prime                              # this text again, after a compaction
...
# Decisions in force
```

`nxs <befehl> --help` listet die Flags jedes Befehls.
