# fast-exact: multi-core scaling on the 24-thread PC

Machine: AMD Ryzen 9 5900XT (16 cores, 32 threads), WSL2 distro with 24 logical CPUs (`.wslconfig processors=24`,
so WSL sees 12 cores x 2 SMT threads), nothing else heavy running (host idle before the run). Binary:
`rust/exact` of this directory at round 4, `cargo build --release` with `target-cpu=native`, all defaults.
Commands as in `bench/runbench.sh` (`KMAX`, `UBLIM=0`, `VERBOSE=1`), plus `THREADS=t`. Wall time of the whole
process (date before and after), 2 runs per cell; the table shows the mean. Nodes = sum of the per-level node counts
of the VERBOSE lines (equal to the node field of the ONE line).

## Wall time (s), mean of 2 runs, and speed-up against 1 thread

| id | benchmark | 1 thr | 4 thr | 8 thr | 16 thr | 20 thr | 24 thr | best speed-up |
|---|---|---|---|---|---|---|---|---|
| E1 | 5x5 1ecd567 c, k <= 10 | 0.273 | 0.085 (3.2x) | 0.103 (2.6x) | 0.113 (2.4x) | 0.124 (2.2x) | 0.139 (2.0x) | 3.2x at 4 |
| E2 | 5x5 1cd5567 c, k <= 10 | 0.280 | 0.088 (3.2x) | 0.102 (2.7x) | 0.114 (2.5x) | 0.124 (2.3x) | 0.142 (2.0x) | 3.2x at 4 |
| E3 | 5x6 34a9e647 c, k <= 11 | 1.363 | 0.372 (3.7x) | 0.218 (6.3x) | 0.168 (8.1x) | 0.175 (7.8x) | 0.362 (3.8x) | 8.1x at 16 |
| E4 | 6x6 eae7d5343 c, k = 11 | 0.406 | 0.124 (3.3x) | 0.079 (5.2x) | 0.070 (5.8x) | 0.074 (5.5x) | 0.078 (5.2x) | 5.8x at 16 |
| E5 | 6x6 eae7d5343 c, k = 12 | 18.969 | 4.830 (3.9x) | 2.543 (7.5x) | 2.185 (8.7x) | 1.625 (11.7x) | 1.520 (12.5x) | 12.5x at 24 |
| T1 | threshold 0,2,1,3,4 c = 10 | 3.103 | 0.718 (4.3x) | 0.362 (8.6x) | 0.263 (11.8x) | 0.266 (11.7x) | 0.268 (11.6x) | 11.8x at 16 |
| T2 | threshold 1,0,3,2,4 c = 10 | 2.570 | 0.697 (3.7x) | 0.386 (6.7x) | 0.271 (9.5x) | 0.309 (8.3x) | 0.297 (8.6x) | 9.5x at 16 |
| T3 | threshold 1,2,0,4,3 c = 11 | 5.766 | 1.515 (3.8x) | 0.771 (7.5x) | 0.540 (10.7x) | 0.547 (10.5x) | 0.522 (11.0x) | 11.0x at 24 |
| T4 | threshold 0,3,4,2,1 m = 12 | 3.380 | 0.914 (3.7x) | 0.491 (6.9x) | 0.343 (9.9x) | 0.334 (10.1x) | 0.371 (9.1x) | 10.1x at 20 |
| T5 | threshold 3,2,1,4,0 m = 12 | 1.831 | 0.508 (3.6x) | 0.286 (6.4x) | 0.226 (8.1x) | 0.223 (8.2x) | 0.271 (6.8x) | 8.2x at 20 |

Run-to-run spread (max/min - 1 over the 2 runs), largest cell: 41.8 %.

## Node counts

