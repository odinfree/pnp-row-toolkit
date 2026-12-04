# satx: SAT engine for "is there a circuit with at most k gates" on the one-x-one-y promise

Result first: the SAT engine is correct but much slower than the exact search solver (six-verify rust/exact,
same algorithm as flipenum). On the deepest level that both engines refuted, single core, SAT (best encoding)
is about 300x slower with NOT and about 10,000x slower monotone on 5x5. It is slower still on the
named 5x5/5x6/6x6 classes. The gap grows with k. SAT is not a route to faster refutation proofs here.

## Contents

- `satx.py`: the engine (python-sat, CaDiCaL 1.9.5 by default). Grid hex as in six-verify: bit u*q+v = cell (u,v),
  nodes 0..r-1 = x_u, r..r+q-1 = y_v. Only the r*q promise cells are rows of the truth table.
  - `python3 satx.py level r q hex c|m k [--enc a|b] [--lim s]`: one level, SAT / UNSAT / TIMEOUT.
  - `python3 satx.py min r q hex c|m [--enc a|b] [--kmax K] [--lim s]`: iterative deepening from the read lower bound.
  - Every SAT model is decoded, expanded to fan-in-2 gates and evaluated on all cells before it is reported.
  - `--lim` runs the solver in a child process and kills it at the limit (CaDiCaL in pysat cannot be interrupted).
- `bench.py`, `mkjobs.py`, `jobs.jsonl`: the benchmark (search solver with VERBOSE level timings vs SAT, per job).
- `corr.py`: correctness run (all 3x3 grids vs the search solver, 4x4 classes vs data/exact/s4x4.tsv).
- `summarize.py`: builds `bench_summary.md` from `bench.jsonl` and `corr.jsonl`.
- `bench.jsonl`, `corr.jsonl`, `bench_summary.md`: the data of the run on 2026-12-04 (one WSL machine, 20 jobs in parallel).

## Encodings

- **a**: k fan-in-2 gates in topological order. Per gate a one-hot choice of operand pair (or one operand for NOT)
  and an AND/OR bit. Symmetry breaking: if gate i+1 does not read gate i, its operand choice is not smaller than
  gate i's (greedy topological order). Every gate except the output is read. All gate tables are distinct,
  non-constant (except a constant output), different from every input and from the target (except the output).
- **b**: the normal form of the search solver. k slots, the active ones form a suffix; an active slot is an
  unbounded fan-in AND or OR (cost fan-in - 1) or a NOT (cost 1); one cardinality constraint
  (sum of memberships + NOTs + inactive slots <= k + slots) bounds the cost. Same distinctness and read rules as a,
  plus N1 (a same-op operand has fan-out >= 2), N2 (every AND/OR operand irredundant) and N4 (consecutive
  independent gates in increasing table order).

Variants tried on 5x5 grid 828c20, kind c, k = 8 (UNSAT; search 0.21 s; all within 1.5x of each other):
no irredundancy, no N4 order (2x slower), no N1 (more than 3x slower), totalizer / kmtotalizer instead of
the sequential counter, an extra "inputs that must be read" cardinality, kissat 4.0.4, CaDiCaL 1.5.3,
Glucose 4. Encoding b is 1.5x to 10x faster than a.

## Correctness

- All 512 3x3 grids, both kinds, both encodings: same minimum as the search solver (constants checked
  against data/exact/s3x3.tsv, see below).
- 182 of the 192 4x4 classes in data/exact/s4x4.tsv, both kinds, both encodings: same values. The other 10 were not
  finished (encoding a is slow at 4x4, k >= 9; the run was stopped).
- `corr.jsonl` marks two rows not ok, both explained:
  - `ffff` (all ones): first run treated constants as free. Fixed; now c = 2, m = 3 as in the table, and 3x3
    `1ff` gives 2 / 2 as in s3x3.tsv. Constant 0 is free (k = 0) as in the tables.
  - `da61` (1000/0110/0101/1011): the table has only bounds (m <= 11, c >= 9), which corr.py read as exact
    values. SAT gives m = 10 and c = 10, and the search solver (gcr / gmr) gives the same, so this class is now exact.
- Benchmark: 209 levels decided by both engines, 0 conflicts. Every SAT circuit was checked on all cells.

## Benchmark (see bench_summary.md for every grid)

44 jobs: 40 5x5 grid/kind pairs picked from the flipenum 5x5 run (complete ones at every k level, timeouts),
plus 1ecd567, 1cd5567 (5x5), 34a9e647 (5x6), eae7d5343 (6x6), kind c. Search and SAT for one job ran on the
same core one after the other, 20 jobs at a time. Note: in this run the per-level SAT cap did not work
(pysat cannot interrupt CaDiCaL), so the levels that were started ran to completion and the next one was skipped.
The current satx.py enforces the cap.

Speed-up of SAT (encoding b) over the search on the deepest level both refuted (search s / SAT s):

| set | grids | geometric mean | best | worst |
|---|---|---|---|---|
| 5x5, c | 19 | 0.0031x | 0.15x | 0.00017x |
| 5x5, m | 19 | 0.00012x | 0.0072x | 0.0000059x |
| named classes, c | 4 | 0.000048x | 0.00042x | 0.0000026x |

Median time of the deepest refuted level:

| kind, level | grids | search s | SAT b s |
|---|---|---|---|
| c, k = 7 | 3 | 0.30 | 24 |
| c, k = 8 | 5 | 2.96 | 218 |
| c, k = 9 | 14 | 2.16 | 2794 |
| m, k = 9 | 3 | 0.05 | 130 |
| m, k = 10 | 13 | 0.05 | 1720 |

Per extra gate SAT costs about 10x, the search 10x to 30x, but the search starts 2 to 5 orders of magnitude
lower; the information pruning of the search (pairs of cells that must be separated) has no cheap SAT
counterpart. On 20 cores both engines scale close to linearly over grids (independent single-threaded jobs),
so batching does not change the comparison.

