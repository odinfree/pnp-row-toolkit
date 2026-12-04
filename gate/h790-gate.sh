#!/usr/bin/env bash
# h790-gate.sh [--calibration] [--allow-concurrent] FILE.lean RECORD.json
# The H790 gate (own gate for heavy files): the hub's own checker (guard, Lake build, CheckLemma, manifest and freshness
# check) on ONE value file, cold-built in a disposable checkout of the hub at the same commit, inside a user systemd scope
# (MemoryMax 16G, no swap), pinned to $HUBGATE_CPUS with $HUBGATE_CORES Lean threads. PASS needs: checker ACCEPTED, exit 0,
# verified thread/affinity settings, the candidate cold-built, zero cgroup OOM events, retained memory <= HUBGATE_RETAINED_MAX
# and wall <= HUBGATE_WALL_LIMIT. Output: one line "PASS|FAIL file=... cpu_s=... wall_s=... retained_bytes=... reason=... logs=DIR".
# Defaults are the H790 settings: 2 threads on CPUs 0-1, wall <= 790 s (watchdog kills at 795 s), retained <= 12,670,153,523 B
# (11.8 GiB). HUBGATE_H790=0 gives the older 4-thread full-check settings (wall 641 s, retained 13.5 GiB, watchdog 1,200 s).
# Run ONE gate at a time on a quiet machine: gate walls are load-sensitive (gate/README.md).
# Needs: x86-64 Linux, user systemd with cgroup v2 memory accounting, python3, node, rsync, a hub checkout with the prebuilt
# Mathlib and built checker ($HUBGATE_SOURCE, default $PNP_HUB or ~/pequalnp-proofs), and gate/check-value.sh next to this file.
#
# pnp-row-toolkit: GENERALISED copy of the gate machine's full-check gate. Changed: paths from env/arguments; H790
# limits as defaults (they were set by a separate dispatcher); the retained-memory limit is a parameter; only V_meta_
# value files are supported (the L_ adapter is not included); removed: a private open-PR mirror check (optional again
# through $OPEN_PRS_FILE), a production-only parking flag and a call into a private OOM latch. Measurement and verdict
# logic unchanged. Not re-run after generalisation.
set -euo pipefail
export LC_ALL=C
lock_mode=-x
calibration_label=
while [[ ${1:-} == --* ]]; do
  case "$1" in
    --allow-concurrent) lock_mode=-s ;;
    --calibration) calibration_label=" CALIBRATION" ;;
    *) echo "FAIL$calibration_label unknown option: $1"; exit 2 ;;
  esac
  shift
done
export HUBGATE_CALIBRATION_LABEL=$calibration_label
if [[ $# != 2 ]]; then echo "FAIL$calibration_label usage: h790-gate.sh [--calibration] [--allow-concurrent] FILE RECORD"; exit 2; fi
if [[ ! -f "$1" || ! -f "$2" ]]; then echo "FAIL$calibration_label missing FILE or RECORD"; exit 2; fi
file=$(realpath -e "$1"); record=$(realpath -e "$2")
name=$(basename "$file" .lean)
case "$name" in
  V_meta_*__k*) adapter=check-value.sh ;;
  *) echo "FAIL$calibration_label unsupported module (this gate takes V_meta_<id>__k<v>.lean value files)"; exit 2 ;;
esac
lockdir=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
# Unmanaged callers run SOLO: an exclusive lock for the whole run (a dispatcher that manages seats sets HUBGATE_MANAGED=1).
if [[ ${HUBGATE_MANAGED:-0} != 1 ]]; then exec 7>"$lockdir/pnp-hubgate-solo.lock"; flock -x 7; fi
exec 9>"$lockdir/pnp-hubgate.lock"
flock "$lock_mode" 9
if [[ ${HUBGATE_WAIT_QUIET:-0} == 1 ]]; then
  while pgrep -x 'lean|lake|checklemma' >/dev/null || systemctl --user list-units --state=active --no-legend 'hubgate-*.scope' | grep -q .; do sleep 3; done
