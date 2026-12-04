#!/bin/bash
# Zwöitgricht (second gate for near-miss heavy files: one hub-timing run of the hub's checker step in YOUR public fork,
# on GitHub Actions; ships if the checker step is ACCEPTED in <= 1,050 s). Spec and measurements: README.md here.
# One-shot driver; safe to start every 5 min (mkdir lock). Blocks while its fork runs are in flight, then exits.
# State survives a crash: $ZG_STATE/zg-work/inflight/.
#
# Todo files ($ZG_INBOX/todo/<row>-<sha8>.tsv; TEST-<row>-<sha8>.tsv = test, never shipped):
#   one data line, TAB-separated:  row  sha256(64 hex)  /abs/path/to/<Name>.lean  gate_wall(s)  reason  [/abs/record.json]
#   lines starting with '#' or 'row' are ignored. record.json defaults to $ZG_RECORDS/<row>.json (the desk's record of
#   the row; trimmed to the fields of the hub's gaps.json before it goes into the fork).
# Verdict ($ZG_INBOX/verdict/<row>-<sha8>.txt):  PASS <secs> <url>   |   FAIL <secs|TIMEOUT|NA|FAULT> <url> [reason]
#   PASS = checker step and verdict step both success, HUBTIMING RESULT: ACCEPTED, run head_sha = our commit, step <= 1050 s.
# Skips write no verdict: merged on hub main -> todo moved to done/ (ledger SKIP:merged); open PR -> left in todo/,
# rechecked at most every 30 min. $ZG_STATE/ZWOEITGRICHT-STOP: no new pushes; in-flight runs are still collected and their
# branches deleted, but no verdict is written (ledger STOPPED:<result>).
# Env (required): ZG_FORK_REPO=<you>/pequalnp-proofs, ZG_GIT_NAME, ZG_GIT_EMAIL (use your GitHub noreply address).
# Env (optional): ZG_STATE (default ~/.zwoeitgricht), ZG_INBOX (default $ZG_STATE/inbox), ZG_RECORDS, ZG_REMOTE=<ssh host>
#   when the todo/verdict inbox and the files live on the gate machine; DRYRUN=1 -> do everything up to (not including)
#   the push for the first eligible todo, print the tree, exit.
# Needs: gh (logged in, with rights on your fork), git, jq, python3, openssl; Actions enabled on the fork.
# Limits we kept: max 4 concurrent fork runs, about 150 GitHub API calls per hour at most, never touch the hub repo, no PRs,
# no secrets in workflows, opaque branch names (zg/<random8>), the branch is deleted right after its run.
#
# pnp-row-toolkit: GENERALISED copy of the driver. Changed: all paths, the fork, the git identity and the
# location of the inbox are parameters (the inbox was on a fixed second machine over ssh; it is local unless ZG_REMOTE
# is set); BSD/GNU stat both work. Run logic, verdict parsing and limits unchanged. Not re-run after generalisation.
set -uo pipefail

C=${ZG_STATE:-$HOME/.zwoeitgricht}
WK=$C/zg-work
LEDGER=$C/ZWOEITGRICHT-LEDGER.tsv
STOP=$C/ZWOEITGRICHT-STOP
TPL=$(cd "$(dirname "$0")" && pwd)/hubtiming.yml
RD=${ZG_INBOX:-$C/inbox}                         # todo/ verdict/ done/ (on $ZG_REMOTE if set: relative to its $HOME or absolute)
REC_DIR=${ZG_RECORDS:-$C/records}
FORK_REPO=${ZG_FORK_REPO:?set ZG_FORK_REPO=<you>/pequalnp-proofs}
: "${ZG_GIT_NAME:?set ZG_GIT_NAME}" "${ZG_GIT_EMAIL:?set ZG_GIT_EMAIL (your GitHub noreply address)}"
FORK=https://github.com/$FORK_REPO.git
HUB_REPO=open-goat/pequalnp-proofs
HUB=https://github.com/$HUB_REPO.git
AUTH_BLOB=55be704a4ff4116266e3013a9ddb1eeddb96f837  # hub .github/workflows/authoritative.yml the template was cut from
MAXRUNS=4; PASS_MAX=1050
FIRST_POLL=480; POLL_SLEEP=150; NORUN_AFTER=1800; RUN_CAP=5400; RIVAL_RECHECK=1800
DRYRUN=${DRYRUN:-0}

