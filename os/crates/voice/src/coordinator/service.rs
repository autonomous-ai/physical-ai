//! The outer service owns no audio. Only a verified physical/software mute, or
//! on the Controls route a switch that cannot be read (closed, #795) or a
//! gate that holds capture shut (`gate_senses`), may create another runtime;
//! faults and cleanup failures never become retries.
use super::*;
use crate::service_privacy::{GateShut, PhysicalMute, SoftwareMute, WaitOutcome, is_unavailable};

/// What earlier runs kept, made ready once before the first wait: the owner's file ([`crate::owner::take_left`]) and
/// the consent folder ([`crate::consent_kept::start`]).
pub(super) fn start_kept() {
    let kept = Path::new(crate::owner::FILE);
    crate::owner::take_left(kept);
    crate::consent_kept::start(
        Path::new(pai_msgs::consent::FOLDER),
        kept,
        pai_msgs::consent::noticing_by_default(),
        crate::consent_kept::consent_group(),
    );
}

pub(super) fn supervise(
    trace: &mut SessionState,
    cues: &mut Option<CueSink>,
    termination: &Termination,
    mut wait: impl FnMut(&mut SessionState, &mut Option<CueSink>) -> Result<WaitOutcome>,
    mut active: impl FnMut(&mut SessionState, &mut Option<CueSink>) -> Result<()>,
) -> Result<()> {
    let mut cycle = 0u64;
    loop {
        if termination.signal_name().is_some() {
            return Ok(());
        }
        record(
            trace,
            json!({"kind":"service_waiting_for_privacy","at_us":monotonic_us(),"next_cycle":cycle.checked_add(1),"audio_workers_open":false}),
        )?;
        flush_cues(trace, cues);
        match wait(trace, cues)? {
            WaitOutcome::Stopped => return Ok(()),
            WaitOutcome::Allowed => {}
        }
        if termination.signal_name().is_some() {
            return Ok(());
        }
        cycle = cycle
            .checked_add(1)
            .ok_or_else(|| io::Error::other("service cycle overflow"))?;
        // The previous rig has been closed and reaped. New boots cannot settle
        // old commands. One logger/queue remains for the whole service invocation.
        trace.receipts = Default::default();
        record(
            trace,
            json!({"kind":"service_cycle_start","at_us":monotonic_us(),"cycle":cycle,"fresh_runtime_required":true,"context_continuity_claimed":false}),
        )?;
        match active(trace, cues) {
            Ok(()) => return Ok(()),
            Err(error)
                if error.downcast_ref::<PhysicalMute>().is_some()
                    || error.downcast_ref::<SoftwareMute>().is_some() =>
            {
                // This branch is reachable only after verified runtime cleanup:
                // service_privacy::finish strips the mute token on cleanup fault.
                let (reason, observed_at_us) =
                    if let Some(mute) = error.downcast_ref::<SoftwareMute>() {
                        let reason = if mute.asleep {
                            "head_sleep"
                        } else {
                            "software_muted"
                        };
                        (reason, mute.observed_at_us)
                    } else {
                        (
                            "physical_muted",
                            error
                                .downcast_ref::<PhysicalMute>()
                                .expect("matched a physical or software mute")
                                .observed_at_us,
                        )
                    };
                record(
                    trace,
                    json!({"kind":"service_cycle_muted","at_us":monotonic_us(),"cycle":cycle,"reason":reason,"observed_at_us":observed_at_us,"cleanup_verified":true}),
                )?;
                flush_cues(trace, cues);
            }
            // The gate held capture shut (`gate_senses`): the microphones and
            // the camera closed as for a mute, and the wait opens again only
            // on a fresh open from `pai-gate`. A failed cleanup is never
            // this: `service_privacy::finish` strips the token.
            Err(error) if error.downcast_ref::<GateShut>().is_some() => {
                let shut = error
                    .downcast_ref::<GateShut>()
                    .expect("matched a gate shut");
                eprintln!("pai-voice: microphones and camera closed: {shut}");
                record(
                    trace,
                    json!({"kind":"service_cycle_muted","at_us":monotonic_us(),"cycle":cycle,"reason":"gate_shut","gate":shut.word,"observed_at_us":shut.observed_at_us,"cleanup_verified":true}),
                )?;
                flush_cues(trace, cues);
            }
            // The switch could not be read: the microphones are closed and
            // the wait reads it again. A failed cleanup is never this.
            Err(error) if is_unavailable(&*error) => {
                eprintln!("pai-voice: microphones closed until the switch can be read: {error}");
                // The privacy worker distinguishes timing faults from other failures (#9142).
                let why = error.to_string();
                let reason = if why.contains(&format!(
                    "{}{}:",
                    crate::privacy_bus::UNREADABLE,
                    crate::privacy_bus::PRIVACY_LATE
                )) {
                    crate::privacy_bus::PRIVACY_LATE
                } else {
                    "privacy_unreadable"
                };
                record(
                    trace,
                    json!({"kind":"service_cycle_muted","at_us":monotonic_us(),"cycle":cycle,"reason":reason,"why":why,"cleanup_verified":true}),
                )?;
                flush_cues(trace, cues);
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// The first builder on #795 (13:50): with the Controls privacy route
    /// on, the red breath is the hardware switch's and the asleep face stays
    /// off, so the two never write the ring at once.
    #[test]
    fn the_asleep_face_stays_off_with_the_controls_privacy_route() {
        assert!(super::super::asleep_face_allowed(true, false));
        assert!(!super::super::asleep_face_allowed(true, true));
        assert!(!super::super::asleep_face_allowed(false, false));
        assert!(!super::super::asleep_face_allowed(false, true));
    }

    /// A lamp with no slide (`PAI_PRIVACY_CONTROLS=no-slide`): its wait
    /// paints no physical-mute indication, so its ring is as with the route
    /// off: the asleep face and the tap face both show.
    /// With a slide (`on`) they stay off, as before.
    #[test]
    fn the_ring_of_a_lamp_with_no_slide_is_as_with_the_route_off() {
        use super::super::{asleep_face_allowed, privacy_ring, tap_face_allowed};
        use crate::privacy_bus::Route;
        assert!(!privacy_ring(None));
        assert!(privacy_ring(Some(Route::Slide)));
        assert!(!privacy_ring(Some(Route::NoSlide)));
        let no_slide = privacy_ring(Some(Route::NoSlide));
        assert!(asleep_face_allowed(true, no_slide));
        assert!(tap_face_allowed(true, false, no_slide));
        let slide = privacy_ring(Some(Route::Slide));
        assert!(!asleep_face_allowed(true, slide));
        assert!(!tap_face_allowed(true, false, slide));
    }

    #[test]
    fn verified_mutes_repeat_the_privacy_wait_and_record_their_actual_source() {
        // Physical, software, and software because the head put it to
        // sleep (#711).
        for (software, asleep) in [(false, false), (true, false), (true, true)] {
            let mut trace = SessionState::default();
            let waits = Cell::new(0);
            let active = Cell::new(0);
            supervise(
                &mut trace,
                &mut None,
                &Termination::inactive(),
                |_, _| {
                    waits.set(waits.get() + 1);
                    assert_eq!(waits.get(), active.get() + 1);
                    Ok(WaitOutcome::Allowed)
                },
                |_, _| {
                    active.set(active.get() + 1);
                    if active.get() == 1 {
                        let mute: Box<dyn std::error::Error + Send + Sync> = if software {
                            Box::new(SoftwareMute {
                                observed_at_us: 71,
                                asleep,
                            })
                        } else {
                            Box::new(PhysicalMute { observed_at_us: 71 })
                        };
                        crate::service_privacy::finish(Err(mute), Ok(()))
                    } else {
                        Ok(())
                    }
                },
            )
            .unwrap();
            assert_eq!((waits.get(), active.get()), (2, 2));
            let muted: Vec<_> = trace
                .iter()
                .filter(|row| row["kind"] == "service_cycle_muted")
                .collect();
            assert_eq!(muted.len(), 1);
            assert_eq!(
                muted[0]["reason"],
                match (software, asleep) {
                    (true, true) => "head_sleep",
                    (true, false) => "software_muted",
                    _ => "physical_muted",
                }
            );
            assert_eq!(muted[0]["observed_at_us"], 71);
            assert_eq!(muted[0]["cleanup_verified"], true);
        }
    }

    /// lamp-0c89's update round, 21 Oct 13:13 (#1396): Controls swapped
    /// mid-session. The conversation ends on its lapsed freshness, and the
    /// next wait's privacy worker ends at its start, before the new
    /// Controls reads the switch. The voice stays, the microphones closed,
    /// reads the switch again, and opens on the next fresh read.
    #[test]
    fn a_controls_swap_mid_session_closes_the_microphones_and_never_ends_the_voice() {
        let mut ended = Some(a_privacy_worker_ended("exit 0"));
        let mut trace = SessionState::default();
        let reads = Cell::new(0);
        let active = Cell::new(0);
        supervise(
            &mut trace,
            &mut None,
            &Termination::inactive(),
            |_, _| {
                crate::service_privacy_controls::unreadable_retried(
                    &Termination::inactive(),
                    Duration::from_millis(1),
                    || {
                        reads.set(reads.get() + 1);
                        // The second wait's first read: its worker ended.
                        let error = if reads.get() == 2 { ended.take() } else { None };
                        match error {
                            Some(error) => crate::service_privacy_controls::started(Err(error))
                                .map(|_| WaitOutcome::Allowed),
                            None => Ok(WaitOutcome::Allowed),
                        }
                    },
                    |_| Ok(()),
                )
            },
            |_, _| {
                active.set(active.get() + 1);
                if active.get() == 1 {
                    crate::service_privacy::finish(
                        Err(crate::service_privacy::unavailable(
                            "service privacy freshness lost before next observation",
                        )),
                        Ok(()),
                    )
                } else {
                    Ok(())
                }
            },
        )
        .unwrap();
        // Three reads: the first wait, the ended worker, the fresh one; and
        // the conversation again after it.
        assert_eq!((reads.get(), active.get()), (3, 2));
        assert!(ended.is_none(), "the ended worker was read");
        let muted: Vec<_> = trace
            .iter()
            .filter(|row| row["kind"] == "service_cycle_muted")
            .collect();
        assert_eq!(muted.len(), 1);
        assert_eq!(muted[0]["reason"], "privacy_unreadable");
    }

    /// A tester's lamp, 11 Nov: pai-cloud's `ready` to the app-make
    /// socket was refused 205 times over three hours while pai-voice sat
    /// in the privacy wait, the switch unreadable; the socket was bound
    /// only by a run, after the wait. Bound before the first wait (as
    /// `run_source` binds it), it answers through a closed switch, an
    /// unreadable one and the run between them.
    #[test]
    fn the_app_make_socket_answers_through_a_closed_and_an_unreadable_switch() {
        // `run_source` starts it after the say service and before the wait.
        let source = include_str!("../coordinator.rs");
        let started = source
            .find("crate::app_make::start_from_environment(crate::say::Says::parked_asks())")
            .expect("the app-make socket is started from the say service bound at start");
        let says = source.find("crate::say::Says::start(notices.recordings())");
        let waits = source.find("let supervised = service::supervise(");
        assert!(
            says.is_some_and(|says| says < started),
            "after the say service"
        );
        assert!(
            waits.is_some_and(|waits| started < waits),
            "before the wait"
        );

        // Short enough for a socket's path.
        let dir = PathBuf::from(format!("/tmp/am-wait-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app-make").join("make.sock");
        fn no_model() -> std::result::Result<crate::second_provider::net::Chat, String> {
            Err("no model here".into())
        }
        let (asks, _asked) = crate::say::OwnAsks::for_test();
        crate::app_make::serve(
            &path,
            None,
            crate::made_skill::Keeping {
                directory: dir.join("made"),
                program: dir.join("no-pack"),
                manage: dir.join("manage.sock"),
                installed: dir.join("skills"),
            },
            Some(asks),
            no_model,
            |_| true,
        )
        .unwrap();
        let ready = || {
            let mut stream = std::os::unix::net::UnixStream::connect(&path)
                .expect("the app-make socket listens");
            writeln!(stream, r#"{{"ready": {{}}}}"#).unwrap();
            let mut told = String::new();
            io::BufRead::read_line(&mut io::BufReader::new(stream), &mut told).unwrap();
            serde_json::from_str::<Value>(&told).unwrap()
        };
        let mut trace = SessionState::default();
        let waits = Cell::new(0);
        let active = Cell::new(0);
        let answered = Cell::new(0);
        supervise(
            &mut trace,
            &mut None,
            &Termination::inactive(),
            |_, _| {
                waits.set(waits.get() + 1);
                if waits.get() == 1 {
                    // The switch closed: the wait holds, the socket answers.
                    assert_eq!(ready(), json!({"ready": true}));
                    answered.set(answered.get() + 1);
                    return Ok(WaitOutcome::Allowed);
                }
                // The switch unreadable: read again, the socket answering
                // between the reads.
                let reads = Cell::new(0);
                crate::service_privacy_controls::unreadable_retried(
                    &Termination::inactive(),
                    Duration::from_millis(1),
                    || {
                        reads.set(reads.get() + 1);
                        assert_eq!(ready(), json!({"ready": true}));
                        answered.set(answered.get() + 1);
                        if reads.get() < 3 {
                            Err(crate::service_privacy::unavailable(
                                "Controls privacy freshness lost while waiting",
                            ))
                        } else {
                            Ok(WaitOutcome::Allowed)
                        }
                    },
                    |_| Ok(()),
                )
            },
            |_, _| {
                active.set(active.get() + 1);
                assert_eq!(ready(), json!({"ready": true}));
                answered.set(answered.get() + 1);
                if active.get() == 1 {
                    crate::service_privacy::finish(
                        Err(crate::service_privacy::unavailable(
                            "service privacy freshness lost before next observation",
                        )),
                        Ok(()),
                    )
                } else {
                    Ok(())
                }
            },
        )
        .unwrap();
        assert_eq!((waits.get(), active.get(), answered.get()), (2, 2, 6));
        let _ = fs::remove_dir_all(&dir);
    }

    use crate::service_privacy_controls::tests::a_privacy_worker_ended;

    /// Seventh on #1396: the conversation's own privacy worker ending
    /// cleanly at its start, on the Controls route, ends the conversation as
    /// an unreadable switch, so the voice goes back to the wait with the
    /// microphones closed and doesn't exit. On the direct GPIO route, for a
    /// worker that crashed and for another start failure, the error is as
    /// it was (the reviewer-lead's P2 on #2506).
    #[test]
    fn a_conversations_privacy_worker_ended_at_its_start_goes_back_to_the_wait() {
        let started = |error, controls| privacy_started(Err(error), controls).err().unwrap();
        assert!(is_unavailable(&started(
            a_privacy_worker_ended("exit 0"),
            true
        )));
        assert!(!is_unavailable(&started(
            a_privacy_worker_ended("exit 0"),
            false
        )));
        assert!(!is_unavailable(&started(
            a_privacy_worker_ended("exit 101"),
            true
        )));
        assert!(!is_unavailable(&started(
            a_privacy_worker_ended("kill -SEGV $$"),
            true
        )));
        let timed_out = io::Error::new(io::ErrorKind::TimedOut, "worker readiness timed out");
        assert!(!is_unavailable(&started(timed_out, true)));
        let mut trace = SessionState::default();
        let waits = Cell::new(0);
        let active = Cell::new(0);
        let mut ended = Some(a_privacy_worker_ended("exit 0"));
        supervise(
            &mut trace,
            &mut None,
            &Termination::inactive(),
            |_, _| {
                waits.set(waits.get() + 1);
                Ok(WaitOutcome::Allowed)
            },
            |_, _| {
                active.set(active.get() + 1);
                match ended.take() {
                    Some(error) => Err(started(error, true).into()),
                    None => Ok(()),
                }
            },
        )
        .unwrap();
        assert_eq!((waits.get(), active.get()), (2, 2));
        assert!(trace.iter().any(
            |row| row["kind"] == "service_cycle_muted" && row["reason"] == "privacy_unreadable"
        ));
    }

    /// #795: on the Controls route a switch that cannot be read closes the
    /// cycle; the service waits and reads again instead of ending, and says
    /// why. With its cleanup failed it still ends.
    #[test]
    fn an_unreadable_switch_repeats_the_wait_unless_its_cleanup_failed() {
        let mut trace = SessionState::default();
        let waits = Cell::new(0);
        let active = Cell::new(0);
        supervise(
            &mut trace,
            &mut None,
            &Termination::inactive(),
            |_, _| {
                waits.set(waits.get() + 1);
                Ok(WaitOutcome::Allowed)
            },
            |_, _| {
                active.set(active.get() + 1);
                if active.get() == 1 {
                    crate::service_privacy::finish(
                        Err(crate::service_privacy::unavailable(
                            "physical privacy closed or lost freshness",
                        )),
                        Ok(()),
                    )
                } else {
                    Ok(())
                }
            },
        )
        .unwrap();
        assert_eq!((waits.get(), active.get()), (2, 2));
        let muted: Vec<_> = trace
            .iter()
            .filter(|row| row["kind"] == "service_cycle_muted")
            .collect();
        assert_eq!(muted.len(), 1);
        assert_eq!(muted[0]["reason"], "privacy_unreadable");
        let error = supervise(
            &mut SessionState::default(),
            &mut None,
            &Termination::inactive(),
            |_, _| Ok(WaitOutcome::Allowed),
            |_, _| {
                crate::service_privacy::finish(
                    Err(crate::service_privacy::unavailable("no switch")),
                    Err(io::Error::other("capture still open")),
                )
            },
        )
        .unwrap_err();
        assert!(error.to_string().contains("verified cleanup failed"));
    }

    /// #9142 P3: a privacy worker that ended on a reading only late
    /// (fault `privacy switch unreadable:
    /// privacy_late: ...`, which the conversation hands on as the switch
    /// unreadable, `lost`). The service closes the cycle and waits, as for
    /// any unreadable switch, and says it as what it is: `privacy_late`, so
    /// the sim can say "this computer is too busy for the real voice" and a
    /// lamp's journal tells load from a switch it cannot read. The voice
    /// runs on: the next wait and the next conversation come.
    #[test]
    fn a_late_privacy_reading_is_said_late_and_the_service_waits_on() {
        let mut trace = SessionState::default();
        let waits = Cell::new(0);
        let active = Cell::new(0);
        supervise(
            &mut trace,
            &mut None,
            &Termination::inactive(),
            |_, _| {
                waits.set(waits.get() + 1);
                Ok(WaitOutcome::Allowed)
            },
            |_, _| {
                active.set(active.get() + 1);
                if active.get() == 1 {
                    crate::service_privacy::finish(
                        Err(crate::service_privacy::unavailable(format!(
                            "{}privacy_late: privacy controller lease expired",
                            crate::privacy_bus::UNREADABLE
                        ))),
                        Ok(()),
                    )
                } else {
                    Ok(())
                }
            },
        )
        .unwrap();
        assert_eq!((waits.get(), active.get()), (2, 2));
        let muted: Vec<_> = trace
            .iter()
            .filter(|row| row["kind"] == "service_cycle_muted")
            .collect();
        assert_eq!(muted.len(), 1);
        assert_eq!(muted[0]["reason"], "privacy_late");
        assert_eq!(muted[0]["cleanup_verified"], true);
        assert!(
            muted[0]["why"]
                .as_str()
                .is_some_and(|why| why.contains("privacy_late")),
            "{:?}",
            muted[0]
        );
    }

    #[test]
    fn software_mute_with_failed_cleanup_never_starts_a_second_wait() {
        let mut trace = SessionState::default();
        let waits = Cell::new(0);
        let active = Cell::new(0);
        let error = supervise(
            &mut trace,
            &mut None,
            &Termination::inactive(),
            |_, _| {
                waits.set(waits.get() + 1);
                assert_eq!(waits.get(), 1, "failed cleanup must not be retried");
                Ok(WaitOutcome::Allowed)
            },
            |_, _| {
                active.set(active.get() + 1);
                crate::service_privacy::finish(
                    Err(Box::new(SoftwareMute {
                        observed_at_us: 73,
                        asleep: false,
                    })),
                    Err(io::Error::other("synthetic cleanup failure")),
                )
            },
        )
        .unwrap_err();
        assert_eq!((waits.get(), active.get()), (1, 1));
        assert!(error.downcast_ref::<SoftwareMute>().is_none());
        assert!(error.to_string().contains("synthetic cleanup failure"));
        assert!(!trace.iter().any(|row| row["kind"] == "service_cycle_muted"));
    }
}
