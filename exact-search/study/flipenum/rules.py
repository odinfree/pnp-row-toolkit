"""rule-set growth across sizes: rules.py an3.json an4.json [an5.json]"""
import sys, json, collections
data = [(f, json.load(open(f))) for f in sys.argv[1:]]
def coarse(r):
    return ' ; '.join(r['rw_sig'])
for kind in 'cm':
    for add in (True, False):
        print('\n## kind %s, %s' % (kind, 'add' if add else 'remove'))
        known = set(); 
        for f, R in data:
            S = [r for r in R if r['kind'] == kind and r['add'] == add and r['stA'] == 'complete' and r['stB'] == 'complete']
            if not S: continue
            sigs = collections.Counter(coarse(r) for r in S)
            cov = sum(c for s, c in sigs.items() if s in known)
            local = [r for r in S if r['rw_cost'] <= 3]
            covl = sum(1 for r in local if coarse(r) in known)
            top = sigs.most_common(1)[0]
            print('%s: flips %d, distinct rewrite signatures %d, new vs smaller sizes %d; flips covered by signatures already seen at smaller sizes: %d (%.0f%%); local (cost<=3) %d (%.0f%%), of these covered %d; top-5 signatures cover %.0f%%' % (
                f, len(S), len(sigs), len(set(sigs) - known), cov, 100.0 * cov / len(S), len(local), 100.0 * len(local) / len(S), covl,
                100.0 * sum(c for s, c in sigs.most_common(5)) / len(S)))
            known |= set(sigs)
