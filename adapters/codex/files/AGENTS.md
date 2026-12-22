## Context bundle

This repository uses `ctx`: it compiles the code that matters for a task and checks the finished work against it.

1. Before you change code, call the tool `ctx_seed` with the task, any stack trace and any failing test. If the tool is not available, run `ctx build --task "…"`. If `.ctx/current.xml` was already built for this task, read that file and the line ranges it lists.
2. Work with that code. Do not search the repository or read other files first.
3. If something is missing, or you have to change or create a file outside the bundle, call `ctx_expand` with a reason (command line: `ctx expand --path … --reason "…"`).
4. Entries under `<uncertainty>` are open questions, not facts. Check them if your change depends on them.
5. When you are done, call `ctx_verify` (command line: `ctx verify`). RED means not done: fix what it lists.
6. Never run `ctx ack` and never edit files under `.ctx/`. If an invariant is touched, tell the user and let them decide.
7. The sandbox keeps `.git` read-only for shell commands. Use the `ctx_*` tools instead of the command line, and undo changes by editing, not with `git checkout`.
