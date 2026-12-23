//! Every skill the stream is told of (`skills/brief` with `all`, contract 0.36) can be run when
//! the stream asks it (`skills/run`, `impulse: null`), with no step named or with each step its
//! list names. The main test lamp's 06:37 build refused three of the stream's skill asks as
//! `not_runnable`. This loads every shipped skill through the real loader and engine, at rest at
//! 10:00, and asks each one as `run_now_on` does for the stream.
use pai_skills::{Engine, load_with};
use std::path::{Path, PathBuf};

const TEN_O_CLOCK_MS: u64 = 1_767_225_600_000 + 10 * 3_600_000;

fn skills_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills")
}

#[test]
fn every_skill_the_stream_is_told_of_runs_when_asked() {
    let mut skills = Vec::new();
    for entry in std::fs::read_dir(skills_root()).unwrap().flatten() {
        if !entry.path().join("skill.toml").exists() {
            continue;
        }
        if let Ok(mut skill) = load_with(&entry.path(), false) {
            skill.enabled = true;
            skills.push(skill);
        }
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    let mut engine = Engine::new(skills);
    let now_us = 60_000_000;
    engine.clock(0, now_us, TEN_O_CLOCK_MS);
    let told: Vec<(String, Vec<Option<String>>)> = engine
        .skills()
        .iter()
        .filter(|skill| skill.name != pai_skills::impulses::REMINDERS)
        .filter(|skill| !skill.description.trim().is_empty() || engine.brief(&skill.name).is_some())
        .map(|skill| {
            let mut asks = vec![None];
            if skill.triggers.len() > 1 {
                for name in skill
                    .triggers
                    .iter()
                    .filter_map(|trigger| trigger.name.clone())
                {
                    asks.push(Some(name));
                }
            }
            (skill.name.clone(), asks)
        })
        .collect();
    let mut refused = Vec::new();
    for (skill, asks) in &told {
        for on in asks {
            // As `made_for` does: a skill with a function runs as its function, with no args.
            let function = engine
                .skills()
                .iter()
                .find(|loaded| &loaded.name == skill)
                .and_then(|loaded| loaded.tool.clone());
            let made = match (&function, on) {
                (Some(function), None) => engine
                    .tool_with_requested_audio(function, &serde_json::json!({}), now_us, false)
                    .map(|_| ())
                    .map_err(|why| format!("as its function: {why}")),
                (Some(_), Some(_)) => continue,
                (None, _) => engine.run_now_on(skill, on.as_deref(), now_us).map(|_| ()),
            };
            if let Err(why) = made {
                refused.push(format!(
                    "{skill} on {}: {why}",
                    on.as_deref().unwrap_or("-")
                ));
            }
        }
    }
    assert!(
        refused.is_empty(),
        "{} of {} skills told to the stream refuse an ask:\n{}",
        refused.len(),
        told.len(),
        refused.join("\n")
    );
}
