//! #8204: a worker that stops reading its control socket (its only thread
//! waiting on a slow call) costs a skipped renewal, never the voice.
use super::optional_ring_tests::{Peers, fixture};
use super::*;

/// Every message waiting on `peer`'s control socket read and dropped, as
/// a worker reading again after its stall reads them: a renewal stale with
/// the next behind it is passed over, and any fault fails the test.
fn read_backlog(peer: &mut WorkerChannels) {
    while peer
        .control
        .receive_renewed(Control::is_renewal)
        .expect("the backlog reads as a worker reads it")
        .is_some()
    {}
}

/// The rig with the second route alone (`PAI_VOICE_ROUTE=second`): its
/// worker in the provider's slot and no standby, so it is mandatory, as on
/// lamp-06c1 when the forget's listing stalled it.
fn second_only(directory: &SessionDirectory) -> (Rig, Peers, WorkerChannels) {
    let (mut rig, peers) = fixture(directory);
    let (second, second_peer) = Worker::command_fixture(&directory.path, "second", "exec sleep 60");
    rig.provider = second;
    (rig, peers, second_peer)
}

/// The second worker's end closed, for good. A program another test starts at
/// that moment holds a copy of it until its own code runs, and a send still
/// goes through meanwhile. So its control socket is asked, under a second
/// name that outlives the first, until nobody is behind it.
fn close(directory: &SessionDirectory, second: WorkerChannels) {
    let still = directory.path.join("still-there");
    std::fs::hard_link(directory.path.join("second.c.w"), &still).unwrap();
    drop(second);
    let asks = std::os::unix::net::UnixDatagram::unbound().unwrap();
    let started = Instant::now();
    // Refused is the one answer that says so: one still open but connected to
    // the voice is told apart by another error.
    while asks.connect(&still).map_err(|error| error.kind())
        != Err(io::ErrorKind::ConnectionRefused)
    {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "somebody still holds the closed socket"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    std::fs::remove_file(&still).unwrap();
}

/// Renewals published until the second worker's full socket has refused
/// some, as the 20 ms ticks do while it does not read: each is `Ok`.
fn fill(rig: &mut Rig, controller: &mut Controller) {
    for _ in 0..4_096 {
        let snapshot = controller.snapshot(now()).unwrap();
        rig.publish(snapshot)
            .expect("a full control socket is a skipped renewal, never an exit");
        if rig.provider.renewal_stall.skipped() >= 3 {
            return;
        }
    }
    panic!("the second worker's control socket never filled");
}

#[test]
fn a_full_control_socket_skips_the_renewal_and_the_next_tick_delivers_it() {
    let directory = SessionDirectory::create().unwrap();
    let (mut rig, mut peers, mut second) = second_only(&directory);
    let (mut controller, _, _) = super::tests::active_reply();
    fill(&mut rig, &mut controller);
    // The worker reads again: its backlog, then the next tick's renewal.
    for peer in [
        &mut second,
        &mut peers.speaker,
        &mut peers.capture,
        &mut peers.privacy,
    ] {
        read_backlog(peer);
    }
    let next = controller.snapshot(now()).unwrap();
    rig.publish(next).unwrap();
    let Some(Control::Authority { snapshot }) = second.control.receive().unwrap() else {
        panic!("the next tick's renewal reaches the worker");
    };
    assert_eq!(snapshot.revision(), next.revision());
    assert_eq!(rig.provider.renewal_stall.skipped(), 0, "the run is over");
    rig.running().unwrap();
}

#[test]
fn a_closed_control_socket_still_ends_the_voice() {
    let directory = SessionDirectory::create().unwrap();
    let (mut rig, _peers, second) = second_only(&directory);
    let (mut controller, _, _) = super::tests::active_reply();
    close(&directory, second);
    let error = rig
        .publish(controller.snapshot(now()).unwrap())
        .expect_err("a peer gone is no skipped renewal");
    assert_ne!(error.kind(), io::ErrorKind::WouldBlock);
    assert_eq!(rig.provider.renewal_stall.skipped(), 0);
}

/// Twelve's HOLD on #8210: a socket that stays full past
/// `RENEWAL_SKIPS_MOST_US` (3 s) is a worker not coming back, deadlocked
/// with its process alive. Its refusal ends the voice as before, so it
/// restarts, never a lamp deaf until someone steps in.
#[test]
fn a_control_socket_full_past_the_bound_ends_the_voice_as_before() {
    let directory = SessionDirectory::create().unwrap();
    let (mut rig, _peers, _second) = second_only(&directory);
    let (mut controller, _, _) = super::tests::active_reply();
    fill(&mut rig, &mut controller);
    // Under the bound, still skipped.
    rig.provider.renewal_stall.began_before(
        monotonic_us(),
        crate::process::RENEWAL_SKIPS_MOST_US - 100_000,
    );
    rig.publish(controller.snapshot(now()).unwrap())
        .expect("under the bound, a skipped renewal");
    // Past it, the refusal it was.
    rig.provider.renewal_stall.began_before(
        monotonic_us(),
        crate::process::RENEWAL_SKIPS_MOST_US + 1_000,
    );
    let error = rig
        .publish(controller.snapshot(now()).unwrap())
        .expect_err("a socket full past the bound ends the voice");
    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
}
