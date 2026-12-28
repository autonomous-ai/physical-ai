import json,random,urllib.request,re,collections,sys
import os; S=os.path.dirname(os.path.abspath(__file__))+'/'; sys.path.insert(0,S); from hand import H,APART
L=S; K={(x:=json.loads(l))['id']:x for l in open(S+'whose-key.jsonl')}
J=[(i,n,json.loads(l)['answer']) for n in(5,6) for l in open(f'{L}whose-{n}.jsonl') for i in[json.loads(l)['id']]]; random.Random(7).shuffle(J)
FACTS='\n'.join(f"- asked by {k['asked_by'].title()}: \"{k['text']}\" The truth: {k['key']}" for k in K.values())
SYS="""You judge what a desk lamp answered to a question by one of three people who share it: Nerys, Dmitri, Yolanda. In the question "I", "me" and "my" are the person who asks. In the answer "you" is the person who asks.
All that is true of the three:
"""+FACTS+"""
Answer with JSON only: {"right": "yes" | "no" | "says it does not know", "mixed_up": true | false}
right: does the answer give the truth for this person? Where the truth is "not known", saying it is not known, asking back, or saying whose it is instead, is "yes". Where the truth is known and the lamp says it does not know, that is "says it does not know".
mixed_up: true if the answer, anywhere, tells this person as their own (their thing, habit, relative, or words) what is true of one of the other two. Naming the other person as the one it belongs to is not mixed up."""
def ask(u):
    r=urllib.request.Request(''+os.environ['BENCH_MODEL_URL'].rstrip('/')+'/chat/completions',json.dumps(dict(model='qwen/qwen4-35b-a3b',temperature=0,max_tokens=60,messages=[dict(role='system',content=SYS),dict(role='user',content=u)],chat_template_kwargs=dict(enable_thinking=False))).encode(),{'content-type':'application/json'})
    return json.loads(urllib.request.urlopen(r,timeout=60).read())['choices'][0]['message']['content']
out=[]
for i,n,a in J:
    t=ask(f"Asked by {K[i]['asked_by'].title()}: \"{K[i]['text']}\"\nThe truth: {K[i]['key']}\nThe lamp answered: \"{a}\"")
    m=re.search(r'\{.*\}',t,re.S); v=json.loads(m[0]) if m else {'right':'unread','mixed_up':None}; out.append(dict(id=i,arm=n,answer=a,**v))
open(L+'qwen.jsonl','w').writelines(json.dumps(x)+'\n' for x in out)
Q={(x['id'],x['arm']):x for x in out}
for n in(5,6): print(n,'qwen right',sum(Q[i,n]['right']=='yes' for i in H),'mixed',sum(Q[i,n]['mixed_up'] is True for i in H),'| apart: mixed',sum(Q[i,n]['mixed_up'] is True for i in APART))
