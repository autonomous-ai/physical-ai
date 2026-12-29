"""calls_tonight.py BUS : lines settled as called by the name's sound: words or none, the name written or not, unread, with a stop sound; and whether the lamp said something. Counts only."""
import gzip,json,sys,re
from collections import Counter
W=re.compile(r"\b(lamp|lamb|lam|lampe|đèn)\b",re.I)
L={};V={};A={}
for l in gzip.open(sys.argv[1],'rt'):
    i=l.find('"t": "');t=l[i+6:l.find('"',i+6)]
    if t not in('hearing/line','call/verdict','voice/line'): continue
    try:x=json.loads(l)
    except ValueError: continue
    b=x['b']
    if t=='hearing/line':
        o=L.setdefault(b['line'],{'any':False,'last':0,'unread':False}); w=b.get('words') or ''
        o['any']|=bool(W.search(w))
        if b.get('final'): o['last']=len(w.split());o['unread']=bool(b.get('words_unknown'))
    elif t=='call/verdict' and b.get('settled') and b.get('line'): V[b['line']]=(b,x['at'])
    elif t=='voice/line' and b.get('answers'): A.setdefault(b['answers'],[]).append(x['at'])
c=Counter();st=Counter()
for k,(b,a) in V.items():
    o=L.get(k,{'any':False,'last':0,'unread':False})
    if b.get('stop_sound'): st[(b['called'].get('open'),b['called'].get('why'),'words' if o['last'] else 'none','spoke' if k in A else 'silent')]+=1
    if b['called'].get('open') and b['called'].get('why')=='name':
        c[('name written' if o['any'] else 'not written','words' if o['last'] else 'no words','hearing failed' if o['unread'] else '-','spoke' if k in A else 'silent')]+=1
print('called by name',sum(c.values()));[print('  ',n,k) for k,n in c.most_common()]
print('settled lines with a stop sound in them');[print('  ',n,k) for k,n in st.most_common()]
