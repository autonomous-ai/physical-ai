use pai_voice::{process::parse_boot, transport::WorkerChannels};
use std::{io, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn main() {
    // The service and its workers: a log line never blocks them or ends
    // them (`pai_voice::log_relay`), and their last lines are passed on.
    let relayed = matches!(std::env::args().nth(1).as_deref(), Some("serve" | "worker"))
        && pai_voice::log_relay::install()
            .map_err(|error| eprintln!("pai-voice: log lines go straight to the journal: {error}"))
            .is_ok();
    // The stall recorders (#1178) finish their lines once every device is
    // closed: after `run`, or while a panic unwinds out of it.
    let stalls_end = pai_voice::stalls::Finishing(std::time::Duration::from_millis(300));
    let result = run();
    // A clean stop: forgets handed off the voice's way are written first,
    // within a bound (`PAI_HISTORY_FORGET`, #7771; Twelve on #8086).
    pai_voice::history_forget::drain();
    if let Err(error) = &result {
        eprintln!("pai-voice: {error}");
    }
    drop(stalls_end);
    if relayed {
        pai_voice::log_relay::finish(std::time::Duration::from_millis(500));
    }
    // A stop (SIGTERM) met at any of the run's checks is the service being
    // stopped, not a fault: exit 0, as the main loop's own stop does.
    if !pai_voice::exits_clean(&result) {
        std::process::exit(1);
    }
}
/// `stt-check`'s `[ROUNDS] [--held-ms MS]`, in that order: three rounds,
/// and nothing held, unless said. At most 20 rounds and 1.6 s held, the
/// longest a paused reply holds (#828).
fn stt_check_options(rest: &[String]) -> Result<(u32, u32)> {
    let usage = || io::Error::other("usage: stt-check CONFIG WAV [ROUNDS] [--held-ms MS]");
    let (rounds, rest) = match rest {
        [rounds, rest @ ..] if !rounds.starts_with("--") => {
            (rounds.parse().map_err(|_| usage())?, rest)
        }
        _ => (3, rest),
    };
    let held = match rest {
        [] => 0,
        [flag, ms] if flag == "--held-ms" => ms.parse().map_err(|_| usage())?,
        _ => return Err(usage().into()),
    };
    if !(1..=20).contains(&rounds) || held > 1_600 {
        return Err(usage().into());
    }
    Ok((rounds, held))
}

/// `probe-cascade`'s `[RUNS] [--look JPEG | --wire [--kept] [--speech] | --wire --socket | --wire --sizes]`,
/// in that order: five runs, every candidate and no look unless said; at
/// most 50 runs, 20 with `--kept` or `--socket`. With `--wire`, `Some`, holding how it
/// asks.
fn probe_options(
    rest: &[String],
) -> Result<(
    u32,
    Option<std::path::PathBuf>,
    Option<pai_voice::second_provider::probe::wire::Mode>,
)> {
    use pai_voice::second_provider::probe::wire::Mode;
    let usage = || {
        io::Error::other(
            "usage: probe-cascade PROVIDER_CONFIG SECOND_CONFIG [RUNS] [--look JPEG | --wire [--kept] [--speech] | --wire --socket | --wire --sizes]",
        )
    };
    let (runs, rest) = match rest {
        [runs, rest @ ..] if !runs.starts_with("--") => (runs.parse().map_err(|_| usage())?, rest),
        _ => (5, rest),
    };
    let (look, wire) = match rest {
        [] => (None, None),
        [flag, jpeg] if flag == "--look" => (Some(std::path::PathBuf::from(jpeg)), None),
        [flag, how @ ..] if flag == "--wire" => {
            let how: Vec<&str> = how.iter().map(String::as_str).collect();
            let (kept, speech, socket, sizes) = match how.as_slice() {
                [] => (false, false, false, false),
                ["--kept"] => (true, false, false, false),
                ["--speech"] => (false, true, false, false),
                ["--kept", "--speech"] => (true, true, false, false),
                ["--socket"] => (false, false, true, false),
                ["--sizes"] => (false, false, false, true),
                _ => return Err(usage().into()),
            };
            (
                None,
                Some(Mode {
                    kept,
                    speech,
                    socket,
                    sizes,
                }),
            )
        }
        _ => return Err(usage().into()),
    };
    if !(1..=50).contains(&runs)
        || (wire.is_some_and(|mode| mode.kept || mode.socket)
            && runs > pai_voice::second_provider::probe::wire::MOST_KEPT_RUNS)
    {
        return Err(usage().into());
    }
    Ok((runs, look, wire))
}

fn run() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if matches!(
        args.first().map(String::as_str),
        Some("serve" | "worker" | "directed" | "stt-check" | "probe-cascade")
    ) {
        pai_voice::call_name::load()?;
    }
    // The voice runs only as a command on its list, and a worker only in a
    // role on it: the lists the records guard knows too
    // (pai-voice-processes, #1071).
    if let Some(command) = args.first()
        && pai_voice_processes::Command::parse(command).is_none()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("command `{command}` is not on the voice's list (pai-voice-processes)"),
        )
        .into());
    }
    if let [command, role, ..] = args.as_slice()
        && command == pai_voice_processes::Command::Worker.as_str()
        && pai_voice_processes::WorkerRole::parse(role).is_none()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("worker role `{role}` is not on the voice's list (pai-voice-processes)"),
        )
        .into());
    }
    match args.as_slice() {
        // type JSON: a line typed on the lamp itself, `{"text":…}`, handed to
        // the running voice (`typed_line`, the PM's 15:14 on #12464). One JSON
        // line out: taken, with its line and request, or refused with why.
        [command, json] if command == "type" => {
            println!(
                "{}",
                pai_voice::typed_line::ask(Path::new(pai_voice::typed_line::SOCKET), json)
            );
        }
        // How often a short sound got an answer, from the lamp's own
        // records (#800): one line a short turn, then counts. Reads only;
        // what was heard is printed as kinds, never as words.
        [command,sessions] if command=="short-turns" => {
            let shorts=pai_voice::short_turns::short_turns(&pai_voice::short_turns::records_under(Path::new(sessions))?);
            for short in &shorts { println!("{}",short.row()); }
            println!("{}",pai_voice::short_turns::summary(&shorts));
        },
        // stt-check CONFIG WAV [ROUNDS] [--held-ms MS]: how soon the second
        // voice's speech-to-text (its CONFIG, the file
        // PAI_VOICE_SECOND_CONFIG names) gives back the first words of a
        // recorded line, 16 kHz mono (#828). The first MS of the line go at
        // once, in one message (the route sends 20 ms frames); the rest at
        // the pace it was said, in 20 ms frames. Its times run from audio
        // queued to the stream to a result parsed from it: not the wire, and
        // not a stop's latency. One line a round, with the words heard.
        [command, config, wav, rest @ ..] if command == "stt-check" && rest.len() <= 3 => {
            let (rounds, held_ms) = stt_check_options(rest)?;
            // Apply the unit’s key terms.
            let config = pai_voice::second_config::load_from_path(Path::new(config))?
                .with_environment(|name| pai_env::var_os(name))?;
            let mut reader = hound::WavReader::open(wav)?;
            let spec = reader.spec();
            if spec.sample_rate != 16_000 || spec.channels != 1 || spec.bits_per_sample != 16 {
                return Err(io::Error::other("stt-check: the line must be 16 kHz mono 16-bit").into());
            }
            let samples = reader.samples::<i16>().collect::<std::result::Result<Vec<_>, _>>()?;
            let held = samples.len().min(held_ms as usize * 16);
            tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async {
                use tokio::time::{Duration, Instant, interval};
                for round in 1..=rounds {
                    let asked = Instant::now();
                    let stream = pai_voice::second_provider::net::SttStream::connect(&config).await?;
                    let connected = asked.elapsed();
                    let first_words = stream.first_words();
                    let sent = Instant::now();
                    if held > 0 {
                        stream.send(&samples[..held])?;
                    }
                    let mut pace = interval(Duration::from_millis(20));
                    for frame in samples[held..].chunks(320) {
                        pace.tick().await;
                        stream.send(frame)?;
                    }
                    let audio_end = Instant::now();
                    let words = stream.finish(u64::from(round)).await?;
                    let finished = audio_end.elapsed();
                    let first = first_words
                        .get()
                        .map_or_else(|| "none".to_owned(), |at| at.duration_since(sent).as_millis().to_string());
                    println!(
                        "round={round} held_ms={held_ms} connect_ms={} first_words_ms={first} audio_ms={} final_after_audio_ms={} words={words:?}",
                        connected.as_millis(),
                        audio_end.duration_since(sent).as_millis(),
                        finished.as_millis()
                    );
                }
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
            })?;
        },
        // The stalls recorded (#1178), longest first with
        // what held each: `pai-voice stalls [DIR] [--minutes N]`, the
        // voice's run folder and the last 15 minutes unless given. Reads only.
        [command, rest @ ..] if command == "stalls" && rest.len() <= 3 => {
            let mut dir = std::path::PathBuf::from(pai_voice::stalls::DEFAULT_DIR);
            let mut minutes = 15u64;
            let mut words = rest.iter();
            while let Some(word) = words.next() {
                if word == "--minutes" {
                    minutes = words
                        .next()
                        .and_then(|n| n.parse().ok())
                        .ok_or("--minutes takes a whole number")?;
                } else {
                    dir = word.into();
                }
            }
            print!(
                "{}",
                pai_voice::stalls::summary(&dir, pai_ipc::monotonic_us(), minutes * 60_000_000)?
            );
        },
        [command] if command == "schedule-consumer" => {
            pai_voice::reminders::run_consumer()?;
        },
        // marked [MARKS]: the moments people marked for review, newest first.
        [command, rest @ ..] if command == "marked" && rest.len() <= 1 => {
            let marks = rest.first().map_or(pai_voice::marked::DEFAULT_MARKS, String::as_str);
            for line in pai_voice::marked::list(Path::new(marks))? {
                println!("{line}");
            }
        },
        // A whole turn with a written note in place of speech, to see what the
        // service makes of one. Nothing is captured and nothing is played.
        // Where each of the lamp's turns spent its time, from its own
        // records (#799): the session records under SESSIONS and, if given,
        // the first-output files under FIRST_OUTPUT. Reads only; prints one
        // line a turn, then medians. Numbers and function names, no words.
        [command,sessions,rest @ ..] if command=="turn-times" && rest.len()<=1 => {
            use pai_voice::turn_times::{lines_under,summary,turns};
            let events=lines_under(Path::new(sessions),"events-")?;
            let first=match rest.first() { Some(directory)=>lines_under(Path::new(directory),"first-output-")?, None=>Vec::new() };
            let turns=turns(&events,&first);
            for turn in &turns { println!("{}",turn.row()); }
            println!("{}",summary(&turns));
        },
        [command, config, wav] if command == "stt-check" => {
            pai_voice::stop_words::stt_check(Path::new(config), Path::new(wav))?;
        }
        #[cfg(target_os = "linux")]
        [command, config, seconds, output] if command == "camera-inspect" => {
            pai_voice::camera_inspect::run(Path::new(config), seconds.parse()?, Path::new(output))?;
        }
        #[cfg(target_os = "linux")]
        [command, role, dir, parent, worker, config, digest, flags @ ..] if command == "worker" && role == "camera" => {
            let parent = parse_boot(parent)?;
            let worker = parse_boot(worker)?;
            let mut channels = WorkerChannels::bind(Path::new(dir), role, parent, worker, true)?;
            channels.connect(Path::new(dir), role, true)?;
            let consumers = pai_voice::camera_worker::parse_frame_consumers(flags)?;
            pai_voice::camera_worker::run(channels, parent, worker, Path::new(config), digest, Path::new(dir), &consumers)?;
        }
        // Off Linux this takes only the silent microphone and the bus speaker
        // (`FixtureOptions::parse`): the one way a Mac starts the voice's workers.
        #[cfg(unix)]
        [command, wav, sha256, seconds, output, flags @ ..] if command == "directed-fixture" => {
            let options = pai_voice::fixture_provider::FixtureOptions::parse(flags)?;
            let seconds = seconds.parse()?;
            options.check_seconds(seconds)?;
            pai_voice::coordinator::run_fixture(Path::new(wav), sha256, seconds, Path::new(output), options)?;
        }
        [command, role, dir, parent, worker, flag, wav, sha256, timed @ ..]
            if command == "worker" && role == "provider" && flag == "--fixture"
                && (timed.is_empty() || timed == [pai_voice::fixture_provider::TIMED_FLAG]) => {
            let parent = parse_boot(parent)?;
            let worker = parse_boot(worker)?;
            let mut channels = WorkerChannels::bind(Path::new(dir), role, parent, worker, true)?;
            channels.connect(Path::new(dir), role, true)?;
            pai_voice::fixture_provider::run(channels, parent, Path::new(wav), sha256, !timed.is_empty())?;
        }
        #[cfg(unix)]
        [command, config, output, flags @ ..] if command == "serve" => {
            let options = pai_voice::options::SessionOptions::parse(flags)?;
            options.validate_serve()?;
            pai_voice::coordinator::run_serve(Path::new(config), Path::new(output), options)?;
        }
        #[cfg(unix)]
        [command, config, seconds, output, flags @ ..] if command == "directed" => {
            let options = pai_voice::options::SessionOptions::parse(flags)?;
            pai_voice::coordinator::run_directed_session(Path::new(config), seconds.parse()?, Path::new(output), options)?;
        }
        #[cfg(unix)]
        [command, role, dir, parent, worker, device, flags @ ..]
            if command == "worker" && matches!(role.as_str(), "capture" | "speaker") => {
            let options = pai_voice::options::AudioWorkerOptions::parse(flags, role == "capture")?;
            let parent = parse_boot(parent)?;
            let worker = parse_boot(worker)?;
            let mut channels = WorkerChannels::bind(Path::new(dir), role, parent, worker, true)?;
            channels.connect(Path::new(dir), role, true)?;
            if role == "capture" {
                pai_voice::audio_workers::capture_with_options(channels,parent,worker,Path::new(dir),device,&options)?;
            } else {
                pai_voice::audio_workers::speaker(channels,parent,worker,Path::new(dir),device,options.diagnostic_directory.as_deref())?;
            }
        }
        // worker second DIR PARENT WORKER PROVIDER_CONFIG SECOND_CONFIG [--wait-cue] [--down-line] [--only-voice] [--deepseek-chat | --agent-chat] [--gemini-speech] [the flags `provider_worker::parse_flags` takes]
        [command, role, dir, parent, worker, provider_config, second_config, flags @ ..] if command == "worker" && role == "second" => {
            let (route, flags) = pai_voice::second_provider::worker::RouteFlags::take(flags);
            let (files, _) = pai_voice::second_provider::worker::parse_flags(Path::new(dir), flags)?;
            let parent = parse_boot(parent)?;
            let worker = parse_boot(worker)?;
            let mut channels = WorkerChannels::bind(Path::new(dir), role, parent, worker, true)?;
            // The only voice takes its input late.
            if route.only_voice {
                channels = channels.taking_late_input();
            }
            channels.connect(Path::new(dir), role, true)?;
            // Both boots, named: the coordinator's for the authority it sends,
            // the worker's own for the offers it stamps (#2793, #3319).
            let boots = pai_voice::second_provider::worker::WorkerBoots { coordinator: parent, own: worker };
            pai_voice::second_provider::worker::serve(channels, boots, Path::new(provider_config), Path::new(second_config), files, route)?;
        }
        // probe-cache PROVIDER_CONFIG SECOND_CONFIG [RUNS]
        [command, provider_config, second_config, rest @ ..] if command == "probe-cache" => {
            let usage = || io::Error::other("usage: probe-cache PROVIDER_CONFIG SECOND_CONFIG [RUNS of 1 to 20]");
            let runs = match rest {
                [] => 3,
                [runs] => runs.parse().ok().filter(|runs| (1..=20).contains(runs)).ok_or_else(usage)?,
                _ => return Err(usage().into()),
            };
            tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(
                pai_voice::second_provider::probe::cache::run(Path::new(provider_config), Path::new(second_config), runs),
            )?;
        }
        // probe-cut-in PROVIDER_CONFIG SECOND_CONFIG [RUNS]
        [command, provider_config, second_config, rest @ ..] if command == "probe-cut-in" => {
            let usage = || io::Error::other("usage: probe-cut-in PROVIDER_CONFIG SECOND_CONFIG [RUNS of 1 to 20]");
            let runs = match rest {
                [] => 3,
                [runs] => runs.parse().ok().filter(|runs| (1..=20).contains(runs)).ok_or_else(usage)?,
                _ => return Err(usage().into()),
            };
            tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(
                pai_voice::second_provider::probe::cut_in::run(Path::new(provider_config), Path::new(second_config), runs),
            )?;
        }
        // probe-tools PROVIDER_CONFIG SECOND_CONFIG [RUNS] [--recall | --when | --nightly | --keep [--keep-said] | --face]
        // probe-tools PROVIDER_CONFIG SECOND_CONFIG --doubt [--wording new|old|off] [--times N]
        // probe-tools PROVIDER_CONFIG SECOND_CONFIG --make [--times N] < RELAY.key
        // probe-tools PROVIDER_CONFIG SECOND_CONFIG --nightly --socket PATH --person ID [--day YYYY-MM-DD] [--chapters --week MONDAY]
        // probe-tools PROVIDER_CONFIG SECOND_CONFIG --observe --socket PATH --person ID --day YYYY-MM-DD
        [command, provider_config, second_config, rest @ ..] if command == "probe-tools" => {
            let usage = || io::Error::other("usage: probe-tools PROVIDER_CONFIG SECOND_CONFIG [RUNS of 1 to 20] [--recall | --when | --nightly | --keep [--keep-said] | --face], or --doubt [--wording new|old|off] [--times 1 to 20], or --held-yes [--wording new|old] [--times 1 to 20], or --make [--times 1 to 20] < RELAY.key, or --nightly --socket PATH --person ID [--day YYYY-MM-DD] [--chapters --week MONDAY], or --observe --socket PATH --person ID --day YYYY-MM-DD");
            // probe-tools PROVIDER_CONFIG SECOND_CONFIG --make [--times N] < RELAY.key (#10046)
            if rest.first().is_some_and(|first| first == "--make") {
                let runs = match &rest[1..] {
                    [] => 3,
                    [times, runs] if times == "--times" => runs.parse().ok().filter(|runs| (1..=20).contains(runs)).ok_or_else(usage)?,
                    _ => return Err(usage().into()),
                };
                tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(
                    pai_voice::second_provider::probe::make_asks::run(Path::new(provider_config), Path::new(second_config), runs),
                )?;
                return Ok(());
            }
            // probe-tools PROVIDER_CONFIG SECOND_CONFIG --held-yes [--wording new|old] [--times N]
            if rest.first().is_some_and(|first| first == "--held-yes") {
                use pai_voice::second_provider::probe::held_yes::Wording;
                let (mut runs, mut wordings) = (10, Wording::ALL.to_vec());
                let mut options = rest[1..].iter();
                while let Some(option) = options.next() {
                    let value = options.next().ok_or_else(usage)?;
                    match option.as_str() {
                        "--times" => runs = value.parse().ok().filter(|runs| (1..=20).contains(runs)).ok_or_else(usage)?,
                        "--wording" => wordings = vec![Wording::parse(value).ok_or_else(usage)?],
                        _ => return Err(usage().into()),
                    }
                }
                tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(
                    pai_voice::second_provider::probe::held_yes::run(Path::new(provider_config), Path::new(second_config), runs, &wordings),
                )?;
                return Ok(());
            }
            if rest.first().is_some_and(|first| first == "--doubt") {
                use pai_voice::second_provider::probe::doubt::Wording;
                let (mut runs, mut wordings) = (3, Wording::ALL.to_vec());
                let mut options = rest[1..].iter();
                while let Some(option) = options.next() {
                    let value = options.next().ok_or_else(usage)?;
                    match option.as_str() {
                        "--times" => runs = value.parse().ok().filter(|runs| (1..=20).contains(runs)).ok_or_else(usage)?,
                        "--wording" => wordings = vec![Wording::parse(value).ok_or_else(usage)?],
                        _ => return Err(usage().into()),
                    }
                }
                tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(
                    pai_voice::second_provider::probe::doubt::run(Path::new(provider_config), Path::new(second_config), runs, &wordings),
                )?;
                return Ok(());
            }
            if let Some(asked) = pai_voice::remember::observe_past::asked(rest) {
                // The pass's own blocking model call, as on the lamp: no outer runtime.
                pai_voice::remember::observe_past::run(Path::new(second_config), &asked.ok_or_else(usage)?)?;
                return Ok(());
            }
            if let Some(past) = pai_voice::second_provider::probe::nightly::past_of(rest) {
                // The night's own runtime, as on the lamp: blocking, no outer one.
                pai_voice::second_provider::probe::nightly::run_past(Path::new(second_config), &past.ok_or_else(usage)?)?;
                return Ok(());
            }
            if let [first @ .., last] = rest
                && last == "--face"
            {
                let runs = match first {
                    [] => 1,
                    [runs] => runs.parse().ok().filter(|runs| (1..=20).contains(runs)).ok_or_else(usage)?,
                    _ => return Err(usage().into()),
                };
                tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(
                    pai_voice::second_provider::probe::face_question::run(Path::new(provider_config), Path::new(second_config), runs),
                )?;
                return Ok(());
            }
            let (rest, keep_said) = match rest {
                [first @ .., last] if last == "--keep-said" => (first, true),
                _ => (rest, false),
            };
            if let [first @ .., last] = rest
                && last == "--keep"
            {
                let runs = match first {
                    [] => 2,
                    [runs] => runs.parse().ok().filter(|runs| (1..=20).contains(runs)).ok_or_else(usage)?,
                    _ => return Err(usage().into()),
                };
                tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(
                    pai_voice::second_provider::probe::keep_quietly::run(Path::new(provider_config), Path::new(second_config), runs, keep_said),
                )?;
                return Ok(());
            }
            if keep_said {
                return Err(usage().into());
            }
            let (rest, recall_only, when_only, nightly) = match rest {
                [first @ .., last] if last == "--recall" => (first, true, false, false),
                [first @ .., last] if last == "--when" => (first, false, true, false),
                [first @ .., last] if last == "--nightly" => (first, false, false, true),
                _ => (rest, false, false, false),
            };
            let runs = match rest {
                [] => 3,
                [runs] => runs.parse().ok().filter(|runs| (1..=20).contains(runs)).ok_or_else(usage)?,
                _ => return Err(usage().into()),
            };
            if nightly {
                // The night's own runtime, as on the lamp: blocking, no outer one.
                pai_voice::second_provider::probe::nightly::run(Path::new(second_config), runs)?;
                return Ok(());
            }
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
            if when_only {
                runtime.block_on(pai_voice::second_provider::probe::when_asked::run(Path::new(provider_config), Path::new(second_config), runs))?;
            } else {
                runtime.block_on(pai_voice::second_provider::probe::tools::run(Path::new(provider_config), Path::new(second_config), runs, recall_only))?;
            }
        }
        // probe-reminders PROVIDER_CONFIG SECOND_CONFIG [RUNS]
        [command, provider_config, second_config, rest @ ..] if command == "probe-reminders" => {
            let usage = || io::Error::other("usage: probe-reminders PROVIDER_CONFIG SECOND_CONFIG [RUNS of 1 to 20]");
            let runs = match rest {
                [] => 3,
                [runs] => runs.parse().ok().filter(|runs| (1..=20).contains(runs)).ok_or_else(usage)?,
                _ => return Err(usage().into()),
            };
            tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(
                pai_voice::second_provider::probe::reminders::run(Path::new(provider_config), Path::new(second_config), runs),
            )?;
        }
        // probe-cascade PROVIDER_CONFIG SECOND_CONFIG [RUNS] [--look JPEG | --wire [--kept] [--speech] | --wire --socket | --wire --sizes]
        [command, provider_config, second_config, rest @ ..] if command == "probe-cascade" => {
            let (runs, look, wire) = probe_options(rest)?;
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
            if let Some(mode) = wire {
                // The relay's near addresses, read as the voice reads them.
                let routes = runtime.block_on(pai_voice::second_provider::probe::relay_routes_at(Path::new(second_config)))?;
                // Its requests are made by hand, one at a time, blocking;
                // the chats that build them are made in the runtime.
                let _entered = runtime.enter();
                pai_voice::second_provider::probe::wire::run(Path::new(provider_config), Path::new(second_config), runs, mode, &routes)?;
            } else {
                runtime.block_on(
                    pai_voice::second_provider::probe::run(Path::new(provider_config), Path::new(second_config), runs, look.as_deref()),
                )?;
            }
        }
        #[cfg(target_os = "linux")]
        [command, role, dir, parent, worker, mode, flags @ ..] if command == "worker" && role == "ring" && mode == pai_voice::ring_caps::FLAG => {
            let parent = parse_boot(parent)?;
            let worker = parse_boot(worker)?;
            let (bus_root, flags) = pai_voice::bus_out::take_root(flags)?;
            if !flags.is_empty() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "unknown capped ring worker option").into());
            }
            let mut channels = WorkerChannels::bind(Path::new(dir), role, parent, worker, true)?;
            channels.connect(Path::new(dir), role, true)?;
            pai_voice::ring_worker::run_with_caps(channels, parent, bus_root.as_deref(), pai_voice::ring_link::capture_barrier())?;
        }
        // worker ring DIR PARENT WORKER --continuous [--resting CEILING] [--bus-root DIR] [--eye] [--head-touch] [--light-requests] [--output-caps]
        #[cfg(target_os = "linux")]
        [command, role, dir, parent, worker, mode, flags @ ..] if command == "worker" && role == "ring" && mode == "--continuous" => {
            let parent = parse_boot(parent)?;
            let worker = parse_boot(worker)?;
            let (ceiling, flags) = match flags {
                [flag, ceiling, rest @ ..] if flag == "--resting" => {
                    let ceiling: u16 = ceiling.parse().map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "resting ceiling must be 0 to 120"))?;
                    (Some(ceiling), rest)
                }
                rest => (None, rest),
            };
            let (bus_root, flags) = pai_voice::bus_out::take_root(flags)?;
            let (eye, flags) = pai_voice::ring_sight::take(flags);
            let (eye_strong, flags) = pai_voice::ring_sight::take_strong(flags);
            let (head_touch, flags) = pai_voice::ring_head::take(flags);
            let (light_requests, flags) = pai_voice::ring_light::take(flags);
            let (light_keep, flags) = pai_voice::ring_light::take_keep(flags);
            let (output_caps, flags) = pai_voice::ring_caps::take(flags);
            if !flags.is_empty() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "unknown ring worker option").into());
            }
            let mut channels = WorkerChannels::bind(Path::new(dir), role, parent, worker, true)?;
            channels.connect(Path::new(dir), role, true)?;
            pai_voice::ring_worker::run_continuous(
                channels,
                parent,
                pai_voice::ring_worker::RingOptions {
                    resting: ceiling,
                    bus_root: bus_root.as_deref(),
                    eye,
                    eye_strong,
                    head_touch,
                    light_requests,
                    light_keep,
                    output_caps,
                    capture_barrier: pai_voice::ring_link::capture_barrier(),
                },
            )?;
        }
        // worker privacy DIR PARENT WORKER --controls-root ROOT [--no-slide]
        [command,role,dir,parent,worker,flags @ ..] if command=="worker" && role=="privacy" && flags.first().is_some_and(|flag| flag==pai_voice::privacy_bus::ROOT_FLAG) => {
            let parent=parse_boot(parent)?;
            let worker=parse_boot(worker)?;
            let (root,route,ride)=pai_voice::privacy_bus::worker_route(flags)?;
            let mut channels=WorkerChannels::bind(Path::new(dir),role,parent,worker,true)?;
            channels.connect(Path::new(dir),role,true)?;
            pai_voice::privacy_bus::run(channels,parent,&root,route,ride)?;
        },
        #[cfg(target_os="linux")]
        [command,role,dir,parent,worker,mode,flag,root] if command=="worker" && role=="ring" && mode=="--privacy" && flag=="--bus-root" => {
            let parent=parse_boot(parent)?;
            let worker=parse_boot(worker)?;
            let root=Path::new(root);
            if !root.is_absolute() { return Err(io::Error::other("privacy indicator root must be absolute").into()); }
            let mut channels=WorkerChannels::bind(Path::new(dir),role,parent,worker,true)?;
            channels.connect(Path::new(dir),role,true)?;
            pai_voice::privacy_indicator::run(channels,parent,root,None)?;
        },
        // The same, painting by the person's kept look (#8696), with
        // PAI_PRIVACY_LIGHT=on in the voice.
        #[cfg(target_os="linux")]
        [command,role,dir,parent,worker,mode,flag,root,look_flag,look] if command=="worker" && role=="ring" && mode=="--privacy" && flag=="--bus-root" && look_flag==pai_voice::privacy_indicator::LOOK_FLAG => {
            let parent=parse_boot(parent)?;
            let worker=parse_boot(worker)?;
            let root=Path::new(root);
            let look=Path::new(look);
            if !root.is_absolute() || !look.is_absolute() { return Err(io::Error::other("privacy indicator paths must be absolute").into()); }
            let mut channels=WorkerChannels::bind(Path::new(dir),role,parent,worker,true)?;
            channels.connect(Path::new(dir),role,true)?;
            pai_voice::privacy_indicator::run(channels,parent,root,Some(look))?;
        },
        [command,role,dir,parent,worker] if command=="worker" => {
            let parent=parse_boot(parent)?;
            let worker=parse_boot(worker)?;
            let mut channels=WorkerChannels::bind(Path::new(dir),role,parent,worker,true)?;
            channels.connect(Path::new(dir),role,true)?;
            match role.as_str() {
                #[cfg(target_os="linux")]
                "privacy"=>pai_voice::physical_privacy::run(channels)?,
                #[cfg(target_os="linux")]
                "ring"=>pai_voice::ring_worker::run(channels,parent,pai_voice::ring_link::capture_barrier())?,
                "probe"=>probe(channels)?,
                _=>return Err(io::Error::other("worker is not integrated yet").into()),
            }
        },
        _=>return Err(io::Error::new(io::ErrorKind::InvalidInput,"usage: pai-voice serve PRIVATE_CONFIG.json NEW_OUTPUT [directed options except --diagnostics] | camera-inspect PRIVATE_CAMERA_CONFIG.json SECONDS NEW_REPORT.json | directed PRIVATE_CONFIG.json SECONDS NEW_OUTPUT [--controls-stop] [--controls-mute ABS_PRIVATE_RECORD] [--controls-bus-root ABS_PATH] [--camera-config ABS_PATH] [--motor-worker ABS_PATH --motor-config ABS_PATH] [--head-qualification-plan ABS_PATH --head-qualification-channel ABS_PRIVATE_DIR] [--failure-notice-dir ABS_PATH --failure-notice-language TAG] [--diagnostics] [--noise-suppression on|off] [--microphone mic1|mic2] [--turn-taking v1-baseline|vad-only|duplex] [--reference-clock fixed|capture] [--reference-recovery off|bounded] [--echo-reference as-given|steady] [--respeaker-stream cancelled|linear|chip] [--provider-continuation off|kept-start] [--playout-start-ms 0..500 | --playout-continuity] [--cue-socket ABS_PATH] [--ring-channel-ceiling 0..120] [--end-silence-ms 300..2000] [--early-end-ms 100..1000, with --provider-continuation kept-start] | directed-fixture REPLY.wav SHA256 SECONDS NEW_OUTPUT --diagnostics [--fixture-at-ms 1..60000, below SECONDS x 1000, diagnostic only: start the fixture that many ms after listening_ready, with no admitted turn] [--noise-suppression on|off] [--microphone mic1|mic2] [--turn-taking v1-baseline|vad-only|duplex] [--reference-clock fixed|capture] [--reference-recovery off|bounded] [--playout-start-ms 0..500 | --playout-continuity] [--cue-socket ABS_PATH] [--ring-channel-ceiling 0..120] | worker ROLE DIR CONTROLLER_BOOT WORKER_BOOT").into()),
    }
    Ok(())
}

