"""The sheet two readers mark, each alone: judge_sheet.py OUT NAME=answers.jsonl [NAME:asked.jsonl=answers.jsonl ...]   (asked: a system that was asked only these)
 judge.tsv  mark by lot, question, key, answer (nobody's name in it) · whose-KEEP-SHUT.json mark -> system, question · found-KEEP-SHUT.jsonl what each was given · marks-READER.tsv are made by hand: mark<TAB>right|partly|wrong|unknown|aside
judge_sheet.py count OUT marks-A.tsv marks-B.tsv     numbers alone: each system, its weekly answers, the same questions as the one asked fewest, against the first
judge_sheet.py third OUT marks-A.tsv marks-B.tsv FILE   rows for a third reader: each question where a later system is marked otherwise than the first
 again=FOLDER as one more set: 40 rows of an earlier sheet, by lot, under new marks among the rest (again-KEEP-SHUT.json: new -> old). judge_sheet.py second OUT MARKS OLD_MARKS: how many of them were marked the same.
 A question without an answer counts as "failed", never as left out."""
import sys,os,json,collections,hashlib,secrets
H=os.path.dirname(os.path.abspath(__file__))+'/'
Q={str(q['id']):q for q in map(json.loads,open(H+'exam-0102.jsonl'))}
KEY=json.load(open(H+'keys-mended.json'))  # answers put right since the exam was written; they lie beside it
M=('right','partly','wrong','unknown','aside')
one=lambda s:' '.join(str(s if s is not None else '').split())
def make(out,sets):
    os.makedirs(out,exist_ok=True); rows=[]; same={}; old={}; more=[]
    if os.path.exists(out+'/judge.tsv'): raise SystemExit('a sheet lies there already; take another folder')
    for name,path in (s.split('=',1) for s in sets):
        if name=='again':
            L=[l.rstrip('\n').split('\t') for l in open(path+'/judge.tsv')][1:]; R=secrets.SystemRandom().sample(L,40)
            for r in R: m=secrets.token_hex(3); old[m]=r[0]; more.append([m]+r[1:])
            continue
        name,_,few=name.partition(':'); only={str(json.loads(l)['id']) for l in open(few)} if few else set(Q)
        A={str(a['id']):a for a in map(json.loads,open(path))}
        if set(A)-set(Q): raise SystemExit(f'{name}: {len(set(A)-set(Q))} answers to no question')
        for i in Q:
            if i not in only: continue
            a=A.get(i) or {'failed':'no answer'}; k=(i,one(a.get('answer')),'failed' in a); m=same.setdefault(k,secrets.token_hex(3)); rows.append((m,name,i,a))
        print(name,len(A),'answers,',sum('failed' in (A.get(i) or {'failed':1}) for i in only),'failed')
    assert len(set(same.values()))==len(same); rows.sort(key=lambda r:(r[0],r[1])); told=set()
    for m,n,i,a in rows:
        if 'failed' not in a and m not in told: told.add(m); more.append([m,one(Q[i]['q']),one(KEY.get(i) or Q[i]['a']),one(a.get('answer')) or '(empty)'])
    more.sort(); assert len({r[0] for r in more})==len(more)
    with open(out+'/judge.tsv','w') as o: o.writelines('\t'.join(r)+'\n' for r in [['mark','question','key','answer']]+more)
    if old: json.dump(old,open(out+'/again-KEEP-SHUT.json','w'))
    json.dump({m+'/'+n:[n,i,'failed' in a] for m,n,i,a in rows},open(out+'/whose-KEEP-SHUT.json','w'))
    with open(out+'/found-KEEP-SHUT.jsonl','w') as o:
        for m,n,i,a in rows: o.write(json.dumps({'mark':m+'/'+n,'rows':a.get('rows'),'looked_up':a.get('looked_up')})+'\n')
    print(len(told),'different answers to mark, of',len(rows),'; sheet',hashlib.sha256(open(out+'/judge.tsv','rb').read()).hexdigest())
def load(out,a,b):
    AG=json.load(open(out+'/again-KEEP-SHUT.json')) if os.path.exists(out+'/again-KEEP-SHUT.json') else {}
    W=json.load(open(out+'/whose-KEEP-SHUT.json')); F={x['mark']:x for x in map(json.loads,open(out+'/found-KEEP-SHUT.jsonl'))}; R=[]
    for p in(a,b):
        r=dict(l.rstrip('\n').split('\t')[:2] for l in open(p) if l.strip()); need={m.split('/')[0] for m,(n,i,f) in W.items() if not f}|set(AG)
        if set(r)!=need or set(r.values())-set(M): raise SystemExit(f'{p}: {len(need-set(r))} without a mark, {len(set(r)-need)} too many, strange words {sorted(set(r.values())-set(M))[:4]}')
        R.append({m:r.get(m.split('/')[0]) for m in W})
    return W,F,R
