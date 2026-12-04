#!/bin/bash
# rsscheck.sh FILE.lean : Rotzbremse (memory pre-check: -j2 plain of the exact file to completion, kill at 10 GiB RSS) on the
# many-core box. Prints one receipt line (also RSS-RECEIPT.txt in the cwd): sha256, bytes, peak_rss_kib, CPU, wall, errors,
# warnings, axioms, verdict_rss = PASS | PASS-SOLO-BAND-8.5-9.7GiB | OVER-9.7GiB | KILLED-AT-10GiB | KILLED-CPU (+ LEAN-ERRORS).
# The box is loaded with searches: wall and CPU here are NOT pregate timing; the peak RSS is the result (it matched the
# pregate peak within 0.5 percent on two files). CPUMAX (default 1320 box CPU-s) kills hopeless files early.
# pnp-row-toolkit: GENERALISED copy (hub checkout from $PNP_HUB, default ~/pequalnp-proofs; elan from ~/.elan). Logic unchanged.
f=$1; export PATH=$HOME/.elan/bin:$PATH; L=${PNP_HUB:-$HOME/pequalnp-proofs}/lean
thm=$(grep -oE '^theorem [A-Za-z0-9_.]+' "$f" | tail -1 | cut -d' ' -f2)
{ cat "$f"; printf '\n#print axioms %s\n' "$thm"; } > chk.lean
cp chk.lean $L/.rss-$$.lean
( cd $L && LEAN_NUM_THREADS=2 /usr/bin/time -v lake env lean -j2 .rss-$$.lean > $OLDPWD/lean.out 2> $OLDPWD/time.out; echo $? > $OLDPWD/lean.rc ) &
w=$!; killed=0; peak=0; slow=0; CPUMAX=${CPUMAX:-1320}
while kill -0 $w 2>/dev/null; do
  r=$(ps -eo rss,args | awk -v t=".rss-$$.lean" 'index($0,t) && $2 ~ /lean$/ {if($1>m)m=$1} END{print m+0}')
  [ "$r" -gt "$peak" ] && peak=$r
  if [ "$r" -gt 10485760 ]; then pkill -f ".rss-$$.lean"; killed=1; break; fi
  c=$(ps -eo cputimes,args | awk -v t=".rss-$$.lean" 'index($0,t) && $2 ~ /lean$/ {if($1>m)m=$1} END{print m+0}')
  if [ "$c" -gt "$CPUMAX" ]; then pkill -f ".rss-$$.lean"; slow=1; break; fi
  sleep 2
done
wait $w 2>/dev/null; rm -f $L/.rss-$$.lean
tr=$(awk '/Maximum resident set size/{print $NF}' time.out); [ -n "$tr" ] && [ "$tr" -gt "$peak" ] && peak=$tr
cpu=$(awk '/User time|System time/{s+=$NF} END{printf "%.1f", s}' time.out); wall=$(awk '/Elapsed \(wall clock\)/{print $NF}' time.out)
err=$(grep -c ': error' lean.out); warn=$(grep -c ': warning' lean.out); ax=$(grep -h 'depends on axioms' lean.out | head -1)
rc=$(cat lean.rc 2>/dev/null || echo 999)
v=PASS; [ -z "$ax" ] && [ "$err" = 0 ] && v="INCOMPLETE-NO-AXIOMS-LINE(rc=$rc)"; [ $slow = 1 ] && v="KILLED-CPU>${CPUMAX}s-ON-BOX(far too slow: gate-machine limit is 440 CPU-s; loaded box runs about 2.0x the gate-machine CPU time)"; [ $killed = 1 ] && v="KILLED-AT-10GiB"; [ "$peak" -ge 10171187 ] && [ $killed = 0 ] && v="OVER-9.7GiB"; [ "$peak" -ge 8912896 ] && [ "$peak" -lt 10171187 ] && [ $killed = 0 ] && [ "$v" = PASS ] && v="PASS-SOLO-BAND-8.5-9.7GiB"; [ "$err" -gt 0 ] && v="$v LEAN-ERRORS"
echo "sha256=$(sha256sum "$f" | cut -c1-64) bytes=$(stat -c %s "$f") peak_rss_kib=$peak peak_gib=$(awk -v p=$peak 'BEGIN{printf "%.2f", p/1048576}') cpu_s_loaded_box=$cpu wall_loaded_box=$wall errors=$err warnings=$warn axioms=\"$ax\" verdict_rss=$v" | tee RSS-RECEIPT.txt
grep ': error' lean.out | head -5
