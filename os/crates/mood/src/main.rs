use pai_mood::runtime::{Config, serve};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("serve") {
        return Err("usage: pai-mood serve [--zone IANA|system] [--bus-root ABS] [--clock-id TEST_ID] [--run-for-ms N] [--clock-file FILE --boot-id ID]".into());
    }
    let mut config = Config::default();
    let (mut clock_file, mut boot_id) = (None, None);
    let mut seen = std::collections::BTreeSet::new();
    while let Some(arg) = args.next() {
        if !seen.insert(arg.clone()) {
            return Err("duplicate option".into());
        }
        match arg.as_str() {
            // Taken and not used: the lamp's unit passes it, and sleep is no
            // longer by the clock, so nothing here reads the local time.
            "--zone" => drop(args.next().ok_or("--zone needs a value")?),
            "--bus-root" => {
                config.bus_root =
                    PathBuf::from(args.next().ok_or("--bus-root needs an absolute path")?)
            }
            "--clock-id" => {
                config.clock_id = Some(args.next().ok_or("--clock-id needs a test identity")?)
            }
            "--run-for-ms" => {
                let ms: u64 = args
                    .next()
                    .ok_or("--run-for-ms needs milliseconds")?
                    .parse()?;
                if !(1..=86_400_000).contains(&ms) {
                    return Err("--run-for-ms must be 1..86400000".into());
                }
                config.run_for = Some(Duration::from_millis(ms));
            }
            // The virtual lamp's scene clock, as pai-bus takes it.
            "--clock-file" => {
                clock_file = Some(PathBuf::from(
                    args.next().ok_or("--clock-file needs a path")?,
                ))
            }
            "--boot-id" => boot_id = Some(args.next().ok_or("--boot-id needs an id")?),
            _ => return Err("unknown option".into()),
        }
    }
    config.scene_clock = match (clock_file, boot_id) {
        (Some(file), Some(boot)) => Some((file, boot)),
        (None, None) => None,
        _ => return Err("--clock-file and --boot-id go together".into()),
    };
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, stop.clone())?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, stop.clone())?;
    let report = serve(config, stop)?;
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("mood: {error}");
        std::process::exit(1);
    }
}
