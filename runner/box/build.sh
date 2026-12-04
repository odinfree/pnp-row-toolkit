#!/bin/bash
# build.sh [SRC_DIR] : build every solver source under SRC_DIR/<package>/*.cpp natively and in parallel (x86-64, -march=native).
# Log: SRC_DIR/build.log ("OK pkg/bin" or "FAIL pkg/bin <first error>"), then BUILD-DONE.
# pnp-row-toolkit: GENERALISED copy (source dir as argument, every package directory instead of a fixed list).
S=${1:-$HOME/src}; cd "$S" || exit 1
: > "$S/build.log"
for d in */; do d=${d%/}; for f in $d/*.cpp; do [ -e "$f" ] || continue; b=$(basename $f .cpp)
  ( g++ -O3 -march=native -std=c++17 -pthread $f -o $d/$b 2>$d/$b.build.log && echo "OK $d/$b" >> "$S/build.log" || echo "FAIL $d/$b $(head -c 160 $d/$b.build.log | tr '\n' ' ')" >> "$S/build.log" ) &
done; done; wait; echo BUILD-DONE >> "$S/build.log"
