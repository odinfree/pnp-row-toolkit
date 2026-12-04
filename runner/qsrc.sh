#!/bin/bash
# qsrc.sh NAME DIR : copy solver SOURCE files (only *.cpp *.c *.h *.hpp *.py *.in *.txt *.json *.tsv, at most 20 MB each) from DIR
# to the box as ~/src/NAME/. Binaries are not copied: build on the box (box/build.sh, or g++ inside your job).
# HARD RULE: no credentials, keys, tokens, .git, lease or desk files. Public inputs and solver sources only.
# pnp-row-toolkit: GENERALISED copy (box address from box.inc). Logic unchanged.
set -eu
. "$(dirname "$0")/box.inc"
n=$1; d=$2
case "$n" in *[!A-Za-z0-9._-]*) echo "bad name" >&2; exit 2;; esac
if grep -r -l -i -E 'BEGIN [A-Z ]*PRIVATE KEY|ghp_[A-Za-z0-9]{20}|github_pat_|sk-[A-Za-z0-9]{20}|password *=|api[_-]?key *=' "$d" 2>/dev/null | head -3 | grep -q .; then echo "REFUSED: something in $d looks like a secret" >&2; exit 3; fi
for i in 1 2 3 4 5 6 7 8; do rsync -a --max-size=20m --prune-empty-dirs -e "$VSSH" --exclude .git --exclude '*.env' --exclude '*token*' --exclude '*secret*' --exclude '*.pem' --exclude '*.key' --exclude 'owner' --include='*/' --include='*.cpp' --include='*.c' --include='*.h' --include='*.hpp' --include='*.py' --include='*.in' --include='*.txt' --include='*.json' --include='*.tsv' --exclude='*' "$d"/ "$BOX:src/$n/" 2>/dev/null && { echo "copied to box:src/$n/"; exit 0; }; sleep 6; done
echo "could not reach the box" >&2; exit 4
