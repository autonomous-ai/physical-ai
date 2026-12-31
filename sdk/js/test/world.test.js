// world: the moment by parts, with "unknown" for what the robot can't tell; the cases are the Python library's too.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

import * as pai from "../src/index.js";
import { told, world } from "../src/world.js";
import { CATALOG } from "../src/catalog.js";
import { startSim } from "./sim.js";

const CASES = JSON.parse(await readFile(new URL("../../python/tests/world_cases.json", import.meta.url), "utf8"));
const QUIET = { people_in_view: 0, someone_talking: false, privacy: "open" };

for (const { name, state, now } of CASES) {
  test(`now: ${name}`, () => {
    const got = told(state);
    assert.deepEqual(Object.fromEntries(Object.keys(now).map((field) => [field, got[field]])), now);
  });
}

test("the fields are those of the reference", () => {
  const fields = CATALOG.topics["world/state"].fields.map((field) => field.name);
  assert.deepEqual(Object.keys(told(null)).slice(0, fields.length), fields);
});

// A connection's own ends that world uses, with the topics' words in hand.
function robot(kept = {}, { without = [], came = {} } = {}) {
  const inboxes = new Map(), at = new Map(Object.entries(came)), since = performance.now();
  const over = new Error("over");
  return {
    closed: false, _closed: null, _closedHere: over,
    _channelOf: new Map(Object.keys(kept).map((topic) => [topic, 1])),
    _lastAt(topic) { return at.get(topic) ?? null; },
    _listenedSince(topic) { return inboxes.has(topic) && !without.includes(topic) ? since : null; },
    _checkOpen() { if (this.closed) throw over; },
    async latest(topic) { return kept[topic]; },
    _attach(topic) {
      const items = [];
      let wake = null, ended = false;
      inboxes.set(topic, { say: (value) => { items.push(value); wake?.(); }, end: () => { ended = true; wake?.(); } });
      return { async take() {
        while (!items.length) { if (ended) throw over; await new Promise((resolve) => { wake = resolve; }); }
        return items.shift();
      } };
    },
    say(topic, value, ago = 0) { at.set(topic, performance.now() - ago); inboxes.get(topic).say(value); },
    close() { this.closed = true; this._closed = over; for (const each of inboxes.values()) each.end(); },
  };
}

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

test("a robot that falls silent is unknown, and never an empty room", async () => {
  const one = robot(), its = world(() => one);
  const first = its.now();
  one.say("world/state", QUIET);
  assert.equal((await first).people_in_view, 0);
  const heard = [];
  for await (const now of its.listen({ seconds: 4 })) heard.push(now.people_in_view);
  assert.deepEqual(heard, [0, pai.UNKNOWN]);
  assert.deepEqual(new Set(Object.values(await its.now())), new Set([pai.UNKNOWN]));
});

test("listen ends with the connection closed here", async () => {
  const one = robot(), its = world(() => one);
  setTimeout(() => one.close(), 50);
  for await (const now of its.listen()) assert.fail(JSON.stringify(now));
  await assert.rejects(its.now());
});

test("no language chosen is null, and a topic that says nothing is unknown", async () => {
  const me = await world(() => robot({ "setup/language": { language: null }, "setup/zone": { zone: "Asia/Ho_Chi_Minh" } })).me();
  assert.deepEqual(me, { name: "unknown", character: "unknown", language: null, zone: "Asia/Ho_Chi_Minh", voice: "unknown", has: "unknown" });
});

test("can lists the apps with what they offer", async () => {
  const installed = { apps: [{ app: "tea", title: "Tea", summary: "Times tea." }, { app: "chess", title: "Chess" }] };
  const running = { apps: [{ app: "tea", tools: [{ name: "start" }] }] };
  assert.deepEqual((await world(() => robot({ "apps/installed": installed })).can()).apps.map((each) => each.tools), ["unknown", "unknown"]);
  assert.deepEqual(await world(() => robot({ "apps/installed": installed, "apps/tools": running })).can(), {
    apps: [{ app: "tea", title: "Tea", summary: "Times tea.", tools: [{ name: "start" }] }, { app: "chess", title: "Chess", summary: null, tools: [] }],
    skills: "unknown",
  });
});

test("an app's line lasts as long as it said", async () => {
  const one = robot(), its = world(() => one);
  assert.equal(await its.apps(), "unknown");
  one.say("apps/context", { app: "tea", name: "Tea timer", line: "2 minutes left", for_ms: 150 });
  one.say("apps/context", { app: "chess", name: "Chess", line: "Your move", for_ms: 60000 });
  await pause(20);
  const both = await its.apps();
  assert.deepEqual(Object.keys(both), ["tea", "chess"]);
  assert.ok(both.tea.for_ms > 0 && both.tea.for_ms <= 150);
  await pause(170);
  assert.deepEqual(Object.keys(await its.apps()), ["chess"]);
  one.say("apps/context", { app: "chess", name: "", line: "", for_ms: 0 });
  await pause(20);
  assert.equal(await its.apps(), "unknown");
});

test("a value the program got long ago is not fresh at the first use", async () => {
  const one = robot(), its = world(() => one);
  const first = its.now();
  one.say("world/state", QUIET, 3100);
  assert.deepEqual(new Set(Object.values(await first)), new Set([pai.UNKNOWN]));
});

test("a list of apps the robot stopped saying is unknown", async () => {
  const kept = { "apps/installed": { apps: [{ app: "tea" }] } };
  const can = (ago) => world(() => robot(kept, { came: { "apps/installed": performance.now() - ago } })).can();
  assert.equal((await can(1000)).apps[0].app, "tea");
  assert.equal((await can(30_100)).apps, "unknown");
});

test("a robot that tells no lines never says there are none", async (t) => {
  for (const [without, answer] of [[["apps/context"], "unknown"], [[], {}]]) {
    const one = robot({}, { without }), its = world(() => one);
    assert.equal(await its.apps(), "unknown");
    const real = performance.now.bind(performance);
    t.mock.method(performance, "now", () => real() + 601_000);
    assert.deepEqual(await its.apps(), answer);
    t.mock.restoreAll();
  }
});

test("what is within a field is the program's own", async () => {
  const one = robot(), its = world(() => one);
  const first = its.now();
  one.say("world/state", { ...QUIET, people: [{ facing: true }] });
  (await first).people.length = 0;
  assert.deepEqual((await its.now()).people, [{ facing: true }]);
});

test("on the simulated robot an old value of the program's own listener is unknown", async (t) => {
  const sim = await startSim();
  const conn = await pai.connect(sim.at);
  try {
    assert.equal(await conn.world.apps(), "unknown");
    const mine = conn.listen("world/state");
    await mine.next();
    assert.ok(performance.now() - conn._lastAt("world/state") < 1000);
    assert.notEqual(conn._listenedSince("world/state"), null);
    // The robot goes silent, and time passes.
    conn._bySubscription.clear();
    const real = performance.now.bind(performance);
    t.mock.method(performance, "now", () => real() + 5000);
    assert.equal((await conn.world.now()).people_in_view, "unknown");
  } finally {
    t.mock.restoreAll();
    conn.close();
    await sim.stop();
  }
});

test("on the simulated robot every part answers", async () => {
  const sim = await startSim();
  const conn = await pai.connect(sim.at);
  try {
    const all = await pai.world.get();
    assert.deepEqual(Object.keys(all), ["me", "can", "people", "today", "happened", "apps", "now"]);
    assert.deepEqual([all.people, all.today, all.happened], ["unknown", "unknown", "unknown"]);
    assert.ok("people_in_view" in all.now);
  } finally {
    conn.close();
    await sim.stop();
  }
});
