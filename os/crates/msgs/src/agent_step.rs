//! What an agent's job does, step by step (`agent/step`, contract 0.340): handed over, each tool it takes
//! up, each call of a model and of a skill, a question for leave, a stop, its end. Said by whoever did the
//! step, once it is done, and read by Robot Monitor, by `pai-control` for
//! a paired computer and by the bridge for a program. Numbers, ids and codes only: never a word handed over
//! or answered, a tool's arguments or its result.
use crate::Invalid;
use crate::tasks::{engine_named, store_named};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// The most bytes of a step's name: a tool's name, never its arguments.
pub const AGENT_STEP_MOST_NAME_BYTES: usize = 40;
/// The most bytes of an agent's id: a UUID, or Harness's `cloud_` id.
pub const AGENT_STEP_MOST_AGENT_BYTES: usize = 64;
/// Last millisecond of 9999-12-31 UTC.
const MOST_UNIX_MS: u64 = 253_402_300_799_999;

/// What was done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentStepKind {
    /// Its words were handed to it. `name`: what for (`spoken`, `skill_task`, `make`, or on a computer
    /// `new`, `reply`).
    Handed,
    /// It went on to something else. `name`: the tool, with none its own thinking; `outcome`: how far
    /// (`queued`, `thinking`, `started`, `finished`, `writing` …).
    Doing,
    /// It asked for leave to run a command. `outcome`: `allow_once` or `deny`.
    AskedLeave,
    /// A skill was started for it.
    SkillStart,
    /// It called a skill's tool.
    SkillCall,
    /// A model was asked for it, or the web searched. `name`: the way (`chat`, `responses`, `search` …).
    ModelCall,
    /// The lamp ended it. `name`: why (`stop`, `cancel`, `stuck`, `switch`, `close`); `outcome`: `ok`
    /// once it was taken.
    Stopped,
    /// It ended. `outcome`: `answered`, `failed`, `aborted`, `stopped`, `lost` …
    Ended,
}

/// One step of an agent's job (`agent/step`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStep {
    pub what: AgentStepKind,
    /// Which agent, as `tasks/status` names it (`openclaw`, `hermes`, `codex`, `claude`), `harness` for
    /// one on a computer. Absent where whoever says the step can't tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    /// The job's id at its agent. Absent where whoever says the step can't tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The work it belongs to, by its number and its store as `tasks/status` names them: both or neither.
    /// Absent for a job that is no task (a skill's own run, a make), and where whoever says the step can't
    /// tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store_id: Option<String>,
    /// The step's name, by its `what`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// How it went, a code.
    pub outcome: String,
    /// Bytes handed over.
    pub bytes_in: u64,
    /// Bytes that came back.
    pub bytes_out: u64,
    /// How long it took, in milliseconds; of an end, since the words were handed over.
    pub ms: u64,
    pub at_unix_ms: u64,
}

impl AgentStep {
    pub const TYPE: &str = "pai_msgs/AgentStep";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "agent/step";

    /// One a step: no period is promised.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// The tool the agent takes up with this step, if it does: what a computer or a program that gave the
    /// work is told of it.
    pub fn tool_begun(&self) -> Option<&str> {
        let begun = self.what == AgentStepKind::Doing && self.outcome == "started";
        (begun && !self.name.is_empty()).then_some(&self.name)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        // A code's shape, which no sentence, path or id fits.
        let code = |code: &str| engine_named(code);
        if !self.engine.as_deref().is_none_or(code) || !code(&self.outcome) {
            return Err(Invalid(
                "an engine and an outcome are 1..32 lowercase letters, digits or underscores"
                    .into(),
            ));
        }
        if !self.agent.as_deref().is_none_or(agent_step_agent) {
            return Err(Invalid(
                "an agent is 1..64 ASCII letters, digits, '-' or '_'".into(),
            ));
        }
        let named = self.store_id.as_deref().is_none_or(store_named);
        if self.task == Some(0) || self.task.is_some() != self.store_id.is_some() || !named {
            return Err(Invalid(
                "a task is a positive number with its store_id, 32 lowercase hexadecimal characters"
                    .into(),
            ));
        }
        if !agent_step_name(&self.name) {
            return Err(Invalid(format!(
                "a step's name is at most {AGENT_STEP_MOST_NAME_BYTES} ASCII letters, digits or _ . : -"
            )));
        }
        if self.at_unix_ms > MOST_UNIX_MS {
            return Err(Invalid("a time is within years 1970 through 9999".into()));
        }
        Ok(())
    }
}

