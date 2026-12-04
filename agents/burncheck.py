# Brennholz-Buechhalter (token-burn meter): read-only, tokens per Claude Code and Codex session over the last 6 h
# (BURN_HOURS), and what the turns were spent on (tool mix, how many Bash calls were sleeps/waits).
#   CLAUDE <id> <cwd> | calls=<model calls> cache_read=<M> cache_write=<M> fresh_in=<M> out=<M> | tools=... | bash=...
#   CODEX  <id> <home> <cwd> | model_calls=<n> input=<M> (cached <M>) out=<M> | calls={'sleep/wait': n, 'other': n}
# Any argument: also scan old session files (by mtime they would be skipped; a Windows NTFS mtime lags for open files).
# cache_read dominates: cost ~ model calls x context. That is the measurement behind SWAP-AT-HALF-CONTEXT.md.
# pnp-row-toolkit: GENERALISED copy (Codex homes and the window are parameters; the session-file glob no longer
# names one year and month). Logic unchanged.
import json,glob,os,time,sys,collections,datetime as d
H=os.path.expanduser('~'); now=time.time(); CUT=now-float(os.environ.get('BURN_HOURS','6'))*3600; WIN=len(sys.argv)>1
HOMES=os.environ.get('CODEX_HOMES','.codex').split()
def ts(s):
    try: return d.datetime.fromisoformat(s.replace('Z','+00:00')).timestamp()
    except: return 0
for f in glob.glob(H+'/.claude/projects/*/*.jsonl'):
    if not WIN and os.path.getmtime(f)<CUT: continue
    n=0;cr=cc=inp=out=0;cwd='';tools=collections.Counter();cmds=collections.Counter()
    for l in open(f,errors='ignore'):
        if '"usage"' not in l or '"assistant"' not in l: continue
        try:o=json.loads(l)
        except: continue
        if ts(o.get('timestamp',''))<CUT: continue
        u=o['message'].get('usage') or {}; n+=1
        cr+=u.get('cache_read_input_tokens',0);cc+=u.get('cache_creation_input_tokens',0);inp+=u.get('input_tokens',0);out+=u.get('output_tokens',0);cwd=o.get('cwd',cwd)
        for c in o['message'].get('content',[]):
            if isinstance(c,dict) and c.get('type')=='tool_use':
                tools[c['name']]+=1
                if c['name']=='Bash':
                    cm=str(c['input'].get('command',''))
                    k='sleep' if 'sleep ' in cm else cm.split()[0] if cm.split() else ''
                    cmds[k]+=1
    if n: print('CLAUDE %s %s | calls=%d cache_read=%dM cache_write=%.1fM fresh_in=%.1fM out=%.2fM | tools=%s | bash=%s'%(os.path.basename(f)[:8],cwd[-40:],n,cr/1e6,cc/1e6,inp/1e6,out/1e6,dict(tools.most_common(4)),dict(cmds.most_common(4))))
for home in HOMES:
  for f in glob.glob(H+'/'+home+'/sessions/*/*/*/rollout-*.jsonl'):
    if not WIN and os.path.getmtime(f)<CUT: continue
    first=None;last=None;n=0;cmds=collections.Counter();cwd='';turns=0
    for l in open(f,errors='ignore'):
        if '"token_count"' in l and '"total_token_usage"' in l:
            try:o=json.loads(l)
            except: continue
            t=ts(o.get('timestamp',''))
            if t<CUT: continue
            try: tu=o['payload']['info']['total_token_usage']
            except: continue
            if first is None:first=tu
            last=tu;n+=1
        elif '"function_call"' in l or '"local_shell_call"' in l or 'exec_command' in l:
            try:o=json.loads(l)
            except: continue
            if ts(o.get('timestamp',''))<CUT: continue
            s=json.dumps(o.get('payload',{}))
            if '"function_call_output"' in s[:60]: continue
            k='sleep/wait' if ('sleep ' in s or 'Start-Sleep' in s or 'timeout /t' in s) else 'other'
            cmds[k]+=1
        elif cwd=='' and '"cwd"' in l:
            try: cwd=json.loads(l).get('payload',{}).get('cwd','')
            except: pass
    if first and last and n>1:
        g=lambda k:(last.get(k,0)-first.get(k,0))/1e6
        print('CODEX %s %s %s | model_calls=%d input=%dM (cached %dM) out=%.2fM | calls=%s'%(os.path.basename(f)[8:27],home,cwd[-40:],n,g('input_tokens'),g('cached_input_tokens'),g('output_tokens'),dict(cmds)))
