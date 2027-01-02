//! Trial only, built in the old build's own tree: its voice's hand controls as `serve` starts and ends them.
use pai_voice::hand_controls::{ControlsOptions, HandControls};
use std::{path::PathBuf, time::Duration};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let options = ControlsOptions {
        stop: true,
        mute_record: Some(PathBuf::from(&args[1])),
        bus_root: Some(PathBuf::from(&args[2])),
        head_touch: true,
    };
    let mut hand = HandControls::restore(&options).unwrap().unwrap();
    let mut seen = hand.poll().unwrap();
    let said = match (seen.muted, seen.asleep, hand.unreadable()) {
        (_, _, true) => "unreadable",
        (false, ..) => "listens",
        (true, true, _) => "asleep",
        (true, false, _) => "muted",
    };
    println!("{said}");
    match args[3].as_str() {
        "look" => {}
        "sleep" => {
            hand.ask_sleep();
            for _ in 0..200 {
                seen = hand.poll().unwrap();
                if seen.asleep {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(seen.asleep, "never asleep");
            hand.persist_muted().unwrap();
        }
        "killed" => {
            hand.arm_active().unwrap();
            std::process::abort();
        }
        other => panic!("{other}"),
    }
    hand.disarm_after_clean_stop().unwrap();
}
