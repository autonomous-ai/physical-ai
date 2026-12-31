use pai_schedule::runtime::{Config, SystemClock, serve};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("serve") {
        return Err("usage: pai-schedule serve --dir ABS --socket ABS --zone IANA|system|environment [--bus-root ABS] [--boot-id ID] [--trust-clock] [--kernel-clock] [--clock-file FILE --clock-boot-id ID (a scene's clock for the topics: the virtual lamp's)] [--run-for-ms N] [--enable]".into());
    }
    let mut dir = None;
    let mut socket = None;
    let mut zone = None;
    let mut bus_root = PathBuf::from(pai_bus::DEFAULT_ROOT);
    let mut boot_id = None;
    let mut trust_clock = false;
    let mut kernel_clock = false;
    let mut enabled = false;
    let mut run_for = None;
    let (mut clock_file, mut clock_boot) = (None, None);
    let mut seen = std::collections::BTreeSet::new();
    while let Some(arg) = args.next() {
        if !seen.insert(arg.clone()) {
            return Err("duplicate option".into());
        }
        match arg.as_str() {
            "--enable" => enabled = true,
            "--trust-clock" => trust_clock = true,
            "--kernel-clock" => kernel_clock = true,
            "--dir" => dir = Some(PathBuf::from(args.next().ok_or("--dir needs a path")?)),
            "--socket" => socket = Some(PathBuf::from(args.next().ok_or("--socket needs a path")?)),
            "--zone" => zone = Some(args.next().ok_or("--zone needs an IANA name")?),
            "--bus-root" => bus_root = PathBuf::from(args.next().ok_or("--bus-root needs a path")?),
            "--boot-id" => boot_id = Some(args.next().ok_or("--boot-id needs an identity")?),
            "--clock-file" => {
                clock_file = Some(PathBuf::from(
                    args.next().ok_or("--clock-file needs a path")?,
                ));
            }
            "--clock-boot-id" => {
                clock_boot = Some(args.next().ok_or("--clock-boot-id needs an identity")?);
            }
            "--run-for-ms" => {
                let ms = args
                    .next()
                    .ok_or("--run-for-ms needs milliseconds")?
                    .parse::<u64>()?;
                if !(1..=86_400_000).contains(&ms) {
                    return Err("--run-for-ms must be 1..86400000".into());
                }
                run_for = Some(Duration::from_millis(ms));
            }
            _ => return Err("unknown option".into()),
        }
    }
    if !enabled {
        println!(
            "{{\"enabled\":false,\"message\":\"Schedule is off; supply --enable to start it.\"}}"
        );
        return Ok(());
    }
    // A scene's clock for the topics alone (`pai_schedule::scene`).
    let topics_clock = match (clock_file, clock_boot) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some(pai_schedule::scene::SceneClock::attach(&file, &boot)?),
        _ => return Err("--clock-file and --clock-boot-id go together".into()),
    };
    let config = Config {
        enabled,
        dir: dir.ok_or("--dir is required")?,
        socket: socket.ok_or("--socket is required")?,
        bus_root,
        zone: match zone.ok_or("--zone is required")? {
            value if value == "environment" => pai_env::var("PAI_ZONE")?,
            value => value,
        },
        // zone.env's other line, in the unit's environment (#1680).
        utc_offset_minutes: pai_env::var("PAI_UTC_OFFSET_MINUTES")
            .ok()
            .and_then(|minutes| minutes.trim().parse().ok()),
        run_for,
        report_every: pai_schedule::runtime::REPORT_EVERY,
        request_deadline: pai_schedule::runtime::REQUEST_DEADLINE,
        topics_clock,
    };
    // How each change a person asked of the timers and reminders ended (`act/progress`), on the
    // clock of the other topics.
    let told = match &config.topics_clock {
        Some(clock) => clock.bus(&config.bus_root).and_then(|bus| {
            pai_ipc::robot_outcome::start_on_bus_clock(&bus, pai_msgs::Actor::Schedule, "schedule")
        }),
        None => pai_bus::Bus::new(&config.bus_root).and_then(|bus| {
            pai_ipc::robot_outcome::start(&bus, pai_msgs::Actor::Schedule, "schedule")
        }),
    };
    if let Err(error) = told {
        eprintln!("schedule: act/progress is not said: {error}");
    }
    let clock = SystemClock::new(boot_id.as_deref(), trust_clock)?.with_kernel_clock(kernel_clock);
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, stop.clone())?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, stop.clone())?;
    serve(config, clock, stop)?;
    Ok(())
}

fn main() {
    // Its log lines never block it or end it, and its last ones reach the
    // journal (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    // Where a panic happened, never its message, for the crash report.
    pai_ipc::stop_note::on_panic();
    if let Err(error) = run() {
        eprintln!("schedule: {error}");
        // `exit` runs no destructor, so the guard would not pass the line on.
        pai_ipc::log_relay::finish(std::time::Duration::from_millis(500));
        std::process::exit(1);
    }
}
