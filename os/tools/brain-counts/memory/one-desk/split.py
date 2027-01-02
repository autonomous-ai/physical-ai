"""split.py SHEET.tsv OUT N: a sheet (row, mark, question, right answer, note, answer) into N parts, all answers to a question together and by lot among themselves; join.py's work: split.py join SHEET.tsv OUT MARKS"""
import sys,random,hashlib,collections,glob
M={'right','partly','wrong','unknown'}
rd=lambda p:[l.rstrip('\n').split('\t') for l in open(p,encoding='utf-8') if l.strip()]
if sys.argv[1]!='join':
    R=rd(sys.argv[1]); head,R=R[0],R[1:]; out,n=sys.argv[2],int(sys.argv[3]); G=collections.defaultdict(list)
    for r in R: G[r[2],r[3]].append(r)
    K=sorted(G,key=lambda k:-len(G[k])); part=[[] for _ in range(n)]
    for k in K: min(part,key=lambda p:sum(len(G[x]) for x in p)).append(k)
    for i,p in enumerate(part,1):
        random.shuffle(p); w=open(f'{out}/part{i}.txt','x',encoding='utf-8')
        for k in p:
            g=G[k]; random.shuffle(g); w.write(f'\n## {k[0]}\nRIGHT ANSWER: {k[1]}\n'+(f'NOTE: {g[0][4]}\n' if g[0][4] else ''))
            for r in g: w.write(f'[{r[0]}] {r[5] or "(empty)"}\n')
        print('part',i,len(p),'questions',sum(len(G[k]) for k in p),'rows')
else:
    want={r[0] for r in rd(sys.argv[2])[1:]}; got={}; doubt=0
    for p in sorted(glob.glob(sys.argv[3]+'/marks-part*.tsv')):
        for r in rd(p):
            if r[0] in got: raise SystemExit('twice: '+r[0])
            m=r[1].split(); got[r[0]]=m[0]; doubt+='?' in r[1]
    if set(got)!=want or set(got.values())-M: raise SystemExit(f'missing {len(want-set(got))}, too many {len(set(got)-want)}, strange {set(got.values())-M}')
    open(sys.argv[4],'w').writelines(f'{k}\t{got[k]}\n' for k in sorted(want,key=int)); print(len(got),'marks,',doubt,'in doubt;',dict(collections.Counter(got.values())),hashlib.sha256(open(sys.argv[4],'rb').read()).hexdigest())
