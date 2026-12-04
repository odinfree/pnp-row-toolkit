#!/bin/bash
# qsub.sh NAME RAM_GB THREADS SCRIPTFILE : queue a job for Chrampfchischte (job queue runner for a many-core box).
# SCRIPTFILE is a bash script that runs on the box in $CQ_DIR/out/NAME/ (write results and checkpoints there).
# Declare honest RAM and threads: the runner starts a job when free RAM > RAM_GB + 10 GB and the threads fit.
# Jobs from this script are back-dated 30 days so they run before bulk filler (the runner takes the oldest mtime first).
# HARD RULE: the script and anything it needs contain NO credentials, keys, tokens, lease or desk data. Inputs = public
# table numbers and public witness/plan JSON only. Results: qpull.sh -> $QLOCAL/out/NAME/{stdout.log,rc,...}.
# pnp-row-toolkit: GENERALISED copy of the fleet's submit script (box address and paths from box.inc). Logic unchanged.
set -eu
. "$(dirname "$0")/box.inc"
n=$1; ram=$2; thr=$3; s=$4
case "$n" in *[!A-Za-z0-9._-]*) echo "bad name" >&2; exit 2;; esac
if grep -q -i -E 'token|secret|password|PRIVATE KEY|\.ssh|\.config|gh auth|pequalnp\.com' "$s"; then echo "REFUSED: script mentions secrets or the desk" >&2; exit 3; fi
d=$QLOCAL/jobs; mkdir -p $d; { echo "$ram $thr"; cat "$s"; } > $d/$n.job
old=$(date -v-30d +%Y%m%d%H%M.%S 2>/dev/null || date -d '30 days ago' +%Y%m%d%H%M.%S); touch -t "$old" $d/$n.job
for i in 1 2 3 4 5 6 7 8; do rsync -a -e "$VSSH" $d/$n.job "$BOX:$CQ_DIR/todo/" 2>/dev/null && { echo "queued $n (ram $ram GB, $thr threads); results in $QLOCAL/out/$n/ after the next qpull"; exit 0; }; sleep 6; done
echo "could not reach the box; job file kept in $d/$n.job" >&2; exit 4
