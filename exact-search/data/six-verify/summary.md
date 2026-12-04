# Claim U verification on 5x6 and 6x6 classes (progress snapshot)

Snapshot: 2026-12-04T17:47:39+01:00. Machine: one 24-thread WSL distro, 20 pipeline cores, stage-D threads 1.
Package: ../../solver/fast-exact (pipeline + round-6 exact solver).
Pass 1: `pipeline.py --cores 20 --no-d`; pass 2: `--only-d --d-first-secs 300 --d-threads 1`, `--d-secs` 3600 (5x6) / 7200 (6x6).
Order: 5x6 pass 1, 5x6 pass 2, 6x6 pass 1, 6x6 pass 2. Status open = no certificate yet, NOT a counterexample.

## Run status

```
run start 2026-12-04T17:25:17+01:00 deadline 2026-12-06T17:25:17+01:00
5x6 pass1 start 2026-12-04T17:25:17+01:00
  exit 0 2026-12-04T17:42:07+01:00
5x6 pass2 start 2026-12-04T17:42:07+01:00
  exit 0 2026-12-04T17:44:24+01:00
6x6 pass1 start 2026-12-04T17:44:24+01:00
```

## collect.py

```
== 5x6: 5433 classes done, 0 missing
   status: {'settled-by-ub': 5428, 'settled-by-c_lb': 5}
   settled: 100.00 %   certificate failures: 0
   core-s per class: mean 3.8 median 0.0 max 494.9; total 5.67 core-hours
== 6x6: 0 classes done, 37995 missing
   status: {}
```
