# SAT-based and other non-DFS exact engines for promise grids (satx)

Directory: <workdir>/satx/
Date: 4 Dec 2026, 12:48 to 14:30 UTC (sections 1 to 7), and 14:23 to about 16:30 UTC (round 3: sections 8 and
9, the mdprs step-2 part of section 4, and the updated short answer). Machine: 4 cores, Xeon 2.1 GHz. At most
2 cores were used by this work. In rounds 1 and 2 another agent used the other 2 cores the whole time (load
average 2.8 to 3.7), so those timings, including the exact_r4m baseline, were taken under that shared load. In
round 3 the machine was quieter, but run-to-run noise was still ±20 to 30 %. The round-3 tables therefore use
the minimum of 2 back-to-back runs of each solver.
One lapse: for about 10 minutes (15:25 to 15:35 UTC) a polling loop of mine took a third core. It ran beside
the exact_r4m k = 15 (mode m) run and the first cdprs k = 13 run, and both are marked where they are used. No
other round-3 timing overlapped it.

Labels: MEASURED = timed here. CHECKED = compared against exact_r4m values, or circuits checked on all cells.
ESTIMATED = extrapolated.

## 0. Short answer

**Round 3 (polarity-aware DP for c, and mdprs step 2).**

- **cdprs, the trees + defects DP for c (NOT counted), is built (section 8).**
  - Factors against exact_r4m on the refutation benchmarks (MEASURED, minimum of 2 back-to-back runs):

    | | E1 | E2 | E3 | E4 | E5 |
    |---|---|---|---|---|---|
    | 1 thread | 1.5x | 2.9x | 2.7x | 4.1x | 3.1x |
    | 2 threads | 1.7x | 1.8x | 2.3x | 4.9x | 3.0x |

    E5 takes 9.3 s against 29.2 s on 1 thread, and 4.8 s against 14.5 s on 2 threads.
  - **The factor does not hold at the next level.** On the same 6x6 grid at k = 13: exact_r4m refutes k = 13 in 1,441 s
    (48.6 M nodes), and cdprs did not finish in 1,800 s. Both ran at the same time, 1 thread each. So at
    k = 13 cdprs is at least 1.25x SLOWER. The gain shrinks with k: 4.1x at k = 11, 3.1x at k = 12, below
    0.8x at k = 13.
  - It finds T1 8.2x and T2 17x faster. It is 9x SLOWER on T3 (74 s against 8.4 s): the T3 circuit uses
    every allowed defect, so it sits in the last and most expensive skeleton family. For find levels the hybrid
    is cdprs for the refutations plus the DFS for the last level; on T3 that only breaks even.
  - This is 1.5x to 5x, not 100x. Per level, the DP grows faster than the DFS: x70 against x40 to x53 from E4
    to E5 (section 8).
- **The mixed-polarity explosion was real and was tamed.** The first version took 2.0 s at E1 k = 9 (the DFS needs
  0.02 s), with 81,762 / 81,714 / 169,816 candidates of class even / odd / mixed. Five steps, each measured,
  brought E1 k = 10 from 6.5 s to 0.25 s and E5 k = 12 from 52 s to 9.3 s:
  - the monotone up-filter whenever all NOTs are inside the subtree;
  - a single "unknown" class instead of guessing even / odd / mixed;
  - grid automorphisms and a unate-cover pretest;
  - constant factors;
  - splitting a main tree with one NOT into NOT(g) plus a NOT-free context.

  What remains on E5:
  - 671,121 mixed-class shared-gate candidates;
  - 21,358 main DPs, which take 69 % of the time.
- **mdprs step 2 (reuse across skeletons) gave nothing measurable.** It is correct: the shared tree of a skeleton
  prefix is now built once for all its extensions, plus a cover pretest. But shared trees are only 3 % of the
  time, and the main DPs are 96 %. The same constant-factor fixes as in cdprs did help (1.2x to 1.5x). New
  factors against exact_r4m:
  - 1 thread: T4 15.4x, T5 3.3x, 6x6 k = 13, 14 6.7x, 6x6 k = 15 4.6x to 5.1x (148 s), the two 5x5
    refutations 1.9x to 2.0x;
  - 2 threads: 1.9x to 10.6x.
- **Correctness (CHECKED, final binaries, 1 and 2 threads).**
  - cdprs (c) and mdprs (m) equal exact_r4m on all 504 3x3 grids, all 178 exact 4x4 grids and all 13 n = 4
    threshold classes.
  - Both agree with it on every benchmark.
  - Every circuit found is rebuilt and checked on all cells.

**Rounds 1 and 2 (SAT, IPASIR-UP, mdp).**

- **Plain SAT loses on every benchmark.** It is 75x to 330x slower than exact_r4m on refutation levels and 4x to
  30x slower on the levels where a circuit is found (MEASURED, best encoding and solver, 1 core). This holds with
  the strongest clausal pruning I could justify.
  - A 2-core solver portfolio gives nothing: CaDiCaL and Kissat are within 10 % of each other.
  - A 2-core cube split is slower than one core (E4: 214 s against 105 s).
  - No hybrid with SAT pays off. No level is faster in SAT, including the "find" levels.
- **CDCL plus an IPASIR-UP user propagator does not help either.** The propagator runs the DFS's
  component/cover bound on every decided gate prefix (CaDiCaL 1.9.5 through python-sat). It is 1.3x to 2x
  slower than plain SAT with my clausal cuts, and it needs 22x to 40x more conflicts than the DFS has nodes
  (MEASURED). Learning does not generalise the information-bound nogoods. This matches round 4's finding that
  states almost never repeat.
