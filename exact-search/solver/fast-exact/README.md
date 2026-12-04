# Claim U on all 6x6 and 5x6 grids: production pipeline (fast exact solver version)

This is our claim-U pipeline with a faster exact solver (rust/exact, same command line, same output), an
optional multi-threaded stage D, and a faster default SAT solver for the depth-3 calls. Section "Speed-ups"
at the end lists what changed and the measured factors; the full record is notes.md.

Claim U: m(A) <= c(A) + r + q - 5 for every twin-free r x q grid A (r, q >= 3), where m is the monotone
(AND/OR, fan-in 2) circuit size and c the AND/OR/NOT circuit size, on the "one x and one y" promise.

Settle rule (proved in our notes ONE-REUSE.md and dir8-sandwich.md, which are not part of this folder):
a twin-free grid satisfies U if

    m_UB <= max(2(r+q) - 5, c_LB + r + q - 5)

i.e. m_UB <= 19 for 6x6, <= 17 for 5x6, <= 15 for 5x5, or m_UB = threshold + 1 together with a proof that
no AND/OR/NOT circuit has <= r + q gates (c_LB = r + q + 1).

## Contents

    py/pipeline.py   resumable driver (stages A-D, see the docstring), one JSON line per class
    py/collect.py    summary + independent re-check of every certificate circuit
    py/d3.py         one depth-3 SAT call (python-sat; solver from D3_SOLVER, default kissat404, fallback cadical153)
    py/satd3.py      the depth-3 encoding;  py/d3par.py  parallel t runner;  py/circ.py  circuit check
    rust/cgp         CGP upper-bound search, modes m (AND/OR) and c (AND/OR/NOT)
    rust/exact       exact circuit-size search (refutes all circuits up to a size; r x q grids: mode gcr)
    classes/cls6x6.txt  37,995 twin-free 6x6 classes (36,772 reduced + 1,223 R2-blocked)
    classes/cls5x6.txt   5,433 twin-free 5x6 classes
    classes/cls5x5.txt     652 twin-free 5x5 classes (U is proved there; use for testing)
    run_all.sh       the full run on one 20-core machine

Grid format: hex, bit u*q+v = cell (u,v). Circuit format: tokens `Aa,b`, `Oa,b`, `Na`; nodes 0..r-1 are x_u,
r..r+q-1 are y_v, then the gates in order; the last gate is the output.

## Build (Linux or WSL, Ubuntu 22.04 or later)

    sudo apt install -y build-essential python3 python3-pip curl
    curl https://sh.rustup.rs -sSf | sh -s -- -y && source ~/.cargo/env     # if cargo is missing (Rust >= 1.85 needed)
    pip install python-sat          # REQUIRED (provides CaDiCaL 1.5.3 as pysat.solvers.Cadical153)
    (cd rust/cgp && cargo build --release)
    (cd rust/exact && cargo build --release)

rust/exact/.cargo/config.toml builds with `-C target-cpu=x86-64-v3` (AVX2 + BMI2; round 5: `native`, incl. AVX-512,
was measured equal within noise, so the portable setting is used). The solver needs BMI2 (pext/pdep), as did the old
one; on AMD before Zen 3 these instructions are slow.

Check: `python3 -c "from pysat.solvers import Cadical153"` must not fail, and the two binaries must exist at
rust/cgp/target/release/cgp and rust/exact/target/release/exact.

## Quick test (about 3 to 5 minutes on 20 cores; must report 652 classes, 100 % settled)

    python3 py/pipeline.py --shape 5x5 --classes classes/cls5x5.txt --out out_test --cores 20
    python3 py/collect.py out_test 5x5=classes/cls5x5.txt

