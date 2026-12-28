"""Tonight's list: a lamp put to sleep before each case, then called. 150 cases, six voices, 25 each, Moira, Karen and Daniel first: 12 in one breath, 8 with half a second behind the name, 5 with a second and a half.
Questions that change nothing on the lamp and move nothing. Form as the other plans: say = [[pause before it in s, words]...]. plan150.py > asleep150.json"""
import json
Q=["How many legs does a spider have?","What is the capital of Norway?","How many minutes are in two hours?","What color do you get from blue and yellow?","What is seven times eight?","Which planet is the biggest?","How many days does April have?","What do bees make?","What is the opposite of heavy?","How do you spell rhythm?","Which ocean is the largest?","How many strings does a violin have?","What is ice made of?","Who wrote Hamlet?","How many sides does a hexagon have?","What is the capital of Peru?","What do pandas eat?","How many grams are in a kilo?","Which month comes after June?","What is half of ninety?","What is the capital of Kenya?","How many hearts does an octopus have?","What is the longest river in Africa?","What is a baby kangaroo called?","How many hours are in three days?"]
KIND=[('one breath',None)]*12+[('half a second',.5)]*8+[('a second and a half',1.5)]*5; out=[]
for half in(('Moira','Karen','Daniel'),('Samantha','Tessa','Rishi')):
    for i in range(25):
        for j,v in enumerate(half):
            k,p=KIND[(i*7+j*3)%25]; q=Q[(i+8*j)%25]
            out.append(dict(id=f'asleep-{v.lower()}-{i+1:02}',row='It wakes when it is called',kind='asleep, '+k,say=[[.6,'Hey Lamp, '+q[0].lower()+q[1:] if q[:4] in('How ','What','Whic') else 'Hey Lamp, '+q]] if p is None else [[.6,'Hey Lamp.'],[p,q]],want='it wakes; asked after a pause, the question is answered',max=20,begin=8,quiet=2.2,voice=v,asleep=True))
print(json.dumps(out,indent=0))
