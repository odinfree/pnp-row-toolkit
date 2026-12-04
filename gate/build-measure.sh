#!/bin/bash
# build-measure.sh FILE.lean [THREADS=2] [MEM=14G] [CHECKOUT]: plain Lean build of one proof file in a hub checkout, in a
# memory-capped user scope (no swap), with GNU time and '#print axioms' on the file's LAST theorem.
# CHECKOUT = a pequalnp-proofs checkout (default $PNP_HUB, else ~/pequalnp-proofs) with the prebuilt Mathlib (tools/pnp.sh setup).
# Imports the file needs are built first OUTSIDE the timing (lake build <imports>). Receipt on stdout: commit, sha256, exit,
# cpu_s, wall, max_rss_kib, axioms, verdict AXIOMS-OK|FAIL. Never stages or sends anything.
# BM_NOSCOPE=1: no systemd user scope (inside a batch job that caps memory itself, or on a host without user systemd).
# Needs Linux (GNU time -v, sha256sum, systemd-run --user unless BM_NOSCOPE=1). This is the "plain" every ratio in gate/README.md uses.
#
# pnp-row-toolkit: GENERALISED copy of the gate machine's script. Changed: checkout and lake paths come from
# arguments / $PNP_HUB / PATH instead of fixed home paths. Added BM_KEEP_OUT=PATH (copy of Lean's full output; the
# original used a hard-link wrapper for this). Measurement logic and receipt format unchanged.
set -u
f=$(realpath -e "${1:?usage: build-measure.sh FILE.lean [THREADS] [MEM] [CHECKOUT]}"); th=${2:-2}; mem=${3:-14G}; P=${4:-${PNP_HUB:-$HOME/pequalnp-proofs}}
LAKE=${LAKE:-$(command -v lake || echo "$HOME/.elan/bin/lake")}
L=$P/lean; tmp=$(mktemp -d); trap 'rm -rf "${tmp:?}"' EXIT
c0=$(git -C "$P" rev-parse HEAD)   # commit at START (a janitor may fast-forward the checkout mid-run)
thm=$(grep -oE '^theorem [A-Za-z0-9_.]+' "$f" | tail -1 | cut -d' ' -f2)
imps=$(grep -oE '^import [A-Za-z0-9_.]+' "$f" | cut -d' ' -f2 | grep -v '^Mathlib' | tr '\n' ' ')
SC="systemd-run --user --scope -q -p MemoryMax=24G -p MemorySwapMax=0"; [ "${BM_NOSCOPE:-0}" = 1 ] && SC=""
( cd "$L" && $SC "$LAKE" build $imps ) > "$tmp/deps" 2>&1 || { echo "commit: $(git -C "$P" rev-parse HEAD)"; echo "verdict: FAIL (imports did not build: $imps)"; tail -3 "$tmp/deps"; exit 1; }
{ cat "$f"; printf '\n#print axioms %s\n' "$thm"; } > "$tmp/chk.lean"
SC="systemd-run --user --scope -q -p MemoryMax=$mem -p MemorySwapMax=0"; [ "${BM_NOSCOPE:-0}" = 1 ] && SC=""
cd "$L" && LEAN_NUM_THREADS=$th $SC \
  /usr/bin/time -v "$LAKE" env lean -j"$th" "$tmp/chk.lean" > "$tmp/out" 2>&1; ex=$?
axl=$(grep -h 'depends on axioms' "$tmp/out" | head -1)
c1=$(git -C "$P" rev-parse HEAD); echo "commit: $c0"; [ "$c1" != "$c0" ] && echo "commit_end: $c1 (checkout fast-forwarded during the run)"; echo "file: $f"; echo "sha256: $(sha256sum "$f" | cut -c1-64)"; echo "theorem: $thm"
echo "exit: $ex threads: $th mem_cap: $mem"
awk '/User time|System time/{s+=$NF} /Elapsed \(wall clock\)/{w=$NF} /Maximum resident set size/{r=$NF} END{printf "cpu_s: %.2f\nwall: %s\nmax_rss_kib: %s\n", s, w, r}' "$tmp/out"
echo "axioms: ${axl:-none}"
{ [ $ex -eq 0 ] && ! grep -q 'sorryAx\|: error' "$tmp/out" && echo "$axl" | grep -qE '\[(propext, Classical.choice, Quot.sound|propext, Quot.sound, Classical.choice)\]'; } && echo "verdict: AXIOMS-OK" || { echo "verdict: FAIL"; grep -m3 ': error' "$tmp/out"; }
# keep Lean's full output when asked (the pregate counts warnings in it)
[ -n "${BM_KEEP_OUT:-}" ] && cp "$tmp/out" "$BM_KEEP_OUT"
exit 0
