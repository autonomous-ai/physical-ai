import json,sys,re
# answers in which the lamp spoke a function call as words
names='set_timer|set_reminder|cancel_reminder|list_reminders|light|volume|turn_skills|start_task|remember|forget|recall|web_search|look_up_web|see|call|feel|set_voice|settings?|what_i_owe|stop_task|correct'
pat=re.compile(r'\{\s*"|\[(?:%s)\b|\b(?:%s)\(|<tool_call>|</?think'%(names,names))
tot=0;hit=0
for run in sys.argv[1:]:
    n=0;h=[]
    for l in open(f'{run}/bus.jsonl'):
        if '"voice/line"' not in l[:120]: continue
        b=json.loads(l)['b']; t=b.get('text') or ''
        n+=1
        if pat.search(t): h.append(t[:140])
    tot+=n;hit+=len(h)
    print(run,n,len(h)); 
    for x in h[:4]: print('    ',x)
print('all',tot,'with a call or a tag in it',hit)
