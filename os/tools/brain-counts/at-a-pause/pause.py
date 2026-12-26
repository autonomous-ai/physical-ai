#!/usr/bin/env python3
"""At a pause: has the person finished? Two wordings, with the last exchange before it. Python alone; the key comes from a file.
   python3 pause.py --url https://…/chat/completions --key-file FILE
   With --noise noise.json: the silence told from the noise's end, as `pai-hear` has it, and from their last word."""
import json,re,sys,time,argparse,collections,urllib.request
p=argparse.ArgumentParser(); p.add_argument('--url',required=True); p.add_argument('--key-file',required=True); p.add_argument('--model',default='qwen/qwen4-35b-a3b'); p.add_argument('--noise',help='noise.json: lines with a noise in the pause'); A=p.parse_args(); KEY=open(A.key_file).read().strip()
NEW="A person in a room said something and has been silent since. You see the words heard so far, written down by speech to text: small words may be misheard or added, and the marks say nothing.\nWhat would a good friend who heard this do now? People take their time to find a word, but the longer it is silent, the more likely they are looking at you and waiting.\nanswer: what they said can be answered as it stands, even if a word of it is odd.\nask: it can't be answered yet, and they have stopped: help them along with a short question.\nwait: they are still in the middle of saying it.\nAnswer with one word: answer, ask or wait."
WHOLE=['Hey Lamp. I sleep badly. Yeah.', 'Hey Lamp. What can I do about a headache? I mean.', 'Tell me about the moon. And.', 'I had a really bad day today.', 'Hey Lamp. My back hurts from sitting. So.', "Hey Lamp. I can't think of a present for my mother.", 'What should we eat tonight? Something.', "Hey Lamp. It's so loud outside. Like.", "I'm bored.", 'Hey Lamp. The coffee is cold again. Yeah.']
OPEN=['Hey Lamp. Set a timer for', 'I need a train to', 'Hey Lamp. Remind me to', "What's the name of that, the", 'My number is zero one seven two', 'Hey Lamp. Can you tell me if the', 'Hey Lamp. Play the song that goes', 'If I leave at six and', 'Hey Lamp. I was thinking that maybe', 'Hey Lamp. Write down milk, eggs and']
BEFORE='Said before, oldest first:\n- 40 s ago, somebody said: "Hey Lamp. How do I say thank you in Japanese?"\n- 33 s ago, you said: "Arigatou! That is the everyday one."\n'
def ask(words,quiet):
    t='In view: nobody.\n'+BEFORE+'Just now, somebody said: "'+words+f'"\nThen silence, {quiet:.1f} s by now.\nBy the sound alone you are 100 of 100 sure that a person spoke just now.'
    b={"model":A.model,"temperature":0,"max_tokens":8,"reasoning_effort":"none","chat_template_kwargs":{"enable_thinking":False},"messages":[{"role":"system","content":NEW},{"role":"user","content":t}]}
    r=urllib.request.Request(A.url,json.dumps(b).encode(),{"Content-Type":"application/json","Authorization":"Bearer "+KEY})
    return re.sub('[^a-z]','',json.load(urllib.request.urlopen(r,timeout=20))['choices'][0]['message']['content'].lower().split()[0])
T=collections.defaultdict(collections.Counter)
if A.noise:
    for row in json.load(open(A.noise)):
        for q in (0.5,1.9,4.2):
            for since,quiet in (('since the noise',q),('since their last word',q+row['after'])): T[(row['kind'],q,since)][ask(row['words'],quiet)]+=1
    for k,v in T.items(): print(*k,dict(v))
    sys.exit()
for kind,L in (('whole',WHOLE),('open',OPEN)):
    for w in L:
        for q in (0.5,1.9,4.2,7.5): T[(kind,q)][ask(w,q)]+=1
for k,v in T.items(): print(*k,dict(v))
