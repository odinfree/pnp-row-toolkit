# gate/ : know the hub verdict before you send

The hub judges a heavy file once, with a 1,200 s limit on its checker step, on a 4-vCPU x86 runner with Lean on
2 cores. A file that times out there wastes the lease and the row. These gates predict that verdict locally, cheapest
first. Every number below was measured between 1 and 4 December 2026.

| Step | Tool (plain description) | Pass line |
|---|---|---|
| 1 | `hdrcheck.py` (verbatim theorem header) | the final `theorem PEqualNP.Outside.V_meta_<id>__k<v> : <statement> :=` matches the posted template, whitespace aside |
| 2 | `runner/qrss.sh` Rotzbremse (memory pre-check) | completed -j2 plain peak < 9.7 GiB, 0 errors, 0 warnings besides `style.nameCheck` |
| 3 | `pregate.sh` Vorchöschtler (pregate: quiet pinned 2-thread plain on the gate machine) | AXIOMS-OK, wall <= 380 s (355 s for OPT7-family renders), CPU <= 440 s, peak <= 8.5 GiB (8.5-9.7 GiB: re-run solo), 0 warnings |
| 4 | `h790-gate.sh` Nünzgi-Schranke (H790 gate: the hub's checker, solo, 2 Lean threads) | ACCEPTED, wall <= 790 s, retained <= 11.8 GiB, 0 OOM events, cold build, file <= 524,000 B |
| 5 | `zwoeitgricht/` Zwöitgricht (second gate: one hub-timing run in your fork) | only for near misses (gate wall 790-850 s or twice load-voided): fork checker step ACCEPTED in <= 1,050 s |

## Files

| File | What | Status |
|---|---|---|
| `build-measure.sh` | the plain: 2-thread build of one file in a hub checkout, GNU time, `#print axioms`, receipt | generalised, logic unchanged |
| `warncount.sh` | counts Lean warnings other than the mandated `style.nameCheck` note | verbatim |
| `hdrcheck.py` | header check, `--fix` restores a whitespace-only difference | generalised (template source) |
| `pregate.sh` | one-shot pregate (production ran it as a two-slot queue daemon) | new wrapper, not run as such |
| `h790-gate.sh` + `check-value.sh` | the H790 gate around the hub's own checker in a disposable checkout | generalised, not re-run after generalisation |
| `zwoeitgricht/` | Zwöitgricht driver and workflow | generalised, see its README |

All gate scripts need x86-64 Linux; `h790-gate.sh` also needs user systemd with cgroup v2 memory accounting and at
least 25 GiB free memory (`HUBGATE_MIN_AVAIL_GIB`). Port the limits and repeat the calibration below before you trust
another CPU class. On our gate machine (x86-64 Linux) gates and plains were pinned to separate physical cores.

## Why these numbers

**The H790 line.** Over 72 merged heavy PRs the hub's checker step divided by our own gate wall ranged from 0.88 to
1.47, all accepted; hub step median 685 s, maximum 1,059 s. 790 s x 1.47 = 1,164 s, under the 1,200 s limit with a
thin margin. The variance looked like runner lottery, not memory. If you want more margin, lower the gate cap; do
not add a rule on plain CPU (next point).

**Plain CPU is not a hub predictor.** Plain-CPU numbers in our records came from several host and command kinds; 7
merged rows with 479-706 s plain ran 622-951 s on the hub and passed. A 470 s plain-CPU rule was proposed and
withdrawn the same night. The tested guard is the gate wall.

**Gate wall vs plain wall** (same machine, quiet): 1.85-2.1 x for OPT6b-era files (8 rows: 222 -> 416, 297 -> 627,
351 -> 688, 392 -> 772, 423 -> 779, 423 -> 790 passed; plains of 413, 424 and 531 s failed), median 1.95, p90 2.11.
For OPT7-family files 2.20 (336 -> 740 s). Hence the pregate lines 380 s and 355 s; 380-420 s is a coin flip;
> 420 s fails. Retained memory in the gate was about 1.35 x the plain peak.

**Load voids walls.** Gate walls are load-sensitive: a file with a 416 s quiet plain failed the gate when the machine
was loaded; searches beside the gate drove load to 60-100 and voided walls. Run the gate alone, give a wall-only
failure under load one quiet re-run, and never run searches on the gate machine.

**Kill times are not walls.** A plain that comes back at 411-424 s with a peak of about 851 MB and under 1 s of CPU
was killed by a watchdog; it says nothing about the file.

**Memory.** The hub's checker limit is about 12.6 GiB; hub logs of passed heavy files showed checker peaks of 8.6-10.0
GB of about 12.9 GB. Files whose plain peaks at 8.5-10 GiB were a coin flip on the hub, so: plain peak under 8.5 GiB
passes, 8.5-9.7 GiB gets a solo re-run and the gate's 11.8 GiB retained cap decides, above that the file goes back.
One template theorem closed by `simpa` drove a file from 3.4 to over 10 GiB; an explicit `have`/`rw`/`exact` proof of
the same step took 50 ms at 3.45 GiB (Simpa-Säuli fix). Find such spots with per-declaration memory attribution before
blaming the certificate.

**Zwöitgricht.** The fork workflow reproduces the hub: a control file ran 676 s in the fork against 699 s on the hub
(0.975). Twelve files our gate had rejected all came back ACCEPTED within 1,200 s in the fork, worst hub/gate ratio
1.41, so the gate cap stayed at 790 s and only near misses go to the fork, with a 1,050 s ship line (150 s left for
runner variance). The first one shipped: own gate 795.13 s, fork checker step 766 s, accepted by the hub.

**Hubwaag (the earlier hub-like full-check gate).** Before H790, the gate ran the full check on 4 pinned CPUs with 4
Lean threads: wall <= 641 s, retained <= 13.5 GiB, calibrated as hub/local = 1.461 on three merged files.
`HUBGATE_H790=0 h790-gate.sh ...` gives those settings. H790 replaced it for heavy rows on 2 Dec 2026.

## Use

```bash
export PNP_HUB=~/pequalnp-proofs                     # checkout with the prebuilt Mathlib, at the hub's current commit
python3 gate/hdrcheck.py --record record.json V_meta_<id>__k<v>.lean
PREGATE_CPUS=12,13 gate/pregate.sh V_meta_<id>__k<v>.lean record.json     # PASS | SOLO | RETURN <numbers>
gate/h790-gate.sh V_meta_<id>__k<v>.lean record.json                       # PASS|FAIL file=... wall_s=... reason=...
```

`h790-gate.sh` uses the hub's `tools/check-lean.mjs` and `.github/scripts/outside-guard.mjs` from your checkout, so it
follows the hub's rules as of that commit. Keep the checkout at the hub's current commit; the hub changes its checker.
