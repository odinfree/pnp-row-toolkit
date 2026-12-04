#!/bin/bash
# pc20.sh [threads list] : scaling run of the exact solver on a many-core machine (written for the
# 20-core the 24-thread PC box; not measured there yet). Run from package/bench after building rust/exact.
# Output: pc_out/<threads>/<id>.{out,err} and pc_out/summary.tsv
#   id  threads  wall_s  cpu_s  nodes  answer
# Checks: answers (levels / sizes) must not depend on the thread count, refutation node counts must be
# identical for every thread count (round 5: the job split no longer re-searches shallow nodes), every
# circuit is re-checked on all cells by checkcirc.py.
set -u
D=$(dirname $(readlink -f $0)); B=$D/../rust/exact/target/release/exact
TL=${1:-"1 2 4 8 12 16 20"}
O=$D/pc_out; mkdir -p $O; : > $O/summary.tsv
run() { # id threads env... -- args...
  id=$1; t=$2; shift 2; mkdir -p $O/$t
  local envs=(); while [ "$1" != "--" ]; do envs+=("$1"); shift; done; shift
  TIMEFORMAT="%R %U %S"
  tm=$( { time env "${envs[@]}" THREADS=$t UBLIM=0 VERBOSE=1 $B "$@" > $O/$t/$id.out 2> $O/$t/$id.err; } 2>&1 )
  set -- $tm
  nodes=$(tail -1 $O/$t/$id.out | awk -F'\t' '{print ($2=="gcr"||$2=="gmr")?$9:"-"}')
  ans=$(tail -1 $O/$t/$id.out | cut -f5-7)
  echo -e "$id\t$t\t$1\t$(echo "$2 + $3" | bc)\t$nodes\t$ans" | tee -a $O/summary.tsv
}
for t in $TL; do
  while IFS=$'\t' read -r id kind a; do
    case "$id" in \#*|D*) continue;; esac
    set -- $a
    if [ "$kind" = exact ]; then run $id $t KMAX=$7 -- $1 $2 $3 $4 $5 $6
    else run $id $t X=0 -- $1 $2 $3 $4; fi
  done < $D/bench.txt
done
# the k = 13 refutation of eae7d5343 (round 4: 68.6 s on 24 threads of a 24-thread PC)
run E6_k13 20 KMAX=13 -- gcr 6 6 eae7d5343 7200 13
python3 $D/checkcirc.py $O/*/*.out
echo "node counts per id must be equal across thread counts:"
awk -F'\t' '$5!="-"{n[$1]=n[$1]" "$5} END{for(i in n) print i":"n[i]}' $O/summary.tsv
# parallel tuning sweep on the short refutations (round 5 defaults: JOBS_PER_THREAD=16, DON_MINSLACK=2)
for cfg in "JOBS_PER_THREAD=64 DON_MINSLACK=0" "JOBS_PER_THREAD=16 DON_MINSLACK=0" "JOBS_PER_THREAD=16 DON_MINSLACK=2" "JOBS_PER_THREAD=4 DON_MINSLACK=2" "JOBS_PER_THREAD=4 DON_MINSLACK=3"; do
  for t in 8 20; do
    TIMEFORMAT=%R
    e3=$( { time env $cfg THREADS=$t KMAX=11 UBLIM=0 $B gcr 5 6 34a9e647 3600 0 > /dev/null 2>&1; } 2>&1 )
    e1=$( { time env $cfg THREADS=$t KMAX=10 UBLIM=0 $B gcr 5 5 1ecd567 3600 0 > /dev/null 2>&1; } 2>&1 )
    e5=$( { time env $cfg THREADS=$t KMAX=12 UBLIM=0 $B gcr 6 6 eae7d5343 3600 12 > /dev/null 2>&1; } 2>&1 )
    echo -e "tune\t$cfg\tthreads $t\tE3 $e3\tE1 $e1\tE5 $e5" | tee -a $O/summary.tsv
  done
done
