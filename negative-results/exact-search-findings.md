# Exact-search findings on posted units (4 Dec 2026)

Status: **NEW**. Contributed by Leg0shii. Tools: [../exact-search/](../exact-search/README.md). Every result below is
a search or SAT result, **not** a Lean proof; none was filed. They are here so that nobody leases these units
expecting a circuit, and so that the refutation route in [../refutations/](../refutations/README.md) knows where to
look. Table numbers are the desk's decimal numbers, with the hex we passed to the solver.

## 1. Six-input "optimal N-gate circuit" units with a depth or NOT cap: false as written

Question: do the six-input units of the form "an optimal N-gate circuit with depth at most D" (or "with at most one
NOT") have a circuit that meets every condition?

Answer: no, for all 40 we ran (listed below). Where we relaxed the cap by one, the depth-capped ones needed one
more level than stated and the one-NOT ones a second NOT.

- UNSAT in both encodings of the PC batch (symmetry-reduced, and `--plain`: no symmetry breaking, unused gates
  allowed), 23 units: depth cap 4: 135919, 135923, 135924, 135929, 135932, 135934, 135935, 135937, 135938,
  135940, 135941, 135965, 135966; depth cap 5: 135930, 135931; one-NOT cap: 135856, 135863, 135864, 135866,
  135867, 135868, 135872, 135899.
- UNSAT in the symmetry-reduced encoding only (the plain run was not made), 16 units: depth cap 4: 135925,
  135928, 135954, 135956, 135957, 135959, 135960; depth cap 5: 135942, 135943, 135944, 135946, 135950, 135951,
  135952, 135953, 135967.
- From the sat6b.py runs only: 135878 (one-NOT cap).
- The PC batch used [sat6x.py](../exact-search/sixinput/sat6x.py) (CaDiCaL 1.9.5 via python-sat, on top of
  ../exact-search/solver/satx) with the cap as a constraint; every SAT model it reports is re-evaluated on all
  64 rows with depth and NOT count re-checked.
- Method: [sat6b.py](../exact-search/sixinput/) (python-sat), exact synthesis with the cap as a constraint, no
  symmetry breaking and dangling gates allowed (`SB=0`), so "UNSAT at k = N" covers every size up to N. Two
  encodings agreed on 135866, 135878, 135899.
- Sanity: with the cap relaxed by one, the same encoding finds a circuit, which is checked on all 64 rows.
  Example: 135899, table 18422537960096137386, has a 9-gate circuit with 2 NOTs (19 s), and none with 1.
- Semantics we used, read from the hub's `CircuitLowerBounds` definitions: every gate counts toward depth, NOT
  included. Our guess (not checked against the generator) is that the unit generator counted depth or NOTs a
  different way, which would explain why these units sat open while their prices rose.
- A Lean refutation was not attempted. For the depth-4, 8-gate case a DRAT proof alone was about 7.5 MB, far
  above the 512 KiB file limit, so this needs a hand-made argument or the hub's search pattern, not a SAT trace.

## 2. One-NOT six-by-six "find a circuit of at most K gates" units: caps at or below the minimum

Question: can the S6-ONE "find <= 13" / "find <= 14" units be won with a witness?

Answer: the ones we measured are false or need exactly the cap. The any-NOT minimum is a lower bound for one NOT.

| Unit | Table (hex) | Cap | What the search showed | Time |
|---|---|---|---|---|
| L-meta-133971 | 16285185663 (3caac367f) | one NOT, <= 13 | no AND/OR/NOT circuit with <= 13 gates, any NOTs: **false** | 346 s, 4 threads |
| L-meta-133977 | 17212435791 (401f0ed4f) | one NOT, below 15 | the merged `V_meta_125044__k15` proves value 15 for one NOT on this table: **false** | none (read the hub file) |
| L-meta-133914 | 3469223224 (cec82538) | one NOT, <= 14 | nothing with <= 13 gates (any NOTs); only 14 is left | 107 s, 19 threads |
| L-meta-134170 | 7677270100 (1c999d854) | one NOT, <= 14 | nothing with <= 12 gates; 13 and 14 not finished | 17 s, 1 core |

The site's note on the units we read gives 16 as the best known circuit. The two we closed sit below the true
minimum. So: screen each table up to K with the any-NOT search (one to six minutes per table on a few cores) before
a long witness search at K.

## 3. Five-by-five value and cap units

- L-meta-124074, table 29080773 (1bbbcc5): the exact search gives c = 13 (no circuit with 12, a 13-gate circuit found
  and checked). A value file still needs the lower-bound certificate, which we cannot produce.
- L-meta-19527 and L-meta-19703 ("at most 10"): both need exactly 11, so both are false as written.

## 4. SAT is not a faster route to refutations on grid tables

Measured on 5x5 grids, single core, deepest level both engines refuted: the SAT encoding (best of two, CaDiCaL) is
about 300 times slower than the exact search with NOT, and about 10,000 times slower monotone. The gap grows with
k. Details: [../exact-search/solver/satx/](../exact-search/solver/satx/README.md).

## 5. Six-input "find <= 11/12 gates" units (about 700 units)

Fence splitting (`fence.py`: one SAT call per level structure, over a process pool) found no 11-gate circuit for
L-meta-139142 in about 17 minutes on 4 cores; that is a timeout, not a refutation. On UNSAT instances the fence
split used 3 to 6 times more CPU in total than one monolithic call, so it only pays when you have many idle cores
and expect SAT. Extra "distinct gates" clauses made it slower (28.8 s against 21.0 s on the same instance).

## 6. Writing value files ourselves

We read how the merged `V_meta_*__kN` files are built (kernel search plus a per-table lemma DAG, the Apache-2.0
engine chain credited in their headers): [../exact-search/findings/lean-lowerbound-route.md](../exact-search/findings/lean-lowerbound-route.md).
We did not build a generator. Turning our search into such a certificate would need its pruning rules (information
bound, unate bound, read-once tests) proved in Lean first; we did not attempt that.
