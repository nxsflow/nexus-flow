# v2's guide

`nxs/<locale>/<topic>.md` is v2's guide, in English (`en`) and German (`de`). The website publishes
it from `main` through `content/` (`lib/docs.mjs`, `BUILDING_BLOCKS`), and
`crates/nxs/tests/guide.rs` holds every console block of every page against the binary, so a page
cannot drift from what `nxs` prints. There is no `nxs guide` command: the guide is read on the
website.

## Adding a page

1. Write `nxs/en/<topic>.md` and `nxs/de/<topic>.md`. Each opens with an `# H1`, the page's title.
2. List `<topic>` in the `nxs` block's `order` in `../lib/docs.mjs`, in reading order, and give it a
   one-line `summaries` entry per locale (the page's meta description).
3. Run the golden test and the content gate:

   ```sh
   cargo test -p nxs --test guide
   (cd content && npm ci && node --test && node assemble.mjs && node validate.mjs --schema schema/content-contract-v1.json)
   ```

The content build fails on a page that is not listed, a listed page missing in a locale, a missing
summary, and a cross-link that does not resolve. Link another page by its published slug,
`nxs-<topic>`, as in `[getting started](nxs-getting-started)`.

## Console blocks

A fence opened with ` ```console ` is run; the rules are in the header of
`crates/nxs/tests/guide.rs`. In short:

- Each page runs on its own, top to bottom, in a fresh, empty `$HOME`, starting in `~/project`. A
  page makes what it needs itself (`git init -q`, `nxs init --md`).
- A line starting with `$ ` is a command; the lines after it, up to the next command, are its
  output (stdout, then stderr). Every command must exit 0.
- The commands a page may run are `nxs`, `git`, `ls`, `cat` and `cd`. `nxs sign-in` runs against
  a fake manufakt.io, so it needs no browser and no network.
- The device's member holds the tag `ka` in every space a page creates, so the first ticket a
  page creates is `ka.1`, the next `ka.2`, and the first goal in the coordination space `ka.1`;
  a later command names them by these keys.
- `[..]` in the output stands for any text within a line, such as an id or a version; a line `...`
  stands for any number of lines. `[$name]` matches the same way and binds the text to `name`;
  `$name` in a later command of the page stands for it, as for the id `nxs space
  create-coordination` prints and `nxs space join-coordination` takes.
- Show only commands that exist on `main`. Prefer `--md`: it prints the same in a terminal and in
  the test, where the terminal's pretty view is not available.
- German pages translate the prose, not the console blocks: both locales show the same commands
  and the same output, and the test checks they do.

A page that needs a file, such as the note `nxs status write` reads, writes it with a fence whose
info string names it, ` ```json file=note.json `: the test writes the fence's lines to that file in
the working directory at that point of the page, with each `$name` replaced as in a command, and
the reader sees the file in full.

A command that cannot run in the test, such as the install line, goes into a fence of another
language (` ```sh `). Such a fence must not hold a line that starts with `$ ` or `nxs `, so that no
`nxs` command is shown without being run.
