# refutations/ : Näisäger (prove a posted unit false)

Some posted units are false: a "find a circuit of at most K gates" unit whose table needs K+1, a value row whose true
minimum is below the posted V, a for-all statement with a small counterexample. The hub's rule for that case is in its
CONTRIBUTING.md: do not change the statement; release the step at the desk with `statement_seems_false`. A false
unit is settled when the hub posts its negation ("It is false that: ...") as a new step, a negation twin, and someone
proves it. This directory is the method we used to have that proof ready, and what it yielded.

## Method

1. **Find it.** An exact search shows no object within the posted bound (for circuit caps: a search closes the
   lower bound at K+1), or a witness search finds a circuit below the posted V (true minimum below V), or a
   counterexample turns up.
2. **Check implication before compute.** If a lower bound already checked on the hub's main implies the opposite (same
   table, same or more general model, bound above the cap), the maintainers decline the unit. We tested this
   mechanically against every merged file that mentions the table number; seven of 55 posted units fell out that way.
3. **Write the file** as the hub will want it once the twin exists: one theorem named after the twin's module, whose
   type is the negation of the posted statement, verbatim inside `¬ ( ... )`. Helpers inside the module's namespace,
   plain-file rules as for any proof.
4. **Check it**: `check_refutation.py FILE RECORD.json` (statement shape, no comments, no `sorry`, `admit`,
   `native_decide`, `bv_decide`, `ofReduceBool`, no global `set_option`), then build it
   (`gate/build-measure.sh`, three standard axioms) and gate it like any heavy file.
5. **Report** through the channel the hub asks for (release with `statement_seems_false`; we also listed our units in
   the hub's discussion thread for false units: original id, model, table, cap). When the twin is posted, rename the
   module and theorem to the twin's name, re-run step 4 against the twin's record, and send it under a lease like any row.

## Lean pattern

Counterexample (small for-all statements), see `examples/`:

```lean
import Mathlib
import PEqualNP.Defs

theorem PEqualNP.Outside.L_meta_<twin> : ¬ (<posted statement>) := by
  intro h
  have h1 := h <a concrete object> <proofs of its side conditions, often by decide>
  exact <contradiction, often Bool.noConfusion or absurd ... by decide>
```

Circuit cap ("at most K gates" is false because the table needs K+1): the type is
`¬ (∃ C : PEqualNP.CircuitLowerBounds.Circuit, <model conditions on C> ∧ C.size ≤ K ∧ <C represents the table>)`.
Destructure the existential and contradict `C.size ≤ K` with a lower bound K+1 for the same model and table. That
lower bound is the for-all half of a value file for V = K+1, i.e. a lower-bound certificate of the kind a
value row carries; the wrapper is written by hand around that rendered lower bound. Our cap refutations of this kind were 330-521 KB; a pilot one (356,951 B) built in
77.7 s wall at 4.45 GiB.

## What it yielded (be warned)

- 55 refutations were posted on 3 Dec 2026 and 93 before; by that evening the hub had minted a negation twin for none
  of them. One was minted later; several were declined because a checked lower bound implied the opposite.
- Earlier (25-27 Nov) the hub did settle false units through negation twins (114 in one family, four more on 27 Nov);
  a settled negation twin paid 10 points then.
- So: worth doing for the hub's correctness, and when a twin is posted you are ready. Not a points route.

## Files

| File | What | Status |
|---|---|---|
| `check_refutation.py` | text check of a refutation file against the posted statement | generalised from the builder's verifier; tested on synthetic files |
| `examples/` | two small counterexample refutations | drafts; their theorem names predate a minted twin |
