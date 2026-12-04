# Other dead routes and costly mistakes (23 Nov - 4 Dec 2026)

Each line: what was tried, what happened, what we do instead.

## Gates and measurement

- **Plain CPU as a hub predictor.** A 470 s plain-CPU staging rule; 7 merged rows with plain 479-706 s passed the hub
  at 622-951 s. Withdrawn the same night. Use the gate wall.
- **Kill times read as walls.** Returns at 411-424 s with a peak of about 851 MB and under 1 s CPU were watchdog kills.
  Check CPU seconds and the axioms line before you call anything a wall.
- **Gating on a loaded machine.** Refutation and search jobs beside the gates drove load to 60-100 and voided gate walls;
  a 416 s plain file failed the gate at high load. Gates run alone; searches never run on the gate machine.
- **Unsplit renders.** Every render with one big decide per node (chunk budget >= 12000) peaked at 10 GiB or more.
  Ship split renders only (budget 2000-6000); the budget does not change x86 time, only memory and bytes.
- **Chunk budget as a time lever.** 95 to 658 lemmas for the same cover: 424-441 CPU-s, no effect on time.
- **Per-chunk prefix re-walk** (Umewaggler-Zelle probe): 0.9-1.1 percent of wall on one row, 0.3 percent on another. Dead.
- **Shipping on fork memory samples.** Files peaking at 8.5-10 GiB were a coin flip on the hub; an adversarial review
  stopped a plan to ship one on the strength of fork samples. The memory rule in gate/README.md replaced it.

## Files and formats

- **Minified theorem header.** A minifier touched the final theorem line; the hub's text match refused the file twice.
  Never minify the header line; `gate/hdrcheck.py` before every drop.
- **One `simpa` closer** in a template theorem took 3.4 -> over 10 GiB (Simpa-Säuli fix in M1-checker-levers.md).
- **Serialized DAG certificates vs compact checkers.** In one monotone row family our serialized-DAG files took about
  100 CPU-s where compact BitVec checker files for the same kind of row took about 11 CPU-s. For families with many
  small rows, a compact checker beats a serialized certificate.
- **S6-ANY at heavy prices.** 11 accepted rows, 3,662 points in all: the family never reached the heavy prices for us.
  The S6-ANY solver chain is not in this toolkit.

## Operations

- **Time zones in shell scripts.** macOS `date -j` parsed ISO times as local time and stopped every daemon for about
  20 minutes. Rule since then: `TZ=UTC` in every script that parses times.
- **A "simplify" that killed a daemon.** One cleanup left a staging daemon dead for 9 hours; a relaunch without the
  right `PATH` ran 45 minutes doing nothing; a filter bug sent 0 pushes for 2 hours. After any edit to a live script:
  test it end to end under `set -euo pipefail`, and watch its first real cycle.
- **Workers dead for two days.** Remote Lean workers had been dead since 2 Dec and were found on 4 Dec. Every
  background worker needs a heartbeat somebody reads.
- **Conversion gap.** On 3 Dec evening the gate stood idle while 31 cover-solved rows had no file; on 4 Dec night 43
  box-solved rows waited for rendering. The bottleneck moves after every fix: count rows per stage (a census) at every
  tick, and automate the stage that piles up.
- **Desk pacing.** A 1 s pacer drew an HTTP 429 after 44 calls in one minute; 2 s never did (desk/README.md).

## Refutations

- 55 refutations of false posted rows were posted on 3 Dec and 93 before; by that evening the hub had minted a negation
  twin for none of them. Later one was minted, and the maintainers declined several because a checked lower bound
  already implied the opposite. See refutations/README.md before you spend compute on refutations.