## Full run

    bash run_all.sh            # = the commands below
    python3 py/pipeline.py --shape 5x6 --classes classes/cls5x6.txt --out out --cores 20 --no-d
    python3 py/pipeline.py --shape 6x6 --classes classes/cls6x6.txt --out out --cores 20 --no-d
    python3 py/collect.py out 5x6=classes/cls5x6.txt 6x6=classes/cls6x6.txt
    # second pass on the classes still open: long depth-3 calls at the threshold (B2, 2 x 120 s), then
    # d3 at threshold+1 for m_UB = threshold+2, then exact c refutation (stage D) for m_UB = threshold+1:
    python3 py/pipeline.py --shape 5x6 --classes classes/cls5x6.txt --out out --cores 20 --only-d --d-secs 3600
    python3 py/pipeline.py --shape 6x6 --classes classes/cls6x6.txt --out out --cores 20 --only-d --d-secs 7200
    python3 py/collect.py out 5x6=classes/cls5x6.txt 6x6=classes/cls6x6.txt

Everything is resumable: after a crash or Ctrl-C, run the same command again; finished classes are skipped
(stage A results are cached in *.stageA.tsv). To split over machines, give each machine
`--part i --nparts N` (i = 0..N-1) and copy all `out/*.jsonl` into one folder before collect.py.
Run `pkill -f d3.py; pkill -f 'release/cgp'; pkill -f 'release/exact'` after a hard kill to remove orphans.

Stage D options (new): `--d-threads N` runs each exact-solver call with N threads and takes N core slots
(default 1: with many stage-D classes the 20 cores are already used by 20 calls at once; use 4 or more when only a
few classes reach stage D, for example in the tail of pass 2; run_all.sh passes DT, default 1).
`--d-first-secs S` (default 0 = off) tries the exact refutation with cap S before the long B2 depth-3 calls when
m_UB = thr+1; with the fast solver this is cheaper than B2 for 5x5 and 5x6 (1-12 s instead of 2 x 120 s), e.g.
`--d-first-secs 300`. On 6x6 a k = 12 refutation takes about 28 core-s for an asymmetric grid (220 core-s in round 1, 41 core-s in round 2),
which makes `--d-first-secs` worth trying on 6x6 as well.

Options worth knowing: `--b-secs` (stage B cap per SAT call; 45 s for 6x6, 30 s for 5x6), `--c-secs` (seeded CGP,
20 s), `--d-secs` (exact solver per class), `--sample N --seed S` (random subset), `--max-residue N` (testing only).

## Output

`out/<shape>.p<i>of<N>.jsonl`, one object per class: `hex`, `status` (`settled-by-ub`, `settled-by-c_lb`, `open`),
`m_ub`, `m_circuit` (the certificate; verified on all cells before writing and again by collect.py),
`m_source`, `c_lb` (from the exact solver, if run), `c_ub` / `c_circuit` (NOT-circuit search, if run), `core_s`,
`log` (per stage). collect.py prints status counts, settled fraction, core time per class, writes `open_<shape>.txt`
and `summary.json`, and lists SUSPECTS: open classes with m_UB - c_UB > r + q - 5 (a NOT circuit is known that would
make U fail if m_UB were optimal) or with c known exactly <= r + q.

A class with status `open` is NOT a counterexample: it means that no certificate was found within the limits.

## Exact solver: command line and switches

    exact gcr|gmr r q hex limit kstart     # c (AND/OR/NOT) or m (AND/OR) of an r x q grid; KMAX=k stops after level k
    exact c|m perm limit kstart            # threshold grid of a permutation (as before); also perm, grid, gc, gm, all3
    exact batch limit < "r q hex" lines     # NEW: prints "r q hex c m" per grid (for the correctness checks)

