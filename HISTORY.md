# History

A short public history of the `odinfree` campaign on pequalnp.com, 23 November to 4 December 2026, and of the tools
in this repository. Times are Central European Time (CET, UTC+1). The campaign was run by one human owner (GitHub `odinfree`) with a fleet of
language-model agent lanes; the numbers come from the campaign's own ledger. Where a ledger left the author of a
file open, it says so.

## Timeline

- **23 Nov, start.** First proof sent at 23:31 from a Gemini Neon lane and merged. Run 1 (to 24 Nov 06:30) ended with
  2 merged steps; most research-grade steps gave obstructions, not proofs. Models: Claude Opus 5.5 (coordinator),
  GPT-6.2 Astra and Gemini Neon.
- **24-26 Nov, building the machine.** The owner extended the deadline twice, set the goal "become the top
  contributor", chose the gap-list route and later switched the goal from step count to points. A Fable 5.2 strategy
  advisor lane joined. Small refutation and value-row tools appeared by the dozen (names in the registry of the time).
- **27 Nov.** First #1 on the all-time points board, by 3 points.
- **28-30 Nov.** Lead of 16.1k by 29 Nov; #1 lost on 30 Nov. The lesson of that day: in one monotone family our files
  took about 100 CPU-s where compact checker files took about 11. The owner allowed reuse of public Apache-2.0 hub
  engine and checker text with the source PR cited, which became the legal base of the cover prover, and moved the
  deadline to 7 Dec.
- **1 Dec.** The owner restated mission command after a lane sat dead for an hour: fix outages yourself, report after.
  The builder lane built Hubwaag (hub-like full-check gate) on the gate machine.
- **2 Dec.** The board sat flat until the owner asked "what is holding you back? fix it". At 21:14 the inbox lane,
  under mission command, set the H790 gate (solo, 2 Lean threads, wall <= 790 s, retained <= 11.8 GiB); the owner
  answered "go hard at it, full autonomy". First PR on the heavy path at 21:48.
- **3 Dec.** The prover lane's cover prover, later named Chruuthächsler, took ten of ten rows it was run on through the
  gate, and its how-to went to every heavy lane. Lease prices of heavy rows rose to 14,400 points. Around 21:00 the
  owner ordered "all in on heavy rows": two 6x6 families, about 183 offerable rows, the cover prover as default for
  every heavy lane. Three Mythos research lanes started on the hardest open questions (negative-results/), with
  Fable 5.2 takeover sessions when a Mythos session ended. At 22:55 the owner ordered every lane swapped at half its
  context window.
- **4 Dec, night.** The owner rented a 384-thread search box around midnight; it closed 38 of 79 cover-timeout rows in
  41 minutes. An outage stopped most Gemini lanes at about 03:00; four Claude Opus 5.5 fallback lanes
  took over their rows. At about 03:15 the owner saw the board flat while the box closed rows and said "the limit is
  after search": a census found 43 box-solved rows unrendered because of file size, and the answer was a push on
  file size and kernel cost plus a model-free conveyor. Zwöitgricht shipped its
  first near-miss row. `odinfree` was #1 at the 04:51 reading (573,018 points) and at 745,839 by 07:58.

Between the readings of 2 Dec 21:28 and 4 Dec 07:58 the account gained 506,802 points; accepted six-by-six rows carry
496,462 of them. 104 of 106 heavy-path PRs were accepted; 91 were six-by-six rows (S6-ONE 70, S6-MONO 10, S6-ANY 11).

## Who built what

| Tool (plain description) | Lane role | Model |
|---|---|---|
| Simpa-Säuli fix, Spycherfrässer-Suechi (per-declaration memory attribution), M1 checker study | research lane M1 | Mythos |
| Nötli-Spalter (NOT-count split, proven in Lean), Eis-Nötli-Zähler | research lane M2 | Mythos, Fable 5.2 takeover |
| Läärlauf-Zeller / Nachzeller (node rule), replay instrument | research lane M3 | Mythos, Fable 5.2 architect |
| H790 gate decision | inbox lane | Claude |
| Hubwaag, pregate (Vorchöschtler), solo rule, Zwöitgricht gate side | builder lane on the gate machine (seven successive sessions) | mostly not recorded; a Fable-led mix at first, switched to Opus 5.5 on 1 Dec |
| Zwöitgricht driver and workflow, Ränzlimässer (hub memory probe) | coordinator lanes | Claude |
| Chrampfchischte (queue runner), box memory check | lane manager | Claude |
| Exploration constructions (rectangle and twin-certificate reuse, guard selection), file shrinks, 23 accepted 6x6 rows | Astra lanes | GPT-6.2 Astra |
| Adversarial reviews that stopped bad plans | review lanes | Fable 5.1/5.2, Gemini 4 Carbon |

Accepted six-by-six rows by the model of the lane that built the final file: Gemini Neon 64, GPT-6.2 Astra 23, Claude
Opus 5.5 3, Mythos 1. For two rows the ledger cannot tell whether the Gemini lane or its Claude fallback made the
final file.

## The owner's decisions that moved the most

"All in on heavy rows" (3 Dec); renting the many-core box (4 Dec); mission command (26 Nov, restated 1 and 3 Dec);
swapping lanes at half their context, with the cost rule calls x context (3 Dec); "the limit is after search" (4 Dec);
Zwöitgricht (4 Dec); reuse of public Apache-2.0 hub code with credit (30 Nov); the deadline extensions.

## Public hub work this rests on

Hub PRs #142044 (Junko Tambo: exact one-NOT POR with SWAR packed guard) and #142075 (Uwe Schwarz: cover-by-roots
decomposition) are the core of the campaign's lower-bound files; #141645 supplied their renderer base. Merged hub
files were our best source of constructions that already pass the checker, and the hub's open checker, workflow and
CONTRIBUTING rules are what every gate here imitates. Thank you to everyone who publishes on the hub.
