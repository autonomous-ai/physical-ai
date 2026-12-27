"""Judged on one reading, answered on another: for each played line that opens with a name, the settled verdict, the words it
was settled on (the first final) and the better words that came after. Verdicts, codes and counts; -v shows the played line."""
import json,os,re,sys,glob,collections
from concurrent.futures import ProcessPoolExecutor
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
try: import gzopen
except ImportError: pass
LAMP=re.compile(r"\b(hey|hi|hello|okay|ok)?\W*\b(lamp|lamb|lam)\b",re.I); HEY=re.compile(r"\b(hey|hi|hello)\W+(lamp|lamb|lam)\b",re.I)
OTHER=re.compile(r"(?:^|[.?!]\s+)(?:(?:Hey|Hi|Okay|OK)\W+)?([A-Z][a-z]+),|\b(?:Hey|Hi)\W+([A-Z][a-z]+)\b"); NOT={'Yes','No','Okay','Well','Oh','Wait','Stop','Thanks','Sorry','Hey','Hi','Hello','Now','So','And','But','Sure','Right','Please','Actually','Good','Great','Honestly','Hmm','Um','Then','Alright','Look','Listen','Ah','Yeah','Nope','Never','Anyway','Also','Fine','Cool','Today','Tomorrow','Tonight'}
W=lambda t:set(re.findall(r"[a-z0-9']+",(t or '').lower()))
def one(d):
    out=[]; run=d.split('/')[-2]
    L=collections.OrderedDict(); V={}; P={}; C=[]
    for l in open(d+'cases.jsonl'):
        c=json.loads(l); C.append(c)
        for e in c['events']:
            b=e['b'] or {}
            if e['t']=='hearing/line' and b.get('line') and b.get('final'): L.setdefault(b['line'],[]).append((e['at'],b))
            if e['t']=='call/verdict' and b.get('settled'): V.setdefault(b['line'],(e['at'],b))
            if e['t']=='voice/line' and b.get('answers'): P.setdefault(b['answers'],e['at'])
    for c in C:
        for s in c.get('said') or []:
            if not isinstance(s,dict) or not s.get('from') or not s.get('to'): continue
            w=s['words']; call=bool(HEY.search(w)); o=OTHER.match(w)
            if not call and (not o or (o[1] or o[2]) in NOT or (o[1] or o[2]).lower() in('lamp','lamb')): continue
            ow=W(w); best=max(((len(ow&W(' '.join(b.get('words') or '' for _,b in v)))/len(ow),k) for k,v in L.items() if s['from']-3000<=v[0][0]<=s['to']+9000),default=(0,None))
            if best[0]<.4: continue
            v=L[best[1]]; first=next((b for _,b in v if b.get('words')),None); bet=[(a,b) for a,b in v if b.get('again')=='better' and b.get('words')]
            if not first or best[1] not in V: continue
            va,vb=V[best[1]]; cd=vb.get('called') or {}
            has=lambda t:bool(LAMP.search(t or ''))
            out.append(('call' if call else 'other',bool(cd.get('open')),cd.get('why'),has(first['words']),has(bet[-1][1]['words']) if bet else None,(bet[-1][0]-va) if bet else None,(P[best[1]]-va) if best[1] in P else None,round(vb.get('score') or 0,2),run,c['id'],w[:60],first['words'][:60],(bet[-1][1]['words'] if bet else '')[:60],bool(vb.get('name_confirmed'))))
    return out
if __name__=='__main__':
    D=[d for d in sorted(glob.glob(os.path.expanduser('~/lamp-camera/*/'))) if glob.glob(d+'cases.jsonl*')]; Z=[]
    with ProcessPoolExecutor(8) as e:
        for r in e.map(one,D): Z+=r
    med=lambda x:sorted(x)[len(x)//2] if x else None
    for g,X in (('all',Z),('since 27 Dec evening',[z for z in Z if re.match(r'[defghi]1-',z[8])])):
        print('==',g,len(X),'better readings',sum(z[4] is not None for z in X))
        for t in('call','other'):
            for op in(True,False):
                Y=[z for z in X if z[0]==t and z[1]==op]; q=collections.Counter((z[3],z[4]) for z in Y)
                print(t,'taken' if op else 'left',len(Y),{f"judged {'name' if a else '-'} / better {'none' if b is None else 'name' if b else '-'}":n for (a,b),n in sorted(q.items(),key=str)},'| better after verdict ms',med([z[5] for z in Y if z[5] is not None]))
    if '-v' in sys.argv:
        for t,op,a,b in(('call',False,False,True),('call',False,True,True),('other',True,True,False),('other',True,False,False),('call',True,True,False),('other',False,False,True)):
            Y=[z for z in Z if (z[0],z[1],z[3],z[4])==(t,op,a,b)]; print('--',t,'taken' if op else 'left','judged',a,'better',b,len(Y),collections.Counter(z[2] for z in Y),'answered',sum(z[6] is not None for z in Y))
            for z in Y[-12:]: print('  ',z[8],z[9],z[7],z[2],'conf' if z[13] else '','|',z[10],'|',z[11],'|',z[12],'|',z[5],z[6])
