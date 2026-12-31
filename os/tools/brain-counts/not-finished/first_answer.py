"""Our own played lists: from the pause told with its words to the first yes, no or not known of pai-mind."""
import sys,os,statistics,collections
sys.argv,av=['x'],sys.argv[1:]
import io,contextlib
with contextlib.redirect_stdout(io.StringIO()): exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'whole_as_heard.py')).read())
A=[];by=collections.defaultdict(list)
for d in av:
    d=R+d
    try: OFF[d]=json.load(open(d+'/run.json')).get('offset_ms') or 0
    except (OSError,ValueError): continue
    told={}
    for r in rows(d,'hearing_line'):
        b=r['b']
        if b.get('until_us') and b.get('words'): told.setdefault((b['line'],b['until_us']),r['at'])
    P=[r for r in rows(d,'call_pause')]
    asked={};first={};n=collections.Counter()
    for r in P:
        k=(r['b']['line'],r['b'].get('until_us'));f=r['b'].get('finished')
        if f=='asked': asked.setdefault(k,r['at'])
        elif f in('yes','no','not_known'): first.setdefault(k,(r['at'],f))
    for k,(t,f) in first.items():
        if k not in told or t<told[k]: continue
        q=asked.get(k,told[k]); w=(t-told[k])/1000
        # how many other pauses had been asked and not answered when this one was asked
        busy=sum(1 for j in asked if j!=k and asked[j]<=q and first.get(j,(1e18,))[0]>q and q-asked[j]<20000)
        A.append((w,(q-told[k])/1000,(t-q)/1000,f,busy,os.path.basename(d))); by[os.path.basename(d)].append(w)
A.sort();n=len(A);p=lambda x,i:sorted(a[i] for a in A)[int(x*(n-1))]
print(n,'told->answer p50 p90 p99',*(round(p(x,0),2) for x in(.5,.9,.99)),'| told->asked p50 p90',round(p(.5,1),2),round(p(.9,1),2),'| asked->answer',round(p(.5,2),2),round(p(.9,2),2),round(p(.99,2),2))
L=[a for a in A if a[0]>=1]; print('1 s and more',len(L),collections.Counter(a[3] for a in L),'larger part before asking',sum(a[1]>a[2] for a in L),'others under way',sum(a[4]>0 for a in L),'of all',sum(a[4]>0 for a in A))
print('by answer',{f:(len(z),round(statistics.median(z),2)) for f in('yes','no','not_known') for z in[[a[0] for a in A if a[3]==f]] if z})
for k,z in sorted(by.items(),key=lambda x:-sum(w>=1 for w in x[1]))[:14]: print(k,len(z),'>=1s',sum(w>=1 for w in z))