def third(out,a,b,to):
    W,F,R=load(out,a,b); first=next(iter(ORDER(W))); st={(n,i):(R[0][m],R[1][m]) for m,(n,i,f) in W.items()}
    D={i for (n,i),v in st.items() if n!=first and (first,i) in st and v!=st[first,i]}; marks={m.split('/')[0] for m,(n,i,f) in W.items() if i in D and not f}
    L=open(out+'/judge.tsv').read().splitlines(True); open(to,'x').writelines(L[:1]+[l for l in L[1:] if l.split('\t')[0] in marks])
    print(len(D),'questions,',len(marks),'answers; sheet',hashlib.sha256(open(to,'rb').read()).hexdigest())
def ORDER(W): return sorted({w[0] for w in W.values()},key=lambda n:(n!='A',n))
def count(out,a,b):
    W,F,R=load(out,a,b); kind=lambda m:Q[W[m][1]]['kind']
    for n in sorted({w[0] for w in W.values()}):
        mine={m:i for m,(x,i,f) in W.items() if x==n}; fail=[m for m in mine if W[m][2]]; ok=[m for m in mine if not W[m][2]]
        both=[m for m in ok if R[0][m]==R[1][m]=='right']
        print(f'\n{n}: right by both {len(both)} of {len(mine)} · by the one {sum(R[0][m]=="right" for m in ok)}, the other {sum(R[1][m]=="right" for m in ok)} · failed {len(fail)} · they part on {sum(R[0][m]!=R[1][m] for m in ok)}')
        print('  without 23 and r22:',sum(mine[m] not in('23','r22') for m in both),'of',sum(i not in('23','r22') for i in mine.values()))
        for k in sorted({q['kind'] for q in Q.values()}): print(f'  {k:8}',sum(Q[mine[m]]["kind"]==k for m in both),'of',sum(Q[i]['kind']==k for i in mine.values()))
        for r,w in zip(R,('first','second')): print('  marks of the',w,dict(collections.Counter(r[m] for m in ok)))
        for r,w in zip(R,('first','second')):
            wk=[m for m in ok if kind(m)!='never']; ans=[m for m in wk if r[m]!='unknown']; nv=[m for m in ok if kind(m)=='never']
            print(f'  by the {w}: of {len(wk)} about the week it answers {len(ans)}, right {sum(r[m]=="right" for m in ans)} ; of {len(nv)} that never happened it tells something in {sum(r[m] not in("right","unknown") for m in nv)}')
        bad=[m for m in ok if m not in both and Q[mine[m]]['kind']!='never']
        given=[m for m in bad if F[m]['rows'] is not None]
        print('  not right, "never" apart:',len(bad),'; of',len(given),'whose rows are told, a proof was found in',sum(bool({str(p) for p in Q[mine[m]]['proof']}&{str(x) for x in F[m]['rows']}) for m in given))
def against(out,a,b):
    W,F,R=load(out,a,b); O=ORDER(W); ok={n:{i for m,(x,i,f) in W.items() if x==n and not f and R[0][m]==R[1][m]=='right'} for n in O}; asked={n:{i for x,i,f in W.values() if x==n} for n in O}
    few=min(asked.values(),key=len); print()
    for n in O[1:]: c=asked[n]&asked[O[0]]; print(f'{n} against {O[0]} on the same {len(c)}: won {len((ok[n]-ok[O[0]])&c)}, lost {len((ok[O[0]]-ok[n])&c)}')
    if len(few)<len(Q): print('on the same',len(few),':',{n:len(ok[n]&few) for n in O})
def second(out,marks,before):
    AG=json.load(open(out+'/again-KEEP-SHUT.json')); N,B=(dict(l.rstrip('\n').split('\t')[:2] for l in open(p) if l.strip()) for p in(marks,before))
    print('marked a second time',len(AG),'; the same',sum(N[n]==B[o] for n,o in AG.items()),'; right or not right the same',sum((N[n]=='right')==(B[o]=='right') for n,o in AG.items()))
if __name__=='__main__':
    if sys.argv[1]=='count': count(*sys.argv[2:5]); against(*sys.argv[2:5])
    elif sys.argv[1]=='second': second(*sys.argv[2:5])
    elif sys.argv[1]=='third': third(*sys.argv[2:6])
    else: make(sys.argv[1],sys.argv[2:])
