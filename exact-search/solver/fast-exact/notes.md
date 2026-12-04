# Faster exact circuit solver for the six3 pipeline

Directory: <workdir>/fast/
Date: 4 Dec 2026, round 1 06:04 to 07:28 UTC, round 2 07:28 to 08:50 UTC, round 3 08:37 to 09:30 UTC, round 4 09:25 to 10:45 UTC, round 5 12:48 to 14:45 UTC, round 6 14:41 to 16:30 UTC (both in fast5/). Machine: 4 cores, Intel Xeon 2.1 GHz.
Goal: 100x on the exact solver pipeline (20 cores on the 24-thread PC allowed). Hot code stays in Rust.

Labels: MEASURED (timed here), CHECKED (compared against independent values), ESTIMATED (extrapolated).

# Round 6 (4 Dec 2026, 14:41 to 16:30 UTC): cheaper RO tests, slack-1 fan-out test, parallel defaults

Directory: <workdir>/fast5/ (r6/ holds the round-6 files).
Code: package/rust/exact/src/main.rs (= bin/main_r6t.rs, binary bin/exact_r6t). At most 2 cores were used. The machine
was shared with other jobs (load 3.5 to 4.7 on 4 cores), so all old/new comparisons below were run in this round, under
the same load, and instruction counts (callgrind Ir) are given next to the times.

New switches (`NAME=0` turns one off, `NAME=1` on):
- **RNS** (on): exact singleton precheck in RON (R6.2).
- **ROF** (on): the RO family runs before the information check (R6.3).
- **NBX** (on): nb_case tries only nodes that cover the first pair (R6.3).
- **IV** (off): RO intervals from per-pair separator masks; fewer instructions, but slower in wall time (R6.1).
- **FO** (off): exact test of the slack-1 states with um(L) empty (outside read or fan-out); prunes every such state,
  but costs more than it saves (R6.4). FOMIN = smallest component count where FO is applied (default 0).
- **JOBS_PER_THREAD** default 16 -> 4 (the 24-thread PC measurements, R6.5).
- Unconditional (no switch): DP loop changes in RO and RON (R6.1).

### R6.0 Short answer

