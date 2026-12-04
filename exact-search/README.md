# exact-search/ : exact circuit search for one-active-row-and-column tables (no Lean output)

Status: **NEW** to this repository. Contributed by Leg0shii under the Apache License 2.0 of this repository. Every
tool here ran as shipped on our own machines (a 4-core cloud box and a 24-thread desktop) between 26 Nov and
4 Dec 2026, unless its own README says otherwise.

## What this is, and what it is not

The six-by-six desk rows are tables on six x-inputs and six y-inputs where exactly one x and one y is on, which
is the same "one x and one y" promise model these tools were built for. The tools compute the exact minimum
number of AND/OR/NOT gates (fan-in 2) for such a table, or the AND/OR-only minimum, and print a witness circuit
that is checked on every cell before it is printed.

They produce **no Lean certificate**. A refutation here ("no circuit with k gates") is a search result, not a
proof the hub accepts. What they are good for, measured:

- **Screening a row before you build a Lean file.** Is the posted value V right? Is a "find a circuit of at most K
  gates" unit false? (See [../negative-results/exact-search-findings.md](../negative-results/exact-search-findings.md):
  several of the one-NOT "at most 13" units are below the any-NOT minimum, so they are false.)
- **Witnesses.** A circuit the search prints is the whole upper-bound half of a value file.
- **Lower bounds across models.** The any-NOT minimum (`gcr`) is a lower bound for the one-NOT model too, since
  one-NOT circuits are a subset. The monotone minimum (`gmr`) is the value for S6-MONO rows.

We built these for our own research question (claim U below), not for the desk, so the documentation inside each
folder is about that question. The mechanics carry over unchanged.

## Folders

| Path | What | Kind |
|---|---|---|
| [solver/fast-exact/](solver/fast-exact/README.md) | `rust/exact`: exact search, modes `gcr` (AND/OR/NOT) and `gmr` (AND/OR), multi-threaded with work donation; `rust/cgp`: fast upper-bound search; `py/`: a resumable pipeline over all grid classes; `classes/`: all twin-free 5x5, 5x6 and 6x6 classes | Rust + Python |
| [solver/treedp/](solver/treedp/notes.md) | `cdprs`, `mdprs`: trees-plus-defects dynamic programs, a different exact engine; `literature.md`: what the literature offers beyond a DFS | Rust + notes |
| [solver/satx/](solver/satx/README.md) | SAT encoding of the same question (python-sat), with a correctness comparison and a benchmark against the search | Python |
| [sixinput/](sixinput/) | `sat6b.py`: exact synthesis for plain six-input tables with optional NOT cap and depth cap; `fence.py`: the same split by level structure ("fences") over a process pool; `sat6x.py`: the variant behind the PC batch of section 1 of the findings, on top of solver/satx (`python3 sat6x.py ../solver/satx TABLE K [--depth D] [--maxnot M] [--plain]`) | Python |
| [study/flipenum/](study/flipenum/README.md) | variant of the exact solver that prints **every** minimal circuit, used to study single-cell flips | Rust + Python |
| [study/flip-notes/](study/flip-notes/README.md) | notes and scripts of that study | notes |
| [data/six-verify/](data/six-verify/summary.md) | results of the full run on all 5,433 twin-free 5x6 classes and part of the 6x6 classes (the per-class 5x6 file `5x6.jsonl` is available on request) | data |
| [data/tree/](data/tree/) | checked certificates of the trees-plus-defects runs (`certificates.txt`) and their check (`verify.log`); the run logs are available on request | data |
| [data/flip5/](data/flip5/rep5.md) | 5x5 flip results (the raw `res5.jsonl` is available on request) | data |
| [findings/lean-lowerbound-route.md](findings/lean-lowerbound-route.md) | how the merged `V_meta_*` value files on the hub are built, read from the files themselves | note |

## Quick start

Needs an x86-64 CPU with BMI2 and AVX2: `rust/exact` builds with `target-cpu=x86-64-v3` and uses pext/pdep (on
Zen 1 and Zen 2 these run in microcode and are slow); the other Rust crates build with `target-cpu=native`. The
SAT tools (solver/satx, sixinput) need Python 3 with python-sat (`pip install python-sat`).

```bash
cd solver/fast-exact/rust/exact && cargo build --release      # needs a recent stable Rust
# c (AND/OR/NOT minimum) of a 6x6 table; hex = the table with bit u*6+v = cell (u, v)
THREADS=8 VERBOSE=1 ./target/release/exact gcr 6 6 3caac367f 0 1
# stop after level 13 (a refutation of all sizes <= 13 if it ends without a circuit)
THREADS=8 KMAX=13 ./target/release/exact gcr 6 6 3caac367f 0 1
```

For the desk tables we used the posted decimal table number, converted to hex (for example L-meta-133971:
16285185663 = 0x3caac367f). Check the bit order against a row whose value you know before relying on it.

## Speed (measured)

- 6x6, asymmetric table, all sizes up to 12 refuted: 17 to 35 s on one core.
- 6x6, level 13: about 6 minutes on 4 threads (L-meta-133971's table: all sizes up to 13 refuted in 346 s; the
  benchmark table eae7d5343: 393 s on 2 threads). On 19 threads of the desktop, L-meta-133914's table took 107 s.
- Each further gate costs about 30 to 40 times more work, so level 14 is roughly 20 to 30 minutes on 24 threads.
  That is an estimate from the growth factor, not a measurement.
- SAT on the same question (solver/satx) is about 300 times slower with NOT and about 10,000 times slower
  monotone on 5x5, and the gap grows with every gate. The search wins because of its information and unate
  pruning, which a CNF does not express.

What these tools do **not** have: a cap on the number of NOT gates. We tried a patch for it (not included,
because its soundness for refutations was never audited). Use the any-NOT lower bound instead.

## Claim U (why these tools exist)

Claim U says that m(A) <= c(A) + r + q - 5 for every twin-free r x q grid A (r, q >= 3). Here m is the monotone
circuit size and c the AND/OR/NOT circuit size, both on the one-x-one-y promise. It is open in general. With
these tools we checked it on every twin-free 5x6 class (5,433 classes, no suspect). The 6x6 run was stopped part
way; [data/six-verify/summary.md](data/six-verify/summary.md) has the state.

Two notes that the fast-exact README cites, ONE-REUSE.md and dir8-sandwich.md, are not included here.
