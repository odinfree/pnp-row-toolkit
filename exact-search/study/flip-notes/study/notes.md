# Flip study: all minimal circuits before and after a single-cell flip (3x3, 4x4, 5x5 trial)

Folder: <workdir>/flip2/

## Method
- Solver: copy of r12/exact/ex (package/src/main.rs) plus mode `enum`: iterative deepening as before; at the first
  level k that has a solution the DFS keeps going and records EVERY normal-form (NF) circuit (pruning rules are necessary
  conditions, so they stay valid). Caps: 5000 circuits, time limit per grid per kind. Status per run: complete / capped /
  timeout (k exact, list partial) / timeout_nok (k not reached). Constants are allowed as targets (0 = AND(x_i,x_j), cost 1).
- "Circuit" = NF circuit: unbounded fan-in AND/OR (cost fanin-1), NOT cost 1, fan-out-1 same-op gates merged. So
  re-associations of one AND/OR chain count as one circuit. Node set = set of truth tables of the NF gates (output included).
- Symmetry: computed per class (row perms, col perms, transposition; 26 classes at 3x3, 192 at 4x4) and mapped to the
  actual grid by relabelling cells. Flips are always done on actual grids.
- Measures per (grid A, cell, kind): counts, best overlap / edit cost, extension (containment of node sets), NOT
  placement, core (= intersection of all node sets), and the smallest structural rewrite (below).
- Rewrite between C (of A) and C' (of A'): a node of C' is "kept" if its table is in C, "perturbed" if table XOR cell
  is in C, else "new". Cost = #new + #deleted nodes + rewired operands on matched nodes (one replace = 1) + op changes.
  The pair is chosen from the 40 best node-level candidates. Signature = the list of edits, operands named
  xu, yv (the flipped row/col literal), x*, y* (other literals), N (new node), K (kept node), D (deleted node), P (perturbed).
- Files: an3.json, an4.json (one record per flip and kind), rep3.md, rep4.md (full tables), rules34.txt.

## Validation
- Every enumerated circuit is expanded to fan-in-2 and checked on all n^2 cells in Rust (assert), and recomputed in
  Python (output table = target, cost = k, monotone circuits have no NOT, NF has no mergeable gate).
- Independent brute force (brute/src/main.rs: all fan-in-2 circuits, weak order rule only, then converted to NF):
  CHECKED on the 26 class reps + 30 random actual 3x3 grids, both kinds (112 grid/kind pairs, 541 NF circuits,
  including k = 7): identical k and identical SETS of NF circuits, 0 mismatches. (A full 512-grid run was started but
  stopped for time; no mismatch had been printed when it was stopped.)
- 3x3 c,m values agree with the known histogram (m-c in {0,1}).

## Coverage / caps
- 3x3: all 512 grids x 9 flips x 2 kinds, all enumerations complete (no cap, no timeout).
- 4x4: 192 classes. Limits: first 20 s, then 8 s, then 5 s per grid per kind (time budget). The 5000 cap was never hit.
  c: 156 complete, 18 timeout with exact k but partial list, 18 timeout without k. m: 186 complete, 1 partial, 5 no k.
  c not complete: 5433 8532 8653 8853 8873 9532 9631 9633 9643 9653 9661 9663 9753 9761 9762 9763 9766 9776 9973 9976
  a965 a973 a975 a977 b721 b751 b765 b774 b975 b976 b977 ca97 cb75 cb77 db71 f973 (hex, rows of 4 bits, row u = bits 4u..4u+3).
  m not complete: a965 b765 b976 ca97 db76 edb7. Tables below use only flips with complete lists on both sides
  (c: 2158 of 2640 usable flips, m: 2936 of 2954). This biases 4x4 c towards easier grids.

## Main numbers (full tables in rep3.md, rep4.md)
| | 3x3 c | 3x3 m | 4x4 c | 4x4 m |
|---|---|---|---|---|
| min circuits per grid: median / max | 4 / 38 | 2 / 29 | 4 / 78 | 4 / 288 |
| grids with a unique minimal circuit | 26% | 45% | 28% | 26% |
| core = output only (no shared internal node) | 72% | 67% | 60% | 76% |
| add: smallest rewrite <= 2 / <= 3 / >= 5 | 76/84/16% | 78/84/12% | 66/81/16% | 61/72/21% |
| remove: smallest rewrite <= 2 / <= 3 / >= 5 | 76/84/16% | 78/84/12% | 54/76/19% | 44/64/24% |
| add: some min C of A contained in some min C' of A' | 19% | 15% | 21% | 13% |
| remove: same | 13% | 13% | 4% | 5% |
| distinct rewrite signatures add / remove | 33/37 | 29/35 | 151/166 | 168/178 |
| 4x4 flips whose signature already occurs at 3x3 (add/remove) | - | - | 47/46% | 66/51% |
| composition (node-level, see below) holds | 77% | 83% | 74% | 76% |

