#!/bin/bash
# Full run on one machine. Resumable: rerun the same script after an interruption.
set -e
cd "$(dirname "$0")"
CORES=${CORES:-20}
# exact solver: all pruning switches (F11 U1 NB PN DM RO RO1) are on by default; F11=0 U1=0 RO=0 gives the round-1 solver
python3 -c "from pysat.solvers import Cadical153" || { echo "pip install python-sat first"; exit 1; }
test -x rust/cgp/target/release/cgp || (cd rust/cgp && cargo build --release)
test -x rust/exact/target/release/exact || (cd rust/exact && cargo build --release)
# pass 1: upper bounds (stages A, B, C, C')
python3 py/pipeline.py --shape 5x6 --classes classes/cls5x6.txt --out out --cores $CORES --no-d 2>&1 | tee -a out_5x6.log
python3 py/pipeline.py --shape 6x6 --classes classes/cls6x6.txt --out out --cores $CORES --no-d 2>&1 | tee -a out_6x6.log
python3 py/collect.py out 5x6=classes/cls5x6.txt 6x6=classes/cls6x6.txt | tee summary_pass1.txt
# pass 2: exact c refutation for classes left at m_UB = threshold + 1 (and d3 at threshold+1 for threshold+2)
python3 py/pipeline.py --shape 5x6 --classes classes/cls5x6.txt --out out --cores $CORES --only-d --d-secs ${D56:-3600} --d-threads ${DT:-1} 2>&1 | tee -a out_5x6.log
python3 py/pipeline.py --shape 6x6 --classes classes/cls6x6.txt --out out --cores $CORES --only-d --d-secs ${D66:-7200} --d-threads ${DT:-1} 2>&1 | tee -a out_6x6.log
python3 py/collect.py out 5x6=classes/cls5x6.txt 6x6=classes/cls6x6.txt | tee summary_final.txt
