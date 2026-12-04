# pnp-row-toolkit

Gates, a queue runner, agent rules and lessons for the heavy six-by-six lower-bound rows of
[pequalnp.com](https://pequalnp.com), the desk of the Lean proof hub
[open-goat/pequalnp-proofs](https://github.com/open-goat/pequalnp-proofs). Everything here was used between
2 and 4 December 2026 by the `odinfree` campaign, a fleet of language-model agent lanes run by one human owner. It
is shared so that other contributors lose fewer rows to timeouts, and so that the dead ends are not walked twice.

One part is an outside contribution: [exact-search/](exact-search/README.md) and its findings file were written and
measured by Leg0shii. The campaign did not use them and has not re-run them.

The toolkit judges Lean files. It never talks to the desk and never opens pull requests: leasing a row and sending
the file stay your own steps, under the hub's rules (see [desk/](desk/README.md)).

## The problem

A heavy row reads, for example, *"Six-by-six table 7429580793 needs exactly 15 AND/OR/NOT gates with at most one NOT
and at most two earlier wires per gate on one active row and column"*. Its Lean statement has two halves:

- **upper bound**: some circuit of that kind with V gates computes the table (a witness circuit, easy to check);
- **lower bound**: every such circuit has at least V gates. This half is the work. It needs a certificate that the
  Lean kernel replays: a search over all circuits of V-1 gates, cut down to a size the kernel can afford.

The hub checks the file on a 4-vCPU x86 Linux runner with Lean on 2 cores, a 1,200 s limit for the checker step,
at most 524,288 bytes per file, the posted statement verbatim and no axioms beyond `propext`, `Classical.choice`,
`Quot.sound`. So a heavy file has to be small **and** fast **and** fit in memory. Most rows in the one-NOT family
(S6-ONE) were priced at 14,400 points each in December 2026; the any-NOT family (S6-ANY) and the monotone family
(S6-MONO) exist too.

A file that times out on the hub wastes the lease and the row. The gates here predict the hub's verdict on your own
machine, cheapest check first.

## The checks, in order

```
your Lean proof file + the row record
  -> header check                   gate/hdrcheck.py
  -> memory check                   runner/qrss.sh  Rotzbremse (memory pre-check, kill at 10 GiB)
  -> pregate                        gate/pregate.sh  Vorchöschtler (quiet 2-thread plain, wall <= 380 s)
  -> H790 gate                      gate/h790-gate.sh  Nünzgi-Schranke (hub checker, 2 threads, wall <= 790 s)
  -> near misses only               gate/zwoeitgricht/  Zwöitgricht (one hub-timing run in your fork)
  -> your lease + your one-file PR  desk/README.md
```

## Quick start (gate one file)

Needs: Python 3.10+, Node (for the hub's guard), a clone of the hub with the prebuilt Mathlib
(`tools/pnp.sh setup` in the hub repo), and an x86-64 Linux machine with user systemd and cgroup v2.

```bash
export PNP_HUB=~/pequalnp-proofs                     # your hub checkout
F=work/V_meta_<id>__k<V>.lean                        # your proof file
R=work/record.json                                   # the desk's entry for the row: id, title, template, imports
python3 gate/hdrcheck.py --record $R $F              # the theorem header matches the posted statement
runner/qrss.sh m-<id> $F                             # or any -j2 plain to completion with a 10 GiB kill
gate/pregate.sh $F $R && gate/h790-gate.sh $F $R
```

Each directory's README has the details, the measured numbers and the failure modes.

## What is in here

| Directory | Tool (plain description) | Kind |
|---|---|---|
| [gate/](gate/README.md) | Nünzgi-Schranke (H790 gate), Vorchöschtler (pregate), header check, Zwöitgricht (second gate: hub-timing run in your fork) | gates, generalised |
| [runner/](runner/README.md) | Chrampfchischte (job queue runner for a many-core box), Rotzbremse (memory pre-check) | runner |
| [desk/](desk/README.md) | polite-client rules, Pünktlizähler (read-only points reader) | note + script |
| [agents/](agents/README.md) | heavy-lane rules, Stafettehölzli (handoff template for a fresh lane), Halbziit-Wächsel (swap a lane at half its context), Rucksackwaag (context meter), Brennholz-Buechhalter (token-burn meter) | harness |
| [negative-results/](negative-results/README.md) | three closed hard problems and other dead routes, with measurements | notes |
| [refutations/](refutations/README.md) | Näisäger (prove a posted unit false): method, Lean pattern, checker | method + script |
| [exact-search/](exact-search/README.md) | exact circuit search for one-active-row-and-column tables (any-NOT and monotone minimum, checked witnesses, no Lean output), six-input SAT synthesis, and their measurements; contributed by Leg0shii | solvers + data |
| [HISTORY.md](HISTORY.md) | the campaign's timeline and who built what, by model and lane role | history |

Each file says in its header whether it ran in production as shipped here ("verbatim"), with paths turned into
parameters ("GENERALISED copy"), or was written for this repository ("NEW"). Test a generalised file on one row
before you rely on it.

## Results (4 December 2026)

- 106 pull requests went out on the heavy path between 2 Dec 21:48 and 4 Dec 08:30 CET; 104 were accepted
  by the hub. 91 of the accepted rows were six-by-six rows worth 510,862 points at their
  lease prices: S6-ONE 70 rows (471,757), S6-MONO 10 (35,443), S6-ANY 11 (3,662).
- Over 72 merged heavy PRs the hub's checker step divided by our own gate wall ranged from 0.88 to 1.47. That ratio
  is where the 790 s line comes from (see [gate/](gate/README.md)).
- Between the readings of 2 Dec 21:28 and 4 Dec 07:58 the account gained 506,802 points; accepted six-by-six rows
  carry 496,462 of them. `odinfree` was #1 on the all-time points board at the 04:51 reading of 4 Dec (573,018
  points) and stood at 745,839 at 07:58.
- A rented 384-thread box, driven by the queue runner, closed 38 of 79 rows on which our local searches had timed
  out, in its first 41 minutes.
- Zwöitgricht's first run shipped a row the own gate had rejected at 795 s (fork checker step 766 s, accepted).

Numbers are from the campaign ledger; times are CET (UTC+1).

## Scope

The toolkit starts where you have a Lean file and ends where you know whether to send it. It holds no lease or send
tooling, no desk automation, no tracking of other accounts and no machine setup.

The contributed `exact-search/` tools sit before that starting point: they screen a posted unit by search and
produce witness circuits, not Lean files.

## Credits and licence

The gates imitate the hub's open checker, workflow and CONTRIBUTING rules; `gate/zwoeitgricht/hubtiming.yml` is a
modified copy of the hub's checker workflow. Details in [NOTICE](NOTICE); who built what in
[HISTORY.md](HISTORY.md). Thank you to everyone who publishes on the hub.

Apache License 2.0, see [LICENSE](LICENSE).
