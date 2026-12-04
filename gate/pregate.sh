#!/bin/bash
# pregate.sh FILE.lean RECORD.json : Vorchöschtler (pregate: the cheap screen in front of the H790 gate).
# Checks in this order and prints one verdict line:
#   bytes <= 524,000 ; verbatim theorem header (hdrcheck.py) ; quiet pinned 2-thread plain build (build-measure.sh) with
#   AXIOMS-OK, wall <= PREGATE_WALL_MAX (380 s; use 355 for OPT7-family renders), CPU <= 440 s, peak <= 8,912,896 KiB
#   (8.5 GiB), and zero Lean warnings other than the mandated style.nameCheck note.
# Verdicts: PASS (send it to h790-gate.sh) | SOLO (only miss: peak 8.5-9.7 GiB; re-run alone, the gate's 11.8 GiB cap
#   decides) | RETURN <why> (cut the file and come back).
# Env: PREGATE_CPUS="12,13" pins the plain to two free physical cores (taskset); PNP_HUB = hub checkout.
# Run it on the gate machine itself, never beside a running gate: the measured gate/plain ratios assume a quiet box.
#
# pnp-row-toolkit: NEW one-shot wrapper. It composes the gate machine's pieces (build-measure.sh, warncount.sh,
# hdrcheck.py) with the thresholds of the production pregate (v4, 3-4 Dec 2026). The production version was a queue
# daemon with inbox directories and two pinned slots; this wrapper was not run as such.
set -u
here=$(cd "$(dirname "$0")" && pwd)
f=${1:?usage: pregate.sh FILE.lean RECORD.json}; rec=${2:?usage: pregate.sh FILE.lean RECORD.json}
WMAX=${PREGATE_WALL_MAX:-380}; CMAX=${PREGATE_CPU_MAX:-440}; KMAX=8912896; KSOLO=10171187
sz=$(wc -c <"$f" | tr -d ' ')
[ "$sz" -le 524000 ] || { echo "RETURN size $sz B > 524,000"; exit 1; }
h=$(python3 -I "$here/hdrcheck.py" --record "$rec" "$f" 2>&1 | tail -1)
[[ "$h" == *" OK" ]] || { echo "RETURN header check: $h"; exit 1; }
out=$(mktemp); log=$(mktemp); trap 'rm -f "$out" "$log"' EXIT
PIN=""; [ -n "${PREGATE_CPUS:-}" ] && PIN="taskset -c $PREGATE_CPUS"
BM_KEEP_OUT=$out $PIN "$here/build-measure.sh" "$f" 2 14G > "$log" 2>&1
cpu=$(awk '/^cpu_s:/{print $2}' "$log"); wl=$(awk '/^wall:/{print $2}' "$log"); rss=$(awk '/^max_rss_kib:/{print $2}' "$log")
vd=$(sed -n 's/^verdict: //p' "$log" | head -1); ax=$(sed -n 's/^axioms: //p' "$log" | head -1)
ws=$(awk -v w="$wl" 'BEGIN{n=split(w,a,":"); s=0; for(i=1;i<=n;i++) s=s*60+a[i]; printf "%.2f", s}')
nw=$("$here/warncount.sh" "$out")
r="cpu ${cpu:-?} s, wall ${ws} s, peak ${rss:-?} KiB, axioms ${ax:-?}, verdict ${vd:-?}, non-nameCheck warnings $nw, bytes $sz"
ok=$(awk -v c="${cpu:-9999}" -v w="$ws" -v m="${rss:-99999999}" -v W="$WMAX" -v C="$CMAX" -v K="$KMAX" 'BEGIN{print (c<=C && w<=W && m<=K)?1:0}')
solo=$(awk -v c="${cpu:-9999}" -v w="$ws" -v m="${rss:-0}" -v W="$WMAX" -v C="$CMAX" -v K="$KMAX" -v S="$KSOLO" 'BEGIN{print (c<=C && w<=W && m>K && m<=S)?1:0}')
if [[ "$vd" == AXIOMS-OK* ]] && [ "$nw" = 0 ] && [ "$ok" = 1 ]; then echo "PASS $r"; exit 0; fi
if [[ "$vd" == AXIOMS-OK* ]] && [ "$nw" = 0 ] && [ "$solo" = 1 ]; then echo "SOLO $r"; exit 3; fi
echo "RETURN $r"; exit 1
