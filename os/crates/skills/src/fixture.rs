//! Virtual lamp only. Substitute systemd's listener and the model's answer.
use pai_skills::package;
use pai_tasks::{
    skill_make,
    skill_task::{Runner, SkillRun},
};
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
                asker: package::Asker::Tasks,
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
        use pai_msgs::{ActAskReply, SkillsOpenRequest, TasksProgress, TasksRequest};
        use skill_make::pages::{Book, From};
        use std::os::unix::net::UnixListener;
        use std::sync::{Arc, atomic::AtomicBool};
        use std::time::Duration;
        let bus = pai_bus::Bus::new(lamp.join("bus")).unwrap();
        let mut starts = bus
            .subscribe_typed(TasksRequest::TOPIC, "pages20", TasksRequest::TYPE)
            .unwrap();
        let maker = Arc::new(skill_make::MakeHandOvers {
            socket: lamp.join("skill-make.sock"),
            runner: Arc::new(Script),
            one_path: None,
            work: lamp.join("work"),
            caller: |_| false,
            tries: None,
        });
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let book = Arc::new(Book::reporting(Some(tx)));
        let busy = Arc::new(AtomicBool::new(false));
        for (file, from) in [
            ("skill-make.sock", From::Talk),
            ("app.sock.page", From::App),
        ] {
            let listener = UnixListener::bind(lamp.join(file)).unwrap();
            let (maker, book, busy) = (maker.clone(), book.clone(), busy.clone());
            std::thread::spawn(move || {
                for conn in listener.incoming() {
                    book.serve(&maker, from, &conn.unwrap(), &busy)
                }
            });
        }
        let mut progress = bus
            .publisher_declared(TasksProgress::TOPIC, &TasksProgress::declaration(), "tasks")
            .unwrap();
        let case: Value = serde_json::from_slice(&fs::read("cases.json").unwrap()).unwrap();
        let c = &case["cases"][0];
        if c["part"] == "talk" {
            use pai_tasks::{
                engine::{Clock, Engine},
                store::Store,
            };
            let clock = || Clock {
                boot_id: "pai-sim-scene".into(),
                monotonic_ms: pai_ipc::monotonic_us() / 1000,
            };
            let store = Store::open(&lamp.join("page-work")).unwrap();
            let mut engine = Engine::open(
                store,
                Default::default(),
                &"a".repeat(32),
                &"b".repeat(32),
                &clock(),
            )
            .unwrap();
            for _ in 0..2 {
                let end = rx.recv_timeout(Duration::from_secs(70)).unwrap();
                engine.page_update(end, &clock()).unwrap();
                let seen = engine.progress(&clock(), &Default::default(), None);
                seen.check().unwrap();
                progress
                    .publish_json(pai_ipc::monotonic_us(), &seen)
                    .unwrap();
            }
        }
        loop {
            let Some(msg) = starts.recv(Duration::from_secs(90)).unwrap() else {
                break;
            };
            let req: TasksRequest = serde_json::from_slice(&msg.payload).unwrap();
            eprintln!("start {:?}", req);
            assert_eq!(req.skill, c["skill"]);
            let client = pai_bus::service::Client::new_private(
                &bus,
                SkillsOpenRequest::SERVICE,
                SkillsOpenRequest::STEM,
                "tasks",
            );
            let opened = pai_tasks::skill_page::open(client, 7, &req.skill).unwrap();
            assert_eq!(opened.page, fs::read_to_string("candidate.md").unwrap());
            fs::write("opened.txt", opened.page).unwrap();
            let mut tell = |status: &str| {
                let now = pai_ipc::monotonic_us();
                progress.publish_json(now,&json!({"store_id":"a".repeat(32),"tasks":[{"id":7,"status":status,"ask":req.id,"skill":req.skill,"line_us":req.line_us.unwrap_or(req.at_us),"cause":req.cause}]})).unwrap();
            };
            tell("started");
            std::thread::sleep(Duration::from_millis(240));
            let mut act = pai_bus::service::Client::new_private(
                &bus,
                ActAskReply::SERVICE,
                ActAskReply::STEM,
                "tasks",
            )
            .unwrap();
            let ask = json!({"id":"page-effect","at_us":pai_ipc::monotonic_us(),"from":"agent","task":7,
                "action":{"kind":"light","what":c["colour"],"args":{"level":c["level"]}}});
            let done = act.call("page-effect", &ask, Duration::from_secs(5));
            eprintln!("page light {done:?}");
            fs::write("page-call.txt", format!("{done:?}")).unwrap();
            for _ in 0..c["seconds"].as_u64().unwrap() {
                tell("started");
                std::thread::sleep(Duration::from_secs(1));
            }
            tell("done");
        }
    }
    ExitCode::SUCCESS
}
