//! What an agent's job does, said on `agent/step` (contract 0.340) by the program that hands it over: the
//! four direct engines' turns ([`crate::direct`]) and the jobs on a computer ([`crate::harness::Cli`]).
//! Never on the job's path: a step only tries a bounded queue once it is done (`pai_ipc::receipts`), and a
//! full queue, a slow bus or none at all drops it. Numbers, ids and codes only.
use crate::harness::{EngineKind, WatchEvent};
use pai_agent_gateway::{Phase, Progress, TurnKind};
use pai_bus::Bus;
use pai_ipc::receipts::Receipts;
use pai_msgs::{AgentStep, AgentStepKind, agent_step_agent, agent_step_name};
use std::cell::Cell;
use std::ffi::OsString;
use std::io;
use std::sync::OnceLock;
use std::time::Duration;

static STEPS: OnceLock<Receipts<AgentStep>> = OnceLock::new();
/// The store the tasks' numbers belong to ([`start`]).
static STORE: OnceLock<String> = OnceLock::new();
thread_local! {
    /// The task this thread works on, over Harness ([`of_task`]).
    static TASK: Cell<Option<u64>> = const { Cell::new(None) };
}

/// `work` done for the store's task `task`: what it hands to a computer, sees there and ends there is said
/// as that task's. One agent may do several tasks, one after the other, so its id alone wouldn't tell.
pub fn of_task<T>(task: u64, work: impl FnOnce() -> T) -> T {
    /// Put back also when `work` panics.
    struct Before(Option<u64>);
    impl Drop for Before {
        fn drop(&mut self) {
            TASK.set(self.0);
        }
    }
    let _before = Before(TASK.replace(Some(task)));
    work()
}

/// A direct turn as its steps name it.
#[derive(Clone, Copy)]
pub struct Turn<'a> {
    pub engine: EngineKind,
    pub agent: &'a str,
    /// Its number in the store, if it has one.
    pub task: Option<u64>,
}

impl Turn<'_> {
    fn step(self, what: AgentStepKind, name: &str, took: Duration) -> AgentStep {
        AgentStep {
            task: self.task,
            ..step(what, &self.engine.bus_name(), Some(self.agent), name, took)
        }
    }
}

/// Each step told, for this binary's tests, which run beside each other on one queue.
#[cfg(test)]
pub(crate) static TOLD: std::sync::Mutex<Vec<AgentStep>> = std::sync::Mutex::new(Vec::new());

/// The topic declared and its worker started (`serve`'s start), the tasks being `store`'s. An error leaves the steps unsaid; the jobs
/// go on as ever.
pub fn start(bus: &Bus, store: &str) -> io::Result<()> {
    let _ = STORE.set(store.to_owned());
    let publisher = bus.publisher_declared(AgentStep::TOPIC, &AgentStep::declaration(), "tasks")?;
    let steps = Receipts::start("agent-steps", publisher, |step: &AgentStep| {
        step.check().is_ok()
    })?;
    let _ = STEPS.set(steps);
    Ok(())
}

/// This binary's queue, for a test: the first caller's.
#[cfg(test)]
pub(crate) fn queue_of(
    steps: impl FnOnce() -> Receipts<AgentStep>,
) -> &'static Receipts<AgentStep> {
    let _ = STORE.set("0123456789abcdef0123456789abcdef".into());
    STEPS.get_or_init(steps)
}

/// Says `step`: a queue tried, never waited on.
pub fn tell(mut step: AgentStep) {
    // A number says nothing without its store.
    step.store_id = step.task.and_then(|_| STORE.get().cloned());
    #[cfg(test)]
    TOLD.lock().unwrap().push(step.clone());
    if let Some(steps) = STEPS.get() {
        steps.tell(step);
    }
}

fn step(
    what: AgentStepKind,
    engine: &str,
    agent: Option<&str>,
    name: &str,
    took: Duration,
) -> AgentStep {
    AgentStep {
        what,
        engine: Some(engine.to_owned()),
        // What isn't a plain id or name is left out, never cut.
        agent: agent.filter(|id| agent_step_agent(id)).map(str::to_owned),
        task: TASK.get(),
        store_id: None,
        name: Some(name)
            .filter(|name| agent_step_name(name))
            .unwrap_or_default()
            .to_owned(),
        outcome: "ok".to_owned(),
        bytes_in: 0,
        bytes_out: 0,
        ms: u64::try_from(took.as_millis()).unwrap_or(u64::MAX),
        at_unix_ms: crate::works::unix_ms(),
    }
}

fn what_for(kind: TurnKind) -> &'static str {
    match kind {
        TurnKind::Spoken => "spoken",
        TurnKind::SkillTask => "skill_task",
        TurnKind::Make => "make",
    }
}

