---
name: wealth-ops
description: Wealth app operations — start, stop, restart, or update (git pull) the local wealth app; back up, list backups, or restore its database. Runs scripts/wealthctl.sh in the pixiu-nest-egg checkout.
---

# Wealth ops

Run the wealth app and manage backups of its database with one script:

```sh
<repo-root>/scripts/wealthctl.sh <subcommand>
```

The repo root is three directories above this `SKILL.md` (`.agents/skills/wealth-ops/` lives inside the checkout) — resolve it from this file's own path so the command works in any checkout, on any machine.

This acts on the live database `data/wealth.db` — that is the point; there is no scratch mode to pick.

## Subcommands

| User asks to | Run | Does |
|---|---|---|
| Check if it's up | `status` | Whether the app answers, its pid and bind address, the last operation's result |
| Start | `start` | Builds the frontend, launches the backend on `0.0.0.0:8787` (reachable on the home network), waits for it to answer |
| Stop | `stop` | Shuts the backend down |
| Restart | `stop`, then `start` | |
| Back up | `backup` | Stop → copy DB to `~/Documents/backup/wealth-db/wealth-<timestamp>.db` → start. Keeps the newest 7 |
| Update the app / pull latest code | `app-update` | Fetches `origin/main`; if nothing is new, reports up to date and leaves the app alone. Otherwise stop → backup → `git pull --ff-only` → start. Refuses (app untouched) when the checkout isn't on `main`, has local changes, or has diverged |
| See backups | `list` | Normal backups and pre-restore safety backups, newest first |
| Restore | `restore <name>` | Safety-backs-up the current DB as `wealth-pre-restore-<timestamp>.db`, swaps in `<name>`, starts, and rolls back to the safety copy if the app won't come up |

## Restore

- `restore` takes an exact file name from `list` — no path, no default. Run `list` immediately before every restore, even when the user already named a file: backups appear between calls and only the newest 7 normal ones are kept, so an older name may already be pruned. When the user hasn't named one ("restore yesterday's"), show the candidates and ask which; once a name is settled, run it without a further confirmation prompt.
- If the name given isn't in `list` (dropped or transposed digit in the timestamp, e.g. `…-54200` for `…-154200.db`), don't guess silently and don't just refuse: when exactly one backup matches the intended time, restore that exact file and tell the user the name you actually used so they can undo; ask only when two or more candidates fit equally well.
- Undo a restore by restoring the `wealth-pre-restore-…` file it reported.

## Reporting

- Each command ends with one `OK …` or `FAIL …` line. Relay it verbatim, plus any backup or safety-backup name it prints — the user needs that name to undo.
- `still running` means the job continues in the background (builds can outlast your command timeout). Run `status` until it shows the final `OK`/`FAIL` before telling the user it worked. If the tool promotes a long `app-update` to a background process, wait on that session for its final line — never re-run the update.
- Both skills live inside the checkout (`.agents/skills/`). Editing either `SKILL.md` leaves the tree dirty, which makes the next `app-update` refuse — commit and push the edit (or revert it) in the same session, and keep HEAD equal to `origin/main` so the `--ff-only` pull still applies.
- On `FAIL`, quote the log tail the script printed; never retry `restore` on your own.
- An `app-update` that fails after pulling leaves the app stopped on purpose — report the commit range and backup name, and leave fixing the code to the user. If new migrations broke the data, `restore` the reported backup.
- Once started, the app is at `http://127.0.0.1:8787` on this Mac and on the home network at the LAN URL `start` prints. For money questions against the running app, use the `wealth-api` skill.
