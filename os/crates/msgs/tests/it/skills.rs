//! `skills/events`: what a physical skill did and why.
use pai_bus::Kind;
use pai_msgs::{
    SkillEvent, SkillFolder, SkillHolds, SkillPush, SkillStage, SkillTask, SkillTaskStage,
    SkillTools, declaration_of, folder_fingerprint, skills_topics,
};
use serde_json::{Value, json};

fn answered() -> SkillEvent {
    SkillEvent {
        skill: "welcome-back".into(),
        stage: SkillStage::Answered,
        why: "policy hello: the ask is skipped".into(),
        allowed: Some(true),
    }
}

#[test]
fn an_event_is_written_as_intended_and_ignores_fields_added_later() {
    let event = answered();
    event.check().unwrap();
    let text = serde_json::to_string(&event).unwrap();
    assert_eq!(
        text,
        r#"{"skill":"welcome-back","stage":"answered","why":"policy hello: the ask is skipped","allowed":true}"#
    );
    let mut later: Value = serde_json::from_str(&text).unwrap();
    later["future"] = json!(1);
    assert_eq!(serde_json::from_value::<SkillEvent>(later).unwrap(), event);
    for field in ["skill", "stage", "why"] {
        let mut without: Value = serde_json::from_str(&text).unwrap();
        without.as_object_mut().unwrap().remove(field);
        assert!(
            serde_json::from_value::<SkillEvent>(without).is_err(),
            "{field}"
        );
    }
    let mut unknown: Value = serde_json::from_str(&text).unwrap();
    unknown["stage"] = json!("dreamt");
    assert!(serde_json::from_value::<SkillEvent>(unknown).is_err());
}

#[test]
fn the_check_holds_the_name_and_allowed_to_answered() {
    let mut event = answered();
    event.skill = "Welcome Back".into();
    assert!(event.check().unwrap_err().0.contains("lowercase"));
    let mut event = answered();
    event.allowed = None;
    assert!(event.check().unwrap_err().0.contains("allowed"));
    let mut event = answered();
    event.stage = SkillStage::Done;
    assert!(event.check().unwrap_err().0.contains("allowed"));
    event.allowed = None;
    event.check().unwrap();
}

#[test]
fn the_topic_is_an_event_found_by_its_name() {
    let declared = declaration_of(SkillEvent::TOPIC).unwrap();
    assert_eq!(declared.type_name, SkillEvent::TYPE);
    assert_eq!(declared.kind, Kind::Event);
    assert_eq!(skills_topics().len(), 6);
    let declared = declaration_of(SkillTask::TOPIC).unwrap();
    assert_eq!(declared.type_name, SkillTask::TYPE);
    assert_eq!(declared.kind, Kind::Event);
}

fn news(stage: SkillTaskStage) -> SkillTask {
    use SkillTaskStage::{Failed, Held, Ran, Started};
    SkillTask {
        skill: "mail-check".into(),
        stage,
        run: matches!(stage, Started | Ran | Failed)
            .then_some("task-1795056147468-853891-0".into()),
        engine: (stage == Started).then_some("openclaw".into()),
        gate: (stage == Held).then_some("not alone".into()),
    }
}

