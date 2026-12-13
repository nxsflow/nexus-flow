# 2026-12-13 · NXS-469 · Guide pages write files with a file fence and name what nxs printed with [$name]

- Decided by: coder on NXS-469
- Why: the guide may run only `nxs`, `git`, `ls`, `cat` and `cd`, so a page could neither make the note `nxs status write` reads nor carry the coordination space's id, a request's key or a note's id from one command to the next. A fence whose info string holds `file=<name>` writes its lines to that file in the working directory, and `[$name]` in shown output matches as `[..]` does and binds the text, which a later command or file fence uses as `$name`; once bound, `[$name]` matches only that text. The reader sees the whole file and reads `$name` as the value the output above named.
- Instead of: allowing a shell in the test (heredocs and pipes would bring `$HOME` and the environment back in); fixed ids from a test hook (the page would show values no device prints); leaving `nxs status write`, `nxs space join-coordination` and every keyed request verb off the pages.
- Topics: docs, testing, v2
