#!/bin/bash
# leansetup.sh [HUB_COMMIT] : install elan, the pinned Lean toolchain and a PUBLIC pequalnp-proofs checkout at one commit
# (public downloads only), fetch the prebuilt Mathlib and build PEqualNP.Defs. Log: ~/leansetup.log. Debian/Ubuntu (apt).
# Pin the SAME hub commit your gate machine uses, or memory numbers will not compare.
# pnp-row-toolkit: GENERALISED copy (home paths, commit as argument; the default is the commit we used on 4 Dec 2026).
exec > $HOME/leansetup.log 2>&1
set -x
C=${1:-2e74f223bd427e54b8cad56cba9817eccb2dac5e}; H=${PNP_HUB:-$HOME/pequalnp-proofs}
export DEBIAN_FRONTEND=noninteractive; apt-get install -y -qq git curl time >/dev/null 2>&1
[ -x $HOME/.elan/bin/elan ] || curl -sSf https://raw.githubusercontent.com/leanprover/elan/master/elan-init.sh | sh -s -- -y --default-toolchain none
export PATH=$HOME/.elan/bin:$PATH
[ -d $H/.git/refs ] || { mkdir -p $H && cd $H && git init -q && git remote add origin https://github.com/open-goat/pequalnp-proofs.git; }
cd $H && git fetch --quiet --depth 1 origin $C && git checkout --quiet FETCH_HEAD && git rev-parse HEAD
cd lean && cat lean-toolchain && (lake exe cache get || echo CACHE-GET-FAILED) && nice -n 5 lake build PEqualNP.Defs && echo LEAN-READY
date -u
