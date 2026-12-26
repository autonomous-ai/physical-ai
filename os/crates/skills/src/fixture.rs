//! Virtual lamp only. Substitute systemd's listener and the model's answer.
use pai_skills::package;
use pai_tasks::{
    skill_make,
    skill_task::{Runner, SkillRun},
};
use pai_voice::{app_make, made_skill::Keeping};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    process::ExitCode,
};
struct Script;
impl Runner for Script {
    fn run(&self, run: &SkillRun, _: &dyn Fn()) -> Result<u64, String> {
        let rules = fs::read_to_string(run.folder.join(skill_make::RULES_FILE)).unwrap();
        let wish = fs::read_to_string("wish.txt").unwrap();
        if !rules.contains(&wish) {
            return Err("the agent missed the person's words".into());
        }
        fs::write("asked.txt", wish).unwrap();
        fs::copy("candidate.md", run.folder.join(skill_make::ANSWER_FILE)).unwrap();
        Ok(1)
    }
}
pub fn fixture(mode: &str) -> ExitCode {
    let lamp = std::env::current_dir().unwrap();
    let made = lamp.join("made");
    let installed = lamp.join("skills");
    let mut line = String::new();
    io::stdin().read_to_string(&mut line).unwrap();
    if mode == "write" {
        let reply = skill_make::answer(line.as_bytes(), &lamp.join("work"), &Script, &mut || {});
        println!("{reply}");
    } else if mode == "manage" {
        let blank = Path::new("/does-not-exist");
        let changed = package::asked(
            &installed,
            &made,
            &lamp.join("skills-state"),
            package::ASKED_LOCK_WAIT,
            None,
            Some(package::Pushes {
                asker: package::Asker::Voice,
                dev: blank,
                push: blank,
                key_file: blank,
                kit: None,
            }),
            line.as_bytes(),
            io::stdout(),
        )
        .unwrap();
        if changed {
            super::say_folder_or_journal(&installed);
        }
    } else {
        let (tx, rx) = std::sync::mpsc::channel();
        let keeping = Keeping {
            directory: made.clone(),
            installed,
            program: std::env::current_exe().unwrap(),
            manage: lamp.join("manage.sock"),
        };
        let told: Value = if mode == "talk" {
            app_make::talk_answer(&line, move |op, work, from| {
                tx.send(app_make::fulfill(&keeping, &op, &work, &from))
                    .unwrap();
            })
        } else {
            app_make::answer(&made, &line, app_make::now_unix_ms(), move |brief, id| {
                tx.send(app_make::typed(
                    &keeping,
                    &brief,
                    &id,
                    app_make::now_unix_ms(),
                ))
                .unwrap();
            })
        };
        println!("{told}");
        if let Ok(result) = rx.recv() {
            println!(
                "{}",
                json!({"reply":result, "app":app_make::status(&made,None,app_make::now_unix_ms())})
            );
        }
    }
    ExitCode::SUCCESS
}