fi
read -r load_start _ </proc/loadavg
export HUBGATE_LOAD_START=$load_start
row_id=${name#*_meta_}
row_id=${row_id%%__k*}
# Optional: OPEN_PRS_FILE = a text file listing rows that already have an open PR (a gate run on those is wasted).
if [[ -n ${OPEN_PRS_FILE:-} && $row_id =~ ^[0-9]+$ ]]; then
  if grep -Eq "(^|[^0-9])${row_id}([^0-9]|$)" "$OPEN_PRS_FILE"; then
    if [[ -z $calibration_label ]]; then
      echo "FAIL file=$name reason=open_pr"
      exit 1
    fi
  elif [[ $? != 1 ]]; then
    echo "FAIL$calibration_label file=$name reason=pr_mirror_unavailable"
    exit 1
  fi
fi
project=$(cd "$(dirname "$0")" && pwd)
source_repo=${HUBGATE_SOURCE:-${PNP_HUB:-$HOME/pequalnp-proofs}}
export HUBGATE_H790=${HUBGATE_H790:-1}
if [[ $HUBGATE_H790 == 1 ]]; then
  cores=${HUBGATE_CORES:-2}; cpus=${HUBGATE_CPUS:-0-1}
  export HUBGATE_WALL_LIMIT=${HUBGATE_WALL_LIMIT:-790} HUBGATE_RETAINED_MAX=${HUBGATE_RETAINED_MAX:-12670153523} HUBGATE_WATCHDOG_S=${HUBGATE_WATCHDOG_S:-795}
else
  cores=${HUBGATE_CORES:-4}; cpus=${HUBGATE_CPUS:-0-3}
  export HUBGATE_WALL_LIMIT=${HUBGATE_WALL_LIMIT:-641} HUBGATE_RETAINED_MAX=${HUBGATE_RETAINED_MAX:-14495514624} HUBGATE_WATCHDOG_S=${HUBGATE_WATCHDOG_S:-1200}
fi
export HUBGATE_CPUS=$cpus
mem=16G   # HUBGATE_CPUS selects the pinned core set; affinity is verified against it
runbase=${HUBGATE_RUNS:-$HOME/.local/state/pnp-hubgate}
mkdir -p "$runbase"
runbase=$(realpath "$runbase")
logdir=$(mktemp -d "$runbase/$name.XXXXXXXX")
unit="hubgate-${logdir##*.}.scope"
scratch=$(mktemp -d "$runbase/.checkout.XXXXXXXX")
cleanup() {
  if [[ -f "$logdir/start" && ! -e "$logdir/release" ]]; then systemctl --user kill --signal=KILL "$unit" >/dev/null 2>&1 || true; fi
  rm -rf -- "$scratch"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
fail() { echo "FAIL$calibration_label file=$name reason=$1 logs=$logdir"; exit 1; }
exec 3>&1
trap 'fail setup_or_monitor >&3' ERR
{ 
  [[ $(awk '/MemAvailable:/{print int($2/1048576)}' /proc/meminfo) -ge ${HUBGATE_MIN_AVAIL_GIB:-25} ]] || fail low_available_memory >&3
  repo=$scratch/r2
  git clone -q --shared --no-checkout "$source_repo" "$repo"
  rev=$(git -C "$source_repo" rev-parse HEAD)
  git -C "$repo" sparse-checkout init --no-cone
  printf '%s\n' '/tools/' '/.github/scripts/' '/lean/' '!/lean/PEqualNP/Outside/' > "$repo/.git/info/sparse-checkout"
  if grep -Eq '^import .*PEqualNP\.Outside' "$file"; then sed -i '$d' "$repo/.git/info/sparse-checkout"; fi
  git -C "$repo" checkout -q --detach "$rev"
  rel=lean/PEqualNP/Outside/$name.lean
  git -C "$repo" update-index --force-remove -- "$rel"
  rm -f "$repo/$rel"
  mkdir -p "$repo/lean/PEqualNP/Outside" "$repo/lean/.lake" "$scratch/queue"
  ln -s "$source_repo/lean/.lake/packages" "$repo/lean/.lake/packages"
  rsync -a --exclude='PEqualNP/Outside/' "$source_repo/lean/.lake/build/" "$repo/lean/.lake/build/"
  cp -a "$source_repo/lean/.lake/config" "$repo/lean/.lake/"
  echo "$cores" > "$scratch/queue/build-jobs.conf"
  # Lake launches its compiler by absolute sysroot path. Forward the pinned binary
  # with an explicit pool size even if the shell defaults to hardware_concurrency.
  pinned=$(cd "$repo/lean" && elan which lean)
  origin=$(dirname "$(dirname "$pinned")")
  mkdir -p "$scratch/sysroot/bin"
  for item in "$origin"/*; do [[ ${item##*/} == bin ]] || ln -s "$item" "$scratch/sysroot/"; done
  for item in "$origin"/bin/*; do [[ ${item##*/} == lean ]] || ln -s "$item" "$scratch/sysroot/bin/"; done
  cat >"$scratch/sysroot/bin/lean" <<'COMPILER'