/// #7873: a skill's run and its answer at its gate, by name, id, engine
/// and the gate's own reason: each field with its stages only.
#[test]
fn a_skill_task_carries_its_run_engine_and_gate_with_their_stages_only() {
    use SkillTaskStage::{Dropped, Failed, Held, Ran, Started, Told};
    for stage in [Started, Ran, Failed, Held, Told, Dropped] {
        news(stage).check().unwrap();
    }
    assert_eq!(
        serde_json::to_string(&news(Started)).unwrap(),
        r#"{"skill":"mail-check","stage":"started","run":"task-1795056147468-853891-0","engine":"openclaw"}"#
    );
    assert_eq!(
        serde_json::to_string(&news(Held)).unwrap(),
        r#"{"skill":"mail-check","stage":"held","gate":"not alone"}"#
    );
    let mut later: Value = serde_json::to_value(news(Told)).unwrap();
    later["future"] = json!(1);
    assert_eq!(
        serde_json::from_value::<SkillTask>(later).unwrap(),
        news(Told)
    );
    let mut wrong = news(Ran);
    wrong.engine = Some("openclaw".into());
    assert!(wrong.check().unwrap_err().0.contains("engine"));
    let mut wrong = news(Told);
    wrong.run = Some("task-1".into());
    assert!(wrong.check().unwrap_err().0.contains("run"));
    let mut wrong = news(Held);
    wrong.gate = None;
    assert!(wrong.check().unwrap_err().0.contains("gate"));
    let mut wrong = news(Held);
    wrong.gate = Some("She said: <b>hi</b>".into());
    assert!(wrong.check().unwrap_err().0.contains("gate"));
    let mut wrong = news(Started);
    wrong.run = Some("task 1; rm".into());
    assert!(wrong.check().unwrap_err().0.contains("run"));
    let mut wrong = news(Started);
    wrong.skill = "Mail Check".into();
    assert!(wrong.check().unwrap_err().0.contains("skill"));
}

/// #10709: the holds are a kept value found by their name.
#[test]
fn the_holds_are_kept_and_found_by_their_name() {
    let declared = declaration_of(SkillHolds::TOPIC).unwrap();
    assert_eq!(declared.type_name, SkillHolds::TYPE);
    assert_eq!(declared.kind, Kind::Latest);
    let declared = declaration_of(SkillTools::TOPIC).unwrap();
    assert_eq!(declared.type_name, SkillTools::TYPE);
    assert_eq!(declared.kind, Kind::Latest);
}

/// #10709: the skills folder is a kept value, and its fingerprint moves
/// with the skill's files and only with them: the same files under
/// another root say the same, and a hidden file or a test does not count.
#[test]
fn the_skills_folder_is_kept_and_its_fingerprint_moves_with_its_files() {
    let declared = declaration_of(SkillFolder::TOPIC).unwrap();
    assert_eq!(declared.type_name, SkillFolder::TYPE);
    assert_eq!(declared.kind, Kind::Latest);
    let root = std::env::temp_dir().join(format!("skill-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (one, two) = (root.join("one"), root.join("two"));
    for folder in [&one, &two] {
        std::fs::create_dir_all(folder.join("dance/tests")).unwrap();
        std::fs::write(folder.join("dance/skill.toml"), "tool = \"dance\"\n").unwrap();
    }
    let at = std::fs::metadata(one.join("dance/skill.toml"))
        .unwrap()
        .modified()
        .unwrap();
    std::fs::File::options()
        .write(true)
        .open(two.join("dance/skill.toml"))
        .unwrap()
        .set_modified(at)
        .unwrap();
    let first = folder_fingerprint(&one);
    assert_eq!(first.len(), 64);
    assert_eq!(folder_fingerprint(&two), first);
    std::fs::write(one.join("dance/tests/case.json"), "{}").unwrap();
    std::fs::write(one.join("dance/._skill.toml"), "mac").unwrap();
    assert_eq!(folder_fingerprint(&one), first);
    std::fs::write(one.join("dance/SKILL.md"), "# Dance\n").unwrap();
    assert_ne!(folder_fingerprint(&one), first);
    let said = SkillFolder::now("/var/lib/pai/skills", &two);
    assert_eq!(said.folder, "/var/lib/pai/skills");
    assert_eq!(said.fingerprint, first);
    std::fs::remove_dir_all(&root).unwrap();
}

/// #10709: the push pai-control keeps is a kept value, found by its
/// topic's name, its folder and SHA-256 read back as said.
#[test]
fn the_push_kept_is_a_kept_value_of_its_folder_and_sha256() {
    let declared = declaration_of(SkillPush::TOPIC).unwrap();
    assert_eq!(declared.type_name, SkillPush::TYPE);
    assert_eq!(declared.kind, Kind::Latest);
    let said = SkillPush {
        folder: "/var/lib/pai-control/push".into(),
        sha256: "a".repeat(64),
    };
    let json = serde_json::to_string(&said).unwrap();
    assert_eq!(serde_json::from_str::<SkillPush>(&json).unwrap(), said);
}
