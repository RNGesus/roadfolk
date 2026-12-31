# token-report

Summarise token usage across T3 Code, Pi and Claude Code. This directory is a
standalone Blood package. It does not need the game, its workspace or its build
scripts. On Linux, build with Blood 0.0.26 and its native toolchain:

```sh
./install                    # install or update ~/.local/bin/token-report
./install /path/to/bin       # or choose a directory on PATH
```

Run the same command from a trusted updated source to replace the executable.
The installer stages and checks the new binary before renaming it into place.
It replaces any existing `token-report` there. No checkout or Blood installation
is needed at runtime. A machine provisioner can run the installer once per
update, not once per project. To uninstall, remove the executable.

```sh
token-report --by day --since 2026-12-01
token-report --json --top 0
token-report --images --by thread
token-report --project 'Example' --project-id 'project-id'
```

By default, `git worktree list --porcelain -z` identifies the main checkout
and its linked worktrees even when run in a subdirectory. The main directory
name selects the T3 project title. Pi and Claude sessions match the encoded
checkout roots, not arbitrary folders containing that name. Sessions started
in subdirectories, deleted worktrees or custom directory layouts may be missed;
encoded paths can also collide. `--project NAME` works outside Git and uses the
legacy **substring** match on transcript directory names, which can include
similarly named projects. `--project-id ID` replaces only the T3 title filter;
use it for renamed or duplicate T3 projects. Automatic selection refuses to
combine turns from multiple T3 project IDs. The ID does not narrow transcript access.

* T3: `--t3-db`, then `T3_STATE_DB`, then `/opt/t3code/userdata/statev2.sqlite`.
  Missing databases are skipped. The `sqlite3` CLI with JSON support reads
  provider turns live in read-only mode, excluding Pi to avoid double counting.
* Pi: `--pi-sessions` (default `~/.pi/agent/sessions`). Input includes cache
  reads. The report deduplicates messages across forks.
* Claude Code: `--claude-projects` (default `~/.claude/projects`) for optional
  `--images` estimates, not additional provider totals.

Relative input paths resolve from the calling directory. Keep reports private:
they may contain thread titles. `--no-cache` skips transcript cache reads and
writes. Otherwise summaries including message IDs, counts and up to 55 characters
of the first Pi prompt are cached under `${XDG_CACHE_HOME:-$HOME/.cache}/token-report/`
(owner-only directory and files). No command logs or image payloads are cached.
Delete that directory to clear the summaries.
