#!/bin/bash
# pnp-row-toolkit: verbatim copy of the pregate's warning counter (works as is).
# warncount.sh LEAN_OUT: number of Lean warning messages other than the exempt style.nameCheck note (H790-DELIVERY 4b); 'nolog' if missing.
[ -s "$1" ] || { echo nolog; exit 0; }
awk 'function close_blk(){ if(blk!="" && blk !~ /nameCheck/) n++; blk="" }
     /^[^ ]*:[0-9]+:[0-9]+: (warning|error|info|note|information)/ { close_blk(); if ($0 ~ /: warning/) blk=$0; next }
     /^(warning|error): / { close_blk(); if ($0 ~ /^warning/) blk=$0; next }
     /Command being timed:/ { close_blk(); next }
     { if (blk!="") blk=blk "\n" $0 }
     END { close_blk(); print n+0 }' "$1"
