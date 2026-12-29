"""stop_looked.py FOLDER : each stop played over the lamp's voice, by what pai-stop made of it:
 came (stop/heard) | looked, alone >= 0.3 | looked, alone < 0.3 | nobody looked: under 0.3 | nobody looked: voice on for less than 4 s.
A list whose journal or bus doesn't cover it says so. No words."""
import gzip,json,os,sys,time
from collections import Counter
O=lambda p:gzip.open(p,'rt') if p.endswith('gz') else open(p)
def rd(d,n):
    for p in(d+'/'+n,d+'/'+n+'.gz'):
        if os.path.exists(p):
            for l in O(p):
                try: yield json.loads(l)
                except ValueError: pass
            return
def parts(cases,bus):
    P=sorted(x['at'] for x in bus if x['t']=='speaker/played' and x['b'].get('level',0)>.02)
    H=[(x['at'],x['b']['score']) for x in bus if x['t']=='stop/heard'];K=[(x['at'],x['b']) for x in bus if x['t']=='stop/looked'];out=[]
    for c in cases:
        if len(c.get('said',[]))<2: continue
        a,e=c['said'][-1]['from'],c['said'][-1]['to']
        on=[p for p in P if p<=a]
        if not on or a-on[-1]>1500: out.append((c['id'],'its voice was over',None));continue
        b=on[-1]
        for p in reversed(on):
            if b-p>1500: break
            b=p
        k=[q for t,q in K if a-100<=t<=e+1500];h=[s for t,s in H if a-100<=t<=e+1200]
        best=max(k,key=lambda q:q['alone'],default=None);v=best and (round(best['heard'],2),round(best['alone'],2))
        if h: w='came'
        elif best: w='looked, alone >= 0.3' if best['alone']>=.3 else 'looked, alone < 0.3'
        elif a-b<4000: w='nobody looked: voice on for less than 4 s'
        else: w='nobody looked: under 0.3'
        out.append((c['id'],w,v))
    return out,len(K)
def test():
    pl=[{'t':'speaker/played','at':t,'b':{'level':.1}} for t in range(0,60000,20)]
    C=[{'id':str(i),'said':[{},{'from':a,'to':a+500}]} for i,a in enumerate((2000,10000,20000,30000,40000,70000))]
    B=pl+[{'t':'stop/heard','at':10400,'b':{'score':.8}},{'t':'stop/looked','at':20600,'b':{'heard':.4,'alone':.9}},{'t':'stop/looked','at':30600,'b':{'heard':.4,'alone':.1}}]
    got=[w for _,w,_ in parts(C,B)[0]]
    assert got==['nobody looked: voice on for less than 4 s','came','looked, alone >= 0.3','looked, alone < 0.3','nobody looked: under 0.3','its voice was over'],got
    print('test ok')
if sys.argv[1:]==['test']: test()
else:
    for d in sys.argv[1:]:
        r,n=parts(list(rd(d,'cases.jsonl')),list(rd(d,'bus.jsonl')));c=Counter(w for _,w,_ in r)
        print(os.path.basename(d.rstrip('/')),'stop/looked in the record',n)
        for x in r: print('  ',*x)
        for w,k in c.most_common(): print(k,w)
        y,z=c['looked, alone >= 0.3'],c['looked, alone < 0.3']
        print('of the lost ones that had a look:',y,'of',y+z,'at 0.3 and over alone')