/// Whether `agent` is an id: 1..64 ASCII letters, digits, `-` or `_`.
pub fn agent_step_agent(agent: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    (1..=AGENT_STEP_MOST_AGENT_BYTES).contains(&agent.len()) && agent.bytes().all(plain)
}

/// Whether `name` is a tool's plain name, or none. One with anything else is left out, never cut.
pub fn agent_step_name(name: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"_.:-".contains(&byte);
    name.len() <= AGENT_STEP_MOST_NAME_BYTES && name.bytes().all(plain)
}

/// Which agent the system service `unit` is (`pai_ipc::caller::unit_of`); `tasks` runs Codex and Claude
/// Code itself.
pub fn agent_of_unit(unit: Option<&str>) -> &'static str {
    match unit {
        Some("pai-openclaw-gateway.service") => "openclaw",
        Some("pai-hermes-gateway.service") => "hermes",
        Some("pai-tasks.service") => "tasks",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step() -> AgentStep {
        AgentStep {
            what: AgentStepKind::Doing,
            engine: Some("claude".into()),
            agent: Some("5f0c2a8e-1b2d-4c3e-8f4a-0123456789ab".into()),
            task: Some(12),
            store_id: Some("0123456789abcdef0123456789abcdef".into()),
            name: "mcp__lamp__light_on".into(),
            outcome: "started".into(),
            bytes_in: 0,
            bytes_out: 0,
            ms: 7,
            at_unix_ms: 1_796_227_200_000,
        }
    }

    #[test]
    fn a_step_names_a_tool_and_never_a_word_said() {
        assert!(step().check().is_ok());
        let json = serde_json::to_value(step()).unwrap();
        assert_eq!(json["what"], "doing");
        let bare = AgentStep {
            engine: None,
            agent: None,
            task: None,
            store_id: None,
            name: String::new(),
            ..step()
        };
        assert!(bare.check().is_ok());
        let keys = serde_json::to_value(&bare).unwrap();
        let keys: Vec<&String> = keys.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            [
                "at_unix_ms",
                "bytes_in",
                "bytes_out",
                "ms",
                "outcome",
                "what"
            ]
        );
        let words = || "turn the light off".to_owned();
        for wrong in [
            AgentStep {
                task: Some(0),
                ..step()
            },
            AgentStep {
                store_id: None,
                ..step()
            },
            AgentStep {
                task: None,
                ..step()
            },
            AgentStep {
                store_id: Some(words()),
                ..step()
            },
            AgentStep {
                engine: Some(words()),
                ..step()
            },
            AgentStep {
                agent: Some(words()),
                ..step()
            },
            AgentStep {
                agent: Some(String::new()),
                ..step()
            },
            AgentStep {
                name: "Bash(cat notes.txt)".into(),
                ..step()
            },
            AgentStep {
                name: "/v1/search/token123?q=words".into(),
                ..step()
            },
            AgentStep {
                name: "x".repeat(AGENT_STEP_MOST_NAME_BYTES + 1),
                ..step()
            },
            AgentStep {
                outcome: words(),
                ..step()
            },
            AgentStep {
                outcome: String::new(),
                ..step()
            },
            AgentStep {
                at_unix_ms: MOST_UNIX_MS + 1,
                ..step()
            },
        ] {
            assert!(wrong.check().is_err(), "{wrong:?}");
        }
    }
}
