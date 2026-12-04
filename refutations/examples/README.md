# refutations/examples/

Two small counterexample refutations from our lanes (26-27 Nov 2026), kept as patterns for step 3 of the method.
They are drafts: the theorem names (`refute_L_...`) predate a minted negation twin; rename the theorem to
`PEqualNP.Outside.<twin module>` and check against the twin's record with `../check_refutation.py` before use.

- `L-lib-784.refute.lean`: a for-all over fields and linear maps, refuted by instantiating at `ZMod 2` with `g = 0`.
- `L-meta-17721.refute.lean`: a monotonicity claim for AND/OR circuits in the hub's list encoding, refuted by a
  one-gate AND circuit that evaluates to true on input `[]` and to false on input `[false]` (`decide` on both), although
  `[]` satisfies the premise of being below `[false]`.
