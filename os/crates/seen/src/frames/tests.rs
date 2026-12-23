use super::*;
use std::collections::VecDeque;

/// The lineages of one `camera/image` publisher: `session` 1 is the first
/// open, each later one another close and open of the camera.
pub(crate) fn lineage(session: u64) -> Lineage {
    Lineage {
        boot: "0123456789abcdef0123456789abcdef".into(),
        session,
    }
}

/// The camera's own 640x480 JPEG under `lineage`, captured at 1 ms.
pub(crate) fn meta(lineage: Lineage) -> Frame {
    Frame {
        request: 1,
        lineage,
        format: *b"MJPG",
        width: 640,
        height: 480,
        dequeue_completed_at_us: 1_000,
    }
}

fn jpeg(len: usize) -> Vec<u8> {
    let mut bytes = vec![7; len];
    bytes[..2].copy_from_slice(&[0xff, 0xd8]);
    bytes[len - 2..].copy_from_slice(&[0xff, 0xd9]);
    bytes
}

/// The camera's end, as told.
#[derive(Default)]
pub(crate) struct Fake {
    connected: bool,
    refuse: bool,
    outstanding: Option<u64>,
    requests: u64,
    frames: VecDeque<io::Result<Frame>>,
    disconnects: u64,
    max_ages: Vec<u32>,
}

impl Source for Fake {
    fn connected(&self) -> bool {
        self.connected
    }
    fn connect(&mut self) -> io::Result<bool> {
        self.connected = !self.refuse;
        Ok(self.connected)
    }
    fn outstanding(&self) -> Option<u64> {
        self.outstanding
    }
    fn request(&mut self, max_age_us: u32) -> io::Result<u64> {
        assert!(self.outstanding.is_none(), "one request at a time");
        assert!(self.connected);
        self.max_ages.push(max_age_us);
        self.requests += 1;
        self.outstanding = Some(self.requests);
        Ok(self.requests)
    }
    fn poll(&mut self, jpeg_out: &mut Vec<u8>) -> io::Result<Option<Frame>> {
        if self.outstanding.is_none() {
            return Ok(None);
        }
        match self.frames.pop_front() {
            None => Ok(None),
            Some(Ok(meta)) => {
                *jpeg_out = jpeg(64);
                self.outstanding = None;
                Ok(Some(meta))
            }
            Some(Err(error)) => {
                self.disconnect();
                Err(error)
            }
        }
    }
    fn disconnect(&mut self) {
        self.connected = false;
        self.outstanding = None;
        self.disconnects += 1;
    }
}

/// A sink that keeps how many frames and bytes it was lent, never the bytes.
#[derive(Default)]
struct Count {
    frames: usize,
    bytes: usize,
}

impl Sink for Count {
    fn frame(&mut self, _: u64, _: &Frame, jpeg: &[u8]) {
        self.frames += 1;
        self.bytes += jpeg.len();
    }
}

#[test]
fn a_closed_gate_asks_nothing_and_holds_nothing() {
    let mut taker = Taker::new(Fake::default());
    let mut sink = Count::default();
    for step in 0..5 {
        assert_eq!(
            taker.step(Err(Closed::NoOptIn), step * EVERY_US, &mut sink),
            Step::Idle
        );
    }
    assert!(!taker.holds_anything());
    assert_eq!(taker.source.requests, 0, "nothing asked of the camera");
    assert_eq!(sink.frames, 0);
}

#[test]
fn an_open_gate_asks_once_copies_hands_and_wipes() {
    let mut taker = Taker::new(Fake::default());
    let mut sink = Count::default();
    assert_eq!(taker.step(Ok(()), 0, &mut sink), Step::Requested);
    // One request at a time: no second while one is out.
    assert_eq!(taker.step(Ok(()), 1, &mut sink), Step::Idle);
    assert_eq!(taker.source.requests, 1);
    taker.source.frames.push_back(Ok(meta(lineage(1))));
    assert_eq!(taker.step(Ok(()), 2, &mut sink), Step::Handed);
    assert_eq!((sink.frames, sink.bytes), (1, 64));
    assert!(taker.jpeg.is_empty(), "the copy is wiped once handed");
    // The next request waits its time.
    assert_eq!(taker.step(Ok(()), 3, &mut sink), Step::Idle);
    assert_eq!(taker.step(Ok(()), 2 + EVERY_US, &mut sink), Step::Requested);
    assert_eq!(taker.counts().handed, 1);
    assert_eq!(taker.counts().requested, 2);
}

#[test]
fn the_gate_closing_with_a_request_out_drops_everything() {
    for closed in [
        Closed::NoOptIn,
        Closed::PrivacyClosed,
        Closed::PrivacyUnknown,
        Closed::Nobody,
        Closed::PresenceUnknown,
        Closed::Asleep,
    ] {
        let mut taker = Taker::new(Fake::default());
        let mut sink = Count::default();
        assert_eq!(taker.step(Ok(()), 0, &mut sink), Step::Requested);
        taker.source.frames.push_back(Ok(meta(lineage(1))));
        // The frame is never read: the gate closed first.
        assert_eq!(taker.step(Err(closed), 1, &mut sink), Step::Dropped(closed));
        assert!(!taker.holds_anything(), "{closed:?}");
        assert_eq!(sink.frames, 0, "{closed:?}");
        assert_eq!(taker.source.disconnects, 1);
    }
}

#[test]
fn a_frame_under_another_lineage_is_dropped_with_everything() {
    let mut taker = Taker::new(Fake::default());
    let mut sink = Count::default();
    taker.step(Ok(()), 0, &mut sink);
    taker.source.frames.push_back(Ok(meta(lineage(1))));
    assert_eq!(taker.step(Ok(()), 1, &mut sink), Step::Handed);
    taker.step(Ok(()), 1 + EVERY_US, &mut sink);
    // The camera closed and opened again between: a new lineage.
    taker.source.frames.push_back(Ok(meta(lineage(2))));
    assert_ne!(lineage(1), lineage(2));
    assert_eq!(
        taker.step(Ok(()), 2 + EVERY_US, &mut sink),
        Step::GrantChanged
    );
    assert_eq!(sink.frames, 1, "the second frame never reaches the sink");
    assert!(!taker.holds_anything());
    assert!(taker.jpeg.is_empty());
}

#[test]
fn a_camera_that_fails_drops_everything() {
    let mut taker = Taker::new(Fake::default());
    let mut sink = Count::default();
    taker.step(Ok(()), 0, &mut sink);
    taker.source.frames.push_back(Ok(meta(lineage(1))));
    taker.step(Ok(()), 1, &mut sink);
    taker.step(Ok(()), 1 + EVERY_US, &mut sink);
    taker.source.frames.push_back(Err(io::Error::new(
        io::ErrorKind::UnexpectedEof,
        "the camera closed",
    )));
    assert_eq!(taker.step(Ok(()), 2 + EVERY_US, &mut sink), Step::Lost);
    assert!(!taker.holds_anything());
    assert_eq!(taker.counts().lost, 1);
}

#[test]
fn no_camera_listening_asks_nothing() {
    let mut taker = Taker::new(Fake {
        refuse: true,
        ..Fake::default()
    });
    let mut sink = Count::default();
    assert_eq!(taker.step(Ok(()), 0, &mut sink), Step::Idle);
    assert_eq!(taker.source.requests, 0);
}