#!/bin/sh
printf '%s\t-j%s\t%s\n' "$(date +%s.%N)" "$HUBGATE_THREADS" "$1" >>"$HUBGATE_COMPILER_LOG"
exec "$HUBGATE_PINNED_LEAN" "-j$HUBGATE_THREADS" "$@"
COMPILER
  chmod +x "$scratch/sysroot/bin/lean"
  export HUBGATE_COMPILER_LOG="$logdir/compiler.tsv" HUBGATE_PINNED_LEAN="$pinned" HUBGATE_SYSROOT="$scratch/sysroot"
  cat >"$scratch/real-lake" <<'WRAPPER'
#!/bin/sh
export LEAN_NUM_THREADS="$HUBGATE_THREADS" LEAN_SYSROOT="$HUBGATE_SYSROOT" LAKE_OVERRIDE_LEAN=true
# Log the queue and verifier paths even when official.sh filters stage messages.
printf '%s\t%s\t%s\n' "$(date +%s.%N)" "$LEAN_NUM_THREADS" "$*" >> "$HUBGATE_LAKE_LOG"
exec "$HOME/.elan/bin/lake" "$@"
WRAPPER
  chmod +x "$scratch/real-lake"
  export HUBGATE_THREADS=$cores HUBGATE_LAKE_LOG=$logdir/lake.tsv PEQUALNP_REAL_LAKE=$scratch/real-lake
  export REPO=$repo PEQUALNP_HOME=$scratch/queue OFFICIAL_LIMIT=1200 LEAN_NUM_THREADS=$cores
  unset PEQUALNP_REPO_ROOT
  printf '%s\n' "$rev" >"$logdir/commit"
  echo "$cores" >"$logdir/threads"
  sha256sum "$file" >"$logdir/sha256"
  # Keep the scope alive until accounting has been sampled, including after an OOM kill.
  cat >"$scratch/run" <<'INNER'
#!/bin/bash
logdir=$1; shift
date +%s.%N >"$logdir/start.tmp"
mv "$logdir/start.tmp" "$logdir/start"
"$@" >"$logdir/check.log" 2>&1
echo $? >"$logdir/status.tmp"
mv "$logdir/status.tmp" "$logdir/status"
while [[ ! -e "$logdir/release" ]]; do sleep .2; done
INNER
  chmod +x "$scratch/run"
  systemd-run --user --scope --unit="${unit%.scope}" -q -p MemoryMax="$mem" -p MemorySwapMax=0 taskset -c "$cpus" "$scratch/run" "$logdir" bash "$project/$adapter" "$record" "$file" >"$logdir/scope.log" 2>&1 &
  runner=$!
  python3 - "$unit" "$logdir" "$runner" "$cores" <<'PY'
import json,os,subprocess,sys,time
from pathlib import Path
unit,folder,pid,cores=sys.argv[1:];folder=Path(folder);pid=int(pid);cores=int(cores)
# H790 accepts at most 790 seconds. The watchdog leaves five seconds
# for a near-boundary exit and preserves the existing timeout receipt.
watchdog_seconds = float(os.environ.get('HUBGATE_WATCHDOG_S', '1200'))
def show(key):
 return subprocess.run(['systemctl','--user','show',unit,'-p',key,'--value'],capture_output=True,text=True).stdout.strip()
def alive():
 try:return Path(f'/proc/{pid}/stat').read_text().split(') ')[1][0]!='Z'
 except FileNotFoundError:return False
