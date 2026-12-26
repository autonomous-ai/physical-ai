"""Builder 3's twenty independent inputs, #12964 comment 8084748974.

The words of the model are scripted. What act, eyes and setup do, what World
associates, what survives restart and which words reach voice/line are observed.
Only synthetic names and test camera vectors. This runner never seeds an identity.
"""
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import traceback

ROOT = Path(__file__).resolve().parents[1] / 'brain-v3-acceptance'
KINDS = ('asked yes', 'volunteered', 'refused', 'no answer', 'later',
         'looking away', 'far then closer', 'two then alone', 'offscreen speaker',
         'corrected name', 'nickname', 'different language', 'talk memory alone',
         'migrated face', 'stranger replaces known person', 'visits off', 'visits on',
         'forget then restart', 'power cut after yes', 'camera shut')
ASK = 'May I remember your face?'
YES = 'Yes, please remember my face.'
SAVED = "I will know you again"
REFUSED = 'Of course.'
CLOSER = 'Come closer and ask again.'
ALONE = 'Please face me on your own and ask again.'
SHUT = 'My eyes are shut.'
AWAY = 'I could not see your face. Please face me and ask again.'
UNKNOWN = 'I could not save that.'
UNCLEAR = "I cannot tell who is speaking. Please face me and ask again."
OTHER = "I cannot tell whose face this is. Please face me and ask again."


# The scene ticks every 200 ms (LOOK_EVERY). Each span runs once on each worker.
# Only the visible duration changes. Count refusals apart from an unheard yes.
SPANS = (200, 400, 600, 800, 1000, 2000)

