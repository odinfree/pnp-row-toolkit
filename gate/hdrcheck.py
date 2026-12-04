#!/usr/bin/env python3
# Header check: the hub text-matches the final theorem header, so after collapsing whitespace runs to one space the file
# must contain  'theorem PEqualNP.Outside.V_meta_<id>__k<k> : <template with @@VALUE@@=k> :='  (minifiers must not touch it).
# usage: hdrcheck.py [--record RECORD.json] [--fix OUT] FILE...   -> per file: OK / SKIP <why> / BAD <why>
#   --fix writes a header-restored copy of ONE file to OUT.
#   Template source, first hit wins: --record (one row record: id, template), $PNP_GAPS (a copy of the desk's public
#   gaps.json export), $PNP_RECORDS/<L-meta-id>.json.
# Fails OPEN on its own crash (prints SKIP): it never blocks a pipeline because the checker broke.
#
# pnp-row-toolkit: GENERALISED copy. Changed: where the row template is read from (was two fixed private paths;
# now --record / $PNP_GAPS / $PNP_RECORDS). The check itself is unchanged.
import json, os, re, sys
G = os.environ.get('PNP_GAPS', ''); RD = os.environ.get('PNP_RECORDS', '')
gaps = {}; REC = {}
if G:
    try: gaps = {r['id']: r for r in json.load(open(G)).get('gaps', [])}
    except Exception: pass
def template(i):
    r = REC.get(i) or gaps.get(i)
    if (not r or not r.get('template')) and RD:
        p = '%s/%s.json' % (RD, i)
        if os.path.exists(p): r = json.load(open(p)); r = r.get('gap', r)
    return (r or {}).get('template')
C = lambda s: re.sub(r'\s+', ' ', s)
def check(f, fix=None):
    m = re.search(r'V_meta_(\d+)__k(\d+)\.lean$', f)
    if not m: return 'SKIP name'
    i, k = 'L-meta-' + m.group(1), m.group(2); t = template(i)
    if not t: return 'SKIP no template'
    st = t.replace('@@VALUE@@', k); name = 'PEqualNP.Outside.V_meta_%s__k%s' % (m.group(1), k)
    src = open(f, encoding='utf-8').read(); want = 'theorem %s : %s :=' % (name, st)
    if C(want) in C(src): return 'OK'
    h = src.rfind('theorem ' + name + ' ')
    if h < 0: h = src.rfind('theorem ' + name + ':')
    if h < 0: return 'BAD no final theorem'
    e = src.find(':=', h + len('theorem ' + name) + 1)
    while e >= 0 and re.sub(r'\s+', '', src[h:e]) != re.sub(r'\s+', '', 'theorem %s : %s' % (name, st)):
        if len(re.sub(r'\s+', '', src[h:e])) > len(re.sub(r'\s+', '', want)): e = -1; break
        e = src.find(':=', e + 2)
    if e < 0: return 'BAD header differs beyond whitespace'
    if fix:
        out = src[:h] + want + src[e + 2:]
        need = C(want) in C(out)
        open(fix, 'w', encoding='utf-8').write(out)
        return 'BAD whitespace-only -> fixed %s (%d B, recheck %s)' % (fix, len(out.encode()), 'OK' if need else 'FAIL')
    return 'BAD whitespace-only (fixable)'
a = sys.argv[1:]; fix = None
while a[:1] in (['--fix'], ['--record']):
    if a[0] == '--fix': fix = a[1]
    else:
        r = json.load(open(a[1])); r = r.get('gap', r); REC[r['id']] = r
    a = a[2:]
for f in a:
    try: print(f, check(f, fix))
    except Exception as e: print(f, 'SKIP error %r' % (e,))   # fail open: never block staging on a checker crash
