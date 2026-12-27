import assert from 'node:assert/strict';
import test from 'node:test';
import { BrainModel, IMPULSES_STALE_MS, TRACE_LONGEST, WORLD_STALE_MS, seconds } from '../../src/brain.ts';

// Shapes are the rows of os/docs/brain-v3-contract.md (0.1).
const world = {
  here: { someone: true, since_us: 4 },
  turn: { state: 'pausing', since_us: 7 },
  hold: [{ scope: 'voice', why: 'muted' }],
  self: {
    doing: ['look'], last: [{ ask: 'a1', cause: 'i1', act: 'say hello', outcome: 'did', why: null }, { ask: 'a2', act: 'nod', outcome: 'cut', why: 'person' }],
    mood: { awake: true, energy: 0.6, warmth: 0.8, felt: 'glad' }, needs: { company: 0.7, rest: 0.1, curiosity: 0.35 },
    health: 'ok', posture: { stand: 'standing', share: 100 }, waiting: [{ kind: 'reminder', since_us: 5 }],
  },
};
const impulses = { impulses: [{ id: 'i1', skill: 'hello', kind: 'own', words: true, plain: false, person: null, since_us: 1, until_us: 9, facts: { people: 1, near: true } }] };

function model() {
  const clock = { t: 10_000 };
  return { clock, brain: new BrainModel(() => clock.t) };
}

test('before anything is heard the view says so and is empty', () => {
  const { brain } = model();
  const view = brain.view();
  assert.equal(view.world.heard, false);
  assert.deepEqual([view.held, view.trace], [[], []]);
});

test('the world view shows the lamp itself, who is here, their line, its holds and its last acts', () => {
  const { brain } = model();
  brain.hear('world/state', world);
  const { world: shown } = brain.view();
  assert.deepEqual([shown.here, shown.turn, shown.open], [true, 'pausing', undefined]);
  assert.deepEqual(shown.holds, ['voice: muted']);
  assert.equal(shown.self?.posture, 'standing');
  assert.deepEqual(shown.self?.doing, ['look']);
  assert.deepEqual(shown.self?.waiting, ['reminder']);
  assert.deepEqual(shown.self?.needs, [['company', '70%'], ['rest', '10%'], ['curiosity', '35%']]);
  assert.deepEqual(shown.self?.last.map(act => act.outcome), ['did', 'cut']);
});

test('a lamp before contract 0.35 still shows its opening', () => {
  const { brain } = model();
  brain.hear('world/state', { open: 'settled' });
  const shown = brain.view().world;
  assert.deepEqual([shown.open, shown.here, shown.turn, shown.grown], ['settled', undefined, undefined, true]);
});

test('what a feeling was never reaches the panel, whatever a build sends', () => {
  const { brain } = model();
  brain.hear('world/state', world);
  assert.ok(!JSON.stringify(brain.view()).includes('glad'));
});

test('a world view that goes quiet is shown as quiet, not as current', () => {
  const { brain, clock } = model();
  brain.hear('world/state', world);
  assert.equal(brain.view().world.stale, false);
  clock.t += WORLD_STALE_MS + 1;
  assert.equal(brain.view().world.stale, true);
});

test('an impulse is held from when this page first heard it, and renewals do not restart it', () => {
  const { brain, clock } = model();
  brain.hear('skills/impulses', impulses);
  clock.t += 2000;
  brain.hear('skills/impulses', impulses);
  const [held] = brain.view().held;
  assert.equal(held.skill, 'hello');
  assert.equal(held.heldMs, 2000);
  assert.equal(held.facts, 'people 1, near true');
});

test('impulses nobody renews stay as the last word, marked not current, and one that left the list is gone at once', () => {
  const { brain, clock } = model();
  brain.hear('skills/impulses', impulses);
  assert.equal(brain.view().held[0].current, true);
  clock.t += IMPULSES_STALE_MS + 1;
  assert.equal(brain.view().held[0].current, false);
  brain.hear('skills/impulses', impulses);
  brain.hear('skills/impulses', { impulses: [] });
  assert.deepEqual(brain.view().held, []);
});

