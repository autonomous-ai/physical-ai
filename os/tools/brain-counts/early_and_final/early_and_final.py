"""Whom a line was for: the answer by its words so far, the final one, and who really spoke, for a played list.

python3 -I early_and_final.py FOLDER   (bus.jsonl.gz, journal.txt.gz and cases.jsonl.gz of one list, 8aaa132eab or later:
older builds write "can't tell" and "for somebody else" as one word). Prints sums, never a word. A line is ours if half its
words are those of a line played at that time; it was to the lamp if "Lamp" stands in either. So a second sentence to the
lamp without its name counts as "to each other": for such a list the cases must say it, and this script doesn't read that yet.
"""
import gzip,json,re,sys,collections
d=sys.argv[1].rstrip('/')+'/'
cs=[json.loads(l) for l in gzip.open(d+'cases.jsonl.gz','rt')]
P=[(s['from'],s['to'],s['words'],c['id']) for c in cs for s in c['said']]
early={};end={}
for l in gzip.open(d+'journal.txt.gz','rt'):
    m=re.search(r'line (\S+), (\d+) words so far, seems for the lamp: (.*?) \(asked, (\d+) ms\)(.*)',l)
    if m:
        t='others' if re.search('Person|Themselves|Phone|Pet|Radio',m[5]) else 'lamp' if 'Lamp' in m[5] else '?'
        early.setdefault(m[1],[]).append((int(m[2]),t))
    m=re.search(r'line (\S+) settled: (called by (\w+)|not called)',l)
    if m: end[m[1]]=m[3] or 'not'
L={}
for l in gzip.open(d+'bus.jsonl.gz','rt'):
    if '"hearing/line"' not in l and '"hearing/turn"' not in l: continue
    r=json.loads(l); b=r['b']; b=json.loads(b) if isinstance(b,str) else b
    x=L.setdefault(b.get('line'),{'a':r['at'],'w':''}); x['z']=r['at']
    if b.get('words') and isinstance(b['words'],str): x['w']=b['words']
norm=lambda s:set(re.findall(r"[a-z']+",s.lower()))
def truth(line):
    x=L.get(line)
    if not x: return 'unknown'
    w=norm(x['w']); best=(0,None)
    if re.search(r'\blamp\b',x['w'],re.I): return 'ours, to the lamp'
    for a,z,t,i in P:
        if z>x['a']-2500 and a<x['z']+500:
            k=len(w&norm(t))/max(1,min(len(w),len(norm(t))))
            if k>best[0]: best=(k,t)
    if best[0]>=.5: return 'ours, to the lamp' if 'Lamp' in best[1] else 'ours, to each other'
    return 'people or unknown'
for lo in(1,3,5):
    C=collections.Counter()
    for q,a in early.items():
        x=[b for b in a if b[0]>=lo]
        if x: C[truth(q),'early '+x[0][1],'end '+('not' if end.get(q,'?')=='not' else 'lamp' if q in end else '?')]+=1
    print('first answer at',lo,'words or more')
    for k,v in sorted(C.items()): print('  ',v,k)
