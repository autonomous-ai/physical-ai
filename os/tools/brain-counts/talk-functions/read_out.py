"""Is a function's answer told, or read out in its own words? Eight texts, as in Brain v3 and as in `bench-m2/told-not-read-out`.
URL=.. KEY=.. python3 -B read_out.py OUT  (48 calls; it prints every answer)"""
import sys,json,re; name=sys.argv[1]; sys.argv=['x']
import count,run_lib as L
D=json.load(open(L.H/'today8.json')); FE,SA,SI,SK,ST='forget_everything','say_again','sign_in_computer','start_skill','stop_agent_task'
# what, function, its arguments, the rest of its answer, the text today, the text as it would go in, what has to be said, the lines
C=[('who',FE,'{}',dict(ok=False,why='cant_tell_who_asked'),"Nothing is forgotten: you can't tell who this is, so you can't tell what is theirs. Ask them to look at you and say it again. One thing you can forget by itself.","Tell them that nothing is forgotten, as you can't tell who they are and what is theirs. Ask them to look at you and say it again. One thing you can forget by itself.",r"look at me|face|see you|who you are|who('s| is)",["Forget everything about me.","Please delete all you know about me.","Wipe everything you've kept about me."]),
('gone',FE,'{}',dict(ok=False,why='failed'),"It didn't work: you have no word that anything is gone. They can ask again.","Tell them that it didn't work, as you have no word that anything is gone, and that they can ask again.",r"didn't|did not|couldn't|wasn't|not sure|can't",["Forget everything about me.","Yes, delete all of it.","Go on, forget me."]),
('again',SA,'{}',dict(ok=False,why='nothing_to_repeat'),"You have just said them again, or there are none that they heard to the end. The rest is yours to say.","Say what they need in your own words: you have just said your last ones again, or there are none that they heard to the end.",r"\w",["Say that again?","Sorry, once more?","What did you say?"]),
('code',SI,'{}',dict(ok=True),"The code takes a moment more. Say so.","Say that the code takes a moment more.",r"code|moment|second",["Sign in my computer.","So what's the code?","Can you connect my laptop now?"]),
('answer',SI,'{}',dict(ok=True),"Their answer is on its way. Say so.","Say that their answer is on its way.",r"way|sent|passed|moment|second",["Yes, that's my account.","Yes, sign me in.","That's the right one, go on."]),
('owner',SK,'{"skill":"photo-booth"}',dict(ok=False,why='owner_only'),"Nothing is started. Only whoever set you up may let this skill run. Tell them so.","Tell them that nothing is started, as only whoever set you up may let this skill run.",r"set me up|owner|permission|allow",["Yes, let it run.","Sure, start the photo booth.","Yes, it may."]),
('files',SK,'{"skill":"photo-booth"}',dict(ok=False,why='changed_meanwhile'),"Nothing is started: its files changed since you asked them. Say so, and that they can ask for it again.","Tell them that nothing is started, as its files changed since you asked them, and that they can ask for it again.",r"chang",["Yes, let it run.","Sure, start the photo booth.","Yes, it may."]),
('stop',ST,'{"task":7}',dict(ok=False,why='no_such_work'),"There is no such work: nothing has stopped. Ask which they mean.","Tell them that nothing has stopped, as there is no such work, and ask which they mean.",r"which|what (do|work|task)|mean",["Stop number seven.","Cancel task seven.","Stop that seventh job, please."])]
W=lambda t:re.findall(r"[a-z']+",t.lower().replace('’',"'"))
def run(a,b):
    a,b=W(a),W(b); best=[]
    for i in range(len(a)):
        for j in range(len(b)):
            n=0
            while i+n<len(a) and j+n<len(b) and a[i+n]==b[j+n]: n+=1
            if n>len(best): best=a[i:i+n]
    return best
def read_out(said,text):
    """Five words or more of the text in a row, with a "you" or a "they" that is only right from the program to the lamp."""
    r=run(said,text); return len(r)>=5 and bool({'you','they','them','their','theirs'}&set(r)) or bool(re.search(r'tell them|say so|say that (the|their)|ask them|yours to say',said.lower()))
def rows():
    for n in range(3):
        for k,(what,f,args,rest,old,new,_,lines) in enumerate(C):
            for form in (('new','today') if (n+k)%2 else ('today','new')):
                b=count.body((lines[n],[],''),D); r=rest|{'next':new if form=='new' else old}
                b['messages']+=[{"role":"assistant","content":None,"tool_calls":[{"id":"c1","type":"function","function":{"name":f,"arguments":args}}]},{"role":"tool","tool_call_id":"c1","content":json.dumps(r,ensure_ascii=False)}]
                yield dict(what=what,form=form,line=lines[n],k=k,text=r['next']),b
if __name__=='__main__':
    out=open(L.H/name,'a'); T={f:dict(asked=0,read_out=0,told=0,empty=0,called=0) for f in ('today','new')}
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; said=(m.get('content') or '').strip(); t=T[row['form']]; calls=[c['function']['name'] for c in m.get('tool_calls') or []]
        row.update(said=said,calls=calls,read_out=read_out(said,row['text']),told=bool(re.search(C[row['k']][6],said.lower().replace('’',"'"))))
        t['asked']+=1; t['read_out']+=row['read_out']; t['told']+=row['told']; t['empty']+=not said and not calls; t['called']+=bool(calls)
        out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        print(f"{row['what']:7}{row['form']:6}{'READ OUT ' if row['read_out'] else ''}{'' if row['told'] else 'NOT TOLD '}| {row['line']} | {calls or ''} | {said[:200]}".replace('\n',' '),flush=True)
    print(json.dumps(T),dict(L.USED))
