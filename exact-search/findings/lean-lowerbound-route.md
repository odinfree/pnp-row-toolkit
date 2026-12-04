# How other teams get "needs exactly N gates" proofs into Lean (read 4 Dec 2026, 17:10 UTC)

Source: public upstream repo brilliant-hq/pequalnp-proofs, lean/PEqualNP/Outside/V_meta_*.lean (read-only).

## Scale
- Upstream has 31,974 merged V_meta exact-value files.
- By k (lower bound): k12 4,929; k13 1,639; k14 479; k15 201; k16 153; k17 88; k18 26.

## Engine
- The engine is credited in-file as "engine_credit_Doraneko80_V_meta_124854__k14_Apache2" (Apache 2, reusable with credit).
- Example: V_meta_125259__k14.lean (6x6, c = 14, 385 KB, 5,611 lines) and V_meta_124877__k13.lean (429 KB).
- About 3,600 lines are a generic engine and its soundness proofs:
  - build / liveTrace;
  - trace compression;
  - partial-order reduction;
  - a separation/"lane" invariant;
  - submatrix restriction (liveTrace_proj_submat);
  - transport under row/column permutations (permGateWord);
  - checkNodeS, a Bool search run with `decide +kernel`.
- The per-table certificate is a DAG of lemmas. For 125259:
  - 149 RootFree checks q_i, each a kernel search on a submatrix M with input subset inpA(am), budget K and required inputs req;
  - 108 SubRefuteFrom lemmas s_i;
  - 320 transports t_i, which reuse a submatrix bound under a permutation;
  - 7 checkNodeS checks.
- The root k=13 search is split by required inputs (q1..q3 at depth 13) and pruned with "lanes", i.e. proved lower bounds of submatrices.
- The witness half is a plain gate list checked with decide +kernel.

## What it would take for us
- The generator that picks submatrices, input subsets, splits and lanes is NOT public.
- To produce these files we would need to:
  1. port checkNodeS to Rust, to predict pass/fail and kernel cost (like the g8bn port of 27 Nov);
  2. write a planner choosing the submatrix DAG;
  3. emit the file with the engine copied verbatim and credited;
  4. check locally with Lean + Mathlib under the 512 KiB / 20 min CI limits.
- Our fast solver helps the planner (finding which submatrix bounds hold), but it does not replace the generator.
- Estimate: a multi-day build with uncertain success. Rivals already run this generator at scale.

## Observation
Several 5x5 and 6x6 VALUE units have been live for 60–70 h despite this generator existing. Their bottleneck may be the witness (upper) half, which our solver supplies. That is unverified.
