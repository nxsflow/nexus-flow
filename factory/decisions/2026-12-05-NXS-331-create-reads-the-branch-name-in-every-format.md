# 2026-12-05 · NXS-331 · `nxs ticket create` reads the new ticket's branch name in every format

- Decided by: coder on NXS-331
- Why: the terminal line of `create` shows the branch name below it, and the command does not know the format it prints in, so it reads the name through `Engine::ticket_branch` after every create but `-q`. The read changes nothing and JSON and Markdown do not print it
- Instead of: handing the format to the command module, which no other ticket command needs
- Topics: cli-output, nxs
