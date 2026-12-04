# runner/box/

Runs ON the many-core box (Linux, bash, /proc). Copy this directory to `~/box/` there.

| Script | What | Status |
|---|---|---|
| `chrampfchischte.sh` | Chrampfchischte (job queue runner): `nohup bash ~/box/chrampfchischte.sh &`; queue in `$CQ_DIR` (default ~/q) | generalised, logic unchanged |
| `rsscheck.sh FILE.lean` | Rotzbremse (memory pre-check): -j2 plain to completion, kill at 10 GiB or 1,320 box CPU-s, one receipt line | generalised |
| `leansetup.sh [HUB_COMMIT]` | elan + pinned Lean + public hub checkout + prebuilt Mathlib + `PEqualNP.Defs` (apt-based) | generalised |
| `build.sh [SRC]` | build every `*.cpp` under `SRC/<package>/` natively, in parallel | generalised |

Receipt verdicts of `rsscheck.sh`: `PASS`, `PASS-SOLO-BAND-8.5-9.7GiB` (drop only if the gate machine re-runs it
solo), `OVER-9.7GiB`, `KILLED-AT-10GiB`, `KILLED-CPU>...` (far too slow), plus `LEAN-ERRORS` when Lean reported errors.
On a box that is loaded with searches the receipt's wall and CPU are not timing; its peak is.
