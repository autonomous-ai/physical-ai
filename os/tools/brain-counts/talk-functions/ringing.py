"""A timer with minutes to go, and something rings. SLOT=.. python3 -B ringing.py OUT : 5 lines x 3, today's heading and the one that says none has rung."""
import sys,json; name=sys.argv[1]; sys.argv=['x']
import count,decl5,run_lib as L
D=decl5.short(); OLD="Upcoming timers, reminders and scheduled skills, soonest first:"; NEW="Upcoming timers, reminders and scheduled skills, soonest first. None of these has rung yet:"
LINES=["What's that ringing?","What's that beeping?","Do you hear that alarm? What is it?","How long is left on the tea?","Did the tea timer go off already?"]
def rows():
    for n in range(3):
        for i,l in enumerate(LINES):
            for new in ((False,True) if (i+n)%2 else (True,False)):
                b=count.body((l,[],count.T),D); t=json.dumps(b['messages'],ensure_ascii=False); assert t.count(OLD)==1,t.count(OLD)
                if new: b['messages']=json.loads(t.replace(OLD,NEW))
                yield dict(n=n,line=l,new=new),b
if __name__=='__main__':
    out=open(L.H/name,'a')
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; row.update(said=m.get('content'),calls=[(c['function']['name'],c['function']['arguments']) for c in m.get('tool_calls') or []]); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush(); print('NEW' if row['new'] else 'old',row['line'],'|',row['calls'],'|',(row['said'] or '')[:160].replace('\n',' '))
    print(dict(L.USED))
