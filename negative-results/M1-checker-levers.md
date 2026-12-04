# M1: checker levers (closed 4 Dec 2026, 00:10 CET, on the owner's order)

**Question.** Is there a change to the certificate checker (the Lean evaluator in the cover templates) that keeps the
existing soundness proofs and saves at least 5 percent of kernel time?

**Answer.** No. Every lever in the brief was measured and closed. The cost of a heavy file is the number of kernel
reduction steps: about 100k search nodes times about 430 counted unfolds per node, paid twice on the hub (build, then
replay), each time on one core. Only fewer nodes (M3, and the polish chain) or fewer kernel steps per node (a
bit-parallel evaluator with new soundness proofs, days of work) can move it.

## Measured

| Lever | Result | Where |
|---|---|---|
| Elaborate the fixed prefix on the second thread | 55 CPU-s, 23 s wall on 2 threads: about 3% of a gate | x86 gate machine |
| A second core for kernel checks | impossible: build checks form a linear chain; replay (`Replay.lean`, `CheckLemma`) is a sequential loop | Lean and hub sources |
| More hub time through imports | impossible: 1,200 s plus 240 s per gap-listed outside import; value rows list none | hub workflow |
| Smaller kernel lemmas (chunk budget) | 95 lemmas 427.1 CPU-s; 168 -> 424.3; 351 -> 441.4; 658 -> 435.7: no time effect; RSS 7.35 -> 5.0 GiB | x86, paired |
| Memory as a hub-time lever | no: 4 hub runs never near the memory cap; a fast run had the highest peak | hub logs |
| `W.rec` destructuring instead of projections | 24% slower (41.6 s vs 33.6 s) | arm64 testbed |
| Local lambdas of the D1 loop as top-level defs | -0.9%, noise | arm64 testbed |
| Lane-budget guard tested once above the dispatch | +0.9%, noise | arm64 testbed |
| All three together | -0.3% | arm64 testbed |
| Upper bound on all outlining | <= ~10% if ALL def-body copying vanished; realistic 1-3% (33 ns per copied node) | arm64 testbed |

Profile of one heavy file (row 125012, x86, 1 thread): 370.8 s over 2,052 declarations, ~300 s in ~90 certificate
lemmas, the largest 21.6 s. `perf`: `lean_dec_ref_cold` 19.4%, instantiate ~19% with its caches, whnf cache tables
~11.5%, GMP ~0%. Unfold census: 42.9M unfolds in 383 s, `Bool.rec` 23.6M; per node 236 `Bool.rec`, 53 `List.rec`,
33 `SL1K.rec`, 13 `bOne*` calls, 1.2 children; live list 5-7 wires.

Kernel cost model (arm64): a recursor step or delta+beta 2-3 us; a Nat operation 0.3-0.8 us at any width up to 14,800
bits; `Nat.rec` forcing 4.5 us, `let` 0.6 us; a 20-lane packed membership test 6.4 us against 147 us for a `List.rec`
scan; packed-Nat table lookup 3.6-4.5 us against 77 us for a binary tree; instance notation (`&&&`, `OfNat`) 2x-10x
dearer than raw `Nat.land`.

## Side results that became rules

- **Gate vs plain.** Passing rows showed gate wall about 2.0-2.05 x plain CPU on the gate machine (340 -> 691,
  347 -> 695, 369 -> 754): the 790 s cap sits at about 365-380 s plain.
- **Hub vs gate.** Over 72 merged heavy PRs the hub checker step divided by our gate wall ranged 0.88-1.47 (median hub
  step 685 s, max 1,059 s). 790 x 1.47 = 1,164 s: the cap holds with a thin margin.
- **No plain-CPU rule.** A staging ceiling of plain CPU <= 470 s was proposed, then withdrawn: plain CPU in the records
  came from five host and command kinds (hub step / plain from 0.93 to 2.6), and 7 merged rows with plain 479-706 s
  ran 622-951 s on the hub. If more margin is wanted, lower the gate cap.
- **Simpa-Säuli fix** (late addendum of the same lane): in one generator's S6-MONO k=18 files a single soundness line,
  `by simpa [okP,heq] using List.all_eq_true.mp ho _ hmem`, elaborated for more than 187 s and took RSS from 3.4 past
  10 GiB. `have h := List.all_eq_true.mp ho _ hmem; rw [heq] at h; exact ...` does the same in about 50 ms at 3.45 GiB.
  Found with Spycherfrässer-Suechi (per-declaration memory attribution: timestamp marks before each declaration joined
  with 1 s RSS samples). The fix was necessary but not sufficient for those rows (one still peaked at 10.97 GiB in two
  certificate blocks).

## Untested when the lane closed

- Every evaluator variant on x86 (arm64 only); expected null.
- A monomorphic in-file list type instead of `List` (`List.rec` measured 1.36x dearer per step): 2-4% at best, needs a
  type change through the soundness proofs.
- A bit-parallel (SWAR) evaluator: from the census at most ~2.5-3x in unfold counts, not seconds; a new evaluator and
  new soundness proofs. A cross-vendor review suggested 2.5-4x from an explicit Nat stack instead of continuation
  passing: a guess, no measurement, also a full rewrite.
- Merged hub files that use no recursors at all, or `BitVec`, have smaller fixed prefixes (312-360 KB at k=14); nobody
  compared their kernel time per node with ours.

Reviews: an adversarial Fable 5.2 review could not refute the conclusion. A Gemini 4 Carbon review disagreed on two
points (parallel checking of separate theorems, cache flushing by splitting); the x86 measurements contradict both
(CPU about equal to wall with 95 to 658 lemmas, chunk A/B null).