mkdir -p "$WK"/{inflight,push,stage,runs,throttle,attempts}
LOG=$WK/driver.log
log() { echo "$(date -u +%FT%TZ) $*" | tee -a "$LOG" >&2; }
SSH() { if [ -n "${ZG_REMOTE:-}" ]; then ssh -o BatchMode=yes -o ConnectTimeout=20 "$ZG_REMOTE" "$@"; else (cd "$HOME" && bash -c "$*"); fi; }
FETCH() { if [ -n "${ZG_REMOTE:-}" ]; then scp -q -o BatchMode=yes "$ZG_REMOTE:$1" "$2"; else cp "$1" "$2"; fi; }
MTIME() { stat -c %Y "$1" 2>/dev/null || stat -f %m "$1"; }
GIT() { git -c credential.helper= -c 'credential.helper=!gh auth git-credential' "$@"; }
now() { date +%s; }
stopped() { [ -e "$STOP" ]; }

# ---------- lock ----------
LOCK=$WK/lock
if ! mkdir "$LOCK" 2>/dev/null; then
  op=$(cat "$LOCK/pid" 2>/dev/null)
  if [ -n "$op" ] && kill -0 "$op" 2>/dev/null; then exit 0; fi
  log "stale lock (pid ${op:-?}) removed"; rm -f "$LOCK/pid"; rmdir "$LOCK" 2>/dev/null; mkdir "$LOCK" || exit 0
fi
echo $$ > "$LOCK/pid"
trap 'rm -f "$LOCK/pid"; rmdir "$LOCK" 2>/dev/null' EXIT

[ -f "$LEDGER" ] || printf 'utc\trow\tsha8\tgate_wall\tfork_step_s\tresult\trun_url\tbranch_deleted\n' > "$LEDGER"
ledger() { printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$(date -u +%FT%TZ)" "$@" >> "$LEDGER"; }

# ---------- branch deletion (only branches in our created-log) ----------
delete_branch() {  # $1 branch -> echoes y|n
  local br=$1
  grep -qxF "$br" "$WK/created-branches.log" 2>/dev/null || { log "REFUSE delete of $br (not in created-log)"; echo n; return; }
  case "$br" in zg/[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]) ;; *) echo n; return;; esac
  local i
  for i in 1 2 3; do
    if ! git ls-remote --exit-code --heads "$FORK" "refs/heads/$br" >/dev/null 2>&1; then echo y; return; fi
    [ -d "$WK/delrepo" ] || git init -q --bare "$WK/delrepo"
    GIT -C "$WK/delrepo" push -q "$FORK" --delete "refs/heads/$br" >>"$LOG" 2>&1
    sleep 3
  done
  git ls-remote --exit-code --heads "$FORK" "refs/heads/$br" >/dev/null 2>&1 && echo n || echo y
}

# never delete scratch: used push/stage dirs go to $ZG_STATE/attic/zg-work-<UTC day>/, closed records to zg-work/closed/
ATTIC=$C/attic/zg-work-$(date -u +%Y%m%dT00Z)
toattic() { local x; mkdir -p "$ATTIC"; for x in "$@"; do [ -e "$x" ] && mv "$x" "$ATTIC/$(basename "$x").$(date -u +%H%M%S)"; done; return 0; }
closerec() { local t s; t=$(rv TOK "$1"); s=$(rv STAGE "$1"); mkdir -p "$WK/closed"
  [[ "$t" =~ ^[0-9a-f]{8}$ ]] && toattic "$WK/push/$t"; [[ "$s" == "$WK"/stage/?* ]] && toattic "$s"; mv "$1" "$WK/closed/$(basename "$1").$(date -u +%Y%m%dT%H%M%SZ)"; }
