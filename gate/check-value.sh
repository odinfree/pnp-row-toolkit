#!/bin/bash
# check-value.sh RECORD.json FILE.lean : the hub's checker on one value file, as the hub runs it: outside-guard.mjs (imports),
# then tools/check-lean.mjs with the statement built from the row record (template with @@VALUE@@ = the k in the file name).
# Called by h790-gate.sh inside its scope with REPO = a disposable hub checkout. Value files only: V_meta_<id>__k<v>.lean.
# pnp-row-toolkit: GENERALISED copy (lock file location and default records directory). Logic unchanged.
set -euo pipefail
name=$(basename "$2" .lean)
[[ "$name" =~ ^V_meta_([0-9]+)__k(0|[1-9][0-9]*)$ ]]
id=L-meta-${BASH_REMATCH[1]}
value=${BASH_REMATCH[2]}
src=$(realpath "$2")
record=${PNP_RECORDS:-$(dirname "$0")/records}/$id.json
[[ -f "$1" ]] && record="$1"
if [[ ! -f "$1" && "$1" != "$name" && "$1" != "PEqualNP.Outside.$name" ]]; then exit 2; fi
repo=${REPO:?set REPO to the checker checkout}
tmp=$(mktemp -d)
rel=lean/PEqualNP/Outside/$name.lean
dst=$repo/$rel
installed=false
cleanup() {
  if $installed; then rm -f -- "$dst"; fi
  rm -rf -- "$tmp"
}
trap cleanup EXIT
python3 - "$record" "$id" "$value" "$tmp" <<'PY'
import json,sys
from pathlib import Path
d=json.loads(Path(sys.argv[1]).read_text())
d=d.get('gap',d)
assert d['id']==sys.argv[2] and d['kind']=='value' and int(sys.argv[3])<=d['value_max']
p=Path(sys.argv[4])
(p/'statement').write_text(d['template'].replace('@@VALUE@@',sys.argv[3]))
(p/'imports').write_text(json.dumps(d['imports']))
PY
node "$repo/.github/scripts/outside-guard.mjs" imports "$src" "$tmp/imports" "$rel" check
echo 'GUARD OK'
exec 9>"${XDG_RUNTIME_DIR:-/tmp}/pnp-official$(echo "$repo" | tr -c 'A-Za-z0-9\n' _).lock"
flock 9
if ! ln "$src" "$dst" 2>/dev/null; then
  (set -o noclobber; cat "$src" > "$dst") || exit 1
fi
installed=true
cd "$repo"
node tools/check-lean.mjs "$rel" "$tmp/statement" check
