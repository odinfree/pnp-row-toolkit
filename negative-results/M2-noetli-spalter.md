# M2: Nötli-Spalter (NOT-count split for S6-ANY lower bounds), closed 4 Dec 2026

**Question.** S6-ANY rows say "needs exactly V AND/OR/NOT gates of fan-in two, any NOTs". Split every circuit by its
number u of NOT gates: u <= 1 is the one-NOT lower bound of the S6-ONE twin on the same table (u = 0 the monotone
bound); u >= 2 leaves at most V-3 two-input gates and could be refuted with NOT free. Does that ship rows?

**Answer.** It is proven in Lean, and it ships nothing. Accepted by the owner on 4 Dec.

## What exists (all with exactly `propext`, `Classical.choice`, `Quot.sound`)

- Definitions of the free-NOT model (wires as functions on the 36 cells modulo complement; one step = one two-input
  gate with free negations: Füessli-Zähler (free-NOT gate counter)).
- BRIDGE: a fan-in-two circuit with u <= notCount and size <= K + u gives a free-NOT circuit of K steps.
- SOUND for two certificate checkers: a first one, and a fast one (`loopAll ... = true -> no K-step free-NOT circuit`).
- One x86 composition built (row 125496 with the binary fact as an explicit hypothesis): exit 0, 113.44 CPU-s,
  3.99 GiB. A complete row file was never assembled.

## The two blockers, measured

- **B1, no row fits.** It fits a row only if the free-NOT minimum F of the table is >= V-1-j while a light bound for
  <= j NOTs exists. All nine open rows with V = 14 equal to the monotone minimum have a replayed 12-gate free-NOT
  circuit, so F = 12 = V-2 and "no 12-gate circuit" is false. With j = 1 (the one-NOT twin) F = 12 would do, but the
  twins alone cost 347-587 CPU-s and 398-514 KB; a pilot row came to 684,101 B packed against the 524,288 B cap.
- **B2, checker cost.** The first checker took 2.1 ms and about 340 KB per viability probe; the pilot certificate (1.14M
  probes) was SIGKILLed at 7.35 GiB after 102 of 165 plans on x86. The proven fast checker cut one plan from 31.5 to
  14.0 CPU-s (0.76 ms per probe); beside a monotone file the budget would have been about 0.2 ms per probe.

## The reopening question, and its answer

Could a cheap argument prove (*) "no circuit with exactly one NOT gate and at most 12 AND/OR gates computes T"
(V = 14)? Measured with Eis-Nötli-Zähler (exact search for circuits with exactly one NOT, or none) on table 19280968448:

| case | K | result | memoised states |
|---|---|---|---|
| monotone | 11 / 12 / 13 | refuted | 2,425 / 72,706 / 1,859,866 |
| monotone | 14 | circuit found | positive control, agrees with the hub's monotone minimum 14 |
| exactly one NOT | 10 | refuted | 151,784 |
| exactly one NOT | 11 | refuted | 4,711,844 |
| exactly one NOT | 12 = (*) | 13 of 56 roots refuted, then stopped (memory) | >= 22.0M |

With the split test at slack zero that the hub formats have, the search at K behaves like the plain search at K-1, so
(*) is about 4.7M states against 1.86M for the complete monotone bound: about 2.5x the monotone bound, roughly 70
percent of a one-NOT twin. The exactly-one-NOT case is the bulk of the one-NOT bound, not a thin slice. Do not reopen
Nötli-Spalter on this hope. Two normal forms tried to shrink it and did not: Zapfe-zerscht (cone-first gate order:
5.36M vs 4.71M states, no gain) and Zwoimol-Probe (split test one slack level higher: x1.3-1.4, too small).

## Failure classes found on the way (adversarial review of the checker design)

- Wurzellos-Stempel (certificate accepted without a root lemma): a lemma-list checker that does not pin the last
  lemma to the theorem's K accepts the empty list. Closed in the checker.
- Selbstbürge (lemma that guards itself), Vorzeiche-Schmuggel (non-canonical start wire), Minus-Gspängstli (truncated
  subtraction in a budget): all closed in the Lean code before anything shipped.

Side note that came later: faster templates (Viererstapel S6-ANY 1.77x) change the time side of B1 but not the bytes,
and may let a direct unrestricted S6-ANY cover ship V = 14 rows without any split. Not measured by this lane.
