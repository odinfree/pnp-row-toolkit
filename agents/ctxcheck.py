# Rucksackwaag (context meter): read-only, the CURRENT context size of every recent Claude Code and Codex session on
# this machine, read from the session files (not from the status line). One line per session:
#   CLAUDE <context>k compactions=<n> <file MB> age=<min> <model> <cwd> <session id>
#   CODEX  <context>k of <window>k cumulative=<M tokens> <file MB> age=<min> <home> <cwd> <rollout id>
# Sessions touched in the last 3 h (CTX_HOURS). Codex homes: CODEX_HOMES (space-separated, default ".codex").
# Use it to decide the half-context swap (SWAP-AT-HALF-CONTEXT.md).
# pnp-row-toolkit: GENERALISED copy (Codex homes and the age window are parameters; the session-file glob no longer
# names one year and month). Logic unchanged.
import json,glob,os,time,sys
H=os.path.expanduser('~'); now=time.time(); AGE=float(os.environ.get('CTX_HOURS','3'))*3600
HOMES=os.environ.get('CODEX_HOMES','.codex').split()
def tail_lines(f,n=400000):
    with open(f,'rb') as fh:
        fh.seek(0,2); s=fh.tell(); fh.seek(max(0,s-n)); return fh.read().decode('utf-8','ignore').splitlines()
for f in glob.glob(H+'/.claude/projects/*/*.jsonl'):
    if now-os.path.getmtime(f)>AGE: continue
    ctx=None;cwd='';comp=0;model=''
    try:
        for l in open(f,errors='ignore'):
            if '"isCompactSummary":true' in l or '"compact_boundary"' in l: comp+=1
        for l in reversed(tail_lines(f)):
            if '"usage"' in l and '"assistant"' in l:
                try: o=json.loads(l)
                except: continue
                if o.get('isSidechain'): continue
                u=o['message']['usage']; ctx=u.get('input_tokens',0)+u.get('cache_read_input_tokens',0)+u.get('cache_creation_input_tokens',0); cwd=o.get('cwd','');model=o['message'].get('model','');break
    except Exception as e: pass
    if ctx: print('CLAUDE\t%dk\tcompactions=%d\t%dMB\tage=%dm\t%s\t%s\t%s'%(ctx/1000,comp,os.path.getsize(f)/1e6,(now-os.path.getmtime(f))/60,model,cwd,os.path.basename(f)[:8]))
for home in HOMES:
  for f in glob.glob(H+'/'+home+'/sessions/*/*/*/rollout-*.jsonl'):
    if now-os.path.getmtime(f)>AGE: continue
    tot=None;win=None;cwd=''
    try:
        with open(f,errors='ignore') as fh:
            first=fh.readline()
            try: cwd=json.loads(first).get('payload',{}).get('cwd','')
            except: pass
        for l in reversed(tail_lines(f)):
            if '"token_count"' in l and '"last_token_usage"' in l:
                try: o=json.loads(l)
                except: continue
                i=o['payload']['info']; tot=i['last_token_usage'].get('total_tokens'); win=i.get('model_context_window'); cum=i['total_token_usage'].get('total_tokens'); break
    except Exception as e: pass
    if tot: print('CODEX\t%dk of %sk\tcumulative=%dM\t%dMB\tage=%dm\t%s\t%s\t%s'%(tot/1000,(win or 0)//1000,cum/1e6,os.path.getsize(f)/1e6,(now-os.path.getmtime(f))/60,home,cwd,os.path.basename(f)[8:27]))
