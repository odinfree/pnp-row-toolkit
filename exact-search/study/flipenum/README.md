# flipenum: all minimal circuits of one-hot grids, before and after single-cell flips (5x5 run package)

Contents
- `src/main.rs`, `Cargo.toml`, `.cargo/config.toml`: exact solver (iterative deepening + DFS over a normal form:
  unbounded fan-in AND/OR of cost fanin-1, NOT cost 1, canonical gate order, component + information pruning),
  extended with mode `enum` that keeps searching at the optimal level and prints EVERY normal-form minimal circuit.
  Every printed circuit is expanded to fan-in-2 gates and checked on all n^2 cells before printing.
- `base5.txt`: 333 base 5x5 grids (33 threshold grids from the earlier exact runs + 300 random twin-free grids),
  hex, bit 5u+v = cell (u,v), canonical under row perms, column perms and transposition.
- `classes5.txt`: the 1879 canonical classes needed (bases first, then every class reached by one flip).
- `prepare.py`: regenerates `classes5.txt` from any base list (`python3 prepare.py 5 base5.txt > classes5.txt`).
- `driver.py`: runs the solver on a class list for both kinds (c = with NOT, m = monotone), resumable, splittable.
- `fl.py`, `an.py`, `report.py`, `rules.py`, `comp.py`: the analysis used for 3x3/4x4 (need numpy; run them where
  the results are collected, not on the workers).

Build (Linux or WSL, Rust >= 1.70):

    cargo build --release        # binary: target/release/flipenum

`.cargo/config.toml` sets `-C target-cpu=native` (uses BMI2 pext if present; a portable fallback is compiled otherwise).
If you build on one machine and run on another, delete `.cargo/config.toml` first.

One grid by hand:

    ./target/release/flipenum enum 5 <hex> c <seconds> <cap> [kstart]
    # first line: ENUM n hex kind k status count secs nodes ; status in complete|capped|timeout|timeout_nok
    # then one line per minimal circuit: C <gates>, gate = A|O|N + operand indices (0..4 = x0..x4, 5..9 = y0..y4, 10.. = gates)

Full run (P workers, here P = 16; each worker is single-threaded):

    for i in $(seq 0 15); do
      nohup python3 driver.py 5 classes5.txt res5_p$i.jsonl --lim 600 --cap 5000 --part $i --nparts 16 > log$i.txt 2>&1 &
    done

Bases come first in `classes5.txt`, so a run that is stopped early still has the base grids. Re-running the same
command resumes (grids already in the output are skipped). To retry the timeouts with a larger limit, delete their
lines from the jsonl and run again with a bigger `--lim`.

Analysis (on the collecting machine, numpy needed):

    cat res5_p*.jsonl > res5.jsonl
    python3 an.py 5 res5.jsonl an5            # pairs (base, flip) for every base present in res5.jsonl
    python3 report.py an5.json "5x5" > rep5.md
    python3 rules.py an3.json an4.json an5.json   # rule-set growth across sizes

`an.py` uses as bases all grids present in the results file; to restrict to `base5.txt` keep only base lines in the
class list before collecting, or filter `an5.json` afterwards (field A).

Expected cost: see the trial timings in ../notes.md (section 5x5 trial). Rough rule: per grid, c costs far more
than m; grids with c <= 9 finish in seconds to minutes, grids with c >= 10 often need more than 10 minutes per kind
for a COMPLETE enumeration (the search must exhaust the optimal level, unlike the first-solution search).
