# M3: Läärlauf-Zeller / Nachzeller for the S6-ONE rows the cover prover cannot crack (closed 4 Dec 2026, 02:45 CET)

**Question.** The cover prover closes many S6-ONE rows, but the rest have certificates far above what the kernel can
replay in time. Can a sharper rule per search node cut them down?

**The rule.** Läärlauf-Zeller (count every gate that is redundant on a sub-table): on a certified sub-table a gate is
charged not only when one of its inputs is constant there, but also when its own restriction is constant or equals
the restriction of a live wire; same certificates, fewer nodes to replay. Its shippable form, Nachzeller (exact
constant flags for the newest wire at node entry, two units per newly flagged lane), applies rule 1 once per child in
a wrapper around the child call instead of per candidate inside the evaluators.

**Answer.** 1.07x-1.23x fewer search nodes on 16 polished plans, mean 1.13x; the whole rule family tops out at 1.28x.
The rows that need it need 1.4x-6x. No row shipped from this lane; no Lean build of the rule exists.

## Measured

- Exact replay instrument: re-runs every searched lemma of a cover plan under the base rule and under a variant rule;
  it reproduced the recorded node count of all 16 plans to the node. Any new pruning idea can be priced on real plans
  in seconds before a line of Lean is written. (The instrument itself is not part of this toolkit; the idea is.)
- Two rows depended on it: 157,498 -> 147,650 and 168,707 -> 150,625 nodes. They would pass only if the Lean wrapper
  cost a few percent per node at most; that timing test was handed to a builder lane and not reported.
- Kernel trap: the rule written as `List.rec` passes over the lanes per candidate made a file SLOWER (1,981 s against
  1,729 s user time, base template) although it visits fewer nodes. Fewer nodes do not help if each costs more.
- The root lemma (K = 14, all 12 inputs) holds 40-70 percent of the nodes of these plans, and the lane rules move it by
  only 1.04x-1.25x. With its 59 sub-table guards removed, a 60,860-node root lemma did not finish in 120 s: the guards
  are what makes it finite, so better guards are where a factor could still come from.
- Dead, do not rebuild: Nachflagger (flag a constant wire at node entry, pay one unit): 1.01x; an entry check without
  flagging: 1.01x.

## Where the remaining rows stand (desk read of 3 Dec 2026, 22:21 CET), by best complete certificate

| Tier | Kernel nodes | Rows | Status |
|---|---|---|---|
| T1 | <= 150k | 13 | ready under the base rule |
| T2 | 150-200k | 7 | under Nachzeller 147.6k-176.0k; borderline |
| T3 | 200-400k | 24 | need a lever of 1.4x-6x; none known |
| T4 | > 400k | 42 | same |
| T5 | class c, V = 15 | 8 | one to three masks short; their failing runs carry 0.2M-3.2M root nodes |
| T6 | V >= 16 | 35 | no kernel-sized certificate under any lever measured; they ship only if a circuit one gate smaller is found |

Two rows first reported as "only the root mask open" were a budget-order effect: closed under the base rule their
complete covers were 820,760 and about 930,000 nodes before polish, against a kernel budget of about 150k. That
earlier report was retracted.

## Review

An adversarial soundness review arrived after closure: the rule was not refuted (2x3 brute force, 0 violations; early
gates that are not normalised do break it, so exactness is load-bearing). One real gap in the spec: the expansion side
(`step1F_imp`, `nopt1F_step_expand*`, `mkPred/mkPredP`) feeds raw kids to the evaluator, so those statements and the
emitter must change too: the port is larger than the spec said.