| id | expected (notes.md R4.3, 1 thread) | 1 thread | 4 thr | 8 thr | 16 thr | 20 thr | 24 thr | match at 1 thread |
|---|---|---|---|---|---|---|---|---|
| E1 | 26,033 | 26,033 | 26,071 | 27,620 | 27,620 | 27,620 | 27,620 | yes |
| E2 | 28,113 | 28,113 | 28,166 | 29,801 | 29,801 | 29,801 | 29,801 | yes |
| E3 | 111,532 | 111,532 | 111,564 | 111,594 | 111,594 | 111,594 | 117,015 | yes |
| E4 | 33,862 | 33,862 | 33,863 | 33,863 | 33,863 | 33,863 | 33,863 | yes |
| E5 | 1,241,607 | 1,241,607 | 1,241,607 | 1,241,608 | 1,241,608 | 1,241,608 | 1,241,608 | yes |
| T1 | 309,314 | 309,314 | 268,079/268,530 | 241,846/242,139 | 228,881/233,740 | 230,886/231,602 | 229,149/230,834 | yes |
| T2 | 269,472 | 269,472 | 269,422/269,663 | 269,457/269,727 | 264,236/266,585 | 259,307/261,184 | 253,691/255,597 | yes |
| T3 | 480,228 | 480,228 | 512,980/514,029 | 462,943/463,242 | 442,588/446,720 | 438,449/445,803 | 417,733/431,626 | yes |
| T4 | 290,920 | 290,920 | 288,683/288,739 | 287,253/287,735 | 276,133/282,661 | 277,231/278,410 | 271,230/274,466 | yes |
| T5 | 192,474 | 192,474 | 192,694/192,781 | 192,712/192,787 | 191,632/191,759 | 191,011/191,997 | 189,885/190,781 | yes |

Per-level answers (UNSAT/SAT by level) are the same at every thread count: yes.
- E1: 7:UNSAT,8:UNSAT,9:UNSAT,10:UNSAT
- E2: 7:UNSAT,8:UNSAT,9:UNSAT,10:UNSAT
- E3: 8:UNSAT,9:UNSAT,10:UNSAT,11:UNSAT
- E4: 11:UNSAT
- E5: 12:UNSAT
- T1: 7:UNSAT,8:UNSAT,9:UNSAT,10:SAT
- T2: 7:UNSAT,8:UNSAT,9:UNSAT,10:SAT
- T3: 7:UNSAT,8:UNSAT,9:UNSAT,10:UNSAT,11:SAT
- T4: 9:UNSAT,10:UNSAT,11:UNSAT,12:SAT
- T5: 9:UNSAT,10:UNSAT,11:UNSAT,12:SAT

Node count notes: at 1 thread every benchmark matches notes.md exactly. With more threads the refutations E1 to E5
count a few extra nodes (E1/E2 up to +6.1 % at >= 8 threads, E3 +4.9 % at 24 threads, E4/E5 +1 node), always with the
same answers; this looks like work counted twice at job split or donation, not a different search. Worth a check.
T1 to T5 stop at the first circuit, so their counts depend on the thread schedule (expected to vary).

## E5 at k = 13 (KMAX=13, kstart 13), one run each

| threads | wall s | solver s | nodes | answer |
|---|---|---|---|---|
| 20 | 74.15 | 72.45 | 48,603,785 | k = 13 UNSAT |
| 24 | 68.56 | 66.75 | 48,603,785 | k = 13 UNSAT |

Cloud reference: 349.6 s on 4 threads, 48,603,784 nodes (1 node fewer here, as for E5 at k = 12 with >= 8 threads).

## Same-machine baseline: original six-verify solver

`rust/exact` (round-5 version), release build (target-cpu=native), `KMAX=12 UBLIM=0 VERBOSE=1
exact gcr 6 6 eae7d5343 3600 12`, 1 thread, one run: **390.0 s wall (377.3 s in the solver), 2,175,238 nodes,
k = 12 UNSAT.** (notes.md gives 2,175,216 nodes for the round-1 to round-3 tree; the original binary counts 22 more.)

| E5 (eae7d5343, k = 12) on the 24-thread PC | time | factor vs original, 1 thread |
|---|---|---|
| original six-verify, 1 thread | 390.0 s | 1x |
| fast-exact round 4, 1 thread | 18.97 s | 20.6x |
| fast-exact round 4, 16 threads | 2.19 s | 178x |
| fast-exact round 4, 24 threads | 1.52 s | 257x |

## Reading

- Long refutations scale: E5 12.5x on 24 logical CPUs (12 cores + SMT), 11.7x at 20; k = 13 refutes in 69 s on 24
  threads (5.1x faster than the cloud 4-thread run).
- The threshold benchmarks (0.2 s to 6 s) reach 8x to 12x at 16 to 24 threads.
- Runs under 0.3 s (E1, E2, E4) do not gain past 4 to 8 threads; start-up and job splitting dominate. E3 is slower at
  24 threads than at 16 (0.36 s vs 0.17 s, both runs) with 5 % more nodes.
- For a pipeline over many classes, one class per core at 1 thread still gives the most throughput (near-linear over
  classes); THREADS pays off only for single long refutations such as k = 13.

