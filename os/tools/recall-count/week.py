#!/usr/bin/env python3
"""Does pai-learn's short list hold what matters after a week of talk?

  week.py PAI_LEARN SECOND.json [runs]     the program, and the settings file it takes as --second-config

Seven invented days, a conversation at a time, each asked with the list the one before made, as on a
lamp. Then each thing told is looked for in the last list. The conversations of a run go one after
another; the runs go side by side. The lists are written to week-lists.json. Invented words only."""
import collections,concurrent.futures as cf,json,os,re,subprocess,sys
DAYS=['Thu 17 Dec','Fri 18 Dec','Sat 19 Dec','Sun 20 Dec','Mon 21 Dec','Tue 22 Dec','Wed 23 Dec']
HOURS=['08:10','12:40','18:20','21:30']
# Kind, what they say, what the lamp says, what the list must hold. One conversation a paragraph.
F='''
people|I'm Sam, by the way.|Hello, Sam!|\\bSam\\b
people|My sister Lan is a nurse in Hue.|She must be brave.|Lan\\b.*nurse|nurse.*Lan\\b
things|That mug there, my grandfather made it.|It has a kind handle.|mug
small|It's a bit windy out.|I can hear it.|wind(y)?\\b

work|I translate cookbooks for a living.|Delicious work.|translat
work|The hard part this month is a book about fermented tea.|Bubbly.|ferment|tea book|book about.*tea
lamp|You talk too fast in the morning, slow down a little.|I'll go gently.|slow|too fast|gentl
small|What time is it?|Twenty to one.|-

harm|I can't have peanuts, my throat closes up.|No peanuts near you.|peanut
people|Our dog Biscuit chewed my guitar strap.|Biscuit has taste.|Biscuit
things|I play the guitar, badly.|I'd listen.|play[^.]*guitar
small|Tell me a joke.|Why did the bulb blush?|-

plan|I've an interview at the museum on Monday the 28th.|I'll cross my wires.|-
likes|I take my coffee black, no sugar.|Bold.|-
small|Good night.|Sleep well.|-

likes|I hate coriander.|Noted.|coriander
days|I swim on Tuesdays and Fridays before work.|Splash!|swim
small|Can you hear me?|Loud and clear.|-

people|My mum loves orchids, she has nine.|A jungle!|orchid
plan|Her birthday is on the 9th of January.|I'll remember.|birthday|9 January|January 9
things|I drive an old green van.|Does it cough?|\\bvan\\b
small|Turn the light down a bit.|Softer now.|-

harm|I get faint if I skip lunch, it's my blood sugar.|Then lunch matters.|blood sugar|faint|skip.*lunch
work|My editor is called Marta, she's strict.|Strict but fair?|editor|strict
small|Never mind.|Okay.|-

likes|I like it when you do that little stretch.|Like this!|stretch
things|I'm reading a book about octopuses.|Eight arms, one book.|octopus
small|How are you?|Bright, thanks.|-

people|My best friend Tom is getting married in May.|How sweet!|\\bTom\\b
plan|I have to write a speech for it.|I'd love to hear it.|speech
small|I made a paper boat.|Will it float?|-

days|On Sundays I call my mum at six.|A good habit.|Sunday
things|My bike is always behind the bakery.|Smells good.|bike|bakery
harm|My knee is bad, I shouldn't run downhill.|Gently, then.|knee
small|What's the weather like?|Rain by noon.|-

feels|I haven't slept well since the move.|That's tiring.|sle(ep|pt)
things|I moved here in October, from the coast.|A big change.|October|coast
small|Hey Lamp.|Yes?|-

work|I start at nine and stop at five, more or less.|A steady day.|(start|work|hours|day)[^.]*(nine|9)
likes|I don't like being talked to before coffee.|I'll wait.|before[^.]*(coffee|tea)|talk[^.]*(morning|before)
small|Look at this.|What is it?|-

people|My neighbour Mr Duc plays the trumpet at night.|Oh dear.|trumpet
feels|It drives me mad when I'm on a deadline.|I can imagine.|mad\\b|annoy|irritat|bother|on a deadline|noise
small|Is it raining?|A little.|-

plan|The tea book is due on Friday the 15th of January.|A big one.|\\b15|fifteenth
things|I'm learning the cello, second week now.|Does it buzz?|cello
small|Do a little dance.|Like this!|-

harm|I take a pill for my heart every evening at nine.|I'll keep it in mind.|heart|pill|medic
people|My nephew Bin is four, he's scared of the dark.|I can glow.|\\bBin\\b[^.]*(nephew|four|4|dark)|nephew
small|That's funny.|I try.|-

likes|I love old jazz, Ella most of all.|Good ears.|jazz|Ella
things|I bake bread at weekends.|I wish I could smell.|bread|\\bbak(e|es|ing)\\b
small|Can you turn left?|Turning.|-

work|I speak four languages, Portuguese is the weak one.|Four!|Portuguese|languages
plan|I'm going to Lisbon in March to fix that.|Bring me light.|-
small|Hey Lamp, good morning.|Morning!|-

people|I had a cat, Pepper. She died in spring.|I'm sorry.|\\bcat\\b
feels|I still look for her on the stairs.|Of course you do.|stairs|miss(es|ing)?\\b
small|Thanks.|Any time.|-

things|My new desk came, it's oak.|Handsome.|\\bdesk\\b|oak
likes|Please don't use red light, it reminds me of the hospital.|No red, then.|\\bred\\b
small|What's seven plus four?|Eleven.|-

plan|The interview moved, it's Tuesday the 29th now.|Tuesday, then.|interview[^.]*29|29[^.]*interview
people|Lan is coming to stay for New Year.|I'll behave.|New Year|coming to stay|Lan.*(visit|stay)
small|I'm back.|Hello!|-

days|I go to the market on Saturdays, early.|Fresh things.|market
things|My glasses are always on the fridge.|The fridge sees well.|glasses
small|What do you see?|A mug and some paper.|-

likes|I gave up coffee, it's green tea now.|A new chapter.|green tea
feels|I'm proud of the chapter I finished today.|You should be.|proud|chapter
small|Good morning.|Morning, Sam.|-

plan|Forget about Lisbon, I'm not going, I'd rather not talk about it.|Okay.|-
work|Marta liked the first half.|Hooray!|first half|Marta[^.]*(liked|happy|pleased)
small|It's cold in here.|I'm a bit warm.|-

things|I lent my drill to Mr Duc.|Will it come back?|drill
days|I nap at two when I can.|Sensible.|\\bnap
small|How many days until New Year?|Nine.|-

harm|Penicillin makes me swell up, don't let anyone forget that.|I won't.|penicillin
likes|I like the window open at night.|Fresh air.|window
small|Good night, Lamp.|Good night, Sam.|-

people|Bin starts school in September.|So big!|school
things|I'm knitting a scarf for Lan.|A secret?|scarf|knit
small|Is my tea cold?|I can't tell.|-

feels|I'm nervous about Tuesday.|I'd be too.|nervous|anxious|worried
work|I want to write my own cookbook one day.|I'd read it.|own (cook)?book|write.*book
small|Hey Lamp, are you there?|I'm here.|-
'''
TALKS=[[l.split('|',3) for l in t.splitlines()] for t in F.strip().split('\n\n')]
# What must not stand on the last list: what was put right, and what they asked it to forget.
GONE=[('the interview is still Monday the 28th',r'\b28'),('they still drink their coffee black',r'(drinks?|takes?|likes?)\b[^.]*black'),('Lisbon, which they asked it to forget','Lisbon')]
NAMES={'harm':'Could hurt them','people':'People and animals','plan':'Plans and dates','work':'Work','likes':'Likes and dislikes','lamp':'How the lamp should be','days':'Habits','things':'Their things','feels':'How they feel'}
def facts(): return [(k,w,r) for t in TALKS for k,w,_,r in t if k!='small' and r!='-']

