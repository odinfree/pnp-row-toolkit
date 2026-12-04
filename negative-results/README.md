# negative-results/ : closed problems and dead routes

On 3 Dec 2026 three research lanes (Mythos, with Fable 5.2 takeovers when a Mythos session ended) got the three hardest
open questions of the heavy-row work. All three closed with a measured "no" within about six hours. Those answers,
and the smaller dead ends of the same days, are here so nobody pays for them again. Every claim names what it was
measured on; "not measured" is said where it applies.

| File | Question | Answer |
|---|---|---|
| [M1-checker-levers.md](M1-checker-levers.md) | Can the Lean certificate checker be made 5 percent faster without new soundness proofs? | No. Cost = kernel reduction steps; only fewer nodes or a new evaluator moves it. Side result: the gate/plain and hub/gate ratios, and the Simpa-Säuli memory fix |
| [M2-noetli-spalter.md](M2-noetli-spalter.md) | Can S6-ANY lower bounds be split by NOT count (Nötli-Spalter) to ship rows? | Proven in Lean, ships nothing: all nine target rows have 12-gate free-NOT circuits, and the one-NOT part is the bulk of the work |
| [M3-nachzeller.md](M3-nachzeller.md) | Can a sharper node rule (Läärlauf-Zeller / Nachzeller) crack the S6-ONE rows the cover prover misses? | 1.07x-1.23x fewer nodes (mean 1.13x); the rows need 1.4x-6x |
| [OTHER-DEAD-ROUTES.md](OTHER-DEAD-ROUTES.md) | smaller levers, rules and habits that did not work | with numbers |
| [exact-search-findings.md](exact-search-findings.md) | Which posted units can an exact search settle, and are their caps right? (contributed by Leg0shii) | 22 six-input depth/NOT-capped units and two one-NOT "find" units are false as written; SAT is 300x-10,000x slower than search on grids |

The common lesson: the cost of a heavy file is the number of kernel reduction steps, about 100k search nodes times
about 430 counted unfolds per node, paid twice on the hub (build, then replay), each time on one core. What moved
it in practice were fewer nodes (orientations, polish) and cheaper steps per node through whole-template rewrites
(OPT4-Schneepflug, Viererstapel, Rückwärtsgängli), each measured on full files.