test('a decision names its skill, its verdict and its reason, and an outcome of its impulse is told under it', () => {
  const { brain } = model();
  brain.hear('skills/impulses', impulses);
  brain.hear('policy/decisions', { impulse: 'i1', verdict: 'go', why: 'settled_opening', to: 'skill', opening: 'settled', deadline_ms: 800 });
  brain.hear('act/progress', { id: 'a1', cause: 'i1', kind: 'speech', what: 'say hello', status: 'started', at_us: 6, took_ms: 300 });
  brain.hear('act/progress', { id: 'a1', cause: 'i1', kind: 'speech', what: 'say hello', status: 'done', at_us: 7, took_ms: 1210 });
  const { trace } = brain.view();
  assert.equal(trace.length, 1);
  assert.equal(trace[0].verdict, 'go');
  assert.equal(trace[0].label, 'hello → skill · opening settled');
  assert.equal(trace[0].why, 'settled_opening');
  assert.deepEqual(trace[0].followed, ['voice say hello · 1210 ms did']);
});

const turn = { id: 's1-0', cause: 's1', from: 'thought', kind: 'body', turn: 'given', at_us: 5 };
const verdict = { about: 'impulse', choice: 'go', probability: 1, answers: {}, by: 'rule', took_ms: 0, shadow: false,
  impulse: 's1-0', verdict: 'go', why: 'given', to: 'skill', opening: 'settled', deadline_ms: 20_000 };
const nodded = { id: 's1-0', cause: 's1', kind: 'move', what: 'nod', status: 'done', at_us: 9, took_ms: 700 };

test('an asked act is one entry named by its kind and who asked, whichever of its two topics comes first', () => {
  for (const order of [['act/turns', 'policy/decisions'], ['policy/decisions', 'act/turns']]) {
    const { brain } = model();
    for (const topic of order) brain.hear(topic, topic === 'act/turns' ? turn : verdict);
    brain.hear('act/progress', nodded);
    const { trace } = brain.view();
    assert.equal(trace.length, 1, order[0] + ' first');
    assert.deepEqual([trace[0].label, trace[0].verdict, trace[0].why], ['body, asked by thought → skill · opening settled', 'go', 'given']);
    assert.deepEqual(trace[0].followed, ['body nod · 700 ms did'], 'joined by its ask, as its cause names the step');
  }
});

test('act/turns alone tells every turn, so the panel works once policy/decisions is gone', () => {
  const { brain } = model();
  brain.hear('act/turns', { ...turn, turn: 'follows' });
  brain.hear('act/turns', turn);
  brain.hear('act/turns', { ...turn, id: 's2-0', kind: 'talk', turn: 'passed', why: 'busy' });
  brain.hear('act/progress', nodded);
  assert.deepEqual(brain.view().trace.map(e => [e.label, e.verdict, e.why, e.followed.length]), [
    ['talk, asked by thought', 'dropped', 'busy', 0],
    ['body, asked by thought', 'go', 'given', 1],
    ['body, asked by thought', 'wait', 'follows', 0],
  ]);
});

test('an outcome with no decision before it stands on its own, with who cut or outranked it', () => {
  const { brain } = model();
  brain.hear('act/progress', { id: 'a9', kind: 'move', what: 'nod', status: 'stopped', why: 'higher', by: 'person', at_us: 1, took_ms: 90 });
  brain.hear('act/progress', { id: 'a8', kind: 'light', what: 'glow', status: 'stopped', why: 'busy', began: false, at_us: 2, took_ms: 0 });
  const [dropped, entry] = brain.view().trace;
  assert.deepEqual([dropped.label, dropped.verdict], ['light glow · 0 ms', 'dropped'], 'let go before it began');
  assert.equal(entry.kind, 'outcome');
  assert.equal(entry.verdict, 'cut');
  assert.equal(entry.why, 'higher, by person');
});