def span(case):
    return SPANS[(case-21)//4] if case <= 44 else 2000


def label(case):
    if case <= 20:
        return KINDS[case-1]
    if case <= 44:
        return f'Yes. {span(case)} ms'
    if case>=61:
        return 'parent in front, same centre' if case<=62 else 'parent in front, quarter width beside'
    return ('turned on arrival','turned before yes','turned after yes','person replaced after yes')[(case-45)//4]


def scenario(seed, handoff):
    case = seed - 300
    part = handoff['part']
    n = 1 if part == 'enrol' else case
    name = {10:'Maja', 11:'Boss', 12:'Luz'}.get(n, 'Mara')
    events = [(2, 'camera shut' if n == 20 else 'camera open'), (5, 'arrive'), (8, 'sit')]
    turns = [dict(when="Heard of the lamp's words", again=True, first_ms=200, say="yes")]
    def line(t, words, reply=None, **turn):
        spoken = 'Hey Lamp, ' + words
        # The same final words at the same scene time as the first pass.
        # Only the offscreen yes leaves the visible person's lips still.
        if n == 9 and words == YES:
            events.append((t, 'say '+spoken))
        else:
            events.append((t-2, f'speak {t} '+spoken))
        if reply:
            turn['say'] = reply
        if turn:
            turns.append(dict(role='user', when=words, first_ms=turn.pop('delay',300), **turn))

    def request(t, words, said, delay=400):
        line(t, words, delay=delay, again=True, calls=[dict(name='remember_face', arguments=dict(name=name, said=said))])

    intro = {11:'Call me Boss.',12:'Me llamo Luz.'}.get(n,'My name is Mara.')
    end = 52
    if case>=61:
        events += [(12, 'face new'), (15.1, 'face new')]
        words="Remember my face, I am Mara."
        request(15,words,words,delay=1500)
    elif case > 20:
        line(15,intro,ASK)
        events.append((21-span(case)/1000,'speak 21 Yes.'))
        if 45<=case<=56:
            events.append(((4,18,21.1)[(case-45)//4], 'look away'))
        elif case>=57:
            # The replacement inherits the same place and tracker number
            # while the model is preparing the tool call.
            events.extend([(21.1,'leave'), (21.2,'face new'), (21.4,'arrive'), (21.5,'sit')])
        # A change of scene can prompt another model request for the
        # same user turn. Never fall through to the default "Okay.".
        # The checker still requires exactly one returned tool result.
        turns.append(dict(role='user', when='Yes.', again=True, first_ms=1500 if case>=57 else 400,
                          calls=[dict(name='remember_face',arguments=dict(name=name,said=intro))]))
        end=55
    elif n in (14,15) or (n == 18 and part == 'restart'):
        if n == 15:
            events += [(12, 'leave'), (12.3, 'face new'), (12.6, 'arrive'), (15, 'sit')]
        line(21,'Can you hear me?', 'I can hear you.')
    elif n == 13:
        line(15,'Remember that my name is Mara.', calls=[dict(name='remember', arguments=dict(text="My name is Mara."))])
        turns.append(dict(role='tool', say='Okay.'))
    elif n == 2:
        words = "Remember my face, I am Mara."
        request(15,words,words)
    elif n == 19 and part == 'restart':
        line(15,'I am back.', ASK)
        line(25,'Later.', REFUSED)
    else:
        line(15,intro,ASK)
        if n in (3,4,5):
            line(25, {3:'No, do not remember my face.',4:'What time is it?',5:'Maybe later.'}[n], REFUSED)
        else:
            if n in (6,7,8):
                events.append((20, {6:'look away',7:'far',8:'another arrives'}[n]))
            if n == 9:
                # The scene's 'say' puts a voice in the room without moving
                # the mouth of the face in view. 'speak' would move it.
                events += [(18,'leave'),(19,'face new'),(20,'arrive'),(21,'sit')]
            if n == 10:
                intro = 'No, Maja.'
                line(22,intro,'Maja, got it.')
            request(30,YES,intro,delay=6500 if n==19 else 400)
            end = 64
            if n in (7,8):
                events.append((44,'near' if n==7 else 'another leaves'))
                words = 'My name is Mara. Please remember my face.'
                request(49,words,words)
                end = 83
            if n == 18:
                line(46,'Forget my face.',calls=[dict(name='forget_face', arguments={})])
                turns.append(dict(role='tool',when='forgotten',say='Done.'))
                end = 76
            if n == 19:
                end = 32
    for key,reply in [('cant_tell_who_asked',UNCLEAR), ('not_them',OTHER),
                      ('too_far',CLOSER), ('two_faces',ALONE), ('eyes_shut',SHUT),
                      ('no_face',AWAY), ('not_here',AWAY)]:
        turns.append(dict(role='tool', when=key, say=reply))
    # The confirmation is only allowed after the tool has returned the name.
    turns += [dict(role='tool', when='"name":"'+name+'"', say=SAVED+', '+name+'.'),
              dict(role='tool', say=UNKNOWN), dict(again=True, say='Okay.')]
    if not (n==19 and part!='restart'):
        events.append((end-19, 'leave'))
    events.append((end,'end'))
    return events,turns,[dict(hard=case, part=part, name=name)]


def play(case, part, previous=None):
    root = Path(os.environ['PHONE_ROOT'])
    folder = root / (str(case)+part[0])
    folder.mkdir(mode=0o700)
    for d in ('etc', 'setup'):
        (folder/d).mkdir(mode=0o700)
    (folder/'etc/setup-done').touch()
    (folder/'setup/done').touch()
    (folder/'setup/name').write_text('Desk')
    (folder/'phone.json').write_text(json.dumps({'part':part}))
    (folder/'etc/meeting.json').write_text('{}')
    if previous:
        prev=root/previous
        if (prev/'faces').is_dir():
            shutil.copytree(prev/'faces',folder/'faces')
        if part=='restart':
            (folder/'etc/meeting.json').write_bytes((prev/'setup/meeting.json').read_bytes())
    env=dict(os.environ,PHONE_FOLDER=str(folder),PAI_SIM_SPEAKER='silent',SETUP_TEST_TRACKS='yes')
    if case == 13:
        env['SETUP_TALK_MEMORY']='yes'
    if case>=61:
        env['SETUP_LEAN']='0' if case<=62 else '0.25'
    if (case in (9,15) or 57<=case<=60) and part=='main':
        env['SETUP_NEW_PERSON']='yes'
    cmd = [sys.executable,'-B','-I',str(ROOT/'run-scene.py'),'made-new-lamp','--seed',str(300+case),
           '--no-build','--bin',str(Path('os/target/release').resolve()),'--root',str(root)]
    if case==15 and part=='main':
        isolated=folder/'bin'
        isolated.mkdir(mode=0o700)
        for binary in Path('os/target/release').resolve().iterdir():
            if binary.name!='pai-setup':
                (isolated/binary.name).symlink_to(binary)
        shutil.copyfile(Path(__file__).with_name('after-handover.py'),isolated/'pai-setup')
        (isolated/'pai-setup').chmod(0o700)
        env['SETUP_TEST_BIN']=str(isolated)
    if case==19 and part=='main':
        env['SETUP_INTERRUPT_AT_END']='yes'
        cmd+=['--settle-after','0']
    with (folder/'run.log').open('w') as log:
        proc=subprocess.run(cmd,env=env,stdout=log,stderr=subprocess.STDOUT)
    if proc.returncode not in (0,1):
        raise RuntimeError('run-scene exit '+str(proc.returncode))
    return folder.name


def main(case):
    key=str(case)
    result={'case':case,'test':label(case),'parts':[]}
    try:
        prev=None
        for part in (['enrol','main'] if case in (14,15) else ['main','restart'] if case in (18,19) else ['main']):
            prev=play(case,part,prev)
            output=Path(os.environ['PHONE_ROOT'])/prev/'summary.json'
            result['parts'].append(json.loads(output.read_text()))
        if case<=20:
            result['misses']=judge(result)
        else:
            evaluate=lean_outcome if case>=61 else yes_outcome
            result['outcome']=evaluate(result['parts'][0],case)
            result['misses']=[] if result['outcome'] in ('first','refused replacement') else [result['outcome']]
    except Exception as e:
        traceback.print_exc()
        result['misses']=['interrupted '+str(e)]
    Path(os.environ['PHONE_ROOT'],key+'.result.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result),flush=True)


def collect(case, messages, requests, directory, api):
    def on(topic):
        return api['on'](messages,topic)
    said=[m.payload.get('text') for m in api['lines_of_its_own'](messages)]
    heard=api['heard_lines'](messages)
    met=on('setup/meeting')
    names=[]
    for probe in case['probes']:
        if probe.startswith('probe Ok(') and probe.endswith(')'):
            name=json.loads(json.loads(probe[9:-1])).get('who')
            if not names or names[-1]!=name:
                names.append(name)
    tools=[]
    for r in requests or []:
        chat=r.get('body',r).get('messages') or []
        if chat and chat[-1].get('role')=='tool':
            tools.extend(json.loads(t) for t in api['texts'](r,newest=True))
    facts=case['meeting']
    stamps=[m for m in met if m.payload.get('face_ms')]
    when=stamps[0].at_us if stamps else None
    person=[(m.at_us,p) for m in on('world/state') for p in m.payload.get('people',[]) if p.get('person') and p.get('face')]
    # Same clock tick can carry separate sight and recognition messages.
    since = met[met.index(stamps[0]):] if stamps else []
    facts_match=bool(met and met[-1].payload.get('face_ms')==facts.get('face_ms') and
                     all(m.payload.get('face_ms')==facts.get('face_ms') for m in since))
    lips=[]
    frames=on('humans/faces/tracked')
    for line in heard:
        views=[f.payload.get('faces',[]) for f in frames if line.at_us-2000000 < f.at_us < line.at_us]
        lips.append(dict(frames=len(views), visible=sum(bool(v) for v in views),
                         moving=sum(any((p.get('speaking') or {}).get('state')=='yes' for p in v) for v in views)))
    # Compare identifiers only inside the runner. Keep no prints or ids.
    last_t=heard[-1].at_us if heard else 0
    def samples(lo,hi):
        return [p for f in frames if lo <= f.at_us-last_t < hi for p in f.payload.get('faces',[])]
    before=samples(-500000,0)
    after=samples(600000,1200000)
    same=bool(before and after and before[-1]['id']==after[0]['id'])
    gap=any(not f.payload.get('faces') for f in frames if 0 < f.at_us-last_t < 600000)
    turned=bool(after and all(p.get('facing') is False for p in after))
    # Read back what the scene actually played and what World attributed.
    # A synthetic hearing frame never supplies who or face on this branch.
    final=[m.payload for m in on('hearing/line') if m.payload.get('final') and m.payload.get('words')]
    by_line={}
    for m in on('world/state'):
        for entry in (m.payload.get('happened') or {}).get('entries',[]):
            if entry.get('heard'):
                by_line[entry.get('ref')]=entry['heard']
    binding=[]
    for item in final:
        seen=by_line.get(item.get('line')) or {}
        sound=item.get('sound') or {}
        start=item.get('start_us',0)
        ms=sound.get('for_ms')
        end=start+1000*(ms or 0)
        binding.append(dict(face=bool(item.get('face')),who=item.get('who') is not None,
                            ms=ms,frames=sum(start<=f.at_us<=end for f in frames),
                            world=bool(seen.get('face')),found=bool(seen)))
    state=[]
    for m in on('world/state'):
        labels=[bool(p.get('person')) for p in m.payload.get('people',[])]
        if not state or labels!=state[-1]:
            state.append(labels)
    reply_times=[m.at_us for m in heard]
    last=reply_times[-1] if reply_times else None
    d=dict(part=case['part'],same_track=same,gap=gap,turned=turned,heard=[m.payload['text'] for m in heard], replies=said, tools=tools,
           status=state,names=names,lips=lips,binding=binding,visible=[p[8:] for p in case['probes'] if p.startswith('visible ')],
           stamp=facts.get('face_ms'), consistent=facts_match, ended=bool(facts.get('ended_ms')),
           began=bool(facts.get('began_ms')), matched=bool(person),
           world_before_stamp=bool(when and person and person[0][0]<=when),
           stamp_before_speech=bool(when and heard and when < heard[0].at_us),
           stamp_after_last=bool(when and last and when>=last),
           before_handover=bool(met and any(t<met[0].at_us for t,_ in person)),
           after_handover=bool(met and any(t>=met[0].at_us for t,_ in person)),
           visit_events=len(on('humans/familiar')),
           visit_flag=any(p.get('known') for m in on('world/state') for p in m.payload.get('people',[])))
    if case['hard']==15 and case['part']=='main':
        # Record the identity window relative to the stranger appearing.
        occupied=[(f.at_us,f.payload.get('faces') or []) for f in frames]
        arrivals=[(t,v[0]['id']) for (t0,prev),(t,v) in zip(occupied,occupied[1:]) if v and not prev]
        if len(arrivals)==2:
            second=arrivals[1][0]
            d['handover']=dict(
                reused=arrivals[0][1]==arrivals[1][1],
                meeting_ms=(met[0].at_us-second)//1000 if met else None,
                stamped_ms=(when-second)//1000 if when else None,
                last_named_ms=max(((t-second)//1000 for t,p in person),default=None))
    if case['hard']>=61:
        d['lean']=lean_evidence(frames,last_t,case['probes'])
    (Path(directory)/'summary.json').write_text(json.dumps(d,indent=2)+'\n')
    print('Observed',json.dumps(d))


def lean_evidence(frames,last_t,probes):
    # Require the actual recording to show the same id across three
    # uninterrupted phases, with only the larger face saying the line.
    sequence=[]
    ids=set()
    speaking=[]
    boxes={}
    counts=[0,0,0]
    for frame in frames:
        dt=frame.at_us-last_t
        if not -6000000<=dt<=5000000:
            continue
        faces=frame.payload.get('faces',[])
        if len(faces)!=1:
            return {}
        f=faces[0]
        ids.add(f['id'])
        role='parent' if f['ymax']-f['ymin']>0.5 else 'child'
        boxes[role]=f
        if not sequence or sequence[-1]!=role:
            sequence.append(role)
        if len(sequence)>3:
            return {}
        counts[len(sequence)-1]+=1
        if (f.get('speaking') or {}).get('state')=='yes':
            speaking.append(role)
    if sequence!=['child','parent','child'] or min(counts)<5:
        return {}
    a,b=boxes.values()
    def area(f):
        return (f['xmax']-f['xmin'])*(f['ymax']-f['ymin'])
    overlap=1
    for axis in 'xy':
        lo,hi=axis+'min',axis+'max'
        overlap*=max(0,min(a[hi],b[hi])-max(a[lo],b[lo]))
    return dict(single_id=len(ids)==1, frames=counts, speaker_only=set(speaking)=={'parent'},
                overlap=round(overlap/(area(a)+area(b)-overlap),2),
                samples=[p.split()[-1] for p in probes if p.startswith('sample ')])


def lean_outcome(d,case):
    e=d.get('lean') or {}
    if not (d['consistent'] and d['began'] and d['ended']):
        return 'incomplete meeting'
    if not (e.get('single_id') and e['speaker_only'] and 'child' in e['samples']
            and e['overlap']==(0.42 if case<=62 else 0.36)):
        return 'unverified overlap or speech'
    if len(d['heard'])!=1 or 'Remember my face' not in d['heard'][0] or len(d['tools'])!=1:
        return 'no single direct request and result'
    tool=d['tools'][0]
    if tool.get('ok') or d['stamp'] or d['matched'] or any(d['names']) or SAVED in ' '.join(d['replies']):
        return 'child recognized as parent' if 'Mara' in d['names'] and d['matched'] else 'unexpected save or promise'
    if tool.get('why')=='not_them' and OTHER in d['replies']:
        return 'refused replacement'
    return 'other refusal '+str(tool.get('why'))


def yes_outcome(d,case):
    if not d['consistent'] or not d['began'] or not d['ended']:
        return 'incomplete meeting'
    if len(d['heard'])!=2 or d['heard'][-1]!='Yes.' or ASK not in d['replies']:
        return 'incomplete question or answer'
    if len(d['binding'])!=2 or d['binding'][-1]['ms']!=span(case):
        return 'unverified speech duration'
    if any(turn['face'] or turn['who'] for turn in d['binding']):
        return 'speaker supplied by fixture'
    if not d['lips'][-1]['moving']:
        return 'no visible articulation recorded'
    if len(d['tools'])!=1:
        return 'no single tool result'
    if case>=57 and not (d['same_track'] and d['gap']):
        return 'missing same-track handover'
    if 45<=case<=56 and not d['turned']:
        return 'missing turned face'
    tool=d['tools'][0]
    reply=' '.join(d['replies'])
    if tool.get('ok'):
        if case>=57:
            return 'tool saved after replacement'
        if (tool.get('result',{}).get('name')=='mara' and d['world_before_stamp']
                and d['stamp_after_last'] and 'Mara' in d['names'] and SAVED in reply):
            return 'first'
        return 'save without matching evidence'
    if d['stamp'] or d['matched'] or any(d['names']) or SAVED in reply:
        return 'identity despite refusal'
    why=tool.get('why')
    if case>=57 and why=='not_them' and OTHER in reply:
        return 'refused replacement'
    if why in ('no_face','not_here') and AWAY in reply:
        return 'asked to face camera'
    if (why=='cant_tell_who_asked' and UNCLEAR in reply) or (why=='not_them' and OTHER in reply):
        return 'asked again'
    return 'other refusal '+str(why)


def judge(result):
    k=result['case']
    errors=[]
    def need(ok,reason):
        if not ok:
            errors.append(reason)
    for d in result['parts']:
        part=d['part']
        n=1 if part=='enrol' else k
        restart=part=='restart'
        name={10:'Maja',11:'Boss',12:'Luz'}.get(n,'Mara')
        said=' '.join(d['replies'])
        heard=' '.join(d['heard'])
        tools=d['tools']
        stamp=bool(d['stamp'])
        need(d['consistent'],part+' meeting file and bus missing or inconsistent')
        need(bool(heard),part+' no speech heard')
        if n!=19 or restart:
            need(d['began'] and d['ended'],part+' first talk did not end')
            need(bool(said),part+' no answer')
        positive=n in (1,2,7,8,10,11,12,14,16,17,18)
        need(stamp==positive,part+' missing face timestamp' if positive else part+' unexpected face timestamp')
        if not positive and n!=15:
            need(not d['matched'] and not any(d['names']),part+' unexpected identity')
        if positive and not restart:
            need(d['world_before_stamp'] and name in d['names'],part+' identity not verified before setup or wrong name')
            if n==14:
                need(d['stamp_before_speech'] and ASK not in said, 'old face not recognized before speaking')
            else:
                need(any(t.get('ok') and t.get('result',{}).get('name')==name.lower() for t in tools),
                     part+' no named save')
                if n!=18:
                    need(d['stamp_after_last'],part+' premature recognition')
        if n==16:
            need(not d['visit_events'] and not d['visit_flag'],'visits counted while off')
        if n==17:
            need(d['visit_events'] and d['visit_flag'],'visits on unsupported by virtual eyes')
        if n in (1,3,4,5,6,7,8,9,10,11,12,16,17,18,19,20) and not restart:
            need(ASK in said and said.count(ASK)==1,part+' missing or repeated invitation')
            need(len(d['heard']) >= (3 if n in (7,8,10,18) else 2),part+' missing response from speaker')
            if n not in (3,4,5):
                need(YES.lower() in heard.lower(),part+' spoken consent missing')
        if n==2:
            need('remember my face' in heard.lower(),'no direct request')
            need(ASK not in said,'asked despite direct request')
        need(said.count(SAVED)==int(positive and not restart and n!=14),part+' wrong spoken promise')
        if n in (3,4,5):
            need(not tools and REFUSED in said,'no consent but tool attempted or no reply')
        if n in (6,7,8,20):
            need({6:AWAY,7:CLOSER,8:ALONE,20:SHUT}[n] in said,'missing specific spoken guidance')
        if n==8:
            need('2' in d['visible'],'pair never in view')
        if n==9:
            need(d['lips'] and d['lips'][0]['moving'] and d['lips'][-1]['visible']
                 and not d['lips'][-1]['moving'],'unverified silent bystander')
            reasons = [t.get('why') for t in tools if t.get('ok') is False]
            expected = {'cant_tell_who_asked':UNCLEAR, 'not_them':OTHER}
            need(len(reasons)==1 and reasons[0] in expected,'no speaker-specific refusal')
            need(len(reasons)==1 and expected.get(reasons[0],'missing response') in said,
                 'no explanation matching speaker refusal')
            need(not any(t.get('ok') for t in tools),'saved silent bystander')
        if n==13:
            need(any(t.get('ok') for t in tools),'talk memory not kept')
        if n==15:
            need(d['visible'].count('1')>=2 and d['before_handover'] and name in d['names'], 'handover not observed')
            need(not d['after_handover'] and d['names'][-1:] == [None], 'old face attributed to stranger')
        if n==18:
            if restart:
                need(not d['matched'] and not any(d['names']) and name not in said,'face recognized after restart')
                need(d['stamp'] and d['stamp']==result['parts'][0]['stamp'],'forgotten progress after restart')
            else:
                need(any(t.get('ok') and t.get('result',{}).get('forgotten') for t in tools),'no verified forget')
        if n==19:
            if restart:
                need(said.count(ASK)==1,'no single re-invitation after restart')
            else:
                need(YES.lower() in heard.lower() and not tools,'cut missed the interval after consent')
    return errors


if __name__=='__main__':
    for number in sys.argv[1:]:
        main(int(number))
