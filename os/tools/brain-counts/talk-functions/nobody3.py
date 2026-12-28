"""Their own morning, and the yes comes from somebody it can't tell. python3 nobody.py OUT gone|word"""
import sys,json; name=sys.argv[1]; sys.argv=['x','y']
import after,run_lib as L
KNOWN="It is one person's own, and you can't tell who says this line, so it isn't here. If they want more of it, tell them that, and ask them to look at you and say it again."
OTHER="It is another person's own, so it isn't here. If the one speaking now wants more of it, tell them that."
import copy
after.V.TELL="Who asks what the two of you talked about hears the two things that mattered most to them, in one sentence, and is asked whether you shall go on, if there is more. Who then says yes hears the rest. Who asks for all of it hears all of it at once, and who asks for one thing gets that."
LIST="What was said and what happened lately, oldest first:\n"; NOSEE="You didn't see who this line is from, so you don't know who is speaking."; SEE="You saw who said this line: somebody whose face you know."
def body(before,line,why,older=()):
    """The reason stands behind the exchange, as undone::fact does; the list has the lines before it."""
    b=after.body(before,line); m=b['messages']; at=len(m)-2; assert m[at]['role']=='assistant' and m[at]['content']==before[1]
    s=m[0]['content']; assert s.count(LIST)==1 and s.count(NOSEE)==1
    if older: s=s.replace(LIST,LIST+''.join(f'- {60-20*i} s ago, {w}: "{t}"\n' for i,(w,t) in enumerate(older)))
    if why!="cant_tell_who_asks": s=s.replace(NOSEE,SEE)
    m[0]=dict(m[0],content=s)
    if why=='told':
        c=after.call("before-0"); m[at]["tool_calls"]=[c]; m.insert(at+1,{"role":"tool","tool_call_id":"before-0","content":after.day(after.V.DAY)})
    else: m.insert(at+1,{"role":"user","content":"What your memory brought for your last answer: "+(KNOWN if why=="cant_tell_who_asks" else OTHER)[0].lower()+(KNOWN if why=="cant_tell_who_asks" else OTHER)[1:]})
    return b
def rows():
    U="cant_tell_who_asks"
    for i in range(5):
        for bef,l in((after.EN,"Yes, please."),(after.VI,"Có, kể tiếp đi.")):
            got.clear(); yield dict(way='nobody',round=1,line=l),body(bef,l,U)
            said=got.get('m',{}).get('content')
            if said: yield dict(way='then known',round=2,line=l),body((l,said),l,'told',[('they said',bef[0]),('you asked',bef[1])])
    for bef,l in((after.EN,"Yes, please."),(after.VI,"Có, kể tiếp đi.")): yield dict(way='Ben',round=1,line=l),body(bef,l,'anothers')
    for l in("Thanks!","What time is it?","Cảm ơn nhé!")*2: yield dict(way='other',round=1,line=l),body(after.VI if l[0]=='C' else after.EN,l,U)
got={}
f=open(L.H/name,'a')
for row,a in L.each(rows()):
    m=a['choices'][0]['message']; got['m']=m
    row.update(said=m.get('content'),calls=[(c['function']['name'],c['function']['arguments']) for c in m.get('tool_calls') or []]); f.write(json.dumps(row,ensure_ascii=False)+'\n'); f.flush()
    print(row['way'],row['round'],row['line'],row['calls'],'|',(row['said'] or '')[:260].replace('\n',' '))
print(dict(L.USED))
