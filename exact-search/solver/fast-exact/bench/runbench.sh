#!/bin/bash
# runbench.sh <exact_bin> <d3_py_dir|-> <outdir> <ids...>   ; runs one benchmark line per call
BIN=$1; PYD=$2; OUT=$3; shift 3
SC=$(dirname $(readlink -f $0))
mkdir -p $OUT
for id in "$@"; do
  line=$(grep -P "^$id\t" $SC/bench.txt); kind=$(echo "$line"|cut -f2); a=$(echo "$line"|cut -f3)
  set -- $a
  t0=$(date +%s.%N)
  if [ $kind = exact ]; then KMAX=$7 UBLIM=0 VERBOSE=1 $BIN $1 $2 $3 $4 $5 $6 > $OUT/$id.out 2> $OUT/$id.err
  elif [ $kind = thr ]; then UBLIM=0 VERBOSE=1 $BIN $1 $2 $3 $4 > $OUT/$id.out 2> $OUT/$id.err
  else python3 $PYD/d3.py $1 $2 $3 $4 $5 > $OUT/$id.out 2> $OUT/$id.err; fi
  t1=$(date +%s.%N)
  echo -e "$id\t$(echo "$t1 - $t0"|bc)\t$(tail -1 $OUT/$id.out|cut -c1-150)" >> $OUT/times.tsv
done