- **E5 (eae7d5343 k = 12), 1 thread: round 5 15.7 s -> round 6 12.2 s (1.28x; both measured now, same load).
  2 threads: 7.98 s -> 6.36 s (1.26x).** Cumulative vs the original 586 s: **48x on one core, 92x on 2 threads**
  (round 5: 33x / 75x; round 5's 17.9 s was measured under heavier load, today it ran in 15.3 to 16.1 s).
- k = 13 on eae7d5343, 2 threads: 463.2 s -> **393.2 s** (1.18x), same 8,279,664 nodes.
- Nodes unchanged on every benchmark (no new prune is on by default), answers unchanged.
- Instructions (callgrind): E4 2.65G -> 2.17G (1.22x), E3 12.65G -> 9.87G (1.28x) (R6.6).
- Did not reach the goal "time per node back to round-4 levels": E5 now spends 35 % in the F11 operand checks
  (gx_code, coverk, nb_case), 16 % in the unate cover of the information check, and about 35 % in the RO family.
- Item 2 (closing more slack cases): an exact slack-1 test (FO) works (it refutes 100 % of the states it is applied
  to, E5 nodes -9 %), but one DP per candidate event costs more than the subtrees it removes; the slack-2 cases need
  one DP per pair of events and were not built. Details and an oracle measurement of the possible gain in R6.4.
- Parallel: JOBS_PER_THREAD 16 -> 4. The T1/T3 multi-thread regression is the job granularity: time to the first
  solution depends on job order by luck (R6.5).

### R6.1 Per-DP cost of the RO tests (item 1)

Profile at the start (E4, callgrind, round-5 binary): the RO family was 52 % of all instructions; per DP call about
45,000 instructions with only about 3.5 DP entries beyond the leaves. The time went into (a) building the pair blocks
of the leaves and the 2^(m/2) subset tables, (b) about 100 interval evaluations per call (one per disjoint pair of
entries, about 200 instructions each), (c) the pair loops of the DP itself.

Changes (all exact: the DP decisions, entries and tables are identical, checked by counting entries, tables, pairs and
nodes on E3/E4 with each change on and off):
- Loops (unconditional): a (k1, k2) split is skipped when level k2 is empty; the pair test "disjoint and the lowest
  leaf in the first part" is one AND (`s2 & (s1 | (low(s1) - 1)) == 0`); the RO pool is laid out ta | na | no | to, so
  the two child ranges of a pair are one slice each; RON keeps its pool/entry/key vectors in S (it allocated three
  vectors per call) and evaluates the up- or fun-interval of a pair only if a table of that kind can be formed.
- **IV** (switch, off): interval(S) from per-pair separator masks. For leaf tables t_i the leaves separating the pair
  (p, q) are prof(p) & !prof(q) (up) or prof(p) ^ prof(q) (fun), prof(c) = mask of the leaves that are 1 on cell c; the
  pairs are grouped by this mask (generation-stamped table, nothing cleared between calls) and interval(S) = OR of the
  cell sets of the masks contained in S (submask walk or scan), memoized per S. A pair separated by no leaf at all
  refutes at once (RO: up; RON: fun). Instructions: E4 -21 %, E3 -15 % vs the RF blocks. Wall time: **slower**
  (E5 13.2 s vs 14.2 s over 4 paired runs, E3/E4 +5 %): the stamped tables are scattered memory and the submask
  walk branches on data, while RF is branch-free SWAR on a few words. Kept as a switch, off.

### R6.2 RNS: exact prefilter for RON (item 1, "cheap prefilter")

A leaf that has no entry of its own in the DP cannot be in any formula. In RON a leaf i gets an entry iff it passes
the NOT-free filter: the pairs that only i fun-separates (and no other leaf) must all be up-separated by i or all
down-separated by i (f is monotone or antitone in every NOT-free subformula). With c1 / c2 = pairs fun-separated by at
least one / two leaves (6-word bitsets), only(i) = fun(i) & !c2, and the test is
`only(i) & !up(i) == 0 || only(i) & !dn(i) == 0`; also c1 must be all pairs. If a mandatory leaf fails, RON returns
false without the DP. E4: 4,664 of 9,957 RON calls end here (47 %). For the monotone RO the singleton test is always
true (only(i) is inside up(i)), so there is no such prefilter there.

### R6.3 Order of the checks: ROF, NBX

- **ROF**: place() ran the information check (info_ok with the unate cover, 16 % of E5) before the RO tests. Both are
  necessary conditions, so the order changes only the cost; the RO tests now run first (when the new slack is 0 to 3)
  and the information check only on states they keep. E3 -4 %, E4 -2 % instructions.
- **NBX**: in nb_case (b = 1) a node that covers t covers its first pair, so only the nodes in that pair's mask are
  tried. E4 -1.5 % instructions, E5 time within noise.
- F11MAX 2/3 = default 4 on E4; F11MAX 1 costs 1.5x, 0 costs 4x (F11 stays essential).

### R6.4 Item 2: closing more slack cases

**Potential (measurement only, unsound oracle switch, removed again):** pruning every state of a case without a test:

| case left open by round 5 | E4 nodes / s | E3 nodes / s |
|---|---|---|
| none (round 5 rules) | 2,166 / 0.23 | 15,903 / 1.10 |
| slack 1, um(L) empty | 1,470 / 0.20 | 14,397 / 0.87 |
| slack 2, uf(L) empty (NOT anywhere) | 1,190 / 0.13 | 8,199 / 0.66 |
| slack 2, one outside node covers um(L) | 1,476 / 0.18 | 13,482 / 0.98 |
| slack 2, um(L) empty | 1,168 / 0.16 | 15,079 / 1.11 |

So an exact test with zero cost could give at most about 1.7x (the NOT-anywhere case) on these benchmarks.

**FO (built, exact, off by default): slack 1 with um(L) empty.** RO1 gave up there because every outside node
qualifies. The one event of a completion is one of:
(a) a read of an outside node v; (b1) a second read of a component v, where a read of a component gate by a gate of
the same operation is itself the non-reducing event (the node then stays a component, so its other read reduces under
any gate: both copies are unrestricted); (b2) a second read of a new gate g (fan-out); (c) an absorbing NOT;
(d) one more optional input than needed. (a)/(b1): RO over L + v for every node v (operation restriction of v lifted).
(b2): g is a subformula over some S of L with at least 2 leaves; f is monotone in g (which appears twice), so the pairs
no leaf outside S separates must be separated by g: g is one of the AND/OR tables of the RO DP over L at S, and the
rest is read-once monotone over (L - S) + {g, g} (RO with S left out and two leaves of table g; optional-input counts
reduced by the inputs inside S). (c): RON over L. (d): RO with need + 1.
Result: refutes every state it is applied to (E4 344/344, E3 1,011/1,011), E5 nodes 150,475 -> 136,294 (-9 %). But
it runs about nn + #candidates + 4 DPs per state: E5 15.8 s -> 17.4 s, E4 +7.5 % instructions; limiting it to states
with many components (FOMIN 6, 8) did not help. **Off.**
A first version missed the same-operation reads in (b1); the differential test found it (4 of 40 random 4x5 grids got
m one too high with FO=1). The fixed version agrees on all 40 grids (c and m) with round 5 and with RO=0.

**A shared DP per state** (a review item, "DP over L once, extend by 1 to 3 leaves") was analysed and tried:
the tables of a subset S of L in the DP over L + w are filtered by the pairs no leaf outside S separates, and w is
outside S, so they depend on w; the base DP's tables are valid only for a copy of an internal subformula (fan-out),
not for outside reads. One DP with a multi-valued leaf Y (all candidates at once; Y counts as separating every pair one
of its candidates separates) is exact for (a) but its filters are much weaker: E4 0.17 s -> 4.6 s, 7 % prunes in the
relaxed form. Also the number of DPs per state that could share is small (RO2: under 1 pair DP per call on E3). Not
kept.

**Slack 2 with uf(L) empty** needs, for every pair of events from {outside read, same-operation read, fan-out of a
new gate, absorbing NOT} plus the non-absorbing NOT, a DP per candidate pair (and a two-NOT RON). Since the one-event
version (FO) already costs more per state than it saves, this was not built.

### R6.5 Parallel: JOBS_PER_THREAD and the T1/T3 regression

- JOBS_PER_THREAD default 16 -> 4 (the 24-thread PC: 2 to 8 best at 20 to 24 threads for E5; 2 best or tied in 7 of 9 cells).
- T1/T3 (searches that end with a found circuit), simulated with 8 threads on one core (CPU seconds until the circuit
  is found; round-5 binary):

| setting | T1 | T3 |
|---|---|---|
| round 4 (JOBS_PER_THREAD 64) | 3.49 | 7.96 |
| round 5 default (16) | 2.04 | 10.14 |
| 64 | 2.16 | 6.60 |
| 32 / 8 / 4 / 2 | 2.24 / 2.86 / 3.15 / 2.97 | 10.52 / 9.97 / 10.26 / 9.93 |
| DON_MINSLACK = 0 | 2.50 | 10.66 |
| 64 and DON_MINSLACK = 0 | 2.13 | 6.46 |

  The time to the first circuit depends on which jobs are being searched when the circuit's subtree comes up; it is
  not monotone in the job count and differs between T1 and T3. The T3 slow-down on the 24-thread PC from 8 threads matches the
  change 64 -> 16 (T3 is fast only with 64 here); DON_MINSLACK has no clear effect. For runs that are expected to find
  a circuit, JOBS_PER_THREAD=64 is the better setting; for refutations (stage D, the E benchmarks) 2 to 4. In the
  pipeline stage D runs one class per core (THREADS=1), where neither matters.
- Final binary, same simulation: T1 2.80 / 1.84 / 1.64 s and T3 10.05 / 9.75 / 5.51 s with JOBS_PER_THREAD
  4 (default) / 16 / 64. JOBS_PER_THREAD=4 was set as requested for refutations; for threshold searches on many
  threads pass JOBS_PER_THREAD=64.

### R6.6 Per-change factors (E5 user seconds, 3 runs each on one core; Ir on E3 and E4)

| step | E5 runs (s) | mean | step factor | E3 Ir | E4 Ir |
|---|---|---|---|---|---|
| round 5 (bin/exact_r5u) | 15.50 15.58 15.67 | 15.58 | | 12.654G | 2.649G |
| loop changes (final binary, RNS=0 ROF=0 NBX=0) | 14.13 14.58 15.39 | 14.70 | 1.06x | 12.094G (1.05x) | 2.463G (1.08x) |
| + RNS | 13.89 14.16 14.42 | 14.15 | 1.04x | 10.487G (1.15x) | 2.197G (1.12x) |
| + ROF | 12.60 13.03 13.95 | 13.20 | 1.07x | 10.197G (1.03x) | 2.196G (1.00x) |
| + NBX = final | 11.62 11.83 11.96 | 11.80 | 1.12x (*) | 9.867G (1.03x) | 2.170G (1.01x) |
| final + IV=1 (not default) | 4 paired runs: 14.2 vs 13.2 with IV=0 | | 0.93x | 8.415G (1.17x) | 1.717G (1.26x) |
| final + FO=1 (not default) | paired: 17.4 vs 15.8 | | 0.91x | | E4 +7.5 % Ir, nodes 2,166 -> 1,470 |

(*) a paired E5 run of NBX on/off was within noise (14.67 vs 14.73 s); the step value is mostly noise. Total: E5
15.58 -> 11.80 s in this series (1.32x), all final-binary runs 11.6 to 13.1 s (mean 12.2 s, 1.28x); Ir E3 1.28x,
E4 1.22x. All steps have the same node counts (E5 150,475, E3 15,903, E4 2,166).

### R6.7 Correctness (CHECKED, final binary bin/exact_r6t)

corr/compare_r6t.txt (corr/run_r5.sh + corr/compare_r5.py): all 504 3x3 grids on 1 and 2 threads 0 differences; 178
exact 4x4 grids 0 differences; 11 partial 4x4 grids consistent (da61 = 10/10); 13 n = 4 threshold classes 0
differences; 9 constant targets 0 differences. Differential test on 40 random 4x5 grids (c and m): 40/40 equal to round 5 (bin/exact_r6t, corr/r6t_g45.txt); against RO=0 only grid 77330's c differs (RO=0 times out there, as in round 5); FO=1 (fixed) also 40/40 equal (corr/r6fo2_g45.txt). Benchmarks
on 1 and 2 threads: lb = 11, 11, 12, 12, 13 and sizes 10, 10, 11, 12, 12 as in all rounds, node counts unchanged
(E1 4,137, E2 4,294, E3 15,903, E4 2,166, E5 150,475); all 15 circuits re-checked on every cell by checkcirc.py;
k = 13 8,279,664 nodes as in round 5.

### R6.8 Benchmark set (MEASURED now, same load; seconds wall; 1 thread on one core, 2 threads on two cores)

| benchmark | nodes | round 5, 1 thr | round 6, 1 thr | factor | round 5, 2 thr | round 6, 2 thr | factor | round 6 vs original, 1 / 2 thr |
|---|---|---|---|---|---|---|---|---|
| E1 5x5 1ecd567 | 4,137 | 0.27 | 0.22 | 1.20x | 0.12 | 0.10 | 1.28x | 152x / 360x |
| E2 5x5 1cd5567 | 4,294 | 0.29 | 0.25 | 1.19x | 0.14 | 0.12 | 1.20x | 126x / 264x |
| E3 5x6 34a9e647 | 15,903 | 1.11 | 1.00 | 1.11x | 0.63 | 0.51 | 1.23x | 123x / 241x |
| E4 6x6 k = 11 | 2,166 | 0.23 | 0.20 | 1.13x | 0.12 | 0.11 | 1.11x | 65x / 121x |
| E5 6x6 k = 12 | 150,475 | 15.62 | 12.22 | 1.28x | 7.97 | 6.36 | 1.25x | **48x / 92x** |
| T1 c = 10 | | 2.39 | 2.06 | 1.16x | 1.77 | 1.32 | 1.34x | 22x / 34x |
| T2 c = 10 | | 2.24 | 2.13 | 1.05x | 2.40 | 1.02 | 2.36x | 27x / 57x |
| T3 c = 11 | | 5.70 | 5.73 | 0.99x | 3.85 | 2.41 | 1.59x | 25x / 60x |
| T4 m = 12 | | 1.62 | 1.62 | 1.00x | 0.71 | 0.51 | 1.40x | 25x / 80x |
| T5 m = 12 | | 0.81 | 0.82 | 0.99x | 0.46 | 0.37 | 1.25x | 32x / 71x |

(1 thread: mean of 2 runs, round 5 and round 6 run at the same time on the two cores; E5 mean of 5 runs each. 2 threads:
one run each. Files: r6/r5b1, r6/r5b1b, r6/b1, r6/b2, r6/r5b2t, r6/b2t. The 2-thread T gains come partly from
JOBS_PER_THREAD 16 -> 4, which on 2 threads happens to help; on 8+ threads it costs, see R6.5.)

### R6.9 Where the time is now, and the next best bet

E5 (callgrind, IV build, 124.7G Ir): gx_code 35 % inclusive (coverk 13 %, nb_case 14 %), info_ok 19 % (ucover 16 %),
RO family about 35 % (ro_core 18 %, ro_not 15 %, IV build/get 15 %), not_phase 15 %.
Next best bets:
1. **Cheaper F11 / information check**, now the larger half of E5: incremental per-pair candidate masks for coverk
   (the cover search repeats for every operand prefix), and the unate cover only for states the RO family keeps (ROF
   did the first step).
2. **FO made cheaper**: one DP for all outside reads that keeps the per-candidate filters (e.g. group candidates by
   their separation pattern), then the slack-2 NOT-anywhere case, which the oracle shows is worth up to 1.7x.
3. **Many threads**: JOBS_PER_THREAD=64 for searches that end with a circuit, 2 to 4 for refutations; a split that
   is not serial (threads start on the first-level jobs at once) would remove the remaining short-run overhead.

# Round 5 (4 Dec 2026, 12:48 to 14:45 UTC): fewer nodes again, cheaper RO, fixes

Directory: <workdir>/fast5/ (copy of fast/ plus r5/).
Code: package/rust/exact/src/main.rs (= bin/main_r5u.rs, binary bin/exact_r5u). At most 2 cores were used. The
machine was shared with another agent's jobs (load 2 to 5 on 4 cores), so wall times vary by about ±10 %; the
per-change factors below therefore also give callgrind instruction counts (Ir), which do not depend on the load.

New switches (all ON by default; `NAME=0` turns one off; `RO=0` turns off RO, RO1, RO2, RON, RO2N, RO3 together):
- **RO2**: exact read-once test at new slack 2 when two outside reads are forced (R5.2).
- **RON**: RO1 extended to completions with one NOT gate (slack 1) (R5.3).
- **RO2N**: RO2 extended to completions with one NOT gate (slack 2) (R5.4).
- **RO3**: the same at new slack 3 (R5.5); RO3MAX (default 64) caps the candidate sets per state (more: no prune).
- **RF**: block-packed interval computation and generation-time filtering inside the RO dynamic programming (R5.6).
- **GXB**, **CK2**: branchless F11 candidate code and a pruned 2-cover search (R5.6).
- Parallel: **JOBS_PER_THREAD** default 64 -> 16; **DON_MINSLACK** (default 2) = smallest slack of a subtree that
  is handed over; the job split no longer re-searches shallow nodes (R5.8).
- Constant targets (0, all-ones) are now answered directly instead of searching forever (R5.9).

### R5.0 Short answer

- **E5 (eae7d5343 k = 12), 1 thread: 29.4 s -> 17.9 s (1.64x; mean of 5 runs each, range 16.2 to 19.6 s).
  2 threads: 15.2 s -> 7.8 s (1.95x).** Cumulative vs the original 586 s: **33x on one core, 75x on 2 threads**
  (round 4: 21x on 1 core; 85x on 4 threads, 4 threads were not used here).
- Nodes: E5 1,241,607 -> **150,475 (-88 %)**; E4 33,862 -> 2,166 (-94 %); E3 111,532 -> 15,903; E1 26,033 -> 4,137;
  E2 28,113 -> 4,294. Same UNSAT levels, same optimal sizes on every benchmark.
- Instructions (callgrind, E4 / E3): 6.19G / 19.4G -> 2.65G / 12.7G (2.3x / 1.5x fewer).
- What gave the speed: the new exact read-once tests (RO2, RON, RO2N, RO3: 1.3x to 1.5x in time, 8x fewer nodes)
  and the low-level work on the RO/F11 code (1.15x). What did not: target-cpu=native vs x86-64-v3 (AVX-512 vs
  AVX2: equal within noise), PGO (no gain), caching of sub-checks (hit rates too low to pay), hand-written assembly
  (not attempted: no loop was left where intrinsics were the limit).
- No 100x: per-node cost went UP (E5: 24 µs -> 120 µs per node) because each remaining node pays for several RO
  tests; the time is now in the RO dynamic programs (RON 31 %, RO 20 %, RO2 24 % incl. sub-calls) and in F11 (25 %).
- Bugs fixed on request: constant targets hung (R5.9); the parallel split re-searched shallow nodes, which was real
  duplicated work and the source of the extra node counts on many threads (R5.8).

### R5.1 Profile at the start (callgrind, x86-64-v3 build; valgrind cannot run the AVX-512 native build)

E4 (6.19G Ir): gx_code (F11/NB candidate checks) 43 % incl. coverk 18 %, ro_core 24 % (of which the interval
closure 13 %, a 2 x 12 KB memset per call 0.5 %, sorting 3 %), not_phase/pre_not 11 %, info_ok 6 %. E5 (first
16G Ir): gx_code 46 %, not_phase 20 %, ucover 18 %, ro_core 17 %, info_ok 15 %. gx_code is called about 85 times
per node, most calls prune (code 0/2/3).

### R5.2 RO2 (new slack 2), and why it is sound

L = all components including all unread inputs; um(L) / uf(L) = pairs no node of L up- / fun-separates.
Slack accounting: every AND/OR operand that does not reduce the component count costs 1, a NOT costs 1 on a
reducing operand and 2 otherwise; a completion from slack s spends exactly s. New gates are functions of the nodes
they read, so a pair separated by no read node is separated by no gate.
**Claim.** If um(L) is not empty, no single outside node up-covers um(L), and no NOT can be used (no NOT gates, or
uf(L) has no fun-cover by one outside node), then every completion is a read-once AND/OR formula over L + {w1, w2},
w1 != w2 outside nodes with up(w1) + up(w2) covering um(L).
**Proof.** Without NOT the circuit is monotone, so every pair of um(L) needs an outside leaf that up-separates it;
one is not enough, so two distinct outside reads (cost 1 each) use the whole slack and every other operand reduces
(read-once, as in R4.2). A completion with a NOT has at most one outside read left, which must fun-cover uf(L) (uf(L)
not empty: it needs one), excluded by the condition. []
RO2 runs the RO test (ro_core with two extra leaves) for every such pair and prunes the child if all fail.

### R5.3 RON (slack 1 with a NOT possible)

RO1 (round 4) gave up whenever a NOT gate was possible (uf(L) empty): 260K of the 274K surviving slack-1 nodes on
E5. With slack 1 a completion is either monotone with one extra event (RO1's candidates, um(L) not empty), or uses one
NOT of cost 1, i.e. an absorbing NOT (on a component or a fresh gate), and nothing else: a read-once AND/OR formula
over exactly L with one NOT gate somewhere. RON decides the second case by a DP over leaf subsets with two layers:
- subformulas containing the NOT: the rest of f is monotone in them and in all other leaves, so the RO interval
  filter applies (must up-separate the pairs no leaf outside S up-separates);
- NOT-free subformulas: f is monotone or antitone in them (antitone iff the NOT is above), and the other leaves enter
  monotone or antitone, so they must up-separate, or down-separate, every pair that no leaf outside S fun-separates
  (weaker filter, still sound).
NOT gates are formed from NOT-free subformulas (not of a NOT gate, as in the normal form), may be the root, and must
not repeat an existing table; leaf-op and input-count rules as in RO. On E5 every one of the 591,635 RON calls refutes.

### R5.4 RO2N (slack 2 with a NOT possible)

When uf(L) is not empty but fun-covered by some outside node w (the case RO2 left open: 322K calls on E5), and um(L)
has no single outside up-cover: a completion without NOT is RO2's case; one with a NOT spends 1 or 2 on it and needs an
outside read for uf(L), so it is either (B1) an absorbing NOT plus a read of w: RON over L + w; or (B2) NOT(w) itself
(cost 2, nothing else): a monotone read-once formula over L + NOT(w), possible only if w down-covers um(L); tested
with ro_core and a virtual leaf of table ~w (skipped if ~w is an existing table; NOT of a NOT gate excluded). Two
NOTs, fan-out, extra input reads would need more slack or leave uf(L) uncovered. []

### R5.5 RO3 (slack 3)

Same reasoning one level up, applied when um(L) has no up-cover by <= 2 outside nodes and (no NOT gates, or uf(L) is
not empty with no single outside fun-cover). Then: no NOT -> three distinct outside reads covering um(L) (RO over L +
3); one NOT -> it needs >= 2 outside reads for uf(L), so either an absorbing NOT + reads of w1, w2 with
fun(w1) + fun(w2) covering uf(L) (RON over L + 2), or NOT(w1) + a read of w2 (RO over L + NOT(w1) + w2, with um(L)
covered by dn(w1) + up(w2)); two NOTs or NOT(w) + NOT would leave one outside read for uf(L), excluded. At most
RO3MAX = 64 candidate sets per state, else no prune (never reached on the benchmarks).

### R5.6 Low level (measured one by one)

| change | what | E4 Ir | factor |
|---|---|---|---|
| round-4 code, x86-64-v3 | | 6.186G | |
| RF part 1 | RO interval from blocks built from the leaf tables (one block per one-cell or zero-cell), scratch buffers kept in S instead of 2 x 12 KB zeroed stack arrays and fresh Vecs per call | 5.849G | 1.06x |
| GXB + CK2 | gx_code without branches (precomputed AND/OR row/column pair sets orin/ocin per node, mask selects); coverk drops a failed first node (all covers containing it were explored) and filters the second node by the last uncovered pair | 5.692G | 1.03x |
| RF part 2 | interval filter applied when a table is generated (not after a sort), u128 keys for the sort | 5.454G | 1.04x |
| RF part 3 | several blocks per 64-bit word, SWAR nonzero test per field + pext (E5: 15 blocks of 21 bits -> 5 words) | (with RO2) 4.471G -> 4.241G | 1.05x |
| total low level | | | 1.17x Ir; E5 time 29.4 -> 26.1 s (1.13x, steps table R5.7) |

Tried and dropped or not built:
- **target-cpu**: native (AVX-512, Sapphire Rapids) vs x86-64-v3 (AVX2 + BMI2): one pair of runs favoured v3 by 7 %,
  the 3 later pairs gave native 29.2 s vs v3 29.7 s: equal within noise. The package now builds x86-64-v3 (portable to
  any AVX2/BMI2 desktop; pext/pdep are microcoded and slow on AMD Zen 1/2). The hot data are 6-word bitsets
  (324 pairs on 6x6), too short for 512-bit vectors to help.
- **PGO** (llvm-profdata, training on E4, E3 k <= 10, T5, T1): E5 32.0 / 31.1 s vs 30.5 / 30.8 s without: no gain (as
  in round 1). **LTO, codegen-units = 1, panic = abort** were already on.
- **Interval memo** per leaf subset inside the RO DP (256-entry direct-mapped): +0.5 % Ir (few repeats), reverted.
- **Caching** (item 2), measured first with CMEAS=1 (exact keys: the cover set, the tables of the candidate nodes and
  the budget): F11 fun-cover calls repeat 71 % at sn = 0 (cheap calls), 42 % at sn = 1 (k = 1 covers, about 30
  instructions each), 19 % at sn = 2; RO inputs (leaf tables + counts) repeat 0.2 % (36 of 17,074 on E4), with the
  table set 0 %. A cache costs a 70-byte key compare plus a likely L2 miss per lookup, more than the sn <= 1 calls
  it would save; at most about 1 % of the time was reachable. Not built.
- **Assembly / explicit intrinsics**: the only intrinsics used are pext/pdep/popcnt/tzcnt (already in round 1); the
  6-word loops are auto-vectorized (AVX2). No loop was found where hand-written code could beat the compiler by a
  measurable amount, so none was written.
- **Allocator**: the hot paths no longer allocate (RO buffers are reused); nothing left for a faster allocator.

### R5.7 Per-change factors on E5 (switches of the final binary; user seconds, 3 runs each, one per core at a time)

| step | runs (s) | mean | step factor | nodes | E3 / E4 Ir |
|---|---|---|---|---|---|
| round 4 (bin/exact_r5base, native) | 29.32 29.06 29.07 | 29.15 | | 1,241,607 | - |
| round 4, x86-64-v3 build | 29.93 29.59 29.72 | 29.75 | 0.98x | 1,241,607 | 19.37G / 6.19G |
| final binary, all round-5 switches off | 30.16 29.98 30.13 | 30.09 | 0.99x | 1,241,607 | 20.51G / 6.52G |
| + RF, GXB, CK2 (low level) | 25.90 26.31 26.09 | 26.10 | 1.15x | 1,241,607 | 17.64G / 5.26G |
| + RO2 | 22.31 22.34 22.51 | 22.39 | 1.17x | 857,693 | 16.20G / 4.22G |
| + RON | 21.70 21.17 21.69 | 21.52 | 1.04x | 597,825 | 15.72G / 3.79G |
| + RO2N | 20.14 18.29 19.37 | 19.27 | 1.12x | 296,547 | 13.95G / 2.65G |
| + RO3 = final | 16.22 18.59 19.64 | 18.15 | 1.06x | 150,475 | 12.65G / 2.65G |

Other runs of the final E5 (benchmark runs): 17.54, 17.96 s; RO3 on/off pair: 15.04 vs 18.23 s. Overall E5 single core
29.4 s (round 4, 5 runs) -> 17.9 s (final, 5 runs): **1.64x**, vs original 586 s: **33x**.

### R5.8 Parallel: the duplicated split work (from the 24-thread report), and the hand-over threshold

**Found and fixed.** run_level built the job list at increasing depth d until it had JOBS_PER_THREAD x threads
jobs, but each new depth restarted the DFS from the root: the nodes above depth d were searched (and counted) again
for every extra level. With more threads more levels are needed, hence the extra nodes (real duplicated, serial
work): 1ecd567 at k <= 10 on 8/24 threads 13,154 nodes instead of 12,515 with the round-5 rules (+5.1 %), 1cd5567
+5.2 %, 34a9e647 +4.4 % at 24 threads, eae7d5343 +1. Now each level expands only the jobs of the previous level
(replay + DFS one level deeper), so every node is searched once: node counts are identical for 1, 2, 8 and 24
threads on E1 to E4 (checked, 24 threads pinned to 2 cores). Answers never changed (the work was only repeated).

**Short runs.** JOBS_PER_THREAD 64 -> 16 (the split is serial; work donation balances the rest): E4 on 2 threads
0.159 -> 0.116 s (min of 5). DON_MINSLACK = 2: a busy worker hands over a subtree only if its root has slack >= 2
(slack 0/1 subtrees are tiny since RO/RO1/RON). On 2 threads it makes no measurable difference (E3 0.60 vs 0.55 s,
E1 0.12 s either way); it is meant for 16 to 24 threads and is a switch (DON_MINSLACK=0 = round 4 behaviour).
Measured 2-thread scaling: E5 7.8 s wall (15.5 s CPU) vs 17.9 s single-thread. More threads could not be measured
here; package/bench/pc20.sh runs the benchmark set at 1 to 20 threads, k = 13, a JOBS_PER_THREAD/DON_MINSLACK
sweep, checks node counts across thread counts and re-checks every circuit.

### R5.9 Constant targets (bug report)

The search's normal form forbids constant node tables, so a constant target (0 or all-ones) was never produced and
the solver deepened forever (both round 4 and earlier). Now answered directly (const_res, circuit verified on all
cells): 0 -> c = m = 1 (AND(x0, x1) = 0 on the promise; no input is constant 0); all-ones -> m = min(r, q) - 1 (a
monotone circuit must read all x or all y, else some cell sees only zeros; the OR chain attains it), c = min(m, 2)
(x0 OR NOT x0; one gate is constant 1 only if min(r, q) = 2); r = 1 or q = 1: an input is constant 1 (cost 0).
Checked: 3x3 0 -> 1/1, 3x3 1ff -> 2/2, 4x4 ffff -> c = 2, m = 3 (as the SAT engine), 5x5/5x6/6x6 all-ones c = 2,
m = 4/4/5. Added to the suite (corr/gconst.txt, corr/gconst_exp.txt).

### R5.10 Correctness (CHECKED, final binary bin/exact_r5u; also after each step: r5h, r5i, r5m, r5n, r5p, r5r)

corr/compare_r5u.txt (corr/run_r5.sh + corr/compare_r5.py, 2 threads where round 4 used 3/4):
- all 504 3x3 grids, 1 thread and 2 threads with small jobs: 0 differences;
- 178 exact 4x4 grids: 0 differences; 11 partial 4x4 grids: consistent, equal to round 1; da61 = c 10, m 10 (as the
  SAT engine);
- 13 n = 4 threshold classes: 0 differences;
- 9 constant targets: 0 differences.
- Differential test of the new prunes on harder grids: 40 random 4x5 grids (corr/grand45.txt), c and m, final binary vs
  the same binary with RO=0 (round-3 rules, none of the RO family): 40/40 equal (one grid, 77330, timed out at 60 s
  with RO=0 and was confirmed c = 10 with RO=0 in 75 s: corr/ro0_77330.txt); 5 random 4x6 grids: equal.
- Benchmarks, 1 and 2 threads: the same UNSAT levels (lb = 11, 11, 12, 12, 13) and optimal sizes (10, 10, 11, 12, 12)
  as all earlier rounds; all circuits found re-checked on every cell by checkcirc.py (15 + 10 circuits); refutation
  node counts equal for every thread count (R5.8). Every RON / RO2N call on E5 refuted its state, as RO/RO1 did in
  round 4 (in these refutations no circuit exists).
- Node counts per switch are reproducible: RF=0 and RF=1 give identical RO decisions (E1, E3, E4 checked).

### R5.11 Benchmark set (MEASURED; 1 thread pinned to one core, 2 threads pinned to two cores; seconds)

| benchmark | nodes r4 -> r5 | round 4, 1 thr | final, 1 thr | factor | round 4, 2 thr | final, 2 thr | final vs original, 1 / 2 thr |
|---|---|---|---|---|---|---|---|
| E1 5x5 1ecd567 | 26,033 -> 4,137 | 0.45 | 0.31 | 1.5x | 0.20 | 0.14 | 110x / 238x |
| E2 5x5 1cd5567 | 28,113 -> 4,294 | 0.44 | 0.25 | 1.8x | 0.24 | 0.16 | 125x / 193x |
| E3 5x6 34a9e647 | 111,532 -> 15,903 | 2.43 | 1.25 | 1.9x | 1.09 | 0.62 | 98x / 198x |
| E4 6x6 k = 11 | 33,862 -> 2,166 | 0.65 | 0.33 | 2.0x | 0.29 | 0.12 | 40x / 110x |
| E5 6x6 k = 12 | 1,241,607 -> 150,475 | 29.4 | 17.9 | 1.64x | 15.2 | 7.8 | **33x / 75x** |
| T1 c = 10 | | 4.72 | 2.54 | 1.9x | 3.55 | 1.93 | 18x / 24x |
| T2 c = 10 | | 3.62 | 1.98 | 1.8x | 2.24 | 1.15 | 29x / 50x |
| T3 c = 11 | | 8.41 | 5.96 | 1.4x | 4.27 | 2.96 | 24x / 49x |
| T4 m = 12 | | 5.17 | 1.63 | 3.2x | 2.17 | 0.74 | 25x / 55x |
| T5 m = 12 | | 2.78 | 0.75 | 3.7x | 1.45 | 0.48 | 34x / 54x |

(r5/b1/base_a, r5/b1/u_a, r5/b2/base, r5/b2/u; E5 1-thread values are the 5-run means.)

k = 13 on 6x6 eae7d5343 (MEASURED, 2 threads pinned to 2 cores, r5/k13.*): refuted in 463.2 s wall, 915.2 s CPU,
**8,279,664 nodes** (round 4: 349.6 s on 4 threads, 48,603,784 nodes, about 1,400 s CPU). Nodes -83 %, CPU about 1.5x
less; ESTIMATED about 15 min on one core (round 3 estimate: 24 min), about 50 s on 20 threads if scaling holds.

### R5.12 Algorithmic items that were measured but not built

- **Nogoods across k levels / iterative deepening:** a refuted (state, slack s) at level k - 1 says nothing about the
  same state at level k, where it has slack s + 1 (more freedom); the sound direction (refuted at k => refuted at
  k - 1) runs against the search order. Within one level full states repeat 0.16 % (R4.4). So learned nogoods have
  nothing to reuse; not built. (E5 is a single level anyway; with kstart = 0 the levels below k cost about 1/30.)
- **Footprint / bottom-up exact-cost table:** the RO family is this idea made exact for the final read-once part of
  every circuit (slack <= 3 now); a table of all functions of cost <= 4 over the current nodes would have to be
  rebuilt per state (the node set changes at every gate), and the cell functions of 6x6 grids are 36-bit, so a
  global table over cell functions is not feasible. Not built.
- **Meet in the middle** (top circuits over candidate inputs vs bottom sets): the RO tests are exactly this for read-
  once tops with up to 3 non-reducing reads; a general top enumeration would have to handle fan-out, which is what
  keeps the remaining 150K nodes alive (R5.13). Not built.

### R5.13 Where the time is now, and the next best bet

E5 final (callgrind, 116.9G Ir in total): ro_not (RON) 31 %, gx_code (F11/NB) 25 %, ro2_ok 24 % (mostly its RON/RO
calls), ro_core 20 %, ucover 19 %, ro3_ok 11 %, not_phase 15 % (overlapping inclusive shares). Nodes left on E5: slack 1
14,181 (um(L) empty: the extra event can be a fan-out), slack 2 80,674 (59,031 with uf(L) empty: NOT possible anywhere;
20,947 where one outside node up-covers um(L): the second event is free), slack 3 55,620.
Next best bets:
1. **Make the RO DPs cheaper** (they are 50 % of the time and every call on these refutations refutes): pack RON's
   tables further, share the DP between the candidates of one state (RO2/RO2N/RO3 run one DP per candidate leaf set
   over the same L; a DP over L computed once, then extended by 1 to 3 extra leaves, would save most of the work), and
   prefilter candidates with a cheap necessary condition (the root must split L into parts whose tables meet the
   interval).
2. **Close the remaining slack-2 cases**: uf(L) empty (NOT anywhere, 59K nodes) needs a DP with one NOT and one extra
   event; "one outside node covers um(L)" needs RO1-style candidates with a free second event (fan-out of a fresh gate
   cannot be modelled read-once, but an outside read or extra NOT can).
3. **Parallel at 20 threads**: run package/bench/pc20.sh on the 24-thread PC; with the split fix and fewer jobs the short
   runs should no longer lose time.

# Round 4 (09:25 to 10:45 UTC): fewer nodes

Code: package/rust/exact/src/main.rs (= bin/main_r4m.rs, binary bin/exact_r4m). New switches: **RO** (exact read-once
test at slack 0, default ON, `RO=0` turns it off together with RO1; ROMAX = largest leaf count it handles, default 16),
**RO1** (the same test at slack 1 when the one extra read must be an outside node, default ON, `RO1=0`), **ORDER**
(branch order, default 0 = as before; bit 1: OR gates before AND gates, bit 2: NOT gates after AND/OR, bit 4: gates
that keep the slack first), **TTMEAS=1** (counts repeated search states, measurement only).

### R4.0 Short answer

- **Nodes (MEASURED):** two new exact tests, RO (slack 0) and RO1 (slack 1, one case), remove 39 % to 77 % of the
  nodes. E5 (eae7d5343 k = 12): **2,175,216 -> 1,241,607 nodes (-43 %)**; E4 (k = 11): 68,990 -> 33,862 (-51 %);
  E3 -43 %, E1 -44 %, E2 -49 %; threshold benchmarks up to the circuit found: T1 -67 %, T2 -59 %, T3 -39 %,
  T4 -77 %, T5 -69 %. At k = 13: 72,175,106 -> 48,603,784 (-32.7 %). Same answers everywhere, and the same first circuit.
- **Time: 1.0x to 1.5x.** E5, 1 thread: 28.2 s -> 27.8 s (same binary with RO=0; round-3 binary 29.1 s in this
  session). E5, 4 threads: 8.7 s -> 6.9 s. Benchmark set: 1.01x to 1.36x on 1 thread, 0.96x to 1.47x on 4 threads
  (R4.3). The tests cost about as much per call as the small subtrees they remove. The big savings are in node count,
  not yet in time.
- **No 10x.** The nodes left are at slack 1 to 3 (274K / 766K / 202K on E5). RO refutes every state it is called on in
  these refutations (139,576 of 139,576 on E5). RO1 refutes 57 % (368,332 of 642,381); the other calls are states
  where the extra read could be a fan-out or a NOT, which the read-once test cannot model (R4.5).
- **Dominance:** not built. The normal form already generates each circuit once. Full states repeat 0 times on E4 and
  0.16 % on E5; table sets repeat 18-21 %, but pruning on them is not sound here (R4.4).
- **Branch order:** ORDER switch, default 0. Refutation node counts are unchanged; ORDER=3 cuts the time to the first
  circuit over T1-T5 from 22.0 s to 13.4 s, but T1 gets slower (R4.6).
- **k = 13:** MEASURED refutation in **349.6 s on 4 threads** (round 3: 361.9 s) with 48,603,784 nodes
  instead of 72,175,106 (-32.7 %); UNSAT, lb = 14. ESTIMATED about 23 min on one core.
- **Cumulative vs the original (586 s):** E5 21.1x on one core, 85x on 4 threads (round 3: 19.8x / 79x).

### R4.1 Where the nodes are

E5 k = 12 (round-3 binary, PROF): nodes by slack at the node: 354,424 (slack 0), 853,234 (1), 765,866 (2), 201,692
(3). By depth: 1, 375, 14,991, 157,272, 608,179, 914,606, 437,073, 42,547, 172. Leaves (no child passes the checks)
make up 67 % of all nodes: 275K / 605K / 474K / 103K by slack. The slack-0 nodes form 219,088 subtrees (roots
with parents at slack 1, 2, 3: 152,856 / 62,838 / 3,394). None of them has a solution.

### R4.2 RO: exact completion test at slack 0, and its proof

At a state with slack 0 (comps = r + 1), RO decides whether the components can still be combined into f with the
remaining r gates. If not, the child is not created. It is called in place() after the information check, for
every gate whose new slack is 0.

**Claim.** Every completion the search can build from a slack-0 state is a read-once AND/OR formula with these
properties:
1. Its leaves are exactly the components, each used once. The components are:
   - gates with reads = 0;
   - gates read once by a gate of their own op (same1);
   - the unread inputs that must still be read: every unread input outside the allowed set, and exactly
     sx - min(sx, gx) of the allowed unread x inputs (likewise for y).
2. A component that is a gate with op o and reads = 0 is never a direct child of an op-o gate.
3. Gates are flattened: the children of an AND gate are OR gates or leaves, and vice versa.
4. No gate's table is 0, all-ones, an existing node's table, or f (except at the root).

**Proof.**
- **Every operand reduces.** A gate with w + 1 operands uses w of the r remaining gates and changes the component
  count by 1 minus its number of reducing operands. place() requires comps <= r2 + 1 after every gate and comps = 1
  at r2 = 0, so at slack 0 every gate must lower comps by exactly w: all its operands reduce.
- **No NOT gates.** A NOT on a component leaves comps unchanged and costs one gate. A NOT on another node raises comps.
  Both are impossible at slack 0.
- **What can be read.** A reducing operand is one of three things:
  - an unread input whose reading lowers needed();
  - a gate with reads = 0 read by a gate of the other op;
  - a same1 node.
  After the read it is no longer a component. Outside nodes never reduce.
- **Tree structure.** A new gate is created with reads = 0. It can be read once by a gate of the other op; a second
  read, or a read by its own op, would not reduce. So the new gates and the components form a tree whose leaves are
  the components (properties 1 to 3; the input counts follow from needed()).
- **Tables.** place() rejects the tables excluded in property 4.

So if no such formula exists, the subtree under the state contains no circuit. []

**Test.** Dynamic programming over subsets S of the leaves. For each S it keeps:
- ta(S) / to(S): the tables of AND / OR collections of at least 2 children;
- na(S) / no(S): the tables allowed as a child of an AND / OR gate.

A collection over S is built from a first child that contains the lowest leaf of S, plus a collection or a child
over the rest. Every flattened formula is generated this way. Duplicate tables are merged. The test passes if f is
the table of a formula over an allowed leaf set.

**Filter (what keeps the DP small).** Take a subformula g over S (or a partial AND/OR collection, which is a
subformula of an equivalent bracketing). Then f = F(g, leaves outside S) for a monotone read-once F. Take any pair
(p, q) with f(p) = 1, f(q) = 0 that no leaf outside S up-separates. Then g must up-separate it: otherwise every
argument of F is at least as large at q as at p, and F monotone gives f(p) <= f(q). So g must contain the one-cells
and avoid the zero-cells of these pairs, an interval [need_in(S), not need_out(S)]. We compute it with all possible
leaves outside S (all optional inputs included). That set is a superset of the real one, so the filter can only be
weaker: sound.

Implementation: the pair set comes from the per-node up-pair bitsets. It is folded per one-cell block, and the cells
are recovered with pdep. When there are more than ROMAX leaves, or the DP exceeds 1e6 entries, there is no prune.

### R4.2b RO1: the slack-1 case where the extra read must be an outside node

At a state with slack 1, every completion has exactly one extra event (every other operand reduces, as in R4.2).
The extra event is one of:
- a non-reducing read: an outside node, a read input, an allowed input over the count, a component read by its own op
  (then read again), or a second read of a new gate (fan-out);
- or a NOT gate on a component or on a new gate.

Let L be all components, including all unread inputs, and um(L) the pairs that no node of L up-separates. RO1 applies
when two things hold:
1. um(L) is not empty;
2. no NOT can be used: either NOT gates are not allowed, or uf(L) (pairs no node of L fun-separates) is not empty.

Condition 2 is enough because a completion that uses a NOT has no slack left for outside reads, so all pairs must be
fun-separated by L. That is the NOT branch of the information check with s' - 1 = 0.

Under these conditions:
- **The circuit is a monotone formula.** It is read-once over L plus one extra leaf w, and f is a monotone function of
  its leaves.
- **w covers um(L).** Every pair of um(L) must be up-separated by some leaf, and the leaves from L do not do it, so w
  must up-separate all of um(L).
- **w is an outside node.** A component read twice, a new gate (a monotone function of L) or an extra unread input (all
  unread inputs are in L) separates nothing that L does not. So w is a node outside L whose up-pairs contain um(L).

RO1 runs the RO test with leaves L + w for every such w (usually 0 to 3 candidates) and prunes the slack-1 child if
all fail. If condition 1 or 2 fails, it does not prune. []

On E5 RO1 is called for 642,381 slack-1 children and prunes 368,332 (57 %). Slack-1 nodes fall from 853,234 to
274,049, slack-0 RO calls from 219,088 to 139,576.

### R4.3 Measurements (MEASURED, final binary bin/exact_r4m; switches on the same binary for the steps)

E5 = eae7d5343 k = 12, 1 thread, run alone, 2 runs each (r4/pc/e5f.tsv):

| version | run 1 | run 2 | mean | step factor | nodes |
|---|---|---|---|---|---|
| round-3 final (exact_r3i) | 28.59 | 29.63 | 29.11 | | 2,175,216 |
| round 4 with RO=0 (= round 3 rules) | 28.50 | 27.89 | 28.20 | 1.03x | 2,175,216 |
| + RO (RO1=0) | 29.44 | 29.70 | 29.57 | 0.95x | 1,820,792 (-16.3 %) |
| + RO1 = final | 26.98 | 28.69 | 27.84 | 1.06x | **1,241,607 (-42.9 %)** |

E4 (k = 11), minimum user time of 7 runs: round 3 0.530 s, RO=0 0.558 s, RO only 0.555 s, final **0.482 s**; nodes
68,990 -> 54,809 -> 33,862.

Benchmark set. Node counts are summed over all levels (1 thread). Times are means of 2 runs: final in r4/m1 and r4/m4;
RO=0 in r4/ro0_1, r4/b_ro0 and r4/ro0_4. The factor columns compare with the original single-thread baseline.

| benchmark | nodes RO=0 | nodes final | change | 1 thread RO=0 | 1 thread final | 4 threads RO=0 | 4 threads final | final vs original, 1 / 4 threads |
|---|---|---|---|---|---|---|---|---|
| E1 5x5 1ecd567 | 46,770 | 26,033 | -44.4 % | 0.49 s | 0.43 s | 0.128 s | 0.134 s | 80x / 255x |
| E2 5x5 1cd5567 | 55,447 | 28,113 | -49.3 % | 0.49 s | 0.40 s | 0.134 s | 0.124 s | 77x / 252x |
| E3 5x6 34a9e647 | 196,313 | 111,532 | -43.2 % | 2.32 s | 2.03 s | 0.616 s | 0.522 s | 61x / 235x |
| E4 6x6 k = 11 | 68,990 | 33,862 | -51.0 % | 0.67 s | 0.57 s | 0.231 s | 0.223 s | 23x / 59x |
| E5 6x6 k = 12 | 2,175,216 | 1,241,607 | -42.9 % | 28.2 s | 27.8 s | 8.69 s | 6.90 s | **21.1x / 85x** |
| T1 c = 10 | 947,449 | 309,314 | -67.4 % | 5.16 s | 4.52 s | 1.17 s | 1.00 s | 10.0x / 45x |
| T2 c = 10 | 648,521 | 269,472 | -58.5 % | 4.32 s | 3.76 s | 1.27 s | 0.94 s | 15.3x / 61x |
| T3 c = 11 | 790,245 | 480,228 | -39.3 % | 8.74 s | 7.97 s | 2.63 s | 2.04 s | 18.2x / 71x |
| T4 m = 12 | 1,238,202 | 290,920 | -76.5 % | 6.44 s | 4.86 s | 1.79 s | 1.28 s | 8.4x / 32x |
| T5 m = 12 | 609,213 | 192,474 | -68.4 % | 3.79 s | 2.79 s | 1.02 s | 0.70 s | 9.2x / 37x |

Timing spread on this machine: ±10 % on runs under 2 s, ±5 % on E5. RO alone (without RO1) was time-neutral, with
-16 % to -38 % nodes (bin/exact_r4j, r4/fin1, r4/fin4).

### R4.4 Dominance between sibling states (item 2)

- **The normal form already removes reordered duplicates.** place() requires a new gate's table to be larger than
  the tables of all gates placed after its last operand. This is the lexicographic normal form of the gate sequence
  under swapping independent gates (Anisimov-Knuth: no factor b u a with a < b where a commutes with b u). Every
  circuit DAG with distinct tables is therefore generated in exactly one order. (Adjacent independent gates must be
  increasing, and this rules out every other order.)
- **Measured repeats (TTMEAS=1, a 128-bit hash of the state per node).**

  | key | E4 k = 11 (68,990 nodes) | E5 k = 12 (2,175,216 nodes) |
  |---|---|---|
  | tables + op + read status of every gate + unread inputs + gates used | 0 | (not counted separately) |
  | same, plus M_j for each node (largest table of a later gate, which fixes the order constraint for the future) | 0 | 3,561 (0.16 %) |
  | set of tables only | 14,219 (20.6 %) | 389,201 (17.9 %) |

  With the full key (including M_j, on an asymmetric grid), two states have identical subtrees up to renaming, so
  pruning repeats would be sound. But it would save only 0.16 %. Not built.
- **Why pruning on table sets alone is not sound.** A completion C of a pruned state τ, rewired onto the gates of
  the refuted state σ (same tables), is a valid circuit σ ∪ C. Its normal form, however, need not have σ as a
  prefix: it may interleave gates of C with gates of σ. σ's refutation covers only the circuits whose normal form
  extends σ, so σ ∪ C might never be visited. The read status (components, the op of fresh gates) also changes the
  bounds below a state. A sound dominance rule would need a different search, for example one that canonicalizes the
  set of tables instead of the gate order.

### R4.5 What RO1 does not cover

RO1 makes no decision (no prune) in two kinds of slack-1 state:
- when um(L) is empty, the extra event can be a fan-out of a new gate;
- when NOT gates are possible.

Fan-out does not fit the DP: the shared subformula's leaves appear twice, so the formula is no longer read-once over
subsets, and treating the extra leaf as "any table" removes the filter that keeps the DP small. The NOT case would
need a second layer of tables ("one NOT inside"), with the fun-filter in place of the up-filter wherever the NOT may
lie outside the subformula. That is possible, but it was not built in this round.

The same idea extends to slack 2 when the monotone cover of um(L) needs two outside nodes and no NOT is possible: RO
with two extra leaves over the pairs of candidates. This is the next step.

### R4.6 Branch order for the SAT levels (item 3)

Refutation node counts do not depend on the order: every rule is a property of the state or of the operand set, and
the dead-operand masks are sets. Checked: E4 68,990, E3 189,445 at k = 11, E1 44,753 at k = 10 with ORDER=0 and 3.
SAT levels, seconds (nodes) up to the first circuit (bin/exact_r4b/h, 1 thread):

| ORDER | T1 c=10 | T2 c=10 | T3 c=11 | T4 m=12 | T5 m=12 | total |
|---|---|---|---|---|---|---|
| 0 (default) | 4.59 (841K) | 4.26 (620K) | 4.17 (378K) | 5.96 (1.19M) | 3.03 (555K) | 22.0 |
| 1 OR first | 6.66 | 2.56 | 4.03 | 3.86 | 0.48 (85K) | 17.6 |
| 2 NOT last | 4.17 | 3.71 | 0.93 (59K) | 5.79 | 3.27 | 17.9 |
| 3 both | 5.83 | 2.32 | 0.55 (71K) | 4.21 | 0.48 | **13.4** |
| 4/5/6/7 (+ slack-keeping first, two passes) | 6.1 to 8.1 | 3.3 to 5.3 | 0.5 to 5.7 | 5.1 to 8.1 | 0.6 to 4.9 | worse |

Gains depend on the instance (T1 is slower with 3), so the default stays 0. ORDER=3 is worth trying in runs that
mostly find circuits.

### R4.7 k = 13 on eae7d5343

MEASURED (fresh run, final binary, defaults): `THREADS=4 KMAX=13 UBLIM=0 exact gcr 6 6 eae7d5343 3600 13` refutes
k = 13 in **349.6 s on 4 threads** with **48,603,784 nodes** (round 3: 361.9 s, 72,175,106 nodes; -32.7 % nodes, 1.04x
time). Counters: 3,459,784 RO calls, all prune; 18,161,255 RO1 calls, 10,703,201 prune; no unate-cover give-ups
(r4/k13m.out, r4/k13m.err). A first run that overlapped for about 35 s with another job took 342.6 s with the same node
count (r4/k13m_a.*). ESTIMATED: about 1,400 s (23 min) on one core (the 4-thread speed-up at k = 12 is
27.8 / 6.9 = 4.0x); about 1.5 min per asymmetric 6x6 grid on 20 cores.

### R4.8 Correctness (CHECKED)

corr/compare_r4m.txt (final defaults, RO and RO1 on), corr/compare_r4l.txt and corr/compare_r4j.txt (intermediate
binaries), corr/compare_r4.txt (RO off), corr/compare_r4x.txt (RO=1 ORDER=3):
- all 504 3x3 grids (1 and 3 threads): 0 differences;
- 178 exact 4x4 grids: 0 differences;
- 13 n = 4 threshold classes: 0 differences;
- 11 partial 4x4 grids: consistent.

Benchmarks with 1 and 4 threads: the same levels and sizes as round 3. With RO=0 the node counts equal round 3
exactly; with RO and RO1 they drop as in R4.3. Every RO call on E4 and E5 refuted its state (every slack-0 subtree in those
refutations is empty, which the round-3 search had already shown node by node).

### R4.9 Tried and changed

- RO as a plain subset DP without the interval filter: the 20,000-entry cap was hit in 93 % of the calls, and E4 took
  41 s instead of 0.6 s.
- First filtered version: 25 µs per call, E4 20 % slower.
- Final version: about 7 µs per call.
- RO1 at first also tried "one more allowed input than the count". This can never help when um(L) is not empty
  (proof in R4.2b), and dropping it made RO1 2x cheaper (E4: 0.67 s -> 0.48 s). The intervals are computed by block folding plus pdep instead of per-pair
  division, there is no hashing, and tables sit in one flat pool.


# Round 3 (08:37 to 09:30 UTC): defaults, operand-level unate condition, cheaper candidates

Code: package/rust/exact/src/main.rs (= bin/main_r3i.rs, binary bin/exact_r3i). Every switch below is ON by default
and can be turned off with `NAME=0` (or by setting `NONAME`): **F11, U1** (round 2, now default), **NB, PN, DM** (new).
F11=0 also turns NB, PN and DM off (they use F11's per-prefix data) and puts INFOMAX back to 3. PF=1 is an extra rule
that was tried and is off (R3.5).

### R3.0 Short answer

- eae7d5343 k = 12, 1 thread: **41.1 s -> 29.5 s (1.39x more; 19.8x over the original 586 s)**. MEASURED, 2 runs each,
  run alone and one after the other.
- eae7d5343 k = 12, 4 threads: **10.6 s -> 7.4 s (1.43x more; 79x over the original single-thread 586 s)**.
- Benchmark set, 1 thread: 1.07x (T4) to 1.48x (E4) more; 4 threads: 1.08x to 1.43x more (table R3.3).
- Same answers and the same search tree everywhere (2,175,216 nodes at k = 12; R3.4). The new rules only remove gates
  that the information check would have rejected, and they do it earlier.
- k = 13 on eae7d5343: MEASURED refutation in **361.9 s on 4 threads** (round 2: 542.8 s, 1.50x;
  same 72,175,106 nodes); ESTIMATED about 24 min on one core (R3.6).

### R3.1 What the profile said, and where the work went

Round-2 final on E5: 11.6M information checks, of which 4.6M failed in the fun cover and 4.76M in the unate cover
(NOT branch). The fun failures were almost all NOT gates (F11 only covers AND/OR); the unate failures were AND/OR
gates that passed F11 and NOT gates. Operand choice (including the F11 covers) was the largest part of the time.
Three changes address this: NB moves the unate condition to the operand level (as F11 did for the monotone part),
PN checks a NOT gate before it is placed, DM stops re-checking operands that F11 has already rejected.

Counters on E5 (1 thread; r3/pc/*.err):

| | round-2 final | + NB | + PN | + DM (final) |
|---|---|---|---|---|
| gates placed | 19.6M | 16.1M | 2.78M | 2.78M |
| information checks | 11.6M | 8.0M | 2.78M | 2.78M |
| of these: fun-cover fails | 4.64M | 4.64M | 213 | 213 |
| of these: unate-cover fails | 4.76M | 1.20M | 0.60M | 0.60M |
| unate-cover calls / steps | 5.0M / 24.9M | 1.44M / 14.5M | 0.85M / 12.3M | 0.85M / 12.3M |
| NOT gates removed before placing (PN) | - | - | 23.2M | 23.2M |
| F11 candidate evaluations that prune (slack 0..3) | 182M | 165M | 165M | 130M |
| nodes | 2,175,216 | same | same | same |

### R3.2 The new rules and their proofs

Notation as in R2.2. In addition: an oriented choice (w, up) covers the pairs w up-separates, (w, dn) the pairs w
down-separates (w(p) = 0, w(q) = 1). The unate cover used by the NOT branch of the information check at slack s'
asks for an orientation of every node of I' and at most s'-1 extra ("paid") oriented choices of any nodes, such that
every pair is covered (this is what ucover searches; R2.2 (ii)).

**NB (operand-level unate condition).** Context: an AND/OR gate g, operand prefix A, sn as in F11, and F11 has found
that Uu has no up-cover by <= sn nodes of C while the fun conditions of the NOT branch hold (if Uu had such a cover,
nothing is decided). Then every completion that passes the information check passes it through the NOT branch
(the proof of F11 shows that the monotone branch of a completion gives an sn-up-cover of Uu), so it has a unate
cover with budget b* = s'* - 1 <= sn - 1 = b. Let R = I \ A_abs, C = O ∪ A_abs and
  Q0 = pairs that no node of R fun-separates,  S1 = pairs that exactly one node of R fun-separates,
  rr = pairs whose one-cell is outside part (AND) / inside part (OR), cc = the same for the zero-cell,
  remf = uf(I) \ fun(A_out)  (as in F11).
For a final gate (AND) the table part* ⊆ part, so on a pair of rr g(p) = 0 and on a pair of cc g(q) = 0; for OR
part* ⊇ part and g(p) = 1 on rr, g(q) = 1 on cc. So g oriented up covers no pair of rr (AND) / cc (OR), and g oriented
down covers no pair of cc (AND) / rr (OR). The rule: the prefix and all its extensions are skipped unless one of
  case 1: T = (Q0 ∩ rr) ∪ remf, E = S1 ∩ rr, budget b,
  case 2: T = (Q0 ∩ cc) ∪ remf, E = S1 ∩ cc, budget b,
  case 3: T = Q0 ∩ rr ∩ cc,    E = S1 ∩ rr ∩ cc, budget b - 1 (only if b >= 1)
passes the test nb(T, E, budget) below.

nb(T, E, b): for b >= 2, T has a cover by <= b oriented choices of nodes of C. For b <= 1, let a conflict be a node w
of R that up-separates a pair of E and down-separates another pair of E. b = 0: T must be empty and there must be no
conflict. b = 1: there must be ONE oriented choice (z, o), z any node, that covers all of T and, for every conflict
w, all pairs of E that w up-separates or all pairs of E that w down-separates (if there is no conflict: T has a cover
by one oriented choice of a node of C).

Proof. Take a completion A* ⊇ A with new slack s'* = sn - j (Z = the j later operands that do not lower the count),
I'* = R* ∪ {g} with R* ⊆ R (later absorbed operands leave), and a unate cover with orientation og of g and a set P of
<= sn - 1 - j paid choices.
(a) Case choice. If P contains g in the orientation other than og, g covers every pair it separates: we are in case 3
with the other paid choices (<= b - 1 of them). Otherwise (g not paid, or paid in its own orientation, which adds
nothing) og = up is case 1 for AND and case 2 for OR, og = down the other one.
(b) Pairs of T. A pair of Q0 is separated by no node of R ⊇ R*, so it is covered by g or by a paid choice; in case 1/2
the pairs of Q0 ∩ rr (resp. cc) are not covered by g in orientation og (above), in case 3 the pairs of Q0 ∩ rr ∩ cc
are not separated by g at all. A pair of remf is separated by no node of I and by no operand in A_out; if g covers it
in orientation og (AND, og = up: g(p) = 1, g(q) = 0, so all operands are 1 on p and one operand z is 0 on q), that
operand z separates it in the same orientation og, and z ∈ Z ∩ O (it is not in I and not in A_out). OR and og = down
are the same with the roles of 0 and 1 exchanged. So adding the <= j choices (z, og), z ∈ Z ∩ O, to P gives a set P'
of <= sn - 1 = b oriented choices that covers T (case 3: <= b - 1 choices, T has no remf part). Choices of P' whose
node lies in R or is a later absorbed operand (also in R) cover no pair of T, and g does not either (in the sense of
(a)), so the choices of P' with nodes in C cover T: this is the b >= 2 test and, without conflicts, the b = 1 test.
(c) Conflicts. A pair of E has exactly one separator w in R; g does not cover it in orientation og (as in (b)). It
is covered by w in w's orientation (if w ∈ R*) or by a paid choice. If w up-separates one pair of E and down-separates
another, one of the two sides is not covered by w's orientation and needs a choice of P (if w was absorbed later, both
sides do). b = 0: P' is empty, so T is empty and there is no conflict. b = 1: P' has at most one choice, and it must
cover T and one side of every conflict (here z may be any node, also w itself paid in the other orientation; the
choices added in (b) are in P' too, which only makes the test weaker). In all cases nb holds, so a prefix that fails
all three cases has no completion that passes the information check. []

The test is applied together with F11 to every candidate operand (gx_code), with the same planes (S1 = plane 0 minus
plane 1 of the separation counts). Where the old code reached the unate cover with budget 2 or 3, NB is only the cover
part (b); the remaining 0.60M unate failures on E5 are such gates.

**PN (NOT gates before placing).** A NOT gate g = NOT(a) separates the same pairs as a (fun), with up(g) = dn(a) and
dn(g) = up(a); its table is known before it is placed. If a is in I and NOT(a) is its last reader, a leaves I
(I' = I - a + g, O' = O + a), else I' = I + g, O' = O; s' = the slack after the gate. PN evaluates the information
check of the new state from the per-node data and the root prefix planes (no placement, no component update): fun
cover of uf(I') by <= s' nodes of O', up-cover of um(I') or [fun cover with s'-1 and the NB test with g's exact
orientation sets: T = Q0 \ up(g) (og = up), T = Q0 \ dn(g) (og = down), or g paid in both orientations:
T = Q0 \ fun(a) with budget b - 1; E likewise from S1]. The exact sets give exactly the old information check for the
cover parts; the unate part is the NB proof with A_out = Z = empty and R* = R. A NOT gate that fails is skipped; the
old code would have placed it and rejected it in info_ok. (fun-cover fails fell from 4.64M to 213: these were NOT gates.)

**DM (dead operands).** At each operand prefix A, pass 1 checks every candidate a once (nonred count and F11/NB of
A ∪ {a}); a candidate that fails is put in a mask `dead` that is passed to all deeper levels below A, which no longer
generate it. Proof: the F11/NB statement is about operand SETS: "no operand set A* ⊇ A ∪ {a} gives a gate that passes
the information check". The proof of F11 (and of NB) only uses the final set A* and counts the non-reducing operands
of A* \ (A ∪ {a}) in the order the prefix was built first; the number of non-reducing operands of a set does not
depend on the order (it is |A*| minus the drop of the component count), and enumerating A, then b, then a gives the
set A ∪ {a, b} ⊇ A ∪ {a}. The count rule (nr > slack) is also monotone: adding an operand lowers the component count by
at most 1, so the number of non-reducing operands never decreases. So every set the deeper levels would build with a
contains A ∪ {a} and fails. (Before, the same failing pair (A, a) was re-evaluated for every intermediate b: on E5 the
pruning F11 evaluations fell from 165M to 130M.)

**Other code changes.** Bit-vector loops run over the constant W words (unrolled by the compiler) instead of the used
word count: faster on 6x6, about the same on 5x6. F11 evaluation (gx_code) computes the fun part first and returns
before the unate sets when it fails.

### R3.3 Factor of each change (MEASURED)

E5 = eae7d5343 k = 12, 1 thread, each run alone, 2 runs each (r3/pc/e5.tsv); the steps are switches of the final
binary (`NB=0 PN=0 DM=0`, `PN=0 DM=0`, `DM=0`, defaults); the round-2 binary is bin/exact_r2i with F11=1 U1=1.

| step | E5 run 1 | E5 run 2 | mean | factor of the step | cumulative vs round 2 |
|---|---|---|---|---|---|
| round-2 final (exact_r2i) | 41.27 | 40.92 | 41.10 | | 1.00x |
| round-3 code, NB, PN, DM off | 42.60 | 39.71 | 41.15 | 1.00x | 1.00x |
| + NB | 35.30 | 35.23 | 35.26 | 1.17x | 1.17x |
| + PN | 31.56 | 32.74 | 32.15 | 1.10x | 1.28x |
| + DM = final | 29.53 | 29.56 | 29.54 | 1.09x | **1.39x** |

Benchmark set, 1 thread (runbench.sh, r3/b_*; T1, T4, T5 are means of 3 runs, the rest one run; short runs vary by
about 15 %):

| benchmark | round 2 | + NB | + PN | + DM = final | final vs round 2 | final vs original |
|---|---|---|---|---|---|---|
| E1 5x5 1ecd567 k <= 10 | 0.55 | 0.41 | 0.47 | 0.46 | 1.19x | 74x |
| E2 5x5 1cd5567 k <= 10 | 0.50 | 0.60 | 0.65 | 0.43 | 1.18x | 73x |
| E3 5x6 34a9e647 k <= 11 | 3.20 | 2.43 | 2.42 | 2.21 | 1.45x | 56x |
| E4 6x6 eae7d5343 k = 11 | 0.88 | 0.78 | 0.69 | 0.60 | 1.48x | 22x |
| E5 6x6 eae7d5343 k = 12 | 41.10 | 35.26 | 32.15 | 29.54 | 1.39x | 19.8x |
| T1 threshold c = 10 | 6.00 | 5.34 | 5.89 | 5.20 | 1.15x | 8.7x |
| T2 threshold c = 10 | 4.95 | 4.67 | 5.08 | 4.41 | 1.12x | 13.1x |
| T3 threshold c = 11 | 10.54 | 10.02 | 9.90 | 8.81 | 1.20x | 16.5x |
| T4 threshold m = 12 | 6.46 | 7.85 | 6.38 | 6.03 | 1.07x | 6.8x |
| T5 threshold m = 12 | 3.84 | 3.98 | 3.52 | 3.50 | 1.10x | 7.4x |

T4 and T5 are monotone (no NOT gates), so only DM applies there. The NB and PN columns of T1, T4, T5 are single runs.

4 threads (THREADS=4, mean of 2 runs, r3/fin4 and r3/r2i4, both binaries in the same session):

| benchmark | round 2 | final | final vs round 2 | final vs original single-thread |
|---|---|---|---|---|
| E1 / E2 | 0.165 / 0.174 | 0.142 / 0.140 | 1.16x / 1.24x | 241x / 224x |
| E3 | 0.831 | 0.581 | 1.43x | 211x |
| E4 | 0.244 | 0.194 | 1.26x | 68x |
| E5 | 10.60 | 7.41 | 1.43x | **79x** |
| T1 / T2 | 1.36 / 1.38 | 1.13 / 1.15 | 1.20x / 1.19x | 40x / 50x |
| T3 | 3.08 | 2.46 | 1.25x | 59x |
| T4 / T5 | 1.68 / 1.01 | 1.56 / 0.93 | 1.08x / 1.09x | 26x / 28x |

Cumulative on E5 against the original 586 s: **19.8x on one core, 79x on 4 threads** (round 1: 2.67x / 10.3x,
round 2: 14.3x / 59x).

### R3.4 Correctness (CHECKED, final binary with the defaults)

corr/compare_r3i.txt (run by `B=bin/exact_r3i P=r3i bash corr/run_r2.sh`): all 504 3x3 grids (1 thread and 3 threads
with small jobs): 0 differences; s4x4.tsv: 178 exact grids, 0 differences; the 13 n = 4 threshold classes: 0
differences. Benchmarks (1 and 4 threads, all variants above): the same UNSAT levels and optimal sizes, and the
refutations visit exactly the round-1/2 node counts (46,770 / 55,447 / 196,313 / 68,990 / 2,175,216), with each
step of R3.3 (NB, PN, DM switched on one after the other). All 39 circuits found in the round-3 benchmark runs
(T1 to T5, 1 and 4 threads, both binaries) re-checked on every cell by corr/checkcirc.py. NB/PN prune where the old
unate cover could give up after UCAP steps (no prune); on these benchmarks it never gave up, so the trees are equal.

### R3.5 What was tried and not kept

- PI: the same NB-style test after AND/OR placement, before info_ok. It never fired (F11 + NB had already removed those
  gates; the failing ones were NOT gates, which led to PN). Removed.
- PF (`PF=1`, still in the code): the part of F11 that does not depend on a non-absorbed candidate, computed once per
  prefix. Prunes a few candidates earlier, but E5 got slower (34.9 s vs 32.6 s). Off.
- NM: an extra mask for non-absorbed candidates at new slack 1: a few prunes, no time gain. Removed.
- A pairwise compatibility mask per node pair (as suggested): with DM, a pair (A, a) that fails is evaluated once
  per prefix A and then removed below it, which is what a per-pair mask would save at prefix length 1; a precomputed
  mask valid for all prefixes would have to hold for every I and O, which the F11 condition does not (it depends on
  the components). Not built. Most F11 evaluations left are at prefix length 0 and 1 (E4: 1.48M at length 0, 3.46M at
  length 1, 0.11M at length 2).

### R3.6 k = 13 on eae7d5343

MEASURED (fresh run, final binary, defaults): `THREADS=4 KMAX=13 UBLIM=0 exact gcr 6 6 eae7d5343 3600 13` refutes
k = 13 in **361.9 s on 4 threads** (round 2: 542.8 s; 1.50x), with exactly the same 72,175,106 nodes as round 2 (UNSAT,
lb = 14; r3/k13.out, r3/k13.err). Information checks fell from 497M to 110M, gates placed from 772M to 110M, unate
give-ups 0. ESTIMATED: single thread about 1,440 s (24 min; the 4-thread speed-up at k = 12 is 29.5 / 7.4 = 4.0x);
20 cores about 1.5 min per asymmetric 6x6 grid; k = 14 remains about 30x to 55x more (most of a day on one core).

### R3.7 Next steps

- Unate failures left (0.60M on E5) are AND/OR gates with budget 2 or 3, where NB is only a cover test; a conflict
  bound for b = 2 (two paid choices must hit every conflict) would catch part of them.
- The tree (2.18M nodes at k = 12) is unchanged in all three rounds; more speed needs a stronger node-level bound.


# Round 2 (07:28 to 08:50 UTC): the asymmetric case

Target: 6x6 eae7d5343, k = 12 refutation, single thread (219 s after round 1; aim 10x more). New code is in
package/rust/exact/src/main.rs, switched on with **F11=1 U1=1** (both default off in round 2, default on since round 3; the proofs are below
and the checks of R2.4 passed with both on). Versions kept in bin/: exact_r2i + main_r2i.rs = final.

### R2.0 Short answer

- eae7d5343 k = 12, 1 thread: **219.3 s -> 41.0 s (5.3x more; 14.3x over the original 586 s)**. Not the 10x asked for.
- eae7d5343 k = 12, 4 threads: **56.7 s -> 10.0 s (5.7x more; 59x over the original single-thread 586 s)**.
- 5x6 34a9e647: 11.6 s -> 2.72 s (1 thread, 45x over the original), 0.76 s on 4 threads (162x).
- Threshold grids, 1 thread: 1.8x to 4.6x more (T3, the slowest: 48.5 s -> 10.5 s).
- Same answers everywhere (R2.4); on the refutations the search visits exactly the same nodes as before
  (68,990 / 2,175,216 / 196,313 / 46,770 / 55,447): every new rule only removes work that the old information
  check would have rejected anyway.
- k = 13 on eae7d5343 is now feasible: MEASURED refutation in 543 s on 4 threads (so lb = 14 for this grid);
  ESTIMATED about 37 min on one core (R2.6).

### R2.1 What the profile said at the start

Per DFS node about 150 gates were placed and 350 operand sets generated; 96 % of the placed gates failed the
information check, mostly with new slack 1 and 2. Transposition table: the greedy normal form fixes the gate
order, so an ordered state never repeats; as unordered sets of node tables only 14,219 of about 80,000 nodes at
k = 11 repeat an earlier set, so a table would save at most 18 % of the nodes before its own cost. Not built.

### R2.2 The new rules and their proofs

Notation (as in section 3). I = the current components (in_info), O = the other nodes ("outside"). A gate g with
operation AND or OR reads the operand set A; A_abs = operands that leave I (absorbed), A_out = A ∩ O, the
remaining operands stay in I. After g: I' = (I \ A_abs) ∪ {g}, O' = O ∪ A_abs, new slack s' = slack minus the
number of operands that do not lower the component count. part = the gate table so far (AND: intersection of the
operand tables, OR: union). A pair (p, q) has f(p) = 1, f(q) = 0; a node w up-separates it if w(p) = 1, w(q) = 0
and fun-separates it if w(p) != w(q). uf(X) / um(X) = pairs no node of X fun- / up-separates.

The information check at slack s' (info_ok2, unchanged) passes iff
 (i) uf(I') has a fun-cover by <= s' nodes of O', and
 (ii) um(I') has an up-cover by <= s' nodes of O', or [NOT gates allowed, s' >= 1, uf(I') has a fun-cover by
      <= s'-1 nodes of O', and the unate cover of all pairs by I' (oriented) plus s'-1 paid nodes exists].

**F11 (operand-level information check, generalises F4, F7, F8, F9).** While the operands are chosen, with the
prefix A (last operand just added) and sn = slack - (non-reducing operands so far) <= F11MAX (default 4), let
R = I \ A_abs and
  Uf = { pairs no node of R fun-separates, whose two cells are both outside part (AND) / both inside part (OR) }
       ∪ ( uf(I) \ fun(A_out) ),
  Uu = { pairs no node of R up-separates, whose one-cell is outside part (AND) / whose zero-cell is inside part (OR) }
       ∪ ( um(I) \ up(A_out) ),
  C  = O ∪ A_abs.
The prefix and every extension of it are skipped unless: Uf has a fun-cover by <= sn nodes of C, and (Uu has an
up-cover by <= sn nodes of C, or [NOT allowed, sn >= 1 and Uf has a fun-cover by <= sn-1 nodes of C]).

Proof. Take any completion A* ⊇ A of the gate with final new slack sn - j (j >= 0 further operands that do not
lower the count, the set Z; the others are absorbed and lower it), and suppose it passes the information check.
(a) Uf minus fun(Z ∩ O) ⊆ uf(I'*). First set: R* = I \ A*_abs ⊆ R separates none of these pairs; the final table
part* ⊆ part (AND) or ⊇ part (OR), so g is 0 on both cells (AND) or 1 on both (OR) and does not separate them.
Second set: a pair of uf(I) is separated by no node of I; if g separated it, some operand would (AND: g(x) = 1
means every operand is 1 at x, g(y) = 0 means some operand is 0 at y; that operand separates; OR symmetric), so an
operand in O, i.e. in A_out ∪ (Z ∩ O). Same for Uu \ up(Z ∩ O) ⊆ um(I'*) (AND: one-cell outside part* means
g(p) = 0; OR: zero-cell inside part* means g(q) = 1; second set as before with up-separation).
(b) Nodes of O'* = O ∪ A*_abs that are not in C are absorbed operands added later; they lie in R and in I, so they
separate no pair of Uf or Uu (first sets: by definition of R; second sets: subsets of uf(I), um(I)).
(c) Hence a cover of uf(I'*) by <= sn - j nodes of O'*, plus the <= j nodes of Z ∩ O, gives a cover of Uf by
<= sn nodes of C (drop the useless nodes of (b)); the same for Uu and for the sn-1 cover of the NOT branch.
So the information check of any completion implies the F11 condition, and a prefix that fails it has no
completion that passes. Inputs are handled the same way (an unread input is in I; reading it removes it).

Implementation (cost per candidate O(words)): for each operand prefix the data GL holds bit planes
cf[k], cu[k] = pairs that at least k+1 nodes of R separate (k = 0..3; removing an absorbed operand a gives
new[k] = old[k+1] ∪ (old[k] \ sep(a)); the top plane saturates, which can only over-estimate the separated pairs,
i.e. make Uf, Uu smaller: weaker, still sound), remf / remu = uf(I) \ fun(A_out), um(I) \ up(A_out), and the pair
sets "p outside part" / "q outside part" (AND; "inside" for OR), kept by OR-ing per operand the sets rin(w) / cin(w)
(pairs whose one-cell / zero-cell is in w's table, stored with each node's pair covers). Covers with <= k nodes
are an exact search (choose a node covering the first uncovered pair; for k = 1 it must also cover the last one).
For the operands that do not lower the count when the new slack becomes 0, the condition "Uu empty" is turned
into a node mask (pairs of R-unseparated pairs need the one-cell inside the gate table (AND) / the zero-cell
outside (OR); the operand must cover remu and remf), so these candidates are not even generated.
NI (the per-node data, and with it F11) was only built for slack <= INFOMAX; with F11 on, INFOMAX defaults to 4
(the information check itself is valid at any slack); this is what helps the threshold grid T3, whose SAT level has
slack-4 nodes with 448M unpruned operand choices before.

**U1/U2 (bounds inside the unate cover).** State of the unate search: pairs still uncovered, free nodes
(unoriented nodes of I'), budget b of paid (node, orientation) choices. Pairs that no free node covers in either
orientation can only be covered by paid choices. b = 0: none may exist (old code). b = 1: one (node, orientation)
must cover all of them: a node in the intersection of their up-masks or of their down-masks. b = 2: the first such
pair is covered by one of the two choices (w, o); for each, the rest must be covered by one choice. These are
necessary conditions of the same search, so returning "no cover" early is the search's own answer (the only
difference: the old search could give up after UCAP steps and then not prune; the bound can only add correct
prunes). With INFOMAX = 4 the budget is <= 3; b = 3 has no bound. A pre-check before the search computes these
from bit planes over the free nodes (and, for b = 0, rejects a free node that is the only cover of one pair
upward and of another downward). ucover steps on eae7d5343 k = 12: 2.67e8 -> 4.0e7 (U1/U2) -> 2.5e7 (with the pre-check).

**F8, F9, F10 (intermediate steps, superseded by F11; kept as switches).** F8: new slack 1, ONE node of C must
up-separate all surely lost up-private pairs (keys: AND one-cell outside part, OR zero-cell inside part) and
um(I) \ up(A_out), unless the NOT branch is still possible. F9: the same with two nodes at new slack 2. A first
F9 used a 2-hitting set over the keys, which is not a valid 2-cover condition (one key's pairs may be split over two
nodes); it changed the node count (68,946 instead of 68,990), was found by that check and replaced by a pair-level
2-cover before any result was taken. F10: F8 plus the fun-cover condition. F11 contains all of them: a surely lost
private pair of an absorbed operand has no separator in R.

### R2.3 Factor of each change (1 thread, seconds)

Measured on the same 4-core machine with 2 to 4 runs at a time (runbench.sh; r2/<dir>/times.tsv). Short runs
(< 2 s) vary by about 15 % between runs; the E5 column is the reliable one.

| change (cumulative) | E5 eae k=12 | E4 eae k=11 | E3 5x6 | T1 | T2 | T3 | T4 | T5 | E1 | E2 |
|---|---|---|---|---|---|---|---|---|---|---|
| round 1 final (v6) | 219.3 | 5.0 | 11.6 | 10.4 | 10.4 | 48.5 | 16.6 | 11.5 | 1.39 | 1.18 |
| F8 (slack 1, F8=1) | 174.7 (1.26x) | 3.28 | 8.35 | 10.4 | 10.8 | 56.2 | 15.6 | 10.9 | 1.12 | 1.36 |
| F8+F9 (slack 2) | 137.7 (1.59x) | 2.64 | 7.51 | 9.9 | 11.8 | 52.6 | 12.1 | 8.9 | 1.64 | 1.31 |
| F11 (replaces F8-F10; INFOMAX 3) | 62.3 (3.5x) | 1.46 | 4.21 | 5.6 | 5.8 | 38.5 | 5.55 | 3.79 | 0.68 | 0.82 |
| + U1/U2 | 43.1 (5.1x) | 0.90 | 3.26 | 6.25 | 5.14 | 38.4 | 6.34 | 3.93 | 0.54 | 0.58 |
| + unate pre-check, INFOMAX/F11MAX 4 = final | **41.0 (5.35x)** | **0.91** | **2.72** | **5.87** | **5.07** | **10.5** | **6.06** | **3.79** | **0.45** | **0.66** |
| final vs v6 | 5.35x | 5.5x | 4.3x | 1.8x | 2.1x | 4.6x | 2.7x | 3.0x | 3.1x | 1.8x |
| final vs original baseline | 14.3x | 14.4x | 45x | 7.7x | 11.4x | 13.8x | 6.7x | 6.8x | 76x | 47x |

(E5 of the F11 row: F11MAX 3, PROF=1, r2/e5_m3; with F11MAX 2: 68.5 s.) Single-thread k = 11 on eae7d5343 alone
(min of 5 runs, user time): v6 4.34 s, F11 0.97 s, final about 0.75 s.

4 threads (THREADS=4, r2/fin4): E5 10.0 s (v6: 56.7 s; original 586 s single-thread: 59x), E4 0.23 s, E3 0.76 s,
E1 0.15 s, E2 0.16 s, T1 1.14 s, T2 1.28 s, T3 2.60 s (v6: 33.2 s), T4 1.49 s, T5 0.93 s.

Where the time goes now (callgrind, eae7d5343 k = 12, first 14e9 instructions): operand enumeration 34 %,
F11 covers 17 %, unate cover 14 %, per-node data 11 %, the rest (place, set_cover, masks) 24 %. The tree itself is
unchanged (2,175,216 nodes); gates placed fell from 384.7M (177 per node, v6) to 19.6M (9.0 per node), information
checks from 139M to 11.6M, unate-cover steps from 2.67e8 to 2.5e7 (same 5.0M unate calls).

### R2.4 Correctness (CHECKED, final binary with F11=1 U1=1)

corr/compare_r2i.txt: all 504 3x3 grids (1 thread, and 3 threads with small jobs): 0 differences; s4x4.tsv: 178
exact grids, 0 differences; the 11 partial 4x4 grids: same values as round 1; the 13 n = 4 threshold classes: 0
differences from the r12 table. Benchmarks with 1 and 4 threads: same UNSAT levels and the same optimal sizes;
node counts of all refutations equal to round 1 (1 thread); all 35 circuits found in round 2 re-checked on every
cell by corr/checkcirc.py (plus the solver's own check). Intermediate binaries (F11 alone, F11+U1) passed the same
suite (corr/compare outputs r2e, r2f).

Slack 4 (INFOMAX 4, F11MAX 4) is checked the same way on the threshold grid T3, whose k = 11 level has slack-4
nodes: the round-1 algorithm with INFOMAX=4 and the final one visit the same nodes (k = 10: 398,361 UNSAT;
k = 11: 377,932 nodes up to the same first circuit). Of the T3 gain, INFOMAX=4 alone gives 48.5 s -> 31.0 s, F11 on
top 10.4 s (r2/t3_*.err).

### R2.5 What was tried and not kept

- Transposition table: not built (R2.1).
- F10 (F8 plus the fun-cover): +4 % over F8+F9, superseded by F11.
- A bit-plane version of the whole unate search (branch on the pair with fewest free covers): 2.6x fewer steps,
  same time; only its pre-check was kept. A greedy "k+1 pairwise disjoint pairs" quick-fail in the cover search:
  slower. Early stop of the MRV scan in the unate cover: within noise.
- 3 instead of 4 count planes in GL: the same prunes up to 0.01 %; 2 planes lose 60 % more gates to the info check.

### R2.6 k = 13 on eae7d5343

MEASURED: `F11=1 U1=1 THREADS=4 KMAX=13 exact gcr 6 6 eae7d5343 3600 13` refutes k = 13 in **542.8 s on 4 threads**
(72,175,106 nodes: 33x the nodes and 54x the time of k = 12; r2/k13.out, r2/k13.err). With k <= 12 refuted before,
the solver's lower bound for this grid is now c >= 14 (one run, not independently confirmed; the rules it uses were
checked node for node at k <= 12 and at slack 4 on T3).
ESTIMATED: single thread about 2,200 s (37 min; the 4-thread speed-up at k = 12 was 4.1x); 20 cores about 2 to 3
min; the round-1 solver would need about 3 h single-thread (219 s x 54). So k = 13 is now feasible: about 37
core-minutes per asymmetric 6x6 grid. The next level would again cost roughly 30x to 55x more (k = 14: about a day
single-thread per grid, ESTIMATED), so it is not for routine use.

### R2.7 Next steps that look worth it

- The search tree is now the cost (2.18M nodes at k = 12, all needed under the present bounds): what is left per
  node is the operand enumeration (34 %), the F11 covers (17 %) and the unate cover (14 %). About 4.8M of the
  information-check failures left at k = 12 are unate-cover failures (NOT branch); an operand-level version of the unate
  condition (like F11 for the monotone part) is the next candidate.
- A node-level bound that is stronger than the cover bound (the remaining gates are new nodes, not outside nodes)
  would shrink the tree itself; not attempted in this round.


# Round 1 (06:04 to 07:28 UTC)

## 0. Short answer

- Single core, same results: **2.6x on asymmetric grids** (6x6 eae7d5343 k = 12: 586 s -> 219 s),
  **2.2x to 5.5x** on the threshold-grid c/m runs, **10x to 26x** on the hard symmetric 5x5/5x6 refutations
  (34a9e647: 123 s -> 11.6 s; 1ecd567: 34 s -> 1.4 s).
- 4 cores (MEASURED): 10.3x on eae7d5343 k = 12 (586 s -> 56.7 s), 47x on 34a9e647, 75x to 87x on the 5x5 pair,
  4.4x to 19.5x on the threshold grids.
- 20 cores (ESTIMATED, not measured: there is no 20-core machine here): about 45x on eae7d5343 k = 12,
  about 180x on 34a9e647, 40x to 90x on the threshold grids.
- **100x is reached only on the symmetric hard grids (the 5x5 pair at 4 cores already, 34a9e647 at about
  8 or more cores). It is NOT reached for the asymmetric 6x6 k = 12 refutation (about 45x on 20 cores) nor for
  the threshold grids.** The d3 SAT calls gain 1.4x to 2.5x from a solver switch (kissat 4.0.4 via python-sat).
- Correctness: identical c and m on all 504 3x3 grids, all 178 exact 4x4 grids of s4x4.tsv, the 13 n = 4
  threshold classes, and all 10 exact-solver benchmarks (same UNSAT levels, same optimal sizes); every found
  circuit re-checked on all cells by an independent Python checker. Except where symmetry breaking removes
  symmetric copies, the new search visits exactly the same nodes as the old one (node counts equal).

## 1. Benchmark set (bench.txt) and baseline

bench.txt lists 14 fixed runs. Exact solver: `KMAX=.. UBLIM=0 exact gcr r q hex 3600 kstart` (E) and
`UBLIM=0 exact c|m perm 3600 0` (T, threshold grids of r12/exact/results.tsv that took 25 to 140 s; T1-T3 are c,
T4-T5 are m, all solved from k = 1 up to the optimum). d3: `python3 py/d3.py 6 6 hex 19 t` (D, six3 task 1 calls).
Runner: runbench.sh (one line per run into <dir>/times.tsv).

Baseline = six3/package/rust/exact binary as shipped, and CaDiCaL 1.5.3 for d3. MEASURED in base/run (2 runs at a
time) and baseq/run (alone; used where available, the difference was under 6 %).

## 2. Profile of the old solver (eae7d5343, k = 12, and 1ecd567, k = 10)

- The old binary's own counters (six3/eae_exact.err): 2.18M nodes, 5.0M unate-cover calls, **2.25e9 unate-cover
  steps** (450 per call, each step a loop over all nodes), 22 calls hit the 20,000-step cap (no pruning there).
  This was the largest single cost.
- New counters (PROF=1, VERBOSE=1): per DFS node about 85 gates are placed and about 350 operand choices are
  generated; 96 % of the placed gates are then rejected by the information check, almost all by its first part
  (functional cover), mostly with new slack 1 (k = 11: 3.0M of 4.8M checks) and 0. Valgrind/callgrind on the
  new code: operand enumeration about 30 %, the information check and its covers about 25 %, set_cover 12 %,
  place 8 %; no single hot spot is left.
- Node count per depth (eae7d5343 k = 11): 1, 170, 3734, 18494, 30415, 14821, 1355: the tree is shallow and
  wide; the slack (budget for non-merging steps) at the root is only 2 to 3 for these grids.

## 3. Changes and the factor each gave (single core)

All in package/rust/exact/src/main.rs. Factors are on the named benchmark, same machine.

| change | what | effect |
|---|---|---|
| F1/F2 | MRV branching for the set covers (per-pair node bitmasks, lazily kept); unate cover as DPLL (unit pairs first, failed free orientation flipped for the siblings) | unate steps 2.25e9 -> 2.7e8 on E5, 0 cap hits. 1ecd567 k = 10: 34 -> 30 s (the cover was cheap there) |
| F4 | new slack 0: every pair that only one absorbed operand separates must survive the gate; this is a pairwise condition (P1(a) inside table(b) for AND, Q0(a) outside table(b) for OR), checked during operand enumeration and later enumerated as a compatibility graph | 1ecd567 k = 10: 30 -> 14 s |
| F3 | exact component count for input operands inside the enumeration (the last unread x or y does not lower the count) | 14 -> 11.3 s |
| (F5) | sure-lost private pairs when the new slack is <= 1 | prunes 8M gates on E4, but costs as much as it saves; off by default (F5=1) |
| F6 | symmetry breaking: automorphisms of the grid (row/column permutations fixing the target, plus transposed ones for square grids) act on circuits; each gate table must be the smallest in its orbit under the automorphisms that fix all earlier gate tables. Proof: take the circuit whose canonical (greedy) table sequence is lexicographically smallest in its orbit; for any automorphism fixing the first d-1 tables, the greedy sequence of the mapped circuit starts with the same tables and its d-th entry is at most the image of the d-th table, so the image is never smaller | 1ecd567 13.5 -> 1.4 s (group of order 16), 1cd5567 12.2 -> 1.6 s (20), 34a9e647 47 -> 11.3 s (8), threshold grids with a group of order 2: 1.5x to 2.2x, asymmetric grids: none |
| F7, Q | two cheap necessary forms of the information check: pairs no component separates can only be separated through operands outside I; quick check from node data before the full one | about 1.0x to 1.05x (within noise; kept because they never change the tree) |
| misc | per-depth buffers, word count adapted to the pair count, target-cpu=native | within noise |
| tried | INFOMAX 4/5 (no effect: slack <= 3 on these grids), profile-guided optimisation (no gain) | not used |

Combined single-core factors are in the table of section 5.

## 4. Parallel search

THREADS=n. The DFS is cut at depth 1 or 2 into prefix jobs (at least 64 per thread) on a shared stack. A worker
replays a prefix and searches below it. While any worker is idle, a busy worker hands over every subtree it
enters within 3 levels below its job's root as a new job (work donation; nothing is searched twice). A found
circuit stops all workers; the result is the same optimum (the level below is fully refuted first).

MEASURED on eae7d5343 k = 12 (2,175,216 nodes in every run): 1 thread 219.3 s, 2 threads 110.9 s (1.98x),
4 threads 54.5 to 56.7 s (3.87x to 4.02x, efficiency about 97 %). With 20 threads on the 4 cores the wall time is
57.6 s and the CPU time 223.6 s, i.e. the splitting into 15,000 jobs plus donations costs about 2 %.
A first version with a static job list (no donation) reached only 3.6x on 4 threads, and a simulation from its job
times gave 9x on 20 threads (largest job 18 s of 221 s); the donation removes that tail.

20 cores: ESTIMATED 17x (85 % efficiency) for refutations of 10 s or more single-threaded: the measured overhead
is 2 % and the 4-thread efficiency is 97 %; the rest is allowance for the initial split and the end of the run.
For levels that find a circuit (SAT), the parallel gain depends on where the circuit lies in the search order
(T3: only 1.46x on 4 threads; T1, T2: 4.3x and 3.5x).

In the pipeline, stage D already runs one class per core; threads per call (`--d-threads`) only help when few
classes reach stage D. So for pipeline throughput the single-core factor is what counts (2.6x for asymmetric
6x6, 10x to 25x for symmetric grids).

## 5. Results per benchmark

Times in seconds (wall). Baseline values marked * were measured alone, the others with one other run in parallel.
v2 = F1-F5, v3 = v2 + F6 (F5 off); final = v3 + F7, Q, work donation.

| id | benchmark | automorphisms | baseline | v2 | v3 | final, 1 thread | x1 | final, 4 threads | x4 | x20 (ESTIMATED) |
|---|---|---|---|---|---|---|---|---|---|---|
| E1 | 5x5 1ecd567 c, k <= 10 refuted | 16 | 34.2 | 13.5 | 1.4 | 1.39 | 24.6 | 0.39 | 87 | >= 87 (run < 0.5 s) |
| E2 | 5x5 1cd5567 c, k <= 10 refuted | 20 | 31.2 | 12.2 | 1.6 | 1.18 | 26.4 | 0.42 | 75 | >= 75 (run < 0.5 s) |
| E3 | 5x6 34a9e647 c, k <= 11 refuted | 8 | 122.9* | 47.0 | 11.3 | 11.6 | 10.6 | 2.60 | 47 | about 180 |
| E4 | 6x6 eae7d5343 c, k = 11 refuted | 1 | 13.1 | 4.5 | 4.7 | 5.0 | 2.6 | 1.23 | 10.7 | about 44 |
| E5 | 6x6 eae7d5343 c, k = 12 refuted | 1 | 586.0* | 219.6 | 225.8 | 219.3 | 2.67 | 56.7 | 10.3 | about 45 |
| T1 | threshold 0,2,1,3,4: c = 10 | 2 | 45.4 | 19.4 | 11.5 | 10.4 | 4.4 | 2.39 | 19.0 | 40 to 75 (SAT level) |
| T2 | threshold 1,0,3,2,4: c = 10 | 2 | 57.7 | 24.5 | 11.4 | 10.4 | 5.5 | 2.95 | 19.5 | 45 to 95 (SAT level) |
| T3 | threshold 1,2,0,4,3: c = 11 | 2 | 145.3* | 76.9 | 52.2 | 48.5 | 3.0 | 33.2 | 4.4 | 6 to 10 (SAT level) |
| T4 | threshold 0,3,4,2,1: m = 12 | 1 | 40.8 | 22.4 | 19.8 | 16.6 | 2.5 | 4.61 | 8.9 | about 40 |
| T5 | threshold 3,2,1,4,0: m = 12 | 1 | 25.8 | 13.3 | 12.4 | 11.5 | 2.2 | 3.37 | 7.6 | about 38 |

d3 SAT calls (size 19; the python-sat solver is now chosen by D3_SOLVER, default kissat404 with fallback to
cadical153). MEASURED, 4 calls at a time (d3x/cmp.tsv):

| call | CaDiCaL 1.5.3 (old) | CaDiCaL 1.9.5 | Kissat 4.0.4 |
|---|---|---|---|
| eb47de343 t3 | 72.5 | 46.0 | 14.5 |
| ef679d343 t3 | 82.4 | 49.4 | 50.6 |
| d72bdc343 t3 | 123.9 | 57.9 | 71.7 |
| f2fa9e647 t4 | 117.4 | 111.7 | 35.1 |
| db36ce143 t3 | 93.4 | 53.8 | 49.6 |
| dafada143 t4 | 107.8 | 20.7 | 17.7 |
| fb9b952c7 t3 | 101.8 | 51.5 | 42.9 |
| sum of the 7 SAT calls | 699 | 391 | 282 (2.5x) |
| eae7d5343 t2 (UNSAT) | 42.9 | 24.9 | 50.0 |

With 2 calls at a time (d3x/times.tsv vs base/run) the same calls gave 1.4x (kissat) and 1.2x (CaDiCaL 1.9.5)
on 3 SAT calls: SAT times vary a lot from call to call, so the honest range is 1.4x to 2.5x. No encoding change
was made.

## 6. Correctness (CHECKED)

corr/compare_v6.txt (final binary):
- all 504 non-trivial 3x3 grids, c and m, 1 thread and 3 threads (with small jobs to force splitting and donation):
  0 differences from the baseline binary; m - c histogram {0: 408, 1: 96} as in r12.
- s4x4.tsv: all 178 grids with exact values: 0 differences in c and m (4 threads). The 11 grids with only bounds
  there: all new values inside the bounds, and they are now exact: c/m = db70 7/10, b721 9/10, d721 8/10,
  da61 10/10, db61 9/10, eb71 9/11, e953 10/11, ca53 11/11, dc73 9/11, ed73 8/11, edb7 8/11 (exact by this
  solver; not independently confirmed).
- the 13 n = 4 threshold classes: c and m equal to the r12 table.
- benchmarks: same UNSAT levels and the same optimal sizes as the baseline in every run (1 and 4 threads);
  all found circuits (25) re-checked on all cells by corr/checkcirc.py (independent Python evaluator), besides the
  Rust check in the solver. Node counts equal to the baseline wherever symmetry breaking is inactive (E4, E5:
  68,990 and 2,175,216; the baseline E5 has 22 more nodes from its 22 unate-cover give-ups).
- pipeline smoke test (smoke_out, smoke_out2): 1ecd567, 1cd5567, 1dddde0 settle as before; stage D now takes
  1.4 to 1.9 s instead of 36 to 39 s.

## 7. What would give the next 10x

- Asymmetric 6x6 (the production case): the search now spends its time generating gates that the information
  check rejects (about 85 placed and 350 generated per node, 96 % rejected, mostly at new slack 1). The next step
  is to turn the slack-1 condition into a pairwise (graph) condition as F4 did for slack 0, so that rejected gates
  are never generated; F5 is a first, too expensive, attempt. A stronger node bound (fewer nodes) would be the
  other route: the 2.2M nodes at k = 12 are all needed under the present bounds.
- Run stage D on several machines: jobs are independent prefixes, so the split extends to more than one machine
  with a small driver (not written).
- Pipeline level: with the fast solver, 5x5/5x6 stage D costs 1 to 12 s, much less than the B2 depth-3 calls
  (2 x 120 s); `--d-first-secs 300` tries D before B2 (smoke test: 3 classes in 102 s wall instead of 327 s).
- d3: the solver choice is worth 1.4x to 2.5x; an encoding with symmetry breaking for the OR layer or an
  incremental encoding over t would be the next step (not tried).

## Files

- bench.txt, runbench.sh, order.txt: benchmark definition and runner; base/run, baseq/run: baseline;
  new1/run (v2), new3/run (v3), v6t1/run, v6t4/run (final, 1 and 4 threads), new4t4, new4t1q, new4t2, new5:
  parallel tests; simsched.py: job-schedule simulation.
- bin/: the binaries and sources of each version (exact_v2 ... exact_v6, main_v*.rs); base/exact_base: baseline.
- corr/: correctness lists, outputs, compare.py, checkcirc.py, compare_v6.txt.
- d3x/: d3 solver comparison; prof/: callgrind profiles.
- package/: the deliverable (drops into six3/package, same CLI; package/bench has bench.txt, runbench.sh and the circuit checker); package.tar.gz without build folders.
- Round 2: r2/ (f8, f89, f11, fin1, fin2 = final 1 thread, fin4 = final 4 threads, k13.*, t3_*, e5_*: single runs),
  corr/run_r2.sh + corr/compare_r2.py <prefix> (suite for any binary; outputs r2e, r2f, r2i = final),
  tmin.sh (min-of-n user time), bin/exact_r2a ... exact_r2i with main_r2*.rs (exact_r2i = round-2 final).
- Round 3: r3/ (pc/ = per-change E5 runs and e5.tsv; b_r2i, b_nb, b_pn, b_fin = 1-thread benchmark set per step;
  rep_* = repeats of T1/T4/T5; fin4, r2i4 = 4 threads; k13.* = fresh k = 13 run), corr/compare_r3i.txt (suite on the
  final binary), bin/exact_r3a ... exact_r3i with main_r3*.rs (exact_r3i = main_r3i.rs = final = package build;
  r3a NB, r3d/e +PN, r3f +DM, r3g PF, r3h/w restructure and constant-W loops).
- Round 4: r4/ (pc/ = E5 runs, e5f.tsv = final per-change table; m1, m4 = final benchmark set 1 / 4 threads; ro0_*, b_ro0 =
  RO off; fin1, fin4, b_ro1 = RO without RO1; ro1_1 = RO1 test run; k13m.* = fresh k = 13; notes_r4.md = this section),
  corr/compare_r4m.txt (suite, final), bin/exact_r4a ... exact_r4m with main_r4j.rs, main_r4m.rs (exact_r4m = main_r4m.rs =
  final = package build).
