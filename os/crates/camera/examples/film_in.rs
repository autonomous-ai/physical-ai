//! What the eyes' own rpicam code takes from whatever stands at `/usr/bin/rpicam-vid` (`tools/film-for-the-eyes`): opened twice for SECONDS each at 1280 by HEIGHT,
//! as the eyes do. Counts alone. Each picture's bytes go into FOLDER, if one is given, to be held against the film.
//!
//!     film_in SECONDS HEIGHT [FOLDER]
use pai_camera::{CaptureConfig, CaptureId, OperationBudget, PortIo, SourceId, rpicam::RpicamPort};
use pai_ipc::monotonic_us;
use pai_turn_owner::{BootId, MonoTime};
use std::{num::NonZeroU64, thread, time::Duration};

fn budget(us: u64) -> OperationBudget {
    let started_at = MonoTime::from_micros(monotonic_us());
    OperationBudget {
        started_at,
        deadline: started_at.checked_add(us).unwrap(),
    }
}

fn main() {
    let mut words = std::env::args().skip(1);
    let seconds: u64 = words.next().and_then(|word| word.parse().ok()).unwrap_or(5);
    let height = words
        .next()
        .and_then(|word| word.parse().ok())
        .unwrap_or(720);
    let folder = words.next();
    let source = SourceId::new("eyes").unwrap();
    let config = CaptureConfig {
        source,
        width: 1280,
        height,
        interval: None,
        max_frame_bytes: pai_camera::MAX_FRAME_BYTES,
        buffers: 2,
    };
    let mut port = RpicamPort::new(source);
    let mut picture = vec![0; pai_camera::MAX_FRAME_BYTES];
    for epoch in 1..=2 {
        let capture = CaptureId {
            worker: BootId::new([1; 16]).unwrap(),
            epoch: NonZeroU64::new(epoch).unwrap(),
        };
        let began = monotonic_us();
        port.start(config, capture, budget(2_000_000))
            .expect("it opens");
        let opened = monotonic_us();
        let (mut got, mut last, mut longest) = (0, opened, 0);
        while monotonic_us() - opened < seconds * 1_000_000 {
            match port
                .try_frame(&mut picture, budget(250_000))
                .expect("it goes on")
            {
                Some(frame) => {
                    let now = monotonic_us();
                    (longest, last) = (longest.max(now - last), now);
                    if let Some(folder) = &folder {
                        std::fs::write(
                            format!("{folder}/{epoch}-{got:05}.jpg"),
                            &picture[..frame.bytes_used],
                        )
                        .unwrap();
                    }
                    got += 1;
                }
                None => thread::sleep(Duration::from_millis(5)),
            }
        }
        println!(
            "open {epoch}: in {} ms, {got} pictures in {seconds} s, the longest wait {} ms",
            (opened - began) / 1_000,
            longest / 1_000
        );
        port.stop(budget(250_000)).expect("it stops");
        thread::sleep(Duration::from_secs(1));
    }
}
