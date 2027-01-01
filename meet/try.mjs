// The published JavaScript package: its own calls, each once.
import * as pai from "@autonomous-ai/physical-ai";
const go = async (label, f) => { const t = Date.now(); try { const r = await f(); console.log("ok    ", label, ((Date.now() - t) / 1000).toFixed(1) + "s", (JSON.stringify(r) ?? String(r)).slice(0, 260)); } catch (e) { console.log("REFUSE", label, e?.name, String(e?.message).slice(0, 260)); } };
const robot = await pai.connect();
await go("topics", async () => robot.topics().length);
await go("services", async () => robot.services());
await go("latest light/state", () => robot.latest("light/state"));
await go("latest room/presence", () => robot.latest("room/presence"));
await go("say", () => pai.say("Hello from JavaScript."));
await go("gesture nod", () => pai.gesture("nod"));
await go("move", () => pai.move([[0, 0, 0, 0, 0], [6, 0, 10, 0, 0], [0, 0, 0, 0, 0]], { stepMs: 1000 }));
await go("light", async () => { const g = await pai.light("blue", 3); await new Promise(r => setTimeout(r, 1500)); const shown = g.shown; await g.release?.(); return { shown }; });
await go("think/fast", () => robot.call("think/fast", { prompt: "hi" }));
await go("skills/list", () => robot.call("skills/list", {}));
robot.close(); process.exit(0);