def sample_memory(cg,folder,now,state):
    procs=(cg/'cgroup.procs').read_text().split()
    stage='setup'; verifier=None
    for pid in procs:
        try:
            cmd=(Path('/proc')/pid/'comm').read_text().strip()
            if cmd=='lean':stage='build'
            if cmd=='checklemma':stage='verify';verifier=Path('/proc')/pid;break
        except OSError:pass
    if stage=='setup' and (folder/'lake.tsv').exists():
        lines=(folder/'lake.tsv').read_text().splitlines()
        if lines:
            args=lines[-1].split('\t')[-1]
            stage=('verify' if args.startswith('env ') else 'freshness' if '--no-build' in args else 'verifier-build' if 'build checklemma' in args else 'build')
    mem=dict((a,int(b)) for a,b in (x.split() for x in (cg/'memory.stat').read_text().splitlines()))
    current=int((cg/'memory.current').read_text())
    retained=mem['anon']+mem.get('shmem',0)+max(0,mem.get('kernel',0)-mem.get('slab_reclaimable',0))
    v=state.setdefault(stage,{'first':now,'last':now,'current':0,'anon':0,'file':0,'retained':0,'verifier_rss':0,'verifier_anon':0,'verifier_file':0})
    v['last']=now
    for key,val in [('current',current),('anon',mem['anon']),('file',mem['file']),('retained',retained)]:v[key]=max(v[key],val)
    if verifier is not None:
        try:
            proc=dict((x.split(':')[0],int(x.split()[1])*1024) for x in (verifier/'status').read_text().splitlines() if x.startswith(('VmRSS:','RssAnon:','RssFile:')))
            for key,var in [('verifier_rss','VmRSS'),('verifier_anon','RssAnon'),('verifier_file','RssFile')]:v[key]=max(v[key],proc.get(var,0))
        except OSError:pass
    state['events']=dict((k,int(v)) for k,v in (x.split() for x in (cg/'memory.events').read_text().splitlines()))

stages={};cg=None;limits={};peak=cpu=0;reason='';roles={};last={};clock=os.sysconf('SC_CLK_TCK')
while alive():
 if cg is None:
  c=show('ControlGroup')
  if not c:
   time.sleep(.1);continue
  cg=Path('/sys/fs/cgroup')/c.lstrip('/')
  try:
   limits={key:(cg/key).read_text().strip() for key in ('memory.max','memory.swap.max')}
   if limits['memory.max']!=str((60 if cores==32 else 16)*2**30) or limits['memory.swap.max']!='0':
    reason='scope_limits_unavailable'
  except OSError:reason='scope_limits_unavailable'
  if reason:
   subprocess.run(['systemctl','--user','kill','--signal=KILL',unit],capture_output=True);break
 try:
  peak=max(peak,int((cg/'memory.peak').read_text()))
  cpu=int(dict(x.split() for x in (cg/'cpu.stat').read_text().splitlines())['usage_usec'])
  now=time.time()
  sample_memory(cg,folder,now,stages)
  active=[(v['last'],k) for k,v in stages.items() if k!='events']
  if active:
   phase=stages[max(active)[1]]
   phase['cpu_last_us']=cpu
   phase.setdefault('cpu_first_us',cpu)
  for p in (cg/'cgroup.procs').read_text().split():
   try:
    root=Path('/proc')/p;comm=(root/'comm').read_text().strip()
    if comm not in ('lake','lean','checklemma'):continue
    stat=(root/'stat').read_text().split(') ')[1].split();ticks=int(stat[11])+int(stat[12])
    status=dict(line.split(':',1) for line in (root/'status').read_text().splitlines() if ':' in line)
    env=(root/'environ').read_bytes().split(b'\0');value=next((x.split(b'=',1)[1].decode() for x in env if x.startswith(b'LEAN_NUM_THREADS=')),'unset')
    entry=roles.setdefault(comm,dict(max_os_threads=0,max_cpu_cores=0,environments=[],affinities=[]))
    entry['max_os_threads']=max(entry['max_os_threads'],int(status['Threads']))
    if value not in entry['environments']:entry['environments'].append(value)
    affinity=status['Cpus_allowed_list'].strip()
    if affinity not in entry['affinities']:entry['affinities'].append(affinity)
    if comm=='lean':
     flags=[a.decode() for a in (root/'cmdline').read_bytes().split(b'\0') if a.startswith(b'-j')]
     entry['j_flags']=sorted(set(entry.get('j_flags',[])+flags))
    if p in last and now-last[p][0]>.05:entry['max_cpu_cores']=max(entry['max_cpu_cores'],round((ticks-last[p][1])/clock/(now-last[p][0]),2))
    last[p]=now,ticks
   except (OSError,KeyError,ValueError):pass
 except (OSError,ValueError):pass
 if (folder/'status').exists():break
 if (folder/'start').exists():
  elapsed=time.time()-float((folder/'start').read_text())
  if elapsed>=watchdog_seconds:reason='wall_timeout'
  if int(next(x.split()[1] for x in Path('/proc/meminfo').read_text().splitlines() if x.startswith('MemAvailable:')))<int(os.environ.get('HUBGATE_MIN_AVAIL_GIB','25'))*1024**2:reason='host_memory_stop'
 if reason:
  subprocess.run(['systemctl','--user','kill','--signal=KILL',unit],capture_output=True);break
 time.sleep(.5)