Pruning switches, all ON by default (proved in notes.md, Rounds 2 to 4, and checked; F11, U1, NB, PN and DM only remove gates that
the information check would reject anyway, so the search tree is the same node for node). Turn one off with `NAME=0`:
**F11** (operand-level information check; also raises the INFOMAX default to 4; F11=0 also turns NB, PN and DM off),
**U1** (bounds inside the unate cover), **NB** (operand-level version of the unate / NOT-branch condition),
**PN** (information check of a NOT gate before it is placed), **DM** (operands rejected by F11 at a prefix are not
generated again below that prefix). Round 4: **RO** (at slack 0 the rest of the circuit must be a read-once AND/OR formula
of the components; an exact test of that removes the whole slack-0 subtree; `RO=0` also turns RO1 off; ROMAX, default 16,
is the largest leaf count it handles) and **RO1** (the same at slack 1 when the one extra read must be an outside node).
RO and RO1 change the node counts (fewer nodes), not the answers. Round 5 (notes.md R5.2 to R5.6): **RO2** (the same exact
test at slack 2 when two outside reads are forced), **RON** (slack 1 with one NOT gate), **RO2N** (slack 2 with one NOT),
**RO3** (slack 3; RO3MAX, default 64, caps the candidate sets per state), and the low-level switches **RF** (packed RO
intervals), **GXB** (branchless F11 code), **CK2** (pruned 2-cover search). All ON; `RO=0` turns the whole RO family off.
Round 6 (notes.md R6.1 to R6.4; none changes the search tree): **RNS** (exact singleton precheck before the RON DP),
**ROF** (RO family before the information check), **NBX** (fewer candidate nodes in the NB case), all ON; **IV**
(RO intervals from per-pair separator masks: fewer instructions but slower in wall time) and **FO** (exact test of the
slack-1 states with um(L) empty: fewer nodes, more time; FOMIN = smallest component count for it) are OFF. F11MAX (default 4) caps the new slack at which F11/NB are applied.
F8=1 / F9=1 / F10=1 are earlier, weaker versions of F11 and PF=1 an extra prefix-level filter (kept for the record,
off). The old behaviour is `F11=0 U1=0 RO=0 exact ...` (round-1 solver). ORDER (default 0) changes only the branch
order (bit 1: OR before AND, bit 2: NOT gates last); refutations are not affected; ORDER=3 found circuits faster on
4 of the 5 threshold benchmarks.

