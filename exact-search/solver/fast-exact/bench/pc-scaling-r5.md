# fast-exact round 5: multi-core scaling on the 24-thread PC

Machine as in pc-scaling.md (Ryzen 9 5900XT, WSL2 with 24 logical CPUs = 12 cores x 2 SMT, host idle).
Binary: rust/exact at commit 3376630 (round 5), `cargo build --release` with the package setting
`target-cpu=x86-64-v3`, all defaults (JOBS_PER_THREAD=16, DON_MINSLACK=2). Run: `bash bench/pc20.sh "1 4 8 16 20 24"`
(one run per cell, wall time from bash `time`), plus k = 13 at 24 threads and a 3-run tuning sweep (below).
The raw outputs (pc_out/: summary.tsv, per-run .out/.err, sweep3.tsv) are not included; they are available on
request. The tables below and pc/scale.tsv carry the numbers.

## Wall time (s), round 5, and factor against round 4 at the same thread count

Round 4 numbers are the means of 2 runs from pc-scaling.md (same machine, target-cpu=native build).

| id | 1 thr | 4 thr | 8 thr | 16 thr | 20 thr | 24 thr | r5 speed-up 1 -> best |
|---|---|---|---|---|---|---|---|
| E1 | 0.161 (1.70x) | 0.051 (1.67x) | 0.039 (2.64x) | 0.055 (2.05x) | 0.095 (1.31x) | 0.106 (1.31x) | 4.1x at 8 |
| E2 | 0.169 (1.66x) | 0.053 (1.66x) | 0.039 (2.62x) | 0.082 (1.39x) | 0.091 (1.36x) | 0.101 (1.41x) | 4.3x at 8 |
| E3 | 0.815 (1.67x) | 0.220 (1.69x) | 0.141 (1.55x) | 0.129 (1.30x) | 0.140 (1.25x) | 0.152 (2.38x) | 6.3x at 16 |
| E4 | 0.163 (2.49x) | 0.047 (2.64x) | 0.075 (1.05x) | 0.083 (0.84x) | 0.094 (0.79x) | 0.099 (0.79x) | 3.5x at 4 |
| E5 | 9.902 (1.92x) | 2.548 (1.90x) | 1.335 (1.90x) | 0.949 (2.30x) | 1.252 (1.30x) | 1.197 (1.27x) | 10.4x at 16 |
| T1 | 2.330 (1.33x) | 0.480 (1.50x) | 0.428 (0.85x) | 0.416 (0.63x) | 0.431 (0.62x) | 0.436 (0.61x) | 5.6x at 16 |
| T2 | 1.433 (1.79x) | 0.374 (1.86x) | 0.311 (1.24x) | 0.279 (0.97x) | 0.314 (0.98x) | 0.326 (0.91x) | 5.1x at 16 |
| T3 | 3.980 (1.45x) | 1.067 (1.42x) | 0.982 (0.79x) | 1.340 (0.40x) | 0.720 (0.76x) | 0.708 (0.74x) | 5.6x at 24 |
| T4 | 1.061 (3.19x) | 0.230 (3.97x) | 0.150 (3.27x) | 0.192 (1.79x) | 0.206 (1.62x) | 0.221 (1.68x) | 7.1x at 8 |
| T5 | 0.508 (3.60x) | 0.132 (3.85x) | 0.129 (2.22x) | 0.130 (1.74x) | 0.160 (1.39x) | 0.179 (1.51x) | 3.9x at 8 |

Single runs: cells under 0.2 s vary by up to about 40 % between runs (pc-scaling.md), so read the small
benchmarks as rough. T1 at 1 thread was the first T run after the E set (2.33 s wall, 1.60 s CPU).

## Node counts across thread counts (refutations)

| id | expected (README round 5) | 1 thr | 4 thr | 8 thr | 16 thr | 20 thr | 24 thr | all equal |
|---|---|---|---|---|---|---|---|---|
| E1 | 4,137 | 4,137 | 4,137 | 4,137 | 4,137 | 4,137 | 4,137 | yes |
| E2 | 4,294 | 4,294 | 4,294 | 4,294 | 4,294 | 4,294 | 4,294 | yes |
| E3 | 15,903 | 15,903 | 15,903 | 15,903 | 15,903 | 15,903 | 15,903 | yes |
| E4 | 2,166 | 2,166 | 2,166 | 2,166 | 2,166 | 2,166 | 2,166 | yes |
| E5 | 150,475 | 150,475 | 150,475 | 150,475 | 150,475 | 150,475 | 150,475 | yes |