/// A direct turn the engine took ([`crate::direct`]'s hand-over).
pub fn handed(turn: Turn<'_>, kind: TurnKind, bytes: usize, took: Duration) {
    let what = AgentStepKind::Handed;
    tell(AgentStep {
        bytes_in: bytes as u64,
        ..turn.step(what, what_for(kind), took)
    });
}

/// A direct turn's end as its engine told it, `took` since it was handed over.
pub fn ended(
    turn: Turn<'_>,
    kind: TurnKind,
    outcome: &'static str,
    bytes: usize,
    took: Duration,
) -> AgentStep {
    let what = AgentStepKind::Ended;
    AgentStep {
        outcome: outcome.into(),
        bytes_out: bytes as u64,
        ..turn.step(what, what_for(kind), took)
    }
}

/// What a run is at now: its tool's name with how far that is, or its own phase.
fn at_now(progress: &Progress) -> (&str, &'static str) {
    let tool = |outcome| {
        let name = progress.last_tool.as_ref().map_or("", |tool| &tool.name);
        (name, outcome)
    };
    match &progress.phase {
        Phase::Queued => ("", "queued"),
        Phase::Thinking => ("", "thinking"),
        Phase::Tool
            if progress
                .last_tool
                .as_ref()
                .is_some_and(|tool| !tool.running) =>
        {
            tool("finished")
        }
        Phase::Tool => tool("started"),
        Phase::Writing => ("", "writing"),
        Phase::Done => ("", "done"),
        Phase::Failed { .. } => ("", "failed"),
        Phase::Aborted => ("", "aborted"),
    }
}

/// The step of a direct run that went on from `old` to `new`. A new text alone is no step, one a sentence would flood; a
/// tool taken up again is one, told by the tools done.
pub fn went_on(turn: Turn<'_>, old: Option<&Progress>, new: &Progress) -> Option<AgentStep> {
    let same = |old: &Progress| at_now(old) == at_now(new) && old.tools_done == new.tools_done;
    if old.is_some_and(same) {
        return None;
    }
    let (name, outcome) = at_now(new);
    let what = AgentStepKind::Doing;
    Some(AgentStep {
        outcome: outcome.into(),
        ..turn.step(what, name, Duration::ZERO)
    })
}

/// One of pai-tasks' Harness calls that hands words to an agent on a computer or ends it, once answered.
/// The others only look, and what they see of a job is said as it goes on ([`watched`]).
pub fn harness_call(args: &[OsString], outcome: &str, out_bytes: usize, took: Duration) {
    if let Some(step) = harness_step(args, outcome, out_bytes, took) {
        tell(step);
    }
}

fn harness_step(args: &[OsString], outcome: &str, out: usize, took: Duration) -> Option<AgentStep> {
    let verb = args.first().and_then(|arg| arg.to_str())?;
    let what = match verb {
        "new" | "reply" => AgentStepKind::Handed,
        "close" => AgentStepKind::Stopped,
        _ => return None,
    };
    // The agent follows `--machine ID`. `new`'s isn't named yet, and a kept session's `close` names it by
    // its own name, which is no id.
    let machine = args.iter().position(|arg| arg == "--machine");
    let agent = (machine.and_then(|at| args.get(at + 2)))
        .and_then(|arg| arg.to_str())
        .filter(|agent| verb != "new" && crate::harness::agent_id(agent));
    Some(AgentStep {
        outcome: outcome.into(),
        bytes_in: args.iter().map(|arg| arg.len() as u64).sum(),
        bytes_out: out as u64,
        ..step(what, "harness", agent, verb, took)
    })
}

/// What `harness watch` saw of `agent`.
pub fn watched(agent: &str, event: WatchEvent) {
    let what = match event {
        WatchEvent::Done | WatchEvent::Failed | WatchEvent::Stopped => AgentStepKind::Ended,
        _ => AgentStepKind::Doing,
    };
    tell(AgentStep {
        outcome: event.name().into(),
        ..step(what, "harness", Some(agent), "", Duration::ZERO)
    });
}

/// A skill started for the agent `of` ([`pai_msgs::agent_of_unit`]), once its launcher had its answer.
pub fn skill_started(of: &str, outcome: &str, took: Duration) {
    tell(AgentStep {
        outcome: outcome.into(),
        ..step(AgentStepKind::SkillStart, of, None, "", took)
    });
}