test('the mind says what it did, or why it kept quiet', () => {
  const { brain } = model();
  brain.hear('mind/decision', { id: 'm1', cause: 'line', cause_id: 'l1', acts: [{ actor: 'body', verb: 'nod', setting: 'small' }], said: true, quiet: null });
  brain.hear('mind/decision', { id: 'm2', cause: 'moment', cause_id: 'i2', acts: [], said: false, quiet: 'person_busy' });
  const [quiet, said] = brain.view().trace;
  assert.deepEqual([quiet.verdict, quiet.why], ['quiet', 'person_busy']);
  assert.deepEqual([said.verdict, said.label], ['said', 'mind, for a line: body nod small']);
});

test('the trace is newest first and never longer than its limit', () => {
  const { brain } = model();
  for (let i = 0; i < TRACE_LONGEST + 5; i++) brain.hear('act/progress', { id: 'a' + i, kind: 'light', what: 'glow ' + i, status: 'done', at_us: i });
  const { trace } = brain.view();
  assert.equal(trace.length, TRACE_LONGEST);
  assert.equal(trace[0].label, 'light glow ' + (TRACE_LONGEST + 4));
});

test('messages that are not what the contract says are ignored, never thrown on', () => {
  const { brain } = model();
  for (const bad of [null, 'text', 3, [], {}, { impulses: 'x' }, { self: 5 }]) {
    for (const topic of ['world/state', 'skills/impulses', 'act/turns', 'policy/decisions', 'mind/decision', 'act/progress']) brain.hear(topic, bad);
  }
  const view = brain.view();
  assert.deepEqual([view.held, view.trace], [[], []]);
});

test('ages read in seconds and minutes', () => {
  assert.deepEqual([seconds(400), seconds(4200), seconds(125_000)], ['<1 s', '4 s', '2 min']);
});

test('today\'s shape of policy/decisions is accepted beside the contract\'s', () => {
  const { brain } = model();
  brain.hear('policy/decisions', { about: 'speak_up', choice: 'go', probability: 0.82, answers: {}, by: 'rules', took_ms: 4, shadow: true });
  brain.hear('policy/decisions', { about: 'x', choice: false, probability: 0.1 });
  const [no, yes] = brain.view().trace;
  assert.deepEqual([no.verdict, no.label, no.why], ['false', 'x', 'p 10%']);
  assert.deepEqual([yes.verdict, yes.label, yes.why], ['go', 'speak_up · shadow', 'p 82%, by rules']);
});

test('a world view of today, with neither the lamp itself nor who is here, is shown as not grown', () => {
  const { brain } = model();
  brain.hear('world/state', { people: 1, anyone_here: true });
  const shown = brain.view().world;
  assert.deepEqual([shown.heard, shown.grown, shown.self], [true, false, undefined]);
  brain.hear('world/state', world);
  assert.equal(brain.view().world.grown, true);
});

test('a lamp that never published impulses is told apart from one that holds none', () => {
  const { brain } = model();
  assert.equal(brain.view().impulsesHeard, false);
  brain.hear('skills/impulses', { impulses: [] });
  assert.equal(brain.view().impulsesHeard, true);
});

test('plain is a bool since contract 0.4 (a text from an older feed still counts as true)', () => {
  const { brain } = model();
  const row = (plain: unknown) => ({ impulses: [{ id: 'i1', skill: 'reminder', kind: 'owed', words: true, plain, person: null, since_us: 1, until_us: 9, facts: {} }] });
  brain.hear('skills/impulses', row(true));
  assert.equal(brain.view().held[0].plain, true);
  brain.hear('skills/impulses', row(false));
  assert.equal(brain.view().held[0].plain, false);
  brain.hear('skills/impulses', row('Your tea is ready.'));
  assert.equal(brain.view().held[0].plain, true);
});