Round 5 fixes the round-4 multi-thread excess: every refutation now has exactly the README count at every thread
count. checkcirc.py re-checked all 30 circuits found by T1 to T5 (6 thread counts): all OK, sizes as at 1 thread.

## k = 13 on eae7d5343 (refutation, KMAX=13, kstart 13)

| threads | round 5 wall s | CPU s | nodes | round 4 wall s (48,603,785 nodes) | factor |
|---|---|---|---|---|---|
| 20 | 52.05 | 1,020 | 8,279,664 | 74.15 | 1.42x |
| 24 | 46.34 | 1,118 | 8,279,664 | 68.56 | 1.48x |

Cloud reference (README): 463.2 s on 2 threads. Node count matches the README (8,279,664).

## Same-machine factor against the original six-verify solver (E5, k = 12; original 390.0 s on 1 thread)

| version | E5 wall | factor |
|---|---|---|
| round 4, 1 thread | 18.97 s | 20.6x |
| round 5, 1 thread | 9.90 s | 39.4x |
| round 4, 24 threads | 1.52 s | 257x |
| round 5, 24 threads, defaults | 1.20 s | 326x |
| round 5, 24 threads, JOBS_PER_THREAD=2 | 0.84 s (median of 3) | 465x |

## JOBS_PER_THREAD / DON_MINSLACK

pc20.sh sweep (single runs) is in summary.tsv. Repeated with 3 runs per cell, 8 / 20 / 24 threads, plus
JOBS_PER_THREAD=8 and 2 (sweep3.tsv). Medians, seconds:

| setting | E1 8 / 20 / 24 thr | E3 8 / 20 / 24 thr | E5 8 / 20 / 24 thr |
|---|---|---|---|
| JPT=64 DMS=0 (round 4) | 0.074 / 0.089 / 0.100 | 0.150 / 0.295 / 0.303 | 1.718 / 1.203 / 1.142 |
| JPT=16 DMS=0 | 0.040 / 0.091 / 0.101 | 0.147 / 0.137 / 0.145 | 1.526 / 1.253 / 1.173 |
| JPT=16 DMS=2 (default) | 0.041 / 0.093 / 0.101 | 0.152 / 0.135 / 0.144 | 1.437 / 1.245 / 1.174 |
| JPT=8 DMS=2 | 0.041 / 0.058 / 0.068 | 0.148 / 0.136 / 0.146 | 1.446 / 0.922 / 0.875 |
| JPT=4 DMS=2 | 0.042 / 0.058 / 0.069 | 0.132 / 0.145 / 0.158 | 1.452 / 0.934 / 0.862 |
| JPT=4 DMS=3 | 0.044 / 0.059 / 0.068 | 0.136 / 0.153 / 0.158 | 1.463 / 0.945 / 0.872 |
| JPT=2 DMS=2 | 0.039 / 0.057 / 0.068 | 0.128 / 0.119 / 0.151 | 1.441 / 0.904 / 0.838 |

- Best: JOBS_PER_THREAD 2 to 8 with DON_MINSLACK=2. At 20 to 24 threads this makes E5 1.35x to 1.40x faster than the
  default 16 and E1 1.5x faster; at 8 threads all settings are within noise. JPT=2 was best or tied in 7 of 9 cells.
- DON_MINSLACK 0, 2 and 3 are within noise of each other at the same JOBS_PER_THREAD.
- JPT=64 (round 4 default) doubles E3 at 20 to 24 threads (0.30 s vs 0.14 s): the E3 slowdown at 24 threads in
  round 4 was this.

## Reading

- Round 5 is 1.9x faster than round 4 on E5 at 1 thread on this machine (9.90 s vs 18.97 s) and 1.3x at 24 threads
  with the defaults; k = 13 is 1.4x to 1.5x faster at 20 to 24 threads.
- E5 scales 8.3x at 24 threads with the defaults (10.4x at 16 threads in this single run; 11.8x with JPT=2 at 24):
  the tree is 8x smaller than in round 4, so a 1 s run has less to split.
- Short benchmarks (under 0.2 s at 1 thread after round 5: E1, E2, E4) peak at 8 threads.

- Regression to look at: the threshold benchmarks T1 to T3 (SAT levels, stop at the first circuit) are slower than
  round 4 from 8 threads up (T1 0.61x to 0.85x, T3 0.40x to 0.79x, single runs), while they are 1.3x to 1.8x faster
  at 1 to 4 threads. Not swept here; the round-4 defaults (JOBS_PER_THREAD=64, DON_MINSLACK=0) on T1 to T3 would
  show whether the new split causes it.
