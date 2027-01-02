// A robot by its .local name, looked up as a Mac does: its IPv4 address at once, and after 5 s when IPv6 is asked for too.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

import * as pai from "@autonomous-ai/physical-ai";
import { startSim } from "./sim.js";

const home = mkdtempSync(join(tmpdir(), "pai-js-"));
process.env.XDG_STATE_HOME = process.env.XDG_CONFIG_HOME = home;
process.env.PAI_HOME = home;
process.env.PAI_PYTHON ??= "python3";

const dns = createRequire(import.meta.url)("node:dns"); // what Node's own WebSocket looks names up with
const { lookup } = dns;
const { lookup: lookupSoon } = dns.promises;
let asked = [];
let answer = (_family, done) => done(new Error("not set"));
let sim;

before(async () => {
  dns.lookup = (host, options, done) => {
    if (!host.endsWith(".local")) return lookup(host, options, done);
    const family = Number(String(options.family ?? 0).replace("IPv", ""));
    asked.push(family);
    answer(family, (error, address) => {
      if (error) done(error);
      else if (options.all) done(null, [{ address, family: 4 }]);
      else done(null, address, 4);
    });
  };
  dns.promises.lookup = (host, options) => new Promise((resolve, reject) => {
    dns.lookup(host, options, (error, address, family) => (error ? reject(error) : resolve({ address, family })));
  });
  sim = await startSim();
});
after(async () => {
  dns.lookup = lookup;
  dns.promises.lookup = lookupSoon;
  await sim?.stop();
  rmSync(home, { recursive: true, force: true });
});

const byName = () => `lamp-1a2b.local:${sim.at.split(":").at(-1)}`;
const unknown = () => Object.assign(new Error("getaddrinfo ENOTFOUND"), { code: "ENOTFOUND" });

test("a robot's name doesn't wait for its IPv6 address", async () => {
  asked = [];
  answer = (family, done) => setTimeout(done, family === 4 ? 0 : 5000, null, "127.0.0.1");
  const began = performance.now();
  const robot = await pai.connect(byName()); // it ended in a Timeout: the lookup took all of its 5 s
  assert.ok(performance.now() - began < 3000);
  assert.equal(robot.url, `ws://${byName()}`);
  assert.deepEqual(asked, [4]);
  robot.close();
});

test("a robot with no IPv4 address is still reached by its name", async () => {
  asked = [];
  answer = (family, done) => (family === 4 ? done(unknown()) : done(null, "127.0.0.1")); // (the sim stands in for it)
  const robot = await pai.connect(byName());
  assert.equal(asked[0], 4);
  assert.ok(asked.length > 1);
  robot.close();
});

test("a name nobody has ends within the time given", async () => {
  answer = (_family, done) => setTimeout(done, 1000, unknown());
  const began = performance.now();
  await assert.rejects(pai.connect(byName(), { timeout: 0.3 }), pai.Timeout);
  assert.ok(performance.now() - began < 900);
});
