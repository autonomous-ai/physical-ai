//! Scratch: asks the real pai-tasks on a bus to start a skill, as pai-act will.
use std::time::{Duration, Instant};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::Path::new(&a[1]);
    let mut table =
        pai_bus::sim_units::Table::at(root.join(pai_bus::sim_units::TABLE_FILE)).unwrap();
    if a[2] == "part" {
        return table.started(a[3].parse().unwrap(), &a[4], "pai").unwrap();
    }
    table
        .started(std::process::id(), "pai-act.service", "pai")
        .unwrap();
    let bus = pai_bus::Bus::new(root).unwrap();
    let mut run =
        pai_bus::action::Client::new_private(&bus, "tasks/run", "pai_msgs/TasksRun", "act")
            .unwrap();
    let mut progress = bus.subscribe("tasks/progress", "ask_skill").unwrap();
    for skill in &a[2..] {
        let at = Instant::now();
        let goal = serde_json::json!({"skill": skill, "words": "Where are my keys?", "cause": "line-9", "line_us": pai_bus::monotonic_us()});
        let id = format!("ask-{skill}-{}", std::process::id());
        println!(
            "{skill}: goal {:?} after {} ms",
            run.goal(&id, &goal, Duration::from_secs(5)).unwrap(),
            at.elapsed().as_millis()
        );
        let mut last = String::new();
        while at.elapsed() < Duration::from_secs(20) {
            if let Ok(Some(m)) = progress.recv(Duration::from_millis(20)) {
                let v: serde_json::Value = m.parse().unwrap();
                let t = v["tasks"].to_string();
                if t != last {
                    println!("  {} ms progress {t}", at.elapsed().as_millis());
                    last = t;
                }
            }
            if let Ok(Some(r)) = run.result(Duration::from_millis(20)) {
                println!("  {} ms ended {:?}", at.elapsed().as_millis(), r);
                break;
            }
        }
    }
}