rv() { sed -n "s/^$1=//p" "$2" | head -1; }   # read a key from a record file
setv() { local k=$1 v=$2 f=$3; grep -v "^$k=" "$f" > "$f.t"; printf '%s=%s\n' "$k" "$v" >> "$f.t"; mv "$f.t" "$f"; }

# ---------- finalize a collected record: verdict + move todo + drop record ----------
finalize() {  # $1 record file
  local f=$1 todo vname vline
  todo=$(rv TODO "$f"); vname=$(rv VNAME "$f"); vline=$(rv VLINE "$f")
  if [ -n "$vline" ]; then
    printf '%s\n' "$vline" | SSH "cat > $RD/verdict/$vname.tmp && mv $RD/verdict/$vname.tmp $RD/verdict/$vname" \
      || { log "verdict write failed for $vname; will retry"; return 1; }
    SSH "[ -e $RD/todo/$todo ] && mv -n $RD/todo/$todo $RD/done/$todo; true" || { log "todo move failed for $todo; will retry"; return 1; }
    log "VERDICT $vname: $vline"
  else
    log "no verdict for $todo (stopped); todo left in place"
  fi
  closerec "$f"
}

# ---------- collect one completed run ----------
collect() {  # $1 record file, $2 run id, $3 url
  local f=$1 rid=$2 url=$3 out br del row sha8 gw res secs vline
  if ! gh api "repos/$FORK_REPO/actions/runs/$rid/jobs" > "$WK/runs/$rid.jobs.json" 2>/dev/null; then
    echo '{"jobs":[{"status":"completed","steps":[]}]}' > "$WK/runs/$rid.jobs.json"; log "jobs fetch failed $rid"
  fi
  local jid; jid=$(jq -r '.jobs[0].id' "$WK/runs/$rid.jobs.json")
  [ "$jid" != null ] && gh api "repos/$FORK_REPO/actions/jobs/$jid/logs" > "$WK/runs/$rid.log" 2>/dev/null || : > "$WK/runs/$rid.log"
  out=$(python3 -I - "$WK/runs/$rid.jobs.json" "$WK/runs/$rid.log" "$(rv COMMIT "$f")" "$PASS_MAX" <<'P'
import json, sys, re, datetime
j = json.load(open(sys.argv[1]))['jobs'][0]; log = open(sys.argv[2], errors='replace').read()
commit, pmax = sys.argv[3], int(sys.argv[4])
T = lambda s: datetime.datetime.fromisoformat(s.replace('Z', '+00:00'))
st = {s['name']: s for s in j['steps']}
ck = next((s for n, s in st.items() if n.startswith('Run the BASE checker')), {})
vd = next((s for n, s in st.items() if n.startswith('hubtiming verdict')), {})
dur = None
if ck.get('started_at') and ck.get('completed_at') and ck.get('conclusion') in ('success', 'failure'):
    dur = int((T(ck['completed_at']) - T(ck['started_at'])).total_seconds())
code = (re.findall(r'HUBTIMING code=(\S+)', log) or ['?'])[-1]
acc = 'HUBTIMING RESULT: ACCEPTED' in log
src = ''
if j.get('status') == 'completed' and not j.get('steps') and j.get('head_sha'):
    # The jobs API sometimes returns a completed job without step data (seen 4 Dec 2026). Fallback: the checker step runs
    # from its '##[group]Run' line to the verdict step's; on the 13 hubtiming runs of 3/4 Dec this matched the API step
    # time within 1 s. Conclusions come from the job (the verdict step is last and exits 0 only on ACCEPTED with code 0).
    P = lambda t: datetime.datetime.strptime(t[:19], '%Y-%m-%dT%H:%M:%S') + datetime.timedelta(seconds=float('0' + t[19:].rstrip('Z')))
    a = b = None
    for l in log.splitlines():
        if a is None and "##[group]Run # The checker's exit code is read below" in l: a = l.split(' ')[0]
        elif a and b is None and '##[group]Run export PATH=/usr/bin:/bin' in l: b = l.split(' ')[0]
    if a and b and code not in ('?', 'none'):
        dur = int(round((P(b) - P(a)).total_seconds())); src = '(logtime)'
        ok = 'success' if j.get('conclusion') == 'success' else 'failure'
        ck = {'conclusion': 'success' if ok == 'success' else 'failure'}; vd = {'conclusion': ok}
if j.get('status') == 'completed' and not src and (not j.get('steps') or (ck.get('conclusion') == 'success' and not ck.get('completed_at'))):
    print('RETRY steps-missing NA'); sys.exit(0)   # API returned the job without step data: fetch again later
firstfail = next((s['name'] for s in j['steps'] if s.get('conclusion') == 'failure'), '')
if j.get('head_sha') != commit:
    kind = 'INFRA'; why = 'head_sha-mismatch'
elif acc and ck.get('conclusion') == 'success' and vd.get('conclusion') == 'success' and dur is not None:
    kind = 'PASS' if dur <= pmax else 'FAIL'; why = 'ACCEPTED' if dur <= pmax else 'ACCEPTED>%d' % pmax
elif code == '124':
    kind = 'FAIL'; why = 'TIMEOUT'
elif dur is not None:
    kind = 'FAIL'; why = 'NOT-ACCEPTED(code=%s)' % code
elif firstfail.startswith(('The posted statement', 'Put the file in place')):
    kind = 'FAIL'; why = 'REFUSED(%s)' % firstfail.split(',')[0][:40].replace(' ', '_')
else:
    kind = 'INFRA'; why = 'no-checker(%s)' % (firstfail[:40].replace(' ', '_') or j.get('conclusion'))
print(kind, why + src, dur if dur is not None else 'NA')
P
) || { log "parse failed $rid"; return 1; }
  read -r res why secs <<<"$out"
  if [ "$res" = RETRY ]; then
    local nt=$(( $(rv FETCH_TRIES "$f" || echo 0) + 1 )); setv FETCH_TRIES "$nt" "$f"
    if [ $nt -lt 12 ]; then log "run $rid: $why (fetch try $nt); will refetch"; return 1; fi
    res=INFRA; why=$why-x$nt
  fi
  br=$(rv BRANCH "$f"); row=$(rv LROW "$f"); sha8=$(rv SHA8 "$f"); gw=$(rv GATEWALL "$f")
  del=$(delete_branch "$br")
  case "$res" in
    PASS) vline="PASS $secs $url";;
    FAIL) if [ "$why" = TIMEOUT ]; then vline="FAIL TIMEOUT $url"; else vline="FAIL $secs $url $why"; fi;;
    INFRA)
      local a=$WK/attempts/$(rv VNAME "$f"); local n=$(( $(cat "$a" 2>/dev/null || echo 0) + 1 )); echo $n > "$a"
      if [ $n -ge 2 ]; then vline="FAIL FAULT $url $why"; res=FAIL; else
        ledger "$row" "$sha8" "$gw" "$secs" "INFRA:$why(retry)" "$url" "$del"; log "INFRA $row $sha8 $why; will retry once"
        closerec "$f"; return 0; fi;;
  esac
  if stopped; then
    ledger "$row" "$sha8" "$gw" "$secs" "STOPPED:$res:$why" "$url" "$del"; setv VLINE "" "$f"
  else
    ledger "$row" "$sha8" "$gw" "$secs" "$res:$why" "$url" "$del"; setv VLINE "$vline" "$f"
  fi
  setv PHASE collected "$f"
  log "DONE $row $sha8 $res $why step=${secs}s branch_deleted=$del $url"
  finalize "$f"
}

