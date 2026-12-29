import sys,re,collections; sys.path.insert(0,'.')
from lines import messages
v={}
for l in open('sound_alone_verdicts.txt'):
    m=re.match(r'(\S+-line-\d+) (.*)',l)
    if m: v[m[1]]=m[2]
A=[];V={};L={};N=[]
for at,t,b in messages(sys.argv[1],('hearing/line','call/verdict','voice/line','name/heard')):
    if t=='hearing/line': L.setdefault(b['line'],at)
    elif t=='name/heard': N.append((at,b.get('score') or 0))
    elif t=='call/verdict': V.setdefault(b['line'],[]).append((b['called'].get('open'),b['called'].get('why'),b.get('said_to'),b.get('settled')))
    elif b.get('answers') and (b.get('text')or'').strip(): A.append((at,b['answers']))
C=collections.Counter()
for l in v:
    a=next(x for x,k in A if k==l); nx=[k for k,x in sorted(L.items(),key=lambda q:q[1]) if a<x<=a+20000]
    go=[k for k in nx if any(q[0] for q in V.get(k,[]))]; s=max([c for x,c in N if L[l]-1500<=x<=a]+[0])
    C[v[l],'somebody went on with it' if go else 'nobody went on']+=1; print(l[-9:],v[l],'| lines after',len(nx),'taken',[k.split('-')[-1]+':'+str([q[1] for q in V[k] if q[0]][-1]) for k in go],'| sound',round(s,2))
print(*C.items(),sep='\n')
