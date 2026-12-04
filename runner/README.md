# runner/ : searches and checks on a many-core box

Lower-bound searches are embarrassingly parallel: one job per thread, a few minutes each. On 4 Dec 2026 a rented
384-thread x86 box (each thread about 1.5x slower than on our desktop machine) closed 38 of 79 rows on which our
local searches had timed out, in its first 41 minutes. These scripts ran it.

## Chrampfchischte (job queue runner for a many-core box)

`box/chrampfchischte.sh` runs on the box. A job is a file `todo/<name>.job`: line 1 `RAM_GB THREADS`, the rest a
bash script that runs in `out/<name>/` and writes its results and checkpoints there (rented boxes vanish). The runner
starts the oldest job when free RAM > RAM_GB + 10 GB and the declared threads fit (`MAXT`, default 360); jobs that
declare >= 5 GB count as Lean jobs, get their full RAM reserved (all together <= `BIGCAP`, default 140 GB) and skip
the thread cap. `out/<name>/rc` marks a finished job. Plain bash and /proc, no daemon framework.

Client side (your machine), all reading `box.inc` (`BOX` = ssh alias of the box, `CQ_DIR`, `QLOCAL`):

| Script | What |
|---|---|
| `qsub.sh NAME RAM_GB THREADS SCRIPT` | queue a job; refuses scripts that mention secrets or the desk; back-dates it so it runs before bulk filler |
| `qsrc.sh NAME DIR` | copy sources only (cpp, py, json, tsv, ...; no .git, no secrets) to `~/src/NAME/` on the box |
| `qpull.sh [--once]` | pull `out/` and a status line every 3 minutes |
| `qrss.sh NAME FILE.lean` | Rotzbremse (memory pre-check) of one proof file, front of the queue |

Box side: `box/leansetup.sh [HUB_COMMIT]` (elan, the pinned toolchain, a public hub checkout, prebuilt Mathlib,
`PEqualNP.Defs`), `box/build.sh` (all sources under `~/src/*/` in parallel), `box/rsscheck.sh` (the memory check).

### Hard rules for a rented box

- It belongs to a stranger. Nothing secret goes there: no credentials, keys, tokens, `.git`, lease or desk data.
  Inputs are public table numbers and public witness and plan JSON.
- It never leases, sends or calls the desk.
- Its output is data: re-verify every plan with your own replay and gate every
  file on your own gate machine.
- Keep it busy or shut it down; an idle rented box helps nobody.

### Measured on the box

- Memory check vs pregate: box peaks matched the gate machine's pregate peaks within 0.5 percent on two files
  (5,972,592 vs 5,997,068 KiB; 7,203,088 vs 7,219,492 KiB). A KILLED-AT-10GiB receipt is real.
- CPU on the loaded box was about 2.0x the gate machine's (692.5 and 620.0 against 333 and 328 CPU-s): divide by 2.0
  for a rough estimate; never use the box's wall or CPU as pregate timing.
- A heavy file takes 8-25 minutes there; about 10 memory checks ran in parallel beside the searches; about 8 Lean jobs
  of 12 GB ran beside the searches on a 125 GB box.
