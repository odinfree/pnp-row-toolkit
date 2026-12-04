#!/bin/bash
# qrss.sh NAME FILE.lean : Rotzbremse (memory pre-check) of one finished proof file on the box: box/rsscheck.sh runs the -j2
# plain to completion with a kill at 10 GiB. Goes to the FRONT of the queue (about 10 run in parallel on a 384-thread box).
# Receipt after the next qpull: $QLOCAL/out/rss-NAME/RSS-RECEIPT.txt. Only the proof file itself goes to the box.
# The box is loaded: its wall/CPU are NOT pregate timing (divide its CPU by about 2.0 for a rough gate-machine estimate).
# Needs box/rsscheck.sh copied to ~/box/ on the box and leansetup.sh done there (same hub commit as your gate machine).
# pnp-row-toolkit: GENERALISED copy (box address and paths from box.inc). Logic unchanged.
set -eu
. "$(dirname "$0")/box.inc"
n=$1; f=$2; case "$n" in *[!A-Za-z0-9._-]*) echo "bad name" >&2; exit 2;; esac
[ -s "$f" ] || { echo "no file" >&2; exit 2; }
case "$f" in *.lean) ;; *) echo "not a .lean file" >&2; exit 2;; esac
b=$(basename "$f")
vtry $VSSH "$BOX" "mkdir -p rss-in/$n $CQ_DIR/prio-in" || { echo "box unreachable" >&2; exit 4; }
vtry rsync -a -e "$VSSH" "$f" "$BOX:rss-in/$n/" || { echo "copy failed" >&2; exit 4; }
d=$QLOCAL/jobs; mkdir -p $d; printf '10 2\nbash $HOME/box/rsscheck.sh $HOME/rss-in/%s/%s\n' "$n" "$b" > $d/rss-$n.job
vtry rsync -a -e "$VSSH" $d/rss-$n.job "$BOX:$CQ_DIR/prio-in/" && vtry $VSSH "$BOX" "touch -d \"2018-01-01 + $(( $(date +%s) - 1796300000 )) seconds\" $CQ_DIR/prio-in/rss-$n.job && mv $CQ_DIR/prio-in/rss-$n.job $CQ_DIR/todo/" && echo "queued rss-$n (front of queue); receipt: $QLOCAL/out/rss-$n/RSS-RECEIPT.txt"