# ---------- poll all in-flight records with one list call ----------
poll() {
  local f any=0 t; t=$(now)
  for f in "$WK"/inflight/*.env; do [ -e "$f" ] || continue
    [ "$(rv PHASE "$f")" = collected ] && { finalize "$f"; continue; }
    [ $(( t - $(rv PUSHED_AT "$f") )) -ge $FIRST_POLL ] && any=1
  done
  [ $any = 1 ] || return 0
  local runs; runs=$(gh api "repos/$FORK_REPO/actions/runs?event=push&per_page=50" \
    --jq '.workflow_runs[] | [.id, .head_branch, .head_sha, .status, (.conclusion // "-"), .html_url] | @tsv' 2>/dev/null) \
    || { log "runs list failed"; return 0; }
  for f in "$WK"/inflight/*.env; do [ -e "$f" ] || continue
    [ "$(rv PHASE "$f")" = pushed ] || continue
    local br c age line rid status url
    br=$(rv BRANCH "$f"); c=$(rv COMMIT "$f"); age=$(( t - $(rv PUSHED_AT "$f") ))
    line=$(awk -F'\t' -v b="$br" -v c="$c" '$2==b && $3==c' <<<"$runs" | head -1)
    if [ -z "$line" ]; then
      if [ $age -ge $NORUN_AFTER ]; then
        local del; del=$(delete_branch "$br")
        local a=$WK/attempts/$(rv VNAME "$f"); local n=$(( $(cat "$a" 2>/dev/null || echo 0) + 1 )); echo $n > "$a"
        if [ $n -ge 2 ]; then
          setv VLINE "FAIL FAULT none no-run" "$f"; stopped && setv VLINE "" "$f"; setv PHASE collected "$f"
          ledger "$(rv LROW "$f")" "$(rv SHA8 "$f")" "$(rv GATEWALL "$f")" NA "FAIL:no-run" none "$del"; finalize "$f"
        else
          ledger "$(rv LROW "$f")" "$(rv SHA8 "$f")" "$(rv GATEWALL "$f")" NA "INFRA:no-run(retry)" none "$del"; closerec "$f"
        fi
        log "NO RUN for $br after ${age}s (attempt $n)"
      fi
      continue
    fi
    IFS=$'\t' read -r rid _ _ status _ url <<<"$line"
    setv RUN_ID "$rid" "$f"; setv URL "$url" "$f"
    if [ "$status" = completed ]; then collect "$f" "$rid" "$url"
    elif [ $age -ge $RUN_CAP ]; then
      log "run $rid over ${RUN_CAP}s: cancelling"
      gh api -X POST "repos/$FORK_REPO/actions/runs/$rid/cancel" >/dev/null 2>&1
      local del; del=$(delete_branch "$br")
      if stopped; then setv VLINE "" "$f"; ledger "$(rv LROW "$f")" "$(rv SHA8 "$f")" "$(rv GATEWALL "$f")" NA "STOPPED:FAIL:RUN_CAP" "$url" "$del"
      else setv VLINE "FAIL TIMEOUT $url" "$f"; ledger "$(rv LROW "$f")" "$(rv SHA8 "$f")" "$(rv GATEWALL "$f")" NA "FAIL:RUN_CAP" "$url" "$del"; fi
      setv PHASE collected "$f"; finalize "$f"
    fi
  done
}

ninflight() { ls "$WK"/inflight/*.env 2>/dev/null | wc -l | tr -d ' '; }

# ---------- launch new runs from todo ----------
BASE_SHA=""; DRIFT_OK=""; FORK_ACTIVE=""
drift_check() {  # once per invocation; sets BASE_SHA
  [ -n "$DRIFT_OK" ] && { [ "$DRIFT_OK" = y ]; return; }
  BASE_SHA=$(git ls-remote "$HUB" refs/heads/main | cut -f1)
  [[ "$BASE_SHA" =~ ^[0-9a-f]{40}$ ]] || { log "hub main sha unreadable"; DRIFT_OK=n; return 1; }
  local blob; blob=$(gh api "repos/$HUB_REPO/contents/.github/workflows/authoritative.yml?ref=$BASE_SHA" --jq .sha 2>/dev/null)
  if [ "$blob" != "$AUTH_BLOB" ]; then
    log "DRIFT: hub authoritative.yml blob at $BASE_SHA is '${blob:-?}', template is from $AUTH_BLOB; launching nothing"
    DRIFT_OK=n; return 1
  fi
  DRIFT_OK=y
}
fork_active() {  # cached; queued/in_progress runs on the fork (any workflow). LAUNCHED counts pushes since this read.
  [ -n "$FORK_ACTIVE" ] && { echo "$FORK_ACTIVE"; return; }
  LAUNCHED=0
  FORK_ACTIVE=$(gh api "repos/$FORK_REPO/actions/runs?per_page=50" --jq '[.workflow_runs[] | select(.status != "completed")] | length' 2>/dev/null || echo 99)
  echo "$FORK_ACTIVE"
}

make_yml() {  # $1 out: template with only the push-branch filter and BASE_SHA changed (checked line by line)
  python3 -I - "$TPL" "$1" "$BASE_SHA" <<'P'
import sys, re
tpl = open(sys.argv[1]).read().split('\n'); base = sys.argv[3]
old_br = "    branches: ['hubtiming/**']"; new_br = "    branches: ['zg/**']"
assert tpl.count(old_br) == 1, 'branches line'
ib = [i for i, l in enumerate(tpl) if re.fullmatch(r'      BASE_SHA: [0-9a-f]{40}', l)]
assert len(ib) == 1, 'BASE_SHA line'
out = list(tpl); out[tpl.index(old_br)] = new_br; out[ib[0]] = '      BASE_SHA: ' + base
diff = [i for i in range(len(tpl)) if tpl[i] != out[i]]
assert len(out) == len(tpl) and set(diff) <= {tpl.index(old_br), ib[0]}
open(sys.argv[2], 'w').write('\n'.join(out))
P
}

pr_state() {  # $1 row -> echoes "merged" | "open" | "none" | "err"
  local row=$1 j
  j=$(gh pr list -R "$HUB_REPO" --search "$row" --state all --limit 30 --json number,state,title,headRefName,author 2>/dev/null) || { echo err; return; }
  python3 -I -c '
import json, sys, re
row = sys.argv[1]; pat = re.compile(re.escape(row) + r"(?![0-9])")
ps = [p for p in json.loads(sys.argv[2]) if pat.search(p.get("title", "") + " " + p.get("headRefName", ""))]
st = {p["state"] for p in ps}
print("merged" if "MERGED" in st else "open" if "OPEN" in st else "none",
      ",".join("%s:%s:%s" % (p["number"], p["state"], (p.get("author") or {}).get("login", "?")) for p in ps) or "-")
' "$row" "$j"
}

launch_one() {  # $1 todo name, $2 todo content -> 0 launched, 1 not launched, 2 stop launching
  local name=$1 content=$2 test="" line row sha path gw reason rec base sha8 vname
  [[ "$name" =~ ^(TEST-)?[A-Za-z0-9._-]+\.tsv$ ]] || { log "bad todo name '$name'"; return 1; }
  [[ "$name" == TEST-* ]] && test=TEST-
  line=$(grep -vE '^(#|row[[:space:]]|[[:space:]]*$)' <<<"$content" | head -1)
  IFS=$'\t' read -r row sha path gw reason rec <<<"$line"
  if ! [[ "$row" =~ ^L-[a-z0-9]+(-[a-z0-9]+)*$ && "$sha" =~ ^[0-9a-f]{64}$ && "$path" =~ ^/[A-Za-z0-9._/-]+/[A-Za-z0-9_]+\.lean$ && "$path" != *..* ]]; then
    local m=$WK/throttle/$name.bad; [ -e "$m" ] || { log "MALFORMED todo $name (left in place): $(head -c 200 <<<"$line" | tr '\t' '|')"; touch "$m"; }
    return 1
  fi
  [ -z "${rec:-}" ] && rec=$REC_DIR/$row.json
  [[ "$rec" =~ ^/[A-Za-z0-9._/-]+\.json$ && "$rec" != *..* ]] || { log "bad record path in $name"; return 1; }
  sha8=${sha:0:8}; base=$(basename "$path"); vname=$test$row-$sha8.txt
  gw=$(tr -d '\t\r' <<<"${gw:-}" | head -c 60)
  # one run per file: verdict already there -> retire the todo
  if [ -n "$(grep -xF "$vname" <<<"$VERDICTS")" ]; then
    log "verdict $vname already exists; moving todo $name to done/"; SSH "mv -n $RD/todo/$name $RD/done/$name"; return 1
  fi
  local thr=$WK/throttle/$name.wait
  [ -e "$thr" ] && [ $(( $(now) - $(MTIME "$thr") )) -lt $RIVAL_RECHECK ] && return 1
  # fetch + verify bytes (no API cost)
  local S=$WK/stage/$test$row-$sha8; toattic "$S"; mkdir -p "$S"
  FETCH "$path" "$S/$base" && FETCH "$rec" "$S/record.json" \
    || { log "fetch failed for $name"; touch "$thr"; return 1; }
  local got; got=$(shasum -a 256 "$S/$base" | cut -d' ' -f1)
  [ "$got" = "$sha" ] || { log "SHA MISMATCH $name: todo $sha8 file ${got:0:8} (left in place)"; touch "$thr"; return 1; }
  [ "$(wc -c < "$S/$base")" -le 524288 ] || { log "file > 512 KiB: $name"; touch "$thr"; return 1; }
  python3 -I - "$S/record.json" "$S/gaps.json" "$row" <<'P' || { log "gaps.json build failed for $name"; touch "$thr"; return 1; }
import json, sys
r = json.load(open(sys.argv[1]))
assert r['id'] == sys.argv[3], 'record id mismatch'
g = {k: r[k] for k in ('id', 'kind', 'template', 'value_holes', 'value_max', 'imports')}
open(sys.argv[2], 'w').write(json.dumps({'gaps': [g]}, ensure_ascii=False))
P
  # slots, drift, skips (API)
  [ "$(ninflight)" -lt $MAXRUNS ] || return 2
  drift_check || return 2
  local fa; fork_active >/dev/null; fa=$FORK_ACTIVE; [ $(( fa + LAUNCHED )) -lt $MAXRUNS ] || { log "fork has $fa active runs; not launching"; return 2; }
  local ps pstate plist; ps=$(pr_state "$row"); pstate=${ps%% *}; plist=${ps#* }
  if [ "$pstate" = err ]; then log "pr search failed for $row"; touch "$thr"; return 1; fi
  if [ -n "$test" ]; then log "TEST $name: hub PR state '$pstate' ($plist) -- skip rules bypassed for TEST"
  elif [ "$pstate" = merged ]; then
    ledger "$row" "$sha8" "$gw" NA "SKIP:merged($plist)" none n; SSH "mv -n $RD/todo/$name $RD/done/$name"
    log "SKIP merged $name ($plist) -> done/"; return 1
  elif [ "$pstate" = open ]; then
    log "SKIP open PR for $row ($plist); recheck in ${RIVAL_RECHECK}s"; touch "$thr"; return 1
  elif [ -z "$test" ] && gh api "repos/$HUB_REPO/contents/lean/PEqualNP/Outside/$base?ref=main" --jq .sha >/dev/null 2>&1; then
    ledger "$row" "$sha8" "$gw" NA "SKIP:merged(file-on-main)" none n; SSH "mv -n $RD/todo/$name $RD/done/$name"
    log "SKIP merged (file on main) $name -> done/"; return 1
  fi
  # build the orphan commit
  local tok br R; tok=$(openssl rand -hex 4); br=zg/$tok; R=$WK/push/$tok
  toattic "$R"; git init -q -b tmp "$R"; mkdir -p "$R/.github/workflows" "$R/hubtiming"
  make_yml "$R/.github/workflows/hubtiming.yml" || { log "workflow template check FAILED; launching nothing"; return 2; }
  cp "$S/$base" "$S/gaps.json" "$R/hubtiming/"
  printf 'GAP=%s\nFILE=lean/PEqualNP/Outside/%s\nSHA256=%s\n' "$row" "$base" "$sha" > "$R/hubtiming/target.env"
  git -C "$R" add -A
  git -C "$R" -c user.name="$ZG_GIT_NAME" -c user.email="$ZG_GIT_EMAIL" commit -q -m "update $tok"
  local commit; commit=$(git -C "$R" rev-parse HEAD)
  if [ "$DRYRUN" = 1 ]; then
    log "DRYRUN $name -> would push $br ($commit), BASE_SHA $BASE_SHA"; echo "$R"; git -C "$R" ls-tree -r HEAD; return 3
  fi
  stopped && { log "STOP appeared; not pushing"; return 2; }
  git ls-remote --exit-code --heads "$FORK" "refs/heads/$br" >/dev/null 2>&1 && { log "branch $br exists?!"; return 1; }
  local f=$WK/inflight/$tok.env
  printf 'TODO=%s\nVNAME=%s\nLROW=%s\nROW=%s\nSHA8=%s\nGATEWALL=%s\nBRANCH=%s\nCOMMIT=%s\nBASE=%s\nPUSHED_AT=%s\nPHASE=pushed\n' \
    "$name" "$vname" "$test$row" "$row" "$sha8" "$gw" "$br" "$commit" "$BASE_SHA" "$(now)" > "$f"
  printf 'TOK=%s\nSTAGE=%s\n' "$tok" "$S" >> "$f"
  echo "$br" >> "$WK/created-branches.log"
  if ! GIT -C "$R" push -q "$FORK" "HEAD:refs/heads/$br" 2>"$WK/push.err"; then
    cat "$WK/push.err" >> "$LOG"
    log "push failed for $br; cleaning"; delete_branch "$br" >/dev/null; closerec "$f"; return 1
  fi
  LAUNCHED=$((LAUNCHED + 1))
  log "PUSHED $test$row $sha8 -> $br $commit (base $BASE_SHA, gate wall '$gw')"
  return 0
}

launch_new() {
  stopped && return 0
  [ "$(ninflight)" -lt $MAXRUNS ] || return 0
  local dump; dump=$(SSH "mkdir -p $RD/todo $RD/verdict $RD/done; cd $RD/todo && for f in *.tsv; do [ -f \"\$f\" ] || continue; echo \"@@FILE \$f\"; head -c 4096 \"\$f\"; echo; done; echo '@@VERDICTS'; ls ../verdict") \
    || { log "inbox unreachable"; return 0; }
  VERDICTS=$(sed -n '/^@@VERDICTS$/,$p' <<<"$dump" | tail -n +2)
  local names; names=$(sed -n 's/^@@FILE //p' <<<"$dump")
  local name content rc
  for name in $names; do
    stopped && return 0
    grep -lxF "TODO=$name" "$WK"/inflight/*.env >/dev/null 2>&1 && continue
    content=$(awk -v n="@@FILE $name" '$0==n{on=1;next} /^@@(FILE |VERDICTS$)/{on=0} on' <<<"$dump")
    launch_one "$name" "$content"; rc=$?
    [ $rc = 2 ] && return 0
    [ $rc = 3 ] && exit 0
  done
}

# ---------- main ----------
LAUNCHED=0; VERDICTS=""; CACHE_T=$(now)
if stopped && [ "$(ninflight)" = 0 ]; then exit 0; fi
poll
while :; do
  launch_new
  [ "$(ninflight)" = 0 ] && break
  sleep $POLL_SLEEP
  # re-read hub main / drift and fork activity at most every 10 min (only spent when a launch is attempted)
  if [ $(( $(now) - CACHE_T )) -ge 600 ]; then FORK_ACTIVE=""; DRIFT_OK=""; CACHE_T=$(now); fi
  poll
done
exit 0