## Findings
1. PROVED (by construction) and CHECKED (9216 records at 3x3): the smallest rewrite cost is symmetric: cost(A->A') =
   cost(A'->A) and the A'->A rewrite is the inverse (new <-> deleted, + <-> -). So "reversible" is automatic; the
   question is only whether a rule is short.
2. CHECKED 3x3 (all), 4x4 (2158 c / 2936 m flips): most flips are local. A rewrite of cost <= 3 exists for 84% (3x3)
   and 64-81% (4x4) of flips; the typical rewrite touches 2 nodes plus a path of about 1.2-1.7 nodes whose table changes
   exactly at the flipped cell. But a tail of 12-24% needs >= 5 edits, up to 16-17 edits at 4x4 (every minimal circuit
   of A' is globally different from every minimal circuit of A). The tail grows from 3x3 to 4x4, most on the monotone
   removal side (24% global at 4x4).
3. CHECKED: the strongest predictor of what a flip does is the change in the number of distinct rows plus distinct
   columns (twin classes). At 3x3 and 4x4, for both kinds and both directions, mean dk = k(A')-k(A) is close to that
   change: -2 -> about -1.6..-1.9, 0 -> about 0, +2 -> about +1.6..+1.9. Flips that split twins cost, flips that merge
   rows into twins save. Containment (A circuit inside an A' circuit) happens almost only when the flip creates a new
   distinct row AND column (+2: 48-80% when adding), and essentially never (0%) when the flip merges twins.
4. CHECKED: the rule list is short in frequency but long in variety. The most frequent rule types (same names at 3x3 and 4x4):
   - add: "OR-patch" O:+N ; new AND(xu,yv) (attach x_u AND y_v to an existing OR, not necessarily the output);
     "widen a literal" A:+N-x* ; new OR(x*,xu) (replace a literal x_w inside an AND by OR(x_w,x_u)), same with y;
     new AND(xu,yv) + new OR at top (the textbook output patch); add a literal xu/yv to an OR.
   - remove: inverses: drop an AND from an OR (O:-D ; del A), drop an OR from an AND (A:+x* -D ; del O, i.e. shrink
     OR(x*,xu) back to x*), and with NOT: insert NOT(xu) under an AND with yv; monotone: build an OR of the other x's.
   The top-5 rule types cover 34-57% of flips. The number of distinct signatures grows ~5x from 3x3 to 4x4 (33 -> 151 etc.),
   and only 46-66% of 4x4 flips use a signature already seen at 3x3. CONJECTURED: the rule set keeps growing with n;
   a fixed small rule list will not produce minimal circuits for all flips at 5x5. A fixed list does cover most cheap flips.
5. CHECKED: the textbook output patch (A OR (x_u AND y_v), cost 2) is the minimal change only when dk = +2:
   3x3 21% (c) / 26% (m) of additions, 4x4 29% (c) / 28% (m). Removal with the NOT patch (dk = +3) is minimal for
   3.5% (3x3) and 2.3% (4x4) of removals; monotone removal is far below its r+q-2 bound in almost all cases
   (dk >= 4 for 23 of 1463 4x4 removals).
6. CHECKED: monotone vs NOT. Monotone grids have more minimal circuits at 4x4 (max 288 vs 78) but fewer at 3x3; the monotone
   side changes more under flips at 4x4 (global rewrites 21-24% vs 16-19%, and removal containment only 5%).
   NOTs: min #NOT is unchanged for most flips (3x3 74%, 4x4 69% of removals, 78% of additions); a flip moves it by +-1 otherwise (+-2 in 8 4x4 cases).
   The SET of NOTed functions can be kept (some min C of A and of A' share it) in 82% (3x3), 66% (4x4 add), 46% (4x4 remove).
   NOT gates on internal nodes occur (e.g. the A:+N-D ; new:N(x*) rule replaces a subcircuit by NOT of a literal).
7. CHECKED: the core is nearly empty: for 60-76% of grids no internal node is common to all minimal circuits, and
   core(A) and core(A') share an internal node in only 1-12% of flips. What IS stable: in 98-100% of flips the core of A'
   contains core(A) XOR cell, i.e. the output with the cell flipped. So there is no invariant skeleton; invariance lives in
   "which cells change", not in the gates.
8. Composition (two flips in a row; node-level distance, kept or perturbed nodes; random samples: 3x3 500, 4x4 300):
   there is a middle circuit that is simultaneously a best target of flip 1 and a best source of flip 2 in 77% (c) /
   83% (m) of 3x3 cases and 74% / 76% of 4x4 cases; in the rest the composed route costs on average 2-3 more node edits than the two separate optima (about 2 at 3x3, 2.9 at 4x4).
   CHECKED, approximate measure (node level, not operand level).

## Is it chaos?
Not pure chaos, not a clean law. Plain answer with numbers: about 3/4 of flips are a 1-3 edit local rewrite of some
minimal circuit (the cheap rules above), the cost change is well predicted by the twin-class change (finding 3), and the
rewrite is exactly reversible. But the minimal circuits themselves are not stable objects: no common core, containment in
only 4-21% of flips, and 12-24% of flips force a global redesign. From 3x3 to 4x4 the local share drops (84% -> 64-81%) and
the number of rule types grows 5x. CONJECTURED for 5x5: the twin-class law and the top rule types carry over; the local
share keeps dropping and the rule list keeps growing.

## Transform section (extra question)
(1) Smallest rewrite per flip: recorded in an3.json / an4.json (fields rw_cost, rw_sig, rw_stats). Examples:
 identity 4x4 (0x8421) remove (0,0): O:-D ; del AND (drop the AND(x0,y0) term). Add (0,1): A:+N-y* ; new OR(y*,yv),
 i.e. inside the AND that produces row 0's cell, the column literal y_0 is replaced by OR(y_0, y_1) (widen-literal rule).
(2) Clusters (top types, counts at 4x4 add c / m): OR-patch 191/317, widen literal 149/268, output patch 112/76,
 add literal to OR 35/29 (+16 swap literal). Remove: inverses (drop AND term 100/166, shrink OR 104/222 ...).
 Flips with no cheap rule (cost >= 5, i.e. every minimal circuit of A' differs globally): 3x3 16%/12%, 4x4 add 16%/21%,
 remove 19%/24% (c/m). Lists: records with rw_cost >= 5 in an4.json.
(3) Reversibility: automatic (finding 1). Composition: finding 8.
(4) Rule list growth: 3x3 -> 4x4 grows from ~30-37 to ~150-178 signatures; 47-66% of 4x4 flips use a 3x3 signature
 (rules34.txt). 5x5: not measured (the trial neighbourhood did not finish in the time budget, see below). Plainly: the
 rule set grows with size; a stable rule set exists only for the cheap majority.

## 5x5 trial (cost estimate) and package
Runs on 1 core (2 other jobs on the machine), limit 30-40 s per grid per kind:
- threshold t=0,1,2,3,4 (1f79c61): m=9 complete 21 circuits 0.46 s; c=8 complete 2 circuits 0.25 s.
- threshold t=0,1,4,3,2 (1f49c61): m=8, 18 circuits 0.04 s; c=8, 18 circuits 0.38 s.
- flipped neighbours: m k=10 complete in 1.3-1.8 s; c k=9 complete in 7-11 s; c k=10 NOT complete in 30 s (16-18 circuits
  found); one grid (149c60f) reached neither c nor m level within 30 s.
Estimate: per class, m costs seconds; c costs ~10 s at k=9 and from several minutes to over an hour at k >= 10 (the full
level must be exhausted; the level-k tree is about 10x the level k-1 tree). Random twin-free 5x5 grids typically have
c >= 10, so plan 10-60 min per class for c. 1879 classes x ~30 min ~ 900 core-hours worst case; with a 600 s limit per
kind: <= 1879 x 20 min = 630 core-hours, ~40 h on 16 cores. Recommended: run the 333 bases first (they come first in
classes5.txt), then the flips; m alone (`--kinds m`) takes about 1-2 core-hours for everything.
Package: <workdir>/flip2/package/ (README.md has commands).
---- full tables ----
### 3x3, all 512 grids x 9 flips

#### kind c (with NOT); pairs 4608, both sides complete enumerations: 4608
- #minimal NF circuits per grid: median 4.0, max 38, unique (1 circuit): 132/512 (26%); distinct node sets median 3.0
- core (nodes in all minimal circuits) size: median 1.0; core = output only: 368/512 (72%)

  ADDING a 1 (2304 flips):
  - dk = k(A')-k(A): {-3: 81, -2: 432, -1: 360, 0: 270, 1: 666, 2: 495}
  - edit cost (gates of best A' circuit not in A circuit): {0: 297, 1: 576, 2: 747, 3: 648, 4: 36}
  - extension: some min circuit of A is contained in some min circuit of A': 441/2304 (19%); new gates then: {1: 54, 2: 387}
  - reverse containment (A' circuit inside A circuit): 297/2304 (13%)
  - core: core(A) and core(A') share a non-output node: 18/2304 (1%); core(A) xor cell meets core(A'): 2250/2304 (98%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 135, 2: 1611, 3: 189, 5: 225, 6: 72, 8: 36, 9: 36}; mean 2.64
  - rewrite cost <= 2: 1746/2304 (76%), <= 3: 1935/2304 (84%), >= 5 ("global"): 369/2304 (16%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.17
  - top rewrite signatures (33 distinct):
        270  A:+N-y* ; new:N(y*)
        234  O:+N- ; new:A(xu,yv)
        225  new:A(xu,yv) ; new:O(K,N)
        198  A:+N-x* ; new:N(x*)
        162  O:+-D ; del:A
        126  O:+yv-D ; del:A
        126  O:+xu-D ; del:A
         90  del:A ; del:N
         81  del:A ; del:A ; del:N
         72  N:+N-x*y*y* ; new:A(x*,yv) ; op:O>N
  - min #NOT changes: {-1: 198, 0: 1710, 1: 396}
  - some min circuit of A and of A' have the same set of NOTed functions: 1890/2304 (82%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2   225  dk -1.60  rw 2.44  ext 0.00
      -1   486  dk -0.81  rw 2.30  ext 0.00
      +0   882  dk 0.07  rw 3.28  ext 0.11
      +1   486  dk 0.93  rw 2.26  ext 0.33
      +2   225  dk 1.92  rw 1.96  ext 0.80
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      936  dk -1.03  rw 2.65  ext 0.00
      plain/empty      243  dk 0.15  rw 3.33  ext 0.07
      empty/plain      243  dk 0.15  rw 3.33  ext 0.07
      empty/twin       189  dk 1.48  rw 2.43  ext 0.62
      twin/empty       189  dk 1.48  rw 2.43  ext 0.62
      empty/empty      144  dk 1.88  rw 1.94  ext 0.94
      plain/twin       144  dk 0.38  rw 2.25  ext 0.00
      twin/plain       144  dk 0.38  rw 2.25  ext 0.00
      twin/twin         72  dk 2.00  rw 2.00  ext 0.50

  REMOVING a 1 (2304 flips):
  - dk = k(A')-k(A): {-2: 495, -1: 666, 0: 270, 1: 360, 2: 432, 3: 81}
  - edit cost (gates of best A' circuit not in A circuit): {0: 441, 1: 225, 2: 1161, 3: 441, 4: 36}
  - extension: some min circuit of A is contained in some min circuit of A': 297/2304 (13%); new gates then: {2: 216, 3: 81}
  - reverse containment (A' circuit inside A circuit): 441/2304 (19%)
  - core: core(A) and core(A') share a non-output node: 18/2304 (1%); core(A) xor cell meets core(A'): 2250/2304 (98%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 135, 2: 1611, 3: 189, 5: 225, 6: 72, 8: 36, 9: 36}; mean 2.64
  - rewrite cost <= 2: 1746/2304 (76%), <= 3: 1935/2304 (84%), >= 5 ("global"): 369/2304 (16%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.24
  - top rewrite signatures (37 distinct):
        306  O:+-D ; del:A
        234  A:+y*-D ; del:N
        234  A:+x*-D ; del:N
        189  del:A ; del:O
        162  O:+N- ; new:A(xu,yv)
        126  O:+N-xu ; new:A(xu,y*)
        126  O:+N-yv ; new:A(x*,yv)
         81  new:A(K,N) ; new:A(xu,yv) ; new:N(N)
         72  O:+x*x*y*-D ; del:A ; op:N>O
         72  O:+x*y*y*-D ; del:A ; op:N>O
  - min #NOT changes: {-1: 396, 0: 1710, 1: 198}
  - some min circuit of A and of A' have the same set of NOTed functions: 1890/2304 (82%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2   225  dk -1.92  rw 1.96  ext 0.00
      -1   486  dk -0.93  rw 2.26  ext 0.00
      +0   882  dk -0.07  rw 3.28  ext 0.15
      +1   486  dk 0.81  rw 2.30  ext 0.26
      +2   225  dk 1.60  rw 2.44  ext 0.16
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      936  dk -1.40  rw 2.72  ext 0.00
      full/plain       243  dk 0.63  rw 3.07  ext 0.15
      plain/full       243  dk 0.63  rw 3.07  ext 0.15
      full/twin        189  dk 1.52  rw 2.10  ext 0.24
      twin/full        189  dk 1.52  rw 2.10  ext 0.24
      plain/twin       144  dk -0.88  rw 2.38  ext 0.00
      twin/plain       144  dk -0.88  rw 2.38  ext 0.00
      full/full        144  dk 2.44  rw 3.00  ext 0.69
      twin/twin         72  dk 2.00  rw 2.00  ext 0.50

#### kind m (monotone); pairs 4608, both sides complete enumerations: 4608
- #minimal NF circuits per grid: median 2.0, max 29, unique (1 circuit): 228/512 (45%); distinct node sets median 2.0
- core (nodes in all minimal circuits) size: median 1.0; core = output only: 341/512 (67%)

  ADDING a 1 (2304 flips):
  - dk = k(A')-k(A): {-4: 45, -3: 36, -2: 432, -1: 297, 0: 261, 1: 630, 2: 603}
  - edit cost (gates of best A' circuit not in A circuit): {0: 297, 1: 468, 2: 1143, 3: 396}
  - extension: some min circuit of A is contained in some min circuit of A': 351/2304 (15%); new gates then: {2: 351}
  - reverse containment (A' circuit inside A circuit): 297/2304 (13%)
  - core: core(A) and core(A') share a non-output node: 108/2304 (5%); core(A) xor cell meets core(A'): 2250/2304 (98%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 207, 2: 1593, 3: 144, 4: 72, 5: 252, 9: 36}; mean 2.47
  - rewrite cost <= 2: 1800/2304 (78%), <= 3: 1944/2304 (84%), >= 5 ("global"): 288/2304 (12%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.10
  - top rewrite signatures (29 distinct):
        414  O:+N- ; new:A(xu,yv)
        297  del:A ; del:O
        270  A:+N-y* ; new:O(y*,yv)
        198  A:+N-x* ; new:O(x*,xu)
        144  new:A(xu,yv) ; new:O(K,N)
        126  O:+xu-D ; del:A
         90  O:+yv-D ; del:A
         81  O:+xu-
         81  O:+yv-
         72  O:+xu-D ; del:A ; del:O
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2   225  dk -1.32  rw 2.80  ext 0.00
      -1   486  dk -0.89  rw 2.30  ext 0.00
      +0   882  dk 0.27  rw 2.16  ext 0.07
      +1   486  dk 0.93  rw 3.30  ext 0.22
      +2   225  dk 1.92  rw 1.96  ext 0.80
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      936  dk -0.97  rw 2.31  ext 0.00
      plain/empty      243  dk 0.37  rw 2.44  ext 0.00
      empty/plain      243  dk 0.37  rw 2.44  ext 0.00
      empty/twin       189  dk 1.38  rw 2.81  ext 0.48
      twin/empty       189  dk 1.38  rw 2.81  ext 0.48
      empty/empty      144  dk 1.88  rw 1.94  ext 0.94
      plain/twin       144  dk 0.62  rw 3.00  ext 0.00
      twin/plain       144  dk 0.62  rw 3.00  ext 0.00
      twin/twin         72  dk 2.00  rw 2.00  ext 0.50

  REMOVING a 1 (2304 flips):
  - dk = k(A')-k(A): {-2: 603, -1: 630, 0: 261, 1: 297, 2: 432, 3: 36, 4: 45}
  - edit cost (gates of best A' circuit not in A circuit): {0: 351, 1: 360, 2: 1125, 3: 396, 4: 36, 5: 36}
  - extension: some min circuit of A is contained in some min circuit of A': 297/2304 (13%); new gates then: {2: 297}
  - reverse containment (A' circuit inside A circuit): 351/2304 (15%)
  - core: core(A) and core(A') share a non-output node: 108/2304 (5%); core(A) xor cell meets core(A'): 2250/2304 (98%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 207, 2: 1593, 3: 144, 4: 72, 5: 252, 9: 36}; mean 2.47
  - rewrite cost <= 2: 1800/2304 (78%), <= 3: 1944/2304 (84%), >= 5 ("global"): 288/2304 (12%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.12
  - top rewrite signatures (35 distinct):
        414  O:+-D ; del:A
        270  A:+y*-D ; del:O
        198  A:+x*-D ; del:O
        180  del:A ; del:O
        126  O:+N-yv ; new:A(x*,yv)
         90  O:+N-xu ; new:A(xu,y*)
         81  O:+-yv
         81  O:+-xu
         72  O:+N-xu ; new:A(N,xu) ; new:O(y*,y*)
         72  O:+N-yv ; new:A(N,yv) ; new:O(x*,x*)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2   225  dk -1.92  rw 1.96  ext 0.00
      -1   486  dk -0.93  rw 3.30  ext 0.00
      +0   882  dk -0.27  rw 2.16  ext 0.15
      +1   486  dk 0.89  rw 2.30  ext 0.33
      +2   225  dk 1.32  rw 2.80  ext 0.00
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      936  dk -1.60  rw 1.88  ext 0.00
      full/plain       243  dk 0.56  rw 3.81  ext 0.15
      plain/full       243  dk 0.56  rw 3.81  ext 0.15
      full/twin        189  dk 1.71  rw 2.29  ext 0.43
      twin/full        189  dk 1.71  rw 2.29  ext 0.43
      plain/twin       144  dk -1.00  rw 1.88  ext 0.00
      twin/plain       144  dk -1.00  rw 1.88  ext 0.00
      full/full        144  dk 2.81  rw 3.25  ext 0.44
      twin/twin         72  dk 1.00  rw 3.00  ext 0.00
### 4x4, 192 class reps x 16 flips

#### kind c (with NOT); pairs 2640, both sides complete enumerations: 2158
- #minimal NF circuits per grid: median 4, max 78, unique (1 circuit): 49/173 (28%); distinct node sets median 4
- core (nodes in all minimal circuits) size: median 1; core = output only: 104/173 (60%)

  ADDING a 1 (1085 flips):
  - dk = k(A')-k(A): {-3: 11, -2: 91, -1: 128, 0: 233, 1: 307, 2: 315}
  - edit cost (gates of best A' circuit not in A circuit): {0: 19, 1: 135, 2: 455, 3: 343, 4: 69, 5: 44, 6: 15, 7: 3, 8: 2}
  - extension: some min circuit of A is contained in some min circuit of A': 229/1085 (21%); new gates then: {1: 23, 2: 206}
  - reverse containment (A' circuit inside A circuit): 19/1085 (2%)
  - core: core(A) and core(A') share a non-output node: 128/1085 (12%); core(A) xor cell meets core(A'): 1072/1085 (99%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 90, 2: 626, 3: 158, 4: 39, 5: 33, 6: 15, 7: 26, 8: 20, 9: 22, 10: 13, 11: 25, 12: 6, 13: 8, 15: 3, 16: 1}; mean 3.14
  - rewrite cost <= 2: 716/1085 (66%), <= 3: 874/1085 (81%), >= 5 ("global"): 172/1085 (16%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.41
  - top rewrite signatures (151 distinct):
        191  O:+N- ; new:A(xu,yv)
        112  new:A(xu,yv) ; new:O(K,N)
         80  A:+N-x* ; new:O(x*,xu)
         69  A:+N-y* ; new:O(y*,yv)
         55  A:+N-D ; del:O ; new:N(x*)
         41  O:+-D ; del:A
         38  A:+x*-D ; del:O
         35  O:+xu-
         21  O:+yv-D ; del:A ; del:N
         16  A:+yv-x*
  - min #NOT changes: {-1: 105, 0: 841, 1: 137, 2: 2}
  - some min circuit of A and of A' have the same set of NOTed functions: 718/1085 (66%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    53  dk -1.81  rw 2.60  ext 0.00
      -1   152  dk -0.70  rw 3.62  ext 0.00
      +0   369  dk 0.21  rw 3.91  ext 0.05
      +1   271  dk 1.04  rw 2.81  ext 0.24
      +2   240  dk 1.82  rw 2.15  ext 0.60
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      340  dk -0.66  rw 3.83  ext 0.00
      twin/empty       179  dk 1.72  rw 2.21  ext 0.55
      twin/plain       173  dk 0.46  rw 3.36  ext 0.01
      plain/empty      119  dk 0.66  rw 3.75  ext 0.07
      twin/twin         94  dk 1.91  rw 2.26  ext 0.59
      empty/empty       68  dk 1.49  rw 2.03  ext 0.68
      empty/plain       50  dk 0.46  rw 2.86  ext 0.08
      plain/twin        43  dk 0.58  rw 3.37  ext 0.00
      empty/twin        19  dk 1.32  rw 2.37  ext 0.79

  REMOVING a 1 (1073 flips):
  - dk = k(A')-k(A): {-2: 119, -1: 192, 0: 255, 1: 221, 2: 261, 3: 25}
  - edit cost (gates of best A' circuit not in A circuit): {0: 75, 1: 72, 2: 290, 3: 389, 4: 180, 5: 39, 6: 19, 7: 5, 8: 4}
  - extension: some min circuit of A is contained in some min circuit of A': 48/1073 (4%); new gates then: {2: 23, 3: 25}
  - reverse containment (A' circuit inside A circuit): 75/1073 (7%)
  - core: core(A) and core(A') share a non-output node: 85/1073 (8%); core(A) xor cell meets core(A'): 1068/1073 (100%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 51, 2: 526, 3: 243, 4: 51, 5: 41, 6: 15, 7: 32, 8: 29, 9: 33, 10: 16, 11: 20, 12: 5, 13: 6, 15: 3, 16: 2}; mean 3.43
  - rewrite cost <= 2: 577/1073 (54%), <= 3: 820/1073 (76%), >= 5 ("global"): 202/1073 (19%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.69
  - top rewrite signatures (166 distinct):
        119  O:+N- ; new:A(xu,yv)
        100  O:+-D ; del:A
         76  A:+x*-D ; del:O
         63  A:+N-D ; del:N ; new:O(x*,x*)
         55  O:+N-yv ; new:A(N,yv) ; new:N(xu)
         54  A:+N-x* ; new:O(x*,xu)
         34  N:+N-y* ; new:A(xu,yv) ; new:O(N,y*)
         28  A:+y*-D ; del:O
         27  A:+N-y* ; new:O(y*,yv)
         25  new:A(K,N) ; new:A(xu,yv) ; new:N(N)
  - min #NOT changes: {-2: 6, -1: 169, 0: 744, 1: 154}
  - some min circuit of A and of A' have the same set of NOTed functions: 490/1073 (46%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    54  dk -1.89  rw 2.35  ext 0.00
      -1   156  dk -0.92  rw 3.18  ext 0.00
      +0   365  dk -0.02  rw 4.13  ext 0.01
      +1   266  dk 0.91  rw 3.42  ext 0.15
      +2   232  dk 1.72  rw 2.75  ext 0.02
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      364  dk -0.90  rw 3.78  ext 0.00
      twin/plain       181  dk 0.10  rw 3.62  ext 0.00
      twin/full        160  dk 1.83  rw 2.83  ext 0.14
      plain/full       103  dk 0.73  rw 3.79  ext 0.02
      twin/twin         94  dk 1.74  rw 2.34  ext 0.00
      full/full         65  dk 1.69  rw 3.78  ext 0.25
      plain/twin        47  dk 0.15  rw 4.26  ext 0.00
      full/plain        42  dk 0.52  rw 2.45  ext 0.00
      full/twin         17  dk 1.53  rw 2.12  ext 0.41

#### kind m (monotone); pairs 2954, both sides complete enumerations: 2936
- #minimal NF circuits per grid: median 4, max 288, unique (1 circuit): 48/187 (26%); distinct node sets median 4
- core (nodes in all minimal circuits) size: median 1; core = output only: 142/187 (76%)

  ADDING a 1 (1473 flips):
  - dk = k(A')-k(A): {-6: 2, -5: 3, -4: 7, -3: 39, -2: 92, -1: 106, 0: 333, 1: 485, 2: 406}
  - edit cost (gates of best A' circuit not in A circuit): {0: 47, 1: 119, 2: 689, 3: 515, 4: 61, 5: 18, 6: 7, 7: 13, 8: 4}
  - extension: some min circuit of A is contained in some min circuit of A': 189/1473 (13%); new gates then: {2: 189}
  - reverse containment (A' circuit inside A circuit): 47/1473 (3%)
  - core: core(A) and core(A') share a non-output node: 67/1473 (5%); core(A) xor cell meets core(A'): 1460/1473 (99%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 82, 2: 819, 3: 155, 4: 108, 5: 115, 6: 81, 7: 14, 8: 15, 9: 35, 10: 3, 11: 1, 12: 9, 13: 18, 14: 9, 15: 5, 16: 3, 17: 1}; mean 3.30
  - rewrite cost <= 2: 901/1473 (61%), <= 3: 1056/1473 (72%), >= 5 ("global"): 309/1473 (21%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.48
  - top rewrite signatures (168 distinct):
        317  O:+N- ; new:A(xu,yv)
        136  A:+N-x* ; new:O(x*,xu)
        132  A:+N-y* ; new:O(y*,yv)
         76  new:A(xu,yv) ; new:O(K,N)
         43  del:A ; del:O
         35  O:+yv-D ; del:A ; del:O
         33  O:+Nxu-D ; del:A ; del:O ; new:A(K,x*)
         29  O:+yv-
         28  O:+Nyv-D ; del:A ; del:O ; new:A(K,y*)
         26  A:+N-x* ; O:+N-x*xu ; new:O(x*,xu)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    64  dk -1.58  rw 4.45  ext 0.00
      -1   199  dk -0.59  rw 3.28  ext 0.00
      +0   573  dk 0.35  rw 3.78  ext 0.02
      +1   363  dk 1.01  rw 3.20  ext 0.12
      +2   274  dk 1.78  rw 2.18  ext 0.48
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      566  dk -0.38  rw 4.17  ext 0.00
      twin/plain       231  dk 0.66  rw 3.37  ext 0.01
      twin/empty       195  dk 1.70  rw 2.52  ext 0.46
      plain/empty      148  dk 0.98  rw 2.42  ext 0.01
      twin/twin        128  dk 1.78  rw 2.50  ext 0.29
      empty/empty       70  dk 1.54  rw 1.77  ext 0.70
      plain/twin        65  dk 0.55  rw 3.63  ext 0.00
      empty/plain       51  dk 0.57  rw 2.39  ext 0.00
      empty/twin        19  dk 1.05  rw 3.58  ext 0.53

  REMOVING a 1 (1463 flips):
  - dk = k(A')-k(A): {-2: 177, -1: 396, 0: 346, 1: 222, 2: 201, 3: 98, 4: 16, 5: 5, 6: 2}
  - edit cost (gates of best A' circuit not in A circuit): {0: 69, 1: 136, 2: 566, 3: 488, 4: 115, 5: 54, 6: 23, 7: 9, 8: 3}
  - extension: some min circuit of A is contained in some min circuit of A': 73/1463 (5%); new gates then: {2: 62, 3: 11}
  - reverse containment (A' circuit inside A circuit): 69/1463 (5%)
  - core: core(A) and core(A') share a non-output node: 77/1463 (5%); core(A) xor cell meets core(A'): 1458/1463 (100%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 88, 2: 551, 3: 299, 4: 170, 5: 139, 6: 90, 7: 23, 8: 8, 9: 48, 10: 4, 11: 4, 12: 10, 13: 17, 14: 4, 15: 2, 16: 5, 17: 1}; mean 3.60
  - rewrite cost <= 2: 639/1463 (44%), <= 3: 938/1463 (64%), >= 5 ("global"): 355/1463 (24%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.57
  - top rewrite signatures (178 distinct):
        166  O:+-D ; del:A
        140  A:+x*-D ; del:O
         82  A:+y*-D ; del:O
         59  O:+N-yv ; new:A(N,yv) ; new:O(x*,x*,x*)
         52  O:+N-yv ; new:A(N,yv) ; new:O(x*,x*)
         45  A:+N-D ; del:O ; new:O(x*,x*)
         38  A:+N-D ; del:O ; new:A(xu,y*) ; new:O(N,x*)
         36  A:+K-D ; del:O
         34  A:+N-D ; del:O ; new:A(xu,y*) ; new:O(N,x*,x*)
         34  O:+-yv
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    61  dk -1.80  rw 2.31  ext 0.00
      -1   205  dk -0.98  rw 3.28  ext 0.00
      +0   556  dk -0.26  rw 3.79  ext 0.05
      +1   359  dk 0.70  rw 3.27  ext 0.13
      +2   282  dk 1.67  rw 4.16  ext 0.00
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      554  dk -1.07  rw 2.97  ext 0.00
      twin/plain       229  dk -0.43  rw 3.10  ext 0.00
      twin/full        189  dk 2.30  rw 3.50  ext 0.25
      plain/full       150  dk 1.08  rw 5.49  ext 0.12
      twin/twin        136  dk 0.97  rw 4.91  ext 0.00
      plain/twin        69  dk -0.30  rw 2.74  ext 0.00
      full/full         66  dk 2.97  rw 4.26  ext 0.12
      full/plain        51  dk 0.49  rw 4.63  ext 0.00
      full/twin         19  dk 1.68  rw 2.68  ext 0.00

## kind c, add
an3.json: flips 2304, distinct rewrite signatures 33, new vs smaller sizes 33; flips covered by signatures already seen at smaller sizes: 0 (0%); local (cost<=3) 1935 (84%), of these covered 0; top-5 signatures cover 47%
an4.json: flips 1085, distinct rewrite signatures 151, new vs smaller sizes 133; flips covered by signatures already seen at smaller sizes: 511 (47%); local (cost<=3) 874 (81%), of these covered 511; top-5 signatures cover 47%

## kind c, remove
an3.json: flips 2304, distinct rewrite signatures 37, new vs smaller sizes 37; flips covered by signatures already seen at smaller sizes: 0 (0%); local (cost<=3) 1935 (84%), of these covered 0; top-5 signatures cover 49%
an4.json: flips 1073, distinct rewrite signatures 166, new vs smaller sizes 145; flips covered by signatures already seen at smaller sizes: 489 (46%); local (cost<=3) 820 (76%), of these covered 489; top-5 signatures cover 38%

## kind m, add
an3.json: flips 2304, distinct rewrite signatures 29, new vs smaller sizes 29; flips covered by signatures already seen at smaller sizes: 0 (0%); local (cost<=3) 1944 (84%), of these covered 0; top-5 signatures cover 57%
an4.json: flips 1473, distinct rewrite signatures 168, new vs smaller sizes 144; flips covered by signatures already seen at smaller sizes: 970 (66%); local (cost<=3) 1056 (72%), of these covered 874; top-5 signatures cover 48%

## kind m, remove
an3.json: flips 2304, distinct rewrite signatures 35, new vs smaller sizes 35; flips covered by signatures already seen at smaller sizes: 0 (0%); local (cost<=3) 1944 (84%), of these covered 0; top-5 signatures cover 52%
an4.json: flips 1463, distinct rewrite signatures 178, new vs smaller sizes 152; flips covered by signatures already seen at smaller sizes: 749 (51%); local (cost<=3) 938 (64%), of these covered 634; top-5 signatures cover 34%