/// An abort sent to `turn`'s run, once it answered. `why`: `stop`, `cancel`, `stuck` or `switch`.
pub fn stopped<T, E>(turn: Turn<'_>, why: &'static str, aborted: &Result<T, E>, took: Duration) {
    let what = AgentStepKind::Stopped;
    tell(AgentStep {
        outcome: if aborted.is_ok() { "ok" } else { "failed" }.into(),
        ..turn.step(what, why, took)
    });
}

/// `policy` as it is, each of its answers said once given (`allows`: its allow-once answer). Never the
/// command asked for.
#[allow(clippy::type_complexity)]
pub fn said_policy<A: 'static, D: Copy + PartialEq + Send + Sync + 'static>(
    engine: EngineKind,
    policy: std::sync::Arc<dyn Fn(&A) -> D + Send + Sync>,
    allows: D,
) -> std::sync::Arc<dyn Fn(&A) -> D + Send + Sync> {
    std::sync::Arc::new(move |ask| {
        let decision = policy(ask);
        let what = AgentStepKind::AskedLeave;
        tell(AgentStep {
            outcome: if decision == allows {
                "allow_once"
            } else {
                "deny"
            }
            .into(),
            ..step(what, &engine.bus_name(), None, "", Duration::ZERO)
        });
        decision
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_a_new_phase_tool_or_count_never_new_text() {
        let at = std::time::SystemTime::UNIX_EPOCH;
        let old = Progress {
            run: pai_agent_gateway::RunId("r".into()),
            task_id: "t".into(),
            phase: Phase::Thinking,
            started_at: at,
            updated_at: at,
            tools_done: 0,
            last_tool: None,
            last_text: None,
            plan: Vec::new(),
        };
        let turn = Turn {
            engine: EngineKind::Hermes,
            agent: "a",
            task: None,
        };
        let on = |old: Option<&Progress>, new: &Progress| {
            let step = went_on(turn, old, new)?;
            step.check().unwrap();
            Some((step.name, step.outcome))
        };
        let is = |name: &str, how: &str| Some((name.to_owned(), how.to_owned()));
        assert_eq!(on(None, &old), is("", "thinking"));
        let text = Progress {
            last_text: Some("more words".into()),
            ..old.clone()
        };
        assert_eq!(on(Some(&old), &text), None);
        let tool = |running, tools_done| Progress {
            phase: Phase::Tool,
            tools_done,
            last_tool: Some(pai_agent_gateway::ToolStep {
                name: "exec".into(),
                brief: "ls my notes".into(),
                running,
            }),
            ..old.clone()
        };
        assert_eq!(on(Some(&old), &tool(true, 0)), is("exec", "started"));
        assert_eq!(
            on(Some(&tool(true, 0)), &tool(false, 1)),
            is("exec", "finished")
        );
        // The same tool again.
        assert_eq!(
            on(Some(&tool(true, 1)), &tool(true, 2)),
            is("exec", "started")
        );
    }

    /// What a computer's agent does is said as the task's this thread works on, and nothing after it.
    #[test]
    fn a_harness_call_belongs_to_the_task_being_worked_on() {
        let args = ["new", "--machine", "m1"].map(OsString::from);
        let its = || harness_step(&args, "ok", 0, Duration::ZERO).unwrap().task;
        let inner = of_task(7, || (its(), of_task(8, its), its()));
        assert_eq!(inner, (Some(7), Some(8), Some(7)));
        assert_eq!(its(), None);
    }

    #[test]
    fn a_harness_call_says_what_was_handed_over_or_ended_and_no_look() {
        const AGENT: &str = "5f0c2a8e-1b2d-4c3e-8f4a-0123456789ab";
        let said = |verb: &str, agent: &str| {
            let args = [verb, "--machine", "m1", agent, "--", "private words"].map(OsString::from);
            let step = harness_step(&args, "ok", 10, Duration::from_millis(3))?;
            step.check().unwrap();
            let text = serde_json::to_string(&step).unwrap();
            assert!(!text.contains("private") && !text.contains("m1"), "{text}");
            Some((step.what, step.agent, step.name))
        };
        let agent = || Some(AGENT.to_owned());
        assert_eq!(
            said("reply", AGENT),
            Some((AgentStepKind::Handed, agent(), "reply".into()))
        );
        assert_eq!(
            said("close", AGENT),
            Some((AgentStepKind::Stopped, agent(), "close".into()))
        );
        // Not named yet, or by its own name.
        assert_eq!(
            said("new", AGENT),
            Some((AgentStepKind::Handed, None, "new".into()))
        );
        assert_eq!(
            said("close", "the lamp's own"),
            Some((AgentStepKind::Stopped, None, "close".into()))
        );
        for look in ["ps", "machines", "login", "show", "wait", "watch"] {
            assert_eq!(said(look, AGENT), None, "{look}");
        }
    }
}