wall=time.time()-float((folder/'start').read_text()) if (folder/'start').exists() else 0
sp=show('MemoryPeak')
if sp.isdigit() and int(sp)<2**63:peak=max(peak,int(sp))
(folder/'metrics.json').write_text(json.dumps(dict(cpu_s=round(cpu/1e6,2),wall_s=round(wall,2),peak_bytes=peak,systemd_peak=sp,reason=reason,roles=roles,stages=stages,limits=limits),indent=2))
(folder/'release').touch()
PY
  wait "$runner" || true
} >"$logdir/setup.log" 2>&1
trap - ERR
python3 - "$logdir" "$name" "$cores" <<'PY'
import json,re,sys
from pathlib import Path
folder=Path(sys.argv[1]);m=json.loads((folder/'metrics.json').read_text());log=folder/'check.log'
s=log.read_text(errors='replace') if log.exists() else ''
rc=(folder/'status').read_text().strip() if (folder/'status').exists() else 'missing'
verdict=next((x for x in reversed(s.splitlines()) if 'ACCEPTED (' in x or 'CHECKER FAULT' in x or 'REJECTED' in x),'no checker verdict')
import os
wall_limit=float(os.environ.get('HUBGATE_WALL_LIMIT','641'))
peak_limit=float(os.environ.get('HUBGATE_RETAINED_MAX', str(13.5*2**30)))
stages=m.get('stages',{});events=stages.get('events',{}); retained=max((v.get('retained',0) for v in stages.values()),default=0)
fail=m['reason']
if events.get('oom',0) or events.get('oom_kill',0):fail='cgroup_oom'
elif rc!='0' or 'ACCEPTED (' not in verdict:fail=fail or 'checker: '+verdict[:110]
elif not retained or not m['peak_bytes']:fail='missing_memory_accounting'
elif not m['roles'].get('checklemma'):fail='unobserved_verifier'
elif set(m['roles']['checklemma']['environments'])!={sys.argv[3]}:fail='thread_configuration'
elif m['roles'].get('lean') and set(m['roles']['lean'].get('j_flags',[]))!={f'-j{sys.argv[3]}'}:fail='compiler_threads'
elif any(set(m['roles'].get(role,{}).get('affinities',[]))!={os.environ.get('HUBGATE_CPUS') or f"0-{int(sys.argv[3])-1}"} for role in ('lake','lean','checklemma') if role in m['roles']):fail='cpu_affinity'
elif not (folder/'compiler.tsv').is_file() or not any(f'\t-j{sys.argv[3]}\t' in line and '/PEqualNP/Outside/' in line for line in (folder/'compiler.tsv').read_text().splitlines()):fail='candidate_was_not_cold_built'
elif retained>peak_limit:fail='retained_memory_margin'
elif m['wall_s']>wall_limit:fail='wall_margin'
lake_env=','.join(sorted(m['roles'].get('lake',{}).get('environments',[]))) or 'unobserved'
ok=not fail
load_end=Path('/proc/loadavg').read_text().split()[0]
load_start=__import__('os').environ['HUBGATE_LOAD_START']
label=__import__('os').environ['HUBGATE_CALIBRATION_LABEL']
print(f"{'PASS' if ok else 'FAIL'}{label} file={sys.argv[2]} cpu_s={m['cpu_s']} wall_s={m['wall_s']} scope_peak_bytes={m['peak_bytes']} retained_bytes={retained} load1_start={load_start} load1_end={load_end} wall_caveat=load_sensitive lake_env={lake_env} rc={rc} reason={fail or 'ACCEPTED'} logs={folder}")
sys.exit(0 if ok else 1)
PY
