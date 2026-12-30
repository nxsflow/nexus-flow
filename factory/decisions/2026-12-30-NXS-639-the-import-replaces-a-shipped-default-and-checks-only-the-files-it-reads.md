# 2026-12-30 · NXS-639 · The import replaces a shipped default and checks only the files it reads

- Decided by: the coder on NXS-639, reported to pm
- Why: `nxs init` installs the shipped defaults into a repository's factory space before any import can run. Read literally, RFC 0013's "a part already present with another text is not overwritten" would make the import write a proposal for every part, and `import --check` could not pass right after it. So:
  - A part holding a text nexus-flow shipped, any version on the shipped list, gets the file's text and is reported `replaced`.
  - Only a text a person wrote gives `differs` and a proposal. While that proposal is open, a new import writes no second one.
  - `import --check` compares each file the import reads, apart from `--skip`, with the space. A part the space holds with no file in `factory/`, such as an installed status-note, is not compared.
  - GENESIS is imported from the file like the other texts. Its body's history can't move from the repository space's object into the factory space's. The repository space's `genesisText` stays readable as RFC 0013 says, so the history is kept there.
  - Every write has a `factoryChange` of source `import` whose reason names the commit, since the record has no field for it.
  - A decision file is mapped as `nxs migrate` maps it and written by the importing device as an ordinary change, with no migration record. A file whose handle the space already holds, imported or moved by `nxs migrate` before, is `unchanged`. `--check` counts a decision file as a difference only when the space holds no decision of its handle, since a decision is never edited once written. Every decision file is vetted before any text or decision is written.
- Instead of: a proposal over a shipped default, which nobody wrote and which the switch would have to accept part by part; comparing every text the space holds, which the installed defaults of parts a team never wrote would fail forever.
- Topics: factory, migration