fn probe(mut channels: WorkerChannels) -> Result<()> {
    use pai_voice::wire::{Control, WorkerEvent};
    channels.control.send(WorkerEvent::Ready)?;
    let mut last = pai_ipc::monotonic_us();
    loop {
        match channels.control.receive()? {
            Some(Control::Stop) => return Ok(()),
            Some(Control::Authority { .. }) => {
                last = pai_ipc::monotonic_us();
                channels.control.send(WorkerEvent::Ready)?;
            }
            Some(
                Control::StartCapture
                | Control::ConnectReference { .. }
                | Control::ProviderOutputCapacity { .. }
                | Control::RingHold { .. }
                | Control::CheckLink
                | Control::AirSaid { .. },
            ) => {
                return Err(io::Error::other("invalid probe command").into());
            }
            None => {}
        }
        if pai_ipc::monotonic_us().saturating_sub(last) > 250_000 {
            return Err(io::Error::other("controller heartbeat expired").into());
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[cfg(test)]
mod tests {
    use super::stt_check_options;

    fn options(list: &[&str]) -> Option<(u32, u32)> {
        let list = list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        stt_check_options(&list).ok()
    }

    #[test]
    fn stt_checks_options_are_rounds_then_what_is_held_within_their_bounds() {
        assert_eq!(options(&[]), Some((3, 0)));
        assert_eq!(options(&["5"]), Some((5, 0)));
        assert_eq!(options(&["--held-ms", "600"]), Some((3, 600)));
        assert_eq!(options(&["2", "--held-ms", "1600"]), Some((2, 1_600)));
        for refused in [
            &["0"][..],
            &["21"],
            &["--held-ms", "1601"],
            &["--held-ms"],
            &["2", "--held"],
            &["many"],
        ] {
            assert_eq!(options(refused), None, "{refused:?}");
        }
    }
}