- **The one method that beats the DFS is a different algorithm: `mdp`, a top-level "trees + defects" DP.** It is
  not SAT and not a gate-sequence DFS, and it is for the MONOTONE size m only.
  - Rust port, 1 core, CHECKED: 1.6x to 9.8x faster than exact_r4m on every monotone instance tried. It is 5.2x
    faster on a 6x6 refutation at k = 14.
  - At k = 15 on the same 6x6 grid: 191 s against 684 s for exact_r4m (3.6x).
  - With 2 threads on each side the factors are 1.7x to 7.1x (section 4).
  - It does not handle NOT gates yet. A first orientation-free attempt for mode c blew up (section 5).
- **Correctness (CHECKED).** satx (SAT, both modes), upx (propagator, mode c and m on 3x3) and mdp (Python and
  Rust, mode m) agree with exact_r4m on all 504 3x3 grids, on the 178 exact 4x4 grids (satx, mdp) and on the 13
  n = 4 threshold classes.
  - They agree on every benchmark level that finished: same UNSAT levels and same optimal sizes.
  - Every SAT model and every DP witness is decoded into a fan-in-2 circuit and evaluated on all cells (assertions
    in the code).

## 1. Files

| file | what |
|---|---|
| literature.md | literature scan: two passes, 23 methods, claimed gains, applicability |
| satx.py | SAT engine. Encodings `ssv` (selection variable per operand pair) and `msv` (one-hot operands plus operand-value variables). Symmetry-breaking bits SB, cut constraints (SB 32). Decodes and checks every model. |
| upx.py | CDCL + IPASIR-UP propagator (python-sat Cadical195) running the DFS's component/cover check on decided prefixes |
| mdp.py | monotone "trees + defects" DP (Python, reference implementation, with the soundness argument in the docstring) |
| mdprs/ | Rust port of mdp.py (`mdprs/target/release/mdprs`): `mdprs r q hex kstart kmax`, `mdprs m perm kstart kmax`, `mdprs batch < "r q hex"` |
| cdprs/ | round 3: polarity-aware trees + defects DP for c (`cdprs/target/release/cdprs`): `cdprs r q hex kstart kmax`, `cdprs c perm kstart kmax`, `cdprs batch < "r q hex"`. Env THREADS=N (skeleton jobs over N threads), PROF=1 (per-skeleton profile, 1 thread); ablation switches NOSYM, NOUNATE, NOREUSE, SIGS=012. Backups of earlier versions are in src/*.rs.bak |
| bench_final.sh, cmp.py, thr4.txt, thr4g.txt | round 3: back-to-back benchmark (exact_r4m vs cdprs/mdprs, 1 and 2 threads; logs/final, logs/final2); value comparison against exact_r4m files; the 13 n = 4 threshold grids with exact_r4m's c and m |
| dpx.py, rodp.py, rodp_fun.py | experiments: filtered read-once DP sizes; orientation-free defect DP for mode c |
| corr.py, corrm.py | correctness drivers (stdin "r q hex", prints values) |
| runsat.sh, abl.sh, cube.py | benchmark runner on fast/bench.txt, ablation runner, 2-core cube experiment |
| logs/ | all raw outputs. Key folders: dfs1, dfs2 (exact_r4m 1 and 2 threads), sat1 (satx CaDiCaL), satk (satx Kissat), up1 (upx), mrs (mdprs vs DFS), corr*_*.txt |

## 2. The SAT encodings (satx.py)

Rows are only the r*q promise cells (25 to 36 rows). Input values are constants per row, so most clauses
simplify. Gates are fan-in-2 AND/OR, plus NOT in mode c. Level k asks for exactly k gates. As in the DFS,
level k assumes all smaller levels are refuted, so a level-k circuit is minimal. That justifies:

- **SB 1, all gates used.** Every non-output gate is read.
- **SB 2, distinct tables.** No gate equals an input, a constant, or the target (except at the output).
- **SB 4, canonical gate order.** For j < p: if gate p reads no gate in [j, p-1], then T_j < T_p (as unsigned
  words).
  - This is the DFS's normal form N4. An order satisfies it if and only if it is the greedy smallest-table
    topological order (proof: at the first position where an order differs from the greedy one, the greedy choice
    p had all its operands before that position, so the condition forces T_j < T_p, a contradiction).
  - So every circuit DAG with distinct tables has exactly one admissible order. This is stronger than the
    co-lexicographic order on operand indices (Knuth, Haaswijk et al.).
- **SB 8, grid automorphisms.** For every automorphism sigma (row/column permutations fixing f, and transposition
  for square grids) and every gate g that reads only inputs: T_0 <= sigma(T_g).
  - Valid because T_0 is the smallest table among input-only gates in the greedy order. Choose the circuit in its
    orbit that minimises T_0. Then T_0 <= T_0(sigma C) = min over input-only g of sigma(T_g).
- **SB 16, absorption (ssv only).** Never op(j, i) where gate i reads j.
- **SB 32, cut constraints (the new part; they gave the largest gain).** For each cut i (after gate i, i = -1..k-2),
  let R_i be the set of nodes (inputs, gates <= i) read by gates after i.
  - (a) |R_i| + #NOT after i <= k - i. Fan-in count: the k-1-i later gates make 2b' + n' reads, of which at
    least k-2-i go to later gates, because all of them are used. At i = -1 this is #inputs read + #NOT <= k + 1.
  - (b) If no NOT gate comes after i, every pair f(p) = 1, f(q) = 0 is up-separated by a node of R_i. The rest
    of the circuit is a monotone function of R_i.
  - (c) In mode c, every such pair is separated, in either direction, by a node of R_i.
  - Encoding: one auxiliary "read after i" variable per (node, cut), a sequential counter per cut, and
    "w -> in R_i and separates" auxiliaries per (gate, cut, pair).
  - (a) to (c) together are the clausal form of the DFS's component bound and of its monotone/functional cover
    test, with the slack allocation left to the solver.

Ablation on E1 at k = 9 (5x5 1ecd567, UNSAT), solve seconds, MEASURED (logs/abl_e1k9.txt). Run-to-run noise
is about ±15 % (SB 47 and SB 63 are the same msv formula: 3.4 s against 4.0 s).

| SB | msv CaDiCaL | msv Kissat | ssv CaDiCaL | ssv Kissat |
|---|---|---|---|---|
| 63 (all) | 3.96 | 4.32 | 14.1 | 11.8 |
| 61 (no distinct) | 2.62 | 2.60 | 15.3 | 11.4 |
| 62 (no all-used) | 3.60 | 5.22 | 16.9 | 14.8 |
| 59 (no order) | 5.76 | 6.15 | 24.1 | 27.5 |
| 55 (no automorphisms; E1 has 16) | 11.3 | 11.0 | 47.8 | 48.4 |

The msv encoding is 3x to 4x faster than ssv. The cut constraints (SB 32) give the largest single gain: E1 at k = 8,
msv, CaDiCaL takes 12.1 s without them (SB 31) and 0.45 s with them (27x; logs/e1_msv_31.txt / e1_msv_63.txt).
For comparison, the parallel run on a 24-thread PC reported about one hour at k = 9 on the E benchmarks.
satx needs 1.1 to 2.9 s there (E1 2.93 s, E2 2.35 s, E3 1.12 s), so the cut constraints are worth about three
orders of magnitude over plain chain encodings. They are still far from the DFS.

## 3. Benchmarks (fast/bench.txt), 1 and 2 cores

exact_r4m was rerun here (logs/dfs1, logs/dfs2; same binary as the round-4 notes). satx: msv, SB = 63, CaDiCaL
1.9.5, levels from kstart as in bench.txt, 600 s cap per benchmark (logs/sat1). All MEASURED, 1 run each.

| id | exact_r4m 1 thr | exact_r4m 2 thr | satx 1 core (total) | satx: hardest level | DFS same level | SAT / DFS |
|---|---|---|---|---|---|---|
| E1 5x5 c, k <= 10 UNSAT | 0.44 s | 0.21 s | 84.2 s | k=10 80.5 s | 0.44 s | 183x |
| E2 5x5 c, k <= 10 UNSAT | 0.50 s | 0.24 s | 37.4 s | k=10 34.0 s | 0.40 s | 85x |
| E3 5x6 c, k <= 11 UNSAT | 2.39 s | 1.15 s | 460.8 s | k=11 443 s | 2.11 s | 210x |
| E4 6x6 c, k = 11 UNSAT | 0.67 s | 0.38 s | 110.2 s | k=11 104.9 s | 0.53 s | 198x |
| E5 6x6 c, k = 12 UNSAT | 29.7 s | 16.4 s | > 600 s (unfinished) | k=12 > 600 s | 29.7 s | > 20x (ESTIMATED >= 1000x from the E4 gap and the about 25x per-gate growth) |
| T1 c = 10 | 4.38 s | 3.40 s | 79.7 s | k=10 SAT 65.2 s | 3.79 s | 17x |
| T2 c = 10 | 4.04 s | 2.22 s | 124.9 s | k=10 SAT 114.8 s | 3.60 s | 32x |
| T3 c = 11 | 7.95 s | 4.43 s | 596.0 s | k=10 UNSAT 501 s | 3.58 s | 140x (find level k=11: 80.5 s vs 4.35 s, 18.5x) |
| T4 m = 12 | 5.35 s | 2.31 s | 61.3 s | k=11 UNSAT 42.8 s | 0.13 s | 330x (find: 16.4 s vs 4.44 s, 3.7x) |
| T5 m = 12 | 3.26 s | 1.40 s | > 600 s | k=11 UNSAT 66.0 s; k=12 unfinished | 0.20 s | 330x on k=11 |

2 cores for SAT (MEASURED pieces):
- Kissat 4.0.4 instead of CaDiCaL: E1 79.3 s, E2 41.0 s, E4 108.7 s (logs/satk). A 2-solver portfolio is
  therefore at most 1.07x.
- Cube split on the types of the first and the output gate (cube.py, E4, 9 cubes): the three cubes with an
  OR first gate each take 104 to 118 s, as long as the whole problem. The sum is 345 s and the 2-core schedule
  214 s, against 105 s uncubed.

The exact_r4m 2-thread speed-up is 1.3x to 2.3x on this loaded machine.

IPASIR-UP prototype (upx.py, 1 core, logs/up_e1_dec0.txt and logs/up1). Times are solve seconds for the top
level; the satx column repeats the hardest-level time from the table above:

| level | upx | satx | conflicts / DFS nodes |
|---|---|---|---|
| E1 k=9 | 4.0 s | 2.9 s | 38,288 / 938 = 41x |
| E1 k=10 | 106.3 s | 80.5 s | 561,905 / 25,074 = 22x |
| E2 k=10 | 46.0 s | 34.0 s | 273,035 / 27,021 = 10x |
| E3 k=10 | 67.1 s | 15.3 s | |
| E4 k=11 | 216.4 s | 104.9 s | 637,915 / 33,862 = 19x |

- With free CDCL branching, a whole gate prefix is rarely decided before a table-level conflict, so the
  propagator fires seldom (E1 k=10: 370 prunes in 118,265 checks).
- With DFS-order decisions (DEC=1) it was much slower: E1 k=9 did not finish in 150 s.
- Each conflict costs about 140 µs, against about 20 µs per DFS node. Even the conflict count alone is 10x to 41x
  the DFS's node count. A C++ propagator would remove the Python cost, not the conflict count.

Hybrid DFS + SAT: SAT never wins a level. The best SAT ratio is on find levels (T4 k=12: 3.7x slower), so no
"DFS for refutation, SAT for the last level" split helps. **Hybrid DFS + mdp for mode m is the useful one
(section 4).**

## 4. mdp: exact monotone size by a "trees + defects" DP (new; mode m only)

**Identity.** Cut a minimal fan-in-2 AND/OR circuit at its shared gates (fan-out >= 2). The pieces are trees.
Their leaf slots are input occurrences and copies of shared gates. Then

    #gates = (#slots over all trees) - (#trees),   k + 1 = I + E,

where I is the number of inputs read and E = sum of (fan-out - 1) over inputs and gates. Twin-free grids have
I >= r + q - 2, so at a refutation level the circuit has only D = k + 1 - I <= 3 "defects": input duplicates
or shared gates.

**Algorithm.**
- At level k, enumerate skeletons:
  - D from 0 to k + 1 - I_min;
  - a multiset of duplicated inputs;
  - an ordered list (composition) of shared-gate fan-outs.
- Shared gates are taken in topological order. The tree of w_j is a subset DP over the slots still free (input
  slots and copies of w_i, i < j). Its table is any entry of that DP with >= 2 slots.
- The main tree is a subset DP over the slots left. A level fails when no skeleton yields f within the slot
  budget. Unused slots are allowed; they make the counted cost an overestimate.

**Filter (soundness; generalises the DFS's RO interval filter).**
- In a shared tree, call an input variable outside a subformula g over slot set S if it has a slot not in S. All
  paths from inside inputs to the output pass through g, so f = F(g, outside inputs) with F monotone.
- Hence every pair f(p) = 1, f(q) = 0 that no outside input up-separates must be up-separated by g, so g lies in
  an interval [need_in(S), not need_out(S)].
- In the main tree the cut {g} + (main-tree slots outside S) is exact, so those slots' tables (including
  shared-gate copies) are the separators.
- Entries outside the interval are dropped. The 0-defect DP on E5's grid keeps only 27 entries (rodp.py).

**Symmetry.** In the greedy topological order by table value, consecutive independent shared gates have
increasing tables (same argument as the DFS normal form).

**Completeness.**
- Every minimal circuit has a skeleton with D <= k + 1 - I_min. I_min comes from the monotone unread-input rule
  of the r12 notes.
- Its trees are binary AND/OR trees over their slot sets, which the subset DP enumerates in full.
- All its subformulas pass the filters, which are necessary conditions.

Correctness (CHECKED):
- m equals exact_r4m on all 504 3x3 grids, on the 178 exact 4x4 grids, and on the 13 n = 4 threshold classes.
- This holds for the Python versions v1, v2 and v3 and for the Rust port (logs/corr3_mdp*.txt,
  corr4_mdp*.txt, corr3_mdprs.txt, corr4ex_mdprs.txt).
- Every found circuit is rebuilt from back pointers and evaluated on all cells.

Speed, Rust port vs exact_r4m, 1 core each, run one after the other (logs/mrs), MEASURED:

| instance | levels | mdprs | exact_r4m | factor |
|---|---|---|---|---|
| T4 threshold 0,3,4,2,1, m = 12 | 1..12 (find at 12) | 0.68 s | 6.60 s | 9.8x |
| T5 threshold 3,2,1,4,0, m = 12 | 1..12 (find at 12) | 1.50 s | 2.98 s | 2.0x |
| 5x5 threshold 1,0,3,2,4 (r12 table: m >= 13) | 11, 12 UNSAT | 2.55 s | 4.43 s | 1.7x |
| 5x5 threshold 1,2,0,4,3 | 11, 12 UNSAT | 1.12 s | 1.82 s | 1.6x |
| 6x6 eae7d5343, mode m | 13, 14 UNSAT | 3.42 s | 17.85 s | 5.2x |
| 6x6 eae7d5343, mode m | 15 UNSAT | 190.9 s | 683.8 s (31.2M nodes) | 3.6x |

Second round, run alone one after the other, 1 and 2 threads. The 2-thread mdprs splits skeletons over
threads (THREADS=2, dynamic job index, a found circuit stops all threads). All MEASURED (logs/mrs/*_t1, *_t2):

| instance | mdprs 1 thr | exact_r4m 1 thr | factor | mdprs 2 thr | exact_r4m 2 thr | factor |
|---|---|---|---|---|---|---|
| T4 (m = 12, levels 1..12) | 0.57 s | 5.59 s | 9.7x | 0.30 s | 2.12 s | 7.1x |
| T5 (m = 12, levels 1..12) | 1.32 s | 2.73 s | 2.1x | 0.78 s | 1.38 s | 1.8x |
| 1,0,3,2,4, k = 11, 12 UNSAT | 2.54 s | 4.48 s | 1.8x | 1.21 s | 2.26 s | 1.9x |
| 1,2,0,4,3, k = 11, 12 UNSAT | 0.94 s | 1.85 s | 2.0x | 0.61 s | 1.05 s | 1.7x |
| 6x6 eae7d5343 m, k = 13, 14 UNSAT | 3.30 s | 16.54 s | 5.0x | 1.80 s | 8.40 s | 4.7x |

mdprs with 2 threads gives the same values as with 1 thread on all 504 3x3 grids, the 178 exact 4x4 grids and
the 13 n = 4 threshold classes (CHECKED).

Growth per level on the 6x6 grid:
- mdp: 0.086 s -> 3.33 s -> 190.9 s (x39, x57).
- DFS: 0.41 s -> 15.65 s -> 683.8 s (x38, x44).

So mdp grows slightly faster per level than the DFS (x57 against x44 at the last step): the factor is
1.6x to 10x, not a change of complexity class.

The Python version is 15x to 40x slower than the Rust port.
Most of the time goes to skeletons with 2 to 3 shared gates, or a duplicate plus shared gates: 50,000 to
6,000,000 small DP runs per level.

### Step 2 (round 3): reuse of sub-results across skeletons

**What was built** (mdprs/src/main.rs; `OLDSKEL=1` restores the old walk):
- **Trie walk.** A job is (duplicate multiset, first fan-out, or "no shared gate"). Below it, the shared-gate
  fan-out lists are walked as a trie. The DP for shared tree j is built once per prefix, for all skeletons that
  extend that prefix; before, it was built once per skeleton. Its slot budget is the loosest of all those
  skeletons, k + 1 + j - used.
- **Cover pretest** at every trie node: the up-masks of the free slots must cover every pair. Any later slot is a
  monotone function of them. `NOCOV=1` disables it.

**Result (MEASURED): no measurable gain.**
- 1,0,3,2,4 at k <= 12: 2.4 to 2.9 s with the trie, 2.4 to 2.7 s with the old walk.
- 6x6 at k = 13, 14: 2.9 s against 3.4 s, which is inside the noise.
- The cover pretest cuts 40 to 70 % of the trie nodes, but those nodes' main DPs were cheap anyway: NOCOV=1
  makes no difference.
- The reason, from timers added to the code: the main-tree DP takes 96 % of the time (1,0,3,2,4 at k = 12:
  3.15 s of 3.28 s), and the shared-tree DPs take only 3 %. Each main DP is unique to its skeleton and its
  shared tables, because the main filter depends on every main slot. So there is nothing left to share.

**What helped: constant factors** (the same changes as in cdprs, section 8), 1.2x to 1.5x:
- the Fx hasher instead of SipHash (SipHash was 30 % of all instructions);
- pair masks limited to the words in use (W = 8 words is the 6x6 maximum; 5x5 needs 3);
- no list clones in the join.

**Correctness of the final binary (CHECKED).** m equals exact_r4m on all 504 3x3 grids, the 178 exact 4x4 grids
and the 13 threshold classes, with THREADS = 1 and 2 (logs/corr3_mdprs_f_t1.txt and _t2, corr4ex_mdprs_f_*,
thr4_mdprs_f_*). The old walk (OLDSKEL=1) also agrees on the 178 4x4 grids.

Round-3 timings, exact_r4m and mdprs back to back, minimum of 2 runs (logs/final, logs/final2), MEASURED. The
k = 15 row is one run of each (logs/heavy):
- mdprs ran alone;
- exact_r4m ran next to a 1-thread cdprs job and, for 10 of its 13 minutes, next to a polling loop of mine that
  took a third core.

So the round-2 figure for exact_r4m, 683.8 s, gives the conservative factor, 4.6x.

| instance | mdprs 1 thr | exact_r4m 1 thr | factor | mdprs 2 thr | exact_r4m 2 thr | factor |
|---|---|---|---|---|---|---|
| T4 (m = 12, levels 1..12) | 0.35 s | 5.36 s | 15.4x | 0.20 s | 2.15 s | 10.6x |
| T5 (m = 12, levels 1..12) | 0.89 s | 2.92 s | 3.3x | 0.55 s | 1.52 s | 2.8x |
| 1,0,3,2,4, k = 11, 12 UNSAT | 1.97 s | 3.96 s | 2.0x | 0.85 s | 2.33 s | 2.7x |
| 1,2,0,4,3, k = 11, 12 UNSAT | 0.90 s | 1.69 s | 1.9x | 0.49 s | 0.92 s | 1.9x |
| 6x6 eae7d5343 m, k = 13, 14 UNSAT | 2.49 s | 16.75 s | 6.7x | 1.19 s | 8.01 s | 6.7x |
| 6x6 eae7d5343 m, k = 15 UNSAT | 148.0 s | 757.9 s (683.8 s in round 2) | 5.1x (4.6x) | | | |

## 5. What did not work for mode c (NOT counted)

dpx.py applies the same DP with NOT gates and duplicated inputs, without shared gates. Without orientation
information the filter weakens: pairs need only be separated in either direction, and outside inputs separate in
either direction.

E1 at k = 9 then needs 67 DP runs with 513,416 entries and 135 s, just for the no-shared-gate subfamily, against
0.02 s for the whole DFS level (MEASURED). The monotone filter is what keeps the DP small. A c version needs:
- polarity-tracked DP states (each subtree's parity of NOTs above it);
- the up-interval for the pairs that only positive outside leaves fail to cover.

Section 7 gave the design after round 2. Round 3 built it as cdprs (section 8).

## 6. Literature (details in literature.md)

- The large published gains are all on FINDING optima for 4 to 6 input functions:
  - symmetry breaking up to 72x, topology families up to 12x, and parallel topologies up to 68x (Haaswijk et al.,
    TCAD 2020);
  - BESWAC 1.8x.
- For refutations, the literature reports that SAT stalls around k = 9 to 10 even for 4-input AIGs (Cirbo,
  Simplifier, Krinkin 2026). Our measurements agree.
- IPASIR-UP / SAT Modulo Symmetries gains are measured against static symmetry breaking. Our DFS already
  generates each circuit once.
- Footprints (Knuth) need a table over all 2^(r*q) functions: possible for 5x5, impossible for 6x6.

## 7. Next steps after round 2 (kept for the record; items 2 and 3 were done in round 3, see sections 4 and 8)

1. **Use mdprs for mode m now (hybrid).** Wherever exact m is needed (gmr levels, the r12 threshold tables with
   open "m = 13..?" entries), call mdprs instead of the DFS: 1.6x to 10x on 1 core so far, more at k = 14, 3.6x at k = 15.
   - It has no parallel version yet. Skeletons are independent, so a job split is easy.
2. **Make mdp faster.**
   - Memoise sub-DPs over input-only subsets across skeletons. Only subsets containing shared copies change.
   - Prune shared-gate candidates by the main tree's leaf filter before running the main DP.
   - Order skeletons so that cheap ones run first (found levels).
   - ESTIMATED 2x to 5x more.
3. **A polarity-aware mdp for mode c (the E benchmarks).** Design (not built; about a day of work in Rust):
   - **Identity.** k = sum of slots - #trees + n, so k + 1 = I + E + n. Defects are input duplicates, shared
     nodes (including shared NOT gates; a shared tree may then have 1 slot if it holds a NOT) and NOT gates;
     D = k + 1 - I_min(c), where unread inputs need identical rows, without the containment condition.
   - **Main tree.** DP state (S, d = #NOT inside, pi = parity of the NOTs above, guessed and checked: AND/OR
     children keep pi, a NOT child flips it, the root has pi = 0).
   - **Filter for g over S.** Pairs not separated, in either direction, by any main slot outside S must be
     up-separated by g if pi = 0 and down-separated if pi = 1. This is still an interval, so the DP stays small.
     - Sound: with all outside slots equal at p and q, f = F(g, z) and F is monotone or antimonotone in g.
     - When d equals the main tree's NOT count (enumerate it per skeleton), every outside slot is positive, and
       the monotone up-filter applies.
   - **Shared trees.** Guess the parity class of each shared gate's copies: all even, all odd, or mixed.
     - Even or odd gives directional (interval) filters inside its tree. Mixed gives the either-way filter, which
       is not an interval.
     - Copies used inside other shared trees force the mixed class.
   - **Risk.** The mixed class has thousands of candidates (dpx.py: 4,344 for E1 at k = 9). Two such shared gates
     would need millions of main DPs. A stronger necessary test on a candidate before the main DP is needed, for
     example the cut test with the candidate's own table.
4. Drop SAT for refutations in this project. satx (msv + SB 63) is a correct, independent cross-check for small
   grids (3x3 and 4x4 in seconds), not a speed path.

## 8. cdprs: the polarity-aware trees + defects DP for c (round 3)

Source: cdprs/src/main.rs (Rust, about 1,150 lines). Usage is in section 1.
- Level k asks whether a circuit with at most k gates exists (fan-in-2 AND/OR, NOT counted). Levels run from
  1 up, and c is the first level that finds one.
- Every circuit found is rebuilt from back pointers. Its gate count is checked against k, and it is evaluated on
  all cells (assertions in `solve`).

### Design as built

**Decomposition.**
- Cut a minimal circuit at its shared nodes: inputs, AND/OR gates and NOT gates with fan-out >= 2. The pieces
  are trees of fan-out-1 gates. Then #gates = #slots - #trees + #NOT, so k + 1 = I + E + n.
- Defect budget: D = k + 1 - I_min(c).
  - I_min(c): a set of 2 or more unread inputs needs identical rows (or columns), and a single input may always
    be unread.
  - Twin-free grids have I_min = r + q - 2, so E5 (k = 12) has D = 3.
- A skeleton is three things, with u + e + nb = d <= D and nb exact:
  - a multiset of duplicated inputs (u extra reads);
  - an ordered fan-out list of shared gates (e extra reads);
  - a NOT count nb.
- Per skeleton:
  - the shared trees are subset DPs over the free slots, in topological order;
  - each shared table becomes fan-out + 1 copy slots;
  - a main-tree DP is run once, for the exact remaining NOT count.

**Polarity.**
- DP keys are (S, d, pi): the slot set, the number of NOTs inside, and the parity of the NOTs between the subtree
  and its tree root (guessed and checked: AND/OR keep pi, NOT flips it, and the root needs pi = 0).
- A shared gate has a class:
  - 0: every path to the output passes an even number of NOTs;
  - 1: every path is odd;
  - 2: unknown or mixed.
- A copy at parity pi inside a tree of class s requires pi ^ s = class.

**Filters (all are necessary conditions).**
1. *Exact cut.*
   - In the main tree, f = F(g, main slots outside S).
   - In a shared tree, f = F(g, input variables with a slot outside S).
   - A pair f(p) = 1, f(q) = 0 on which every outside member agrees must be separated by g:
     - upward when the orientation class ^ pi is 0 (F is monotone in g);
     - downward when it is 1;
     - in either direction for class 2 (this test is not an interval).
2. *Refinement for NOT-free remainders.* Suppose every NOT of the main tree lies inside S (for a shared tree:
   every NOT of the circuit). Then pi = 0 and F is monotone in all its arguments. So every pair not UP-separated
   by the outside members must be up-separated by g. This is the monotone mdp filter, and it is much stronger
   than the either-way test.
3. *Unate-cover pretest before a main DP.*
   - Push the main tree's NOTs down to its leaves (De Morgan). The tree stays read-once, so f must be a
     monotone function of signed main slots.
   - Hence some sign assignment must cover every pair; all signs are + when the main tree has no NOT.
   - The test is a small branching search with a step cap (on a timeout it does not prune).
4. *Separation at every skeleton step.* The free slots must separate all pairs.
5. *Symmetry.*
   - Consecutive independent shared gates have increasing tables (the DFS normal form).
   - Grid automorphisms: the duplicate multiset must be lexicographically minimal in its orbit, and the first
     shared table must be <= its image under the multiset's stabiliser.
   - E1 has 15 non-trivial automorphisms; E4 and E5 have none.

### The candidate explosion: measured, then tamed

The first working version guessed classes 0, 1 and 2 for every shared gate. It had the exact-cut filter only
(MEASURED, 1 thread):
- **E1, k = 9:** 2.03 s and 51,897 DP runs, against 0.02 s for the DFS's whole level. Shared candidates:
  81,762 (class 0), 81,714 (class 1), 169,816 (class 2).
- **E1, k = 10:** 6.5 to 7.8 s and 3.8 M table entries.
- **E4, k = 11:** 12.7 to 16.5 s.

So the explosion was real, and it came from shared gates under mixed or unknown polarity. These steps tamed it,
each measured on the same levels (logs/cdp and logs/final; a range means repeated runs):

| version | E1 k = 10 | E4 k = 11 | E5 k = 12 | E5 DP runs | E5 shared candidates (cl. 0 / 1 / 2) |
|---|---|---|---|---|---|
| v0: classes 0/1/2, exact-cut filter only | 6.5-7.8 s | 12.7-16.5 s | not run | | |
| v1: + refinement 2 and the class rules (class 1 needs a NOT left; class-2 trees accept only class-2 copies) | 1.0-1.3 s | 0.26-0.36 s | 51.8 s | 206,701 | 378,447 / 285,290 / 707,704 |
| v2: one "unknown" class 2 instead of guessing 0/1/2 | 0.76 s | 0.25 s | 31.2 s | 83,906 | 0 / 0 / 671,121 |
| v3: + automorphisms, + unate pretest, + one main DP per exact main NOT count | 0.52 s | 0.24 s | 24.4 s | 22,182 | 0 / 0 / 671,121 |
| v4: + constant factors (Fx hasher, mask words in use, filter test specialised per key, indexed disjoint join, buffer reuse) | 0.30-0.38 s | 0.17-0.20 s | 12.5-13.3 s | 22,182 | 0 / 0 / 671,121 |
| v5 (final): + one-NOT main trees split into NOT(g) plus a NOT-free context (below) | 0.25 s | 0.11-0.13 s | 9.3-9.9 s | 26,155 | 0 / 0 / 671,121 |

Notes on the table:
- **v2 is faster although class 2 accepts more tables per tree.** It replaces three separate enumerations, and
  with the refinement in place the directional classes pruned little extra.
- **Reuse across skeletons gave nothing in cdprs either.** The entries of the first shared tree over input-only
  subsets were reused for the later shared trees: 32.2 s against 31.2 s without (E5, v2). It is kept, and
  NOREUSE switches it off.
- **The one-NOT split (v5).** A main tree with exactly one NOT is NOT(g) inside a NOT-free context C.
  1. One NOT-free DP at parity 1 lists the candidates g. Then an exact test at g's own slot set S1: every main
     slot outside S1 is positive in C, so the pairs not UP-separated by them must be DOWN-separated by g.
  2. For each surviving g, a NOT-free main DP runs over (main slots minus S1) plus one extra leaf with the table
     of NOT g. This DP uses the strong monotone filter.
  - In v4 such a main tree cost about 4.8 ms. Now it costs one cheap DP plus about 3 g's. On E5: 3,973 g's for
    1,237 main trees, and the time with a NOT in the main tree drops from 5.9 s to 2.8 s.
  - The split is exact: every one-NOT main tree has this form, and the slot budget is the same.
  - NOHOLE=1 switches it off. A found circuit is rebuilt through the NOT entry, like a shared gate.
- **Where E5 (k = 12) spends its 9.3 s in v5**, from the timers printed on the LEVEL line:
  - Main DPs: 6.4 s over 21,358 main trees.
    - Trees with NOTs take 2.8 s.
    - A NOT-free main DP costs about 0.2 ms.
    - The unate pretest skipped 61,724 main DPs.
  - Shared-tree DPs: 2.5 s.
  - The candidate loop takes the rest.
  - The mixed-class candidates are not gone. The skeleton with two fan-out-2 shared gates and one NOT alone
    yields 604,724 of the 671,121.

### Benchmarks against exact_r4m (MEASURED)

exact_r4m and cdprs (v5) ran back to back on each benchmark at 1 and 2 threads; the table gives the minimum of 2
passes (bench_final.sh; logs/final3, logs/final4). The exception is T3, which had 1 pass (logs/final4). cdprs with
2 threads spreads skeleton jobs over threads, and a found circuit stops all of them. v4 measured 1.3x to 4.2x on
E1-E5 (logs/final, logs/final2).

| id | levels | exact_r4m 1 thr | cdprs 1 thr | factor | exact_r4m 2 thr | cdprs 2 thr | factor |
|---|---|---|---|---|---|---|---|
| E1 5x5 | 0..10 UNSAT | 0.36 s | 0.25 s | 1.5x | 0.19 s | 0.11 s | 1.7x |
| E2 5x5 | 0..10 UNSAT | 0.42 s | 0.14 s | 2.9x | 0.22 s | 0.12 s | 1.8x |
| E3 5x6 | 0..11 UNSAT | 1.97 s | 0.74 s | 2.7x | 0.98 s | 0.43 s | 2.3x |
| E4 6x6 | 11 UNSAT | 0.55 s | 0.13 s | 4.1x | 0.31 s | 0.06 s | 4.9x |
| E5 6x6 | 12 UNSAT | 29.16 s | 9.31 s | 3.1x | 14.50 s | 4.81 s | 3.0x |
| T1 c = 10 | 1..10 | 4.42 s | 0.54 s | 8.2x | 3.27 s | 0.93 s | 3.5x |
| T2 c = 10 | 1..10 | 4.03 s | 0.24 s | 17x | 2.04 s | 0.15 s | 14x |
| T3 c = 11 | 1..11 | 8.36 s | 73.85 s | 0.11x | 3.79 s | 44.34 s | 0.09x |

The noise of ±20 to 30 % moves the small cases. E2 at 1 thread was 0.14 s and 0.20 s for cdprs, and 0.42 s and
0.45 s for exact_r4m.

**Growth with k (MEASURED, logs/heavy).**
- On the E4/E5 grid at k = 13, exact_r4m and cdprs v5 ran at the same time, 1 thread each, with nothing else
  running.
  - exact_r4m refutes the level in 1,441 s (48.6 M nodes; so c >= 14 for this grid).
  - cdprs did not finish within its 1,800 s cap.
  - An earlier v4 run, which shared the machine with the k = 15 exact_r4m run, was also cut off, at 1,200 s.
- So the factor goes 4.1x (k = 11), 3.1x (k = 12), below 0.8x (k = 13).
- The cause is the defect budget. D grows from 3 to 4 at k = 13. With D = 4 the skeleton families with three
  shared gates, or two shared gates and two NOTs, open up. These are exactly the families whose candidate
  counts exploded on T3 (41.5 M candidates).
- **For c, cdprs is a constant-factor tool for levels with D <= 3. It does not scale past them.**

**The find-level problem (T3).**
- At k = 11 (SAT), cdprs takes 71 s, against 8.4 s for the whole DFS: 41.5 M shared candidates, 88 M DP
  entries, 55 s in shared-tree DPs.
- The circuit found has the maximal defect count: no duplicate input, three fan-out-2 shared gates and one NOT,
  so d = 4 = D. Skeletons run cheapest first, so it is found in the last and most expensive family.
- T1 and T2 find their circuits in cheap families, hence their large factors. At a find level the order of
  skeletons decides everything, and no cheap order is known in advance.
- **Hybrid for find levels:** cdprs refutes levels up to c - 1, then the DFS searches level c with kstart = c.
  On T3, MEASURED with v4 (logs/hyb):

  | threads | cdprs, levels <= 10 | DFS, level 11 | hybrid total | DFS alone |
  |---|---|---|---|---|
  | 1 | 3.25 s | 4.63 s | 7.9 s | 7.0 to 8.6 s |
  | 2 | 1.78 s | 1.78 s | 3.6 s | 3.7 to 4.6 s |

  It breaks even.

### Correctness (CHECKED, final binary v5, THREADS = 1 and 2)

- **All 504 3x3 grids:** c equals exact_r4m (logs/corr3_cdprs_h_t1.txt and _t2).
- **All 178 exact 4x4 grids:** equal (logs/corr4ex_cdprs_h_t1.txt and _t2, 120 s cap per grid, no timeout).
  - The slowest grid is cc31: 39 s on 1 thread. It is not twin-free, so its defect budget is large.
  - The whole table takes 106 s on 1 thread and 60 s on 2.
- **All 13 n = 4 threshold classes:** equal (logs/thr4_cdprs_h_t1.txt and _t2).
- **v4 (without the one-NOT split) also agrees** on all three sets at 1 and 2 threads (logs/*_cdprs_f_*).
- **Benchmarks:** the refuted levels match exact_r4m's lower bounds (E1 and E2 c >= 11, E3 c >= 12, E4 and E5
  levels 11 and 12 refuted). T1, T2 and T3 give the same c (10, 10, 11).
- Every circuit found was checked on all cells. No assertion fired in any run.

### Why this is at most 5x and not 100x

- The DP replaces the DFS's search over gate sequences with a search over skeletons and slot subsets. The
  filters are the same kind of information bound the DFS uses: exact cuts and separation intervals.
- In mode m on the 6x6 grid, the per-level growth is similar to the DFS's (section 4: x57 against x44 per
  level).
- For c, the E4 to E5 step costs x70 for cdprs (0.13 s to 9.3 s) and x40 to x53 for the DFS (0.55 to 0.71 s,
  to 29.2 s). So the factor shrinks as k grows. k = 13 confirms it (above).
- The two remaining costs grow with D, which grows by 1 per level:
  - main DPs with NOTs (an O(3^slots) subset join with 2 to 4 times more keys than the monotone DP);
  - mixed-polarity shared candidates (hundreds of thousands per skeleton with two shared gates).
- A 100x gain would need a test that kills a skeleton before its subset DPs run. The unate cover is the only
  cheap one I found that prunes (61,724 main DPs skipped on E5). The obvious stronger candidate is a
  read-once-realisability test on the signed slot functions. That problem is hard in general for partial
  functions, and I did not try it.

## 9. Next steps (after round 3)

1. **Use the engines where they win.**
   - mdprs for every exact m: 1.9x to 15x, and still 4.6x to 5.1x at k = 15.
   - cdprs for the refutation levels of c only while D <= 3: 1.5x to 4.9x on E1-E5. At k = 13 on 6x6 (D = 4) it
     is slower than the DFS, so the DFS stays the tool there.
   - The DFS for the level where c is found. The hybrid is neutral to slightly positive.
2. **Main DPs.**
   - The one-NOT split is done (v5): 1.4x on E5.
   - The same split for two NOTs is not built: nested NOT(..NOT(g)..) or two disjoint holes.
   - NOT-free main DPs are now the larger part: 21,358 runs at about 0.2 ms on E5. They are unique per skeleton
     and per shared table, so they can only get cheaper per run, not be shared.
3. **Mixed-class candidates.**
   - Split the NOT budget per tree instead of per skeleton, so that more trees can use the up-filter (refinement 2).
   - A candidate is already tested by the separation check of the next step. The unate cover is NOT a valid test
     between steps, because later shared gates read the free slots more than once.
4. **Find levels.** Order skeletons by an estimate of their cost (candidates of the first shared tree times the
   fan-out family), or run the DFS for the last level (item 1).

No job is left running (checked with ps at the end).
