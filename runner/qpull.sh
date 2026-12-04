#!/bin/bash
# qpull.sh [--once] : pull results from the box every 3 min (data only; nothing is pushed except job files and sources).
# Writes $QLOCAL/out/<job>/, $QLOCAL/runner.log and one status line per pull to $QLOCAL/box-status.log
# (load, free GB, todo/run/done counts). Run it in the background on the machine that owns the work.
# pnp-row-toolkit: GENERALISED copy (box address and paths from box.inc; --once added). Logic unchanged.
. "$(dirname "$0")/box.inc"
D=$QLOCAL; mkdir -p $D/out
while :; do
  vtry rsync -a --timeout=120 -e "$VSSH" --exclude='job.sh' "$BOX:$CQ_DIR/out/" $D/out/ || echo "$(date -u +%FT%TZ) PULL-FAILED" >> $D/box-status.log
  vtry rsync -a --timeout=30 -e "$VSSH" "$BOX:$CQ_DIR/runner.log" $D/runner.log
  s=$(vtry $VSSH "$BOX" "cd $CQ_DIR && echo \"\$(date -u +%FT%TZ) load=\$(cut -d' ' -f1 /proc/loadavg) free_gb=\$(awk '/MemAvailable/{print int(\$2/1048576)}' /proc/meminfo) todo=\$(ls todo | wc -l) run=\$(ls run | wc -l) done=\$(ls done | wc -l)\"" | tail -1); [ -n "$s" ] && echo "$s" >> $D/box-status.log || echo "$(date -u +%FT%TZ) STATUS-FAILED" >> $D/box-status.log
  [ "${1:-}" = --once ] && break
  sleep 180
done
