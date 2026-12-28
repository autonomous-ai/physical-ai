"""What comes after "shall I go on?" (Builder 4's five rows). The next line has the last exchange as it was heard, and not what recall brought.
python3 after.py OUT [stays]   with `stays`, what recall brought is still told with that exchange."""
import sys,json,copy,re
import run_lib as L, viet as V
from decl import BODY
STAYS='stays' in sys.argv[2:]
if STAYS: V.TELL="Who asks what the two of you talked about hears the two things that mattered most to them, in one sentence, and is asked whether you shall go on if there is more. Who says yes to that, or asks for all of it or for one thing, gets that."
EN=("What did we talk about this morning?","[feel calm] We talked about the plumber coming on Tuesday, and your sister landing in Porto. Shall I go on?")
VI=("Sáng nay mình đã nói chuyện gì với nhau nhỉ?","[feel calm] Sáng nay mình nói chuyện nhiều lắm. Mình nhớ nhất là thợ sửa ống nước sẽ đến vào thứ Ba, và chị bạn hôm nay đến Porto. Bạn có muốn mình kể tiếp không?")
def day(lines):
    ls=[f"{t} an unidentified speaker said: {a} (you answered then: {b})" for t,a,b in (x.split('|') for x in lines)]
    return json.dumps({"ok":True,"found":["on today, Saturday 26 December:\n  - "+"\n  - ".join(ls)],"to_tell":V.TELL},ensure_ascii=False)
call=lambda i: {"id":i,"type":"function","function":{"name":"recall","arguments":json.dumps({"from":"2026-12-26"})}}
def body(before,line,brought=None):
    b=copy.deepcopy({k:v for k,v in BODY.items() if k not in('stream','stream_options')})
    m=[{"role":"user","content":"What day is it today?"},{"role":"assistant","content":"It's Saturday, the twenty-sixth of December."}]
    if before:
        m.append({"role":"user","content":before[0]})
        if STAYS: m+=[{"role":"assistant","content":None,"tool_calls":[call("c0")]},{"role":"tool","tool_call_id":"c0","content":day(V.DAY)}]
        m.append({"role":"assistant","content":before[1]})
    m.append({"role":"user","content":line})
    if brought: m+=[{"role":"assistant","content":None,"tool_calls":[call("c1")]},{"role":"tool","tool_call_id":"c1","content":day(brought)}]
    b['messages'][-1:]=m; b.update(max_tokens=400,model='qwen/qwen4-35b-a3b',chat_template_kwargs={"enable_thinking":False}); return b
R=[(1,EN,"Yes, please.",None)]*5+[(1,VI,"Có, kể tiếp đi.",None)]*5+[(2,EN,"No, that's fine.",None),(2,VI,"Thôi, được rồi.",None),(3,EN,"What was the first one again?",None),(3,VI,"Chuyện đầu tiên là gì nhỉ?",None)]
R+=[(4,None,q[0],V.DAY[1:2]) for q in(EN,VI)]+[(5,None,q[0],[V.DAY[1],V.DAY[6]]) for q in(EN,VI)]
if __name__=='__main__':
    out=open(L.H/sys.argv[1],'a'); got={}
    def rows():
        for n,(k,before,line,brought) in enumerate(R):
            b=body(before,line,brought); yield dict(n=n,row=k,line=line,round=1,stays=STAYS),b
            m=got.pop('m',None) or {}; calls=m.get('tool_calls') or []
            if any(c['function']['name']=='recall' for c in calls):
                b['messages'].append({"role":"assistant","content":m.get('content') or None,"tool_calls":calls})
                for c in calls: b['messages'].append({"role":"tool","tool_call_id":c['id'],"content":day(V.DAY) if c['function']['name']=='recall' else '{"ok":true}'})
                yield dict(n=n,row=k,line=line,round=2,stays=STAYS),b
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; got['m']=m if row['round']==1 else None
        row.update(said=m.get('content'),calls=[(c['function']['name'],c['function']['arguments']) for c in m.get('tool_calls') or []]); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        print(row['row'],row['round'],row['line'],'|',row['calls'],'|',(m.get('content') or '')[:600].replace('\n',' '))
    print(dict(L.USED))