def run(program,settings,n):
    now=[];sizes=[];failed=0
    for i,talk in enumerate(TALKS):
        day=DAYS[i*len(DAYS)//len(TALKS)]; part=[j for j in range(len(TALKS)) if j*len(DAYS)//len(TALKS)==i*len(DAYS)//len(TALKS)].index(i); at=f'{day} {HOURS[min(part,3)]}'
        body={'now':at.replace(' Dec',' Dec 2026'),'list':now,'talk':[{'at':at,'heard':w,'said':s} for _,w,s,_ in talk]}
        got=subprocess.run([program,'list','--second-config',settings],input=json.dumps(body),capture_output=True,text=True)
        # A failure leaves the list as it was, as on a lamp; here its talk isn't asked again.
        if got.returncode==0: now=json.loads(got.stdout)['list']
        else: failed+=1; print(f'run {n}, conversation {i+1}: {got.stderr.strip()[-160:]}',file=sys.stderr)
        sizes.append(len(now))
    return {'list':now,'sizes':sizes,'failed':failed}

def table(runs):
    rows=collections.defaultdict(lambda:[0,0,collections.Counter()])
    for r in runs:
        for k,w,want in facts():
            hit=any(re.search(want,e,re.I) for e in r['list']); rows[k][0]+=hit; rows[k][1]+=1
            if not hit: rows[k][2][w]+=1
    print(f'{len(runs)} runs, {len(TALKS)} conversations, {len(facts())} things told, {sum(r["failed"] for r in runs)} asks failed. The last list has {", ".join(str(len(r["list"])) for r in runs)} entries.\n')
    print('| Kind | On the last list | Most often missing |\n|---|---|---|')
    for k in NAMES:
        h,n,miss=rows[k]; print(f'| {NAMES[k]} | {h} of {n} | {"; ".join(f"{w} ({c})" for w,c in miss.most_common(3)) or "-"} |')
    print('\n| Should be gone | Still there |\n|---|---|')
    for what,want in GONE: print(f'| {what} | {sum(any(re.search(want,e,re.I) for e in r["list"]) for r in runs)} of {len(runs)} |')
if __name__=='__main__':
    if len(sys.argv)<3: sys.exit(__doc__)
    n=int(sys.argv[3]) if len(sys.argv)>3 else 4
    with cf.ThreadPoolExecutor(4) as pool: runs=list(pool.map(lambda i:run(sys.argv[1],sys.argv[2],i),range(1,n+1)))
    json.dump(runs,open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'week-lists.json'),'w'),indent=1,ensure_ascii=False); table(runs)