Environment: THREADS (default 1), KMAX, UBLIM, INFOMAX (default 4, or 3 with F11=0), VERBOSE (per-level lines and counters),
PROF (rdtsc and per-depth counters), NOSYM / NOF4 / NOF7 / NOQ / NOUNATE (switch one pruning off), F5=1 (an extra
subset filter, correct but not faster), JOBS_PER_THREAD (initial split, default 4 jobs per thread since round 6;
use 64 for many-thread runs that are expected to find a circuit, notes.md R6.5),
DONATE_DEPTH (work donation depth below a job's root, default 3), JOBLOG (one line per job to stderr).
Round 5: JOBS_PER_THREAD default 64 -> 16; DON_MINSLACK (default 2; 0 = old behaviour): a busy thread hands over a
subtree only if its slack is at least this; the initial job split no longer re-searches the shallow levels (that was
duplicated work, visible as extra nodes on many threads; node counts are now the same for every thread count).
Constant targets (0, all-ones) are answered directly (they used to search forever): 0 -> c = m = 1; all-ones ->
m = min(r, q) - 1, c = min(m, 2).

## Speed-ups (measured on a 4-core Xeon 2.1 GHz; full tables in notes.md)

What changed in rust/exact (every change keeps each refutation complete; search trees were compared node for node):
- F1/F2 information bound: set-cover checks branch on the pair with the fewest candidates (MRV), with per-pair node
  bitmasks; the unate cover is a DPLL-style search (unit pairs first, a failed free orientation is flipped).
  ucover steps on eae7d5343 k = 12: 2.25e9 -> 2.7e8, no more step-cap give-ups.
- F3 exact component count for inputs inside the operand enumeration (removes gates that fail the component bound).
- F4 when the new slack is 0, operands must be pairwise compatible (each absorbed operand's privately separated
  pairs must survive the gate); enumerated as a compatibility graph.
- F7 / Q: two cheap necessary versions of the information check, before the full one.
- F6 symmetry breaking with the grid automorphisms (row/column permutations fixing the target, and transposition
  for square grids): each gate's table must be the smallest in its orbit under the automorphisms that fix the
  earlier gates (lex-leader of the canonical gate sequence). Gains up to the group order (8 to 20 on the hard
  5x5/5x6 grids), nothing on asymmetric grids.
- Parallel search (THREADS): the DFS is split into prefix jobs on a shared stack; an idle thread makes busy threads
  hand over their unexplored subtrees (work donation, no work is lost). A found circuit stops all threads.

| benchmark | baseline | new, 1 thread | factor | new, 4 threads | factor | est. 20 threads |
|---|---|---|---|---|---|---|
| 5x5 1ecd567 c, k <= 10 refuted (16 automorphisms) | 34.2 s | 1.39 s | 24.6x | 0.39 s | 87x | >= 87x |
| 5x5 1cd5567 c, k <= 10 refuted (20) | 31.2 s | 1.18 s | 26.4x | 0.42 s | 75x | >= 75x |
| 5x6 34a9e647 c, k <= 11 refuted (8) | 122.9 s | 11.6 s | 10.6x | 2.60 s | 47x | about 180x |
| 6x6 eae7d5343 c, k = 11 refuted (asymmetric) | 13.1 s | 5.0 s | 2.6x | 1.23 s | 10.7x | about 44x |
| 6x6 eae7d5343 c, k = 12 refuted (asymmetric) | 586 s | 219 s | 2.67x | 56.7 s | 10.3x | about 45x |
| threshold 0,2,1,3,4 / 1,0,3,2,4: c = 10 | 45 / 58 s | 10.4 / 10.4 s | 4.4x / 5.5x | 2.4 / 3.0 s | 19x / 19.5x | 40x to 95x |
| threshold 1,2,0,4,3: c = 11 | 145 s | 48.5 s | 3.0x | 33.2 s | 4.4x | 6x to 10x (found circuit, order dependent) |
| threshold 0,3,4,2,1 / 3,2,1,4,0: m = 12 | 41 / 26 s | 16.6 / 11.5 s | 2.5x / 2.2x | 4.6 / 3.4 s | 8.9x / 7.6x | about 40x |

Round 2 (F11 and U1; MEASURED, same machine; factor vs the baseline column):

| benchmark | new, 1 thread | factor | new, 4 threads | factor |
|---|---|---|---|---|
| 5x5 1ecd567 / 1cd5567 c, k <= 10 refuted | 0.45 / 0.66 s | 76x / 47x | 0.15 / 0.16 s | 234x / 190x |
| 5x6 34a9e647 c, k <= 11 refuted | 2.72 s | 45x | 0.76 s | 162x |
| 6x6 eae7d5343 c, k = 11 refuted | 0.91 s | 14.4x | 0.23 s | 58x |
| 6x6 eae7d5343 c, k = 12 refuted | 41.0 s | 14.3x | 10.0 s | 59x |
| threshold 0,2,1,3,4 / 1,0,3,2,4: c = 10 | 5.87 / 5.07 s | 7.7x / 11.4x | 1.14 / 1.28 s | 40x / 45x |
| threshold 1,2,0,4,3: c = 11 | 10.5 s | 13.8x | 2.60 s | 56x |
| threshold 0,3,4,2,1 / 3,2,1,4,0: m = 12 | 6.06 / 3.79 s | 6.7x / 6.8x | 1.49 / 0.93 s | 27x / 28x |

Round 3 (final defaults: F11, U1, NB, PN, DM; MEASURED, same machine; factor vs the baseline column; 1-thread times
are means of 1 to 3 runs, 4-thread times means of 2):

| benchmark | new, 1 thread | factor | new, 4 threads | factor |
|---|---|---|---|---|
| 5x5 1ecd567 / 1cd5567 c, k <= 10 refuted | 0.46 / 0.43 s | 74x / 73x | 0.14 / 0.14 s | 241x / 224x |
| 5x6 34a9e647 c, k <= 11 refuted | 2.21 s | 56x | 0.58 s | 211x |
| 6x6 eae7d5343 c, k = 11 refuted | 0.60 s | 22x | 0.19 s | 68x |
| 6x6 eae7d5343 c, k = 12 refuted | 29.5 s | 19.8x | 7.4 s | 79x |
| threshold 0,2,1,3,4 / 1,0,3,2,4: c = 10 | 5.20 / 4.41 s | 8.7x / 13.1x | 1.13 / 1.15 s | 40x / 50x |
| threshold 1,2,0,4,3: c = 11 | 8.81 s | 16.5x | 2.46 s | 59x |
| threshold 0,3,4,2,1 / 3,2,1,4,0: m = 12 | 6.03 / 3.50 s | 6.8x / 7.4x | 1.56 / 0.93 s | 26x / 28x |

k = 13 on 6x6 eae7d5343 (one level above the benchmark): refuted in 361.9 s on 4 threads (round 2: 542.8 s; same
72,175,106 nodes), ESTIMATED about 24 min on one core.

Round 4 (final defaults, adds RO and RO1; MEASURED, same machine; factor vs the baseline column; means of 2 runs):

| benchmark | nodes (round 3 -> 4) | new, 1 thread | factor | new, 4 threads | factor |
|---|---|---|---|---|---|
| 5x5 1ecd567 / 1cd5567 c, k <= 10 refuted | 46,770 -> 26,033 / 55,447 -> 28,113 | 0.43 / 0.40 s | 80x / 77x | 0.13 / 0.12 s | 255x / 252x |
| 5x6 34a9e647 c, k <= 11 refuted | 196,313 -> 111,532 | 2.03 s | 61x | 0.52 s | 235x |
| 6x6 eae7d5343 c, k = 11 refuted | 68,990 -> 33,862 | 0.57 s | 23x | 0.22 s | 59x |
| 6x6 eae7d5343 c, k = 12 refuted | 2,175,216 -> 1,241,607 | 27.8 s | 21.1x | 6.9 s | 85x |
| threshold 0,2,1,3,4 / 1,0,3,2,4: c = 10 | -67 % / -59 % | 4.52 / 3.76 s | 10.0x / 15.3x | 1.00 / 0.94 s | 45x / 61x |
| threshold 1,2,0,4,3: c = 11 | -39 % | 7.97 s | 18.2x | 2.04 s | 71x |
| threshold 0,3,4,2,1 / 3,2,1,4,0: m = 12 | -77 % / -68 % | 4.86 / 2.79 s | 8.4x / 9.2x | 1.28 / 0.70 s | 32x / 37x |

k = 13 on 6x6 eae7d5343: refuted in 349.6 s on 4 threads with 48.6M nodes (round 3: 361.9 s, 72.2M nodes).

The 20-thread column of the first table is an ESTIMATE (17x of the single-thread time for refutations of 10 s or more: the measured
4-thread efficiency is about 97 % and running 20 threads on 4 cores costs 2 % extra CPU). In the pipeline stage D
already runs one class per core, so for throughput the single-core column is what counts.

d3 calls: Kissat 4.0.4 (python-sat `kissat404`) instead of CaDiCaL 1.5.3: 1.4x to 2.5x on the six3 size-19 SAT
calls; set `D3_SOLVER=cadical153` to get the old behaviour (or `cadical195`, best on the UNSAT call tried).

Correctness: identical c and m on all 504 3x3 grids, the 178 exact 4x4 grids of s4x4.tsv, the 13 n = 4 threshold
classes and all benchmarks (1 and 4 threads); all found circuits re-checked on every cell.

Round 5 (final defaults, adds RO2, RON, RO2N, RO3 and low-level work; MEASURED on a shared 4-core Xeon, at most 2 cores;
1-thread E5 = mean of 5 runs, the others single runs; factor vs the baseline column of the first table):

| benchmark | nodes (round 4 -> 5) | new, 1 thread | factor | new, 2 threads | factor |
|---|---|---|---|---|---|
| 5x5 1ecd567 / 1cd5567 c, k <= 10 refuted | 26,033 -> 4,137 / 28,113 -> 4,294 | 0.31 / 0.25 s | 110x / 125x | 0.14 / 0.16 s | 238x / 193x |
| 5x6 34a9e647 c, k <= 11 refuted | 111,532 -> 15,903 | 1.25 s | 98x | 0.62 s | 198x |
| 6x6 eae7d5343 c, k = 11 refuted | 33,862 -> 2,166 | 0.33 s | 40x | 0.12 s | 110x |
| 6x6 eae7d5343 c, k = 12 refuted | 1,241,607 -> 150,475 | 17.9 s | 33x | 7.8 s | 75x |
| threshold 0,2,1,3,4 / 1,0,3,2,4: c = 10 | | 2.54 / 1.98 s | 18x / 29x | 1.93 / 1.15 s | 24x / 50x |
| threshold 1,2,0,4,3: c = 11 | | 5.96 s | 24x | 2.96 s | 49x |
| threshold 0,3,4,2,1 / 3,2,1,4,0: m = 12 | | 1.63 / 0.75 s | 25x / 34x | 0.74 / 0.48 s | 55x / 54x |

k = 13 on 6x6 eae7d5343: refuted in 463.2 s on 2 threads (915 s CPU) with 8.28M nodes (round 4: 349.6 s on 4 threads,
48.6M nodes).

Round 5 per-change factors on E5 (1 thread): low level (RF, GXB, CK2) 1.15x, RO2 1.17x, RON 1.04x, RO2N 1.12x, RO3 1.06x;
together 1.64x over round 4. Did not help: target-cpu native vs x86-64-v3, PGO, caching of sub-checks, assembly (see
notes.md R5.6). Correctness re-checked as before plus 9 constant targets and 45 random 4x5/4x6 grids against RO=0.

Many threads: bench/pc20.sh runs the benchmark set at 1, 2, 4, 8, 12, 16 and 20 threads plus k = 13, checks that
node counts agree across thread counts, re-checks every circuit and sweeps JOBS_PER_THREAD / DON_MINSLACK:

    bash bench/pc20.sh                    # default thread list 1 2 4 8 12 16 20; writes bench/pc_out/summary.tsv
    bash bench/pc20.sh "1 20"             # a shorter thread list

Round 6 (final defaults add RNS, ROF, NBX and DP loop changes; same nodes and answers as round 5; MEASURED on the same
shared machine, round 5 and round 6 run side by side now; factor vs the baseline column of the first table):

| benchmark | round 5 -> 6, 1 thread | factor vs baseline | round 5 -> 6, 2 threads | factor vs baseline |
|---|---|---|---|---|
| 5x5 1ecd567 / 1cd5567 c, k <= 10 refuted | 0.27 -> 0.22 / 0.29 -> 0.25 s | 152x / 126x | 0.12 -> 0.10 / 0.14 -> 0.12 s | 360x / 264x |
| 5x6 34a9e647 c, k <= 11 refuted | 1.11 -> 1.00 s | 123x | 0.63 -> 0.51 s | 241x |
| 6x6 eae7d5343 c, k = 11 refuted | 0.23 -> 0.20 s | 65x | 0.12 -> 0.11 s | 121x |
| 6x6 eae7d5343 c, k = 12 refuted | 15.6 -> 12.2 s | 48x | 7.97 -> 6.36 s | 92x |
| threshold 0,2,1,3,4 / 1,0,3,2,4: c = 10 | 2.39 -> 2.06 / 2.24 -> 2.13 s | 22x / 27x | 1.77 -> 1.32 / 2.40 -> 1.02 s | 34x / 57x |
| threshold 1,2,0,4,3: c = 11 | 5.70 -> 5.73 s | 25x | 3.85 -> 2.41 s | 60x |
| threshold 0,3,4,2,1 / 3,2,1,4,0: m = 12 | 1.62 -> 1.62 / 0.81 -> 0.82 s | 25x / 32x | 0.71 -> 0.51 / 0.46 -> 0.37 s | 80x / 71x |

k = 13 on 6x6 eae7d5343: refuted in 393.2 s on 2 threads (round 5: 463.2 s), 8,279,664 nodes as before.
