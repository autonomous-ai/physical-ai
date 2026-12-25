use super::*;
use pai_msgs::ClockStamp;

/// A made-up photo with no face in it, in a folder of the test's own.
fn photo_file(name: &str) -> (std::path::PathBuf, Vec<u8>) {
    let dir = std::env::temp_dir().join(format!("voice-attach-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
    jpeg.resize(2_048, 9);
    let path = dir.join("0123456789abcdef");
    std::fs::write(&path, &jpeg).unwrap();
    (path, jpeg)
}

fn attach(path: &Path, kind: &str) -> AttachRef {
    AttachRef {
        path: path.to_str().unwrap().to_owned(),
        id: "0123456789abcdef".into(),
        kind: kind.into(),
        mime: if kind == "photo" {
            "image/jpeg".into()
        } else {
            "text/plain".into()
        },
        bytes: 2_048,
        sent_at: 0,
    }
}

#[test]
fn a_forget_a_closed_privacy_lease_and_30_min_let_it_go() {
    let (path, _) = photo_file("let-go");
    let t0 = Instant::now();
    // A forget: the file goes at once.
    arrive(&mut inbox(), attach(&path, "photo"), t0);
    forget();
    assert!(inbox().arrived.is_none());
    assert!(!path.exists());
    // 30 min after the conversation's last line, not before.
    let (path, _) = photo_file("let-go");
    let mut kept = Inbox::default();
    arrive(&mut kept, attach(&path, "photo"), t0);
    kept.last_line = Some(t0 + Duration::from_secs(60));
    assert_eq!(
        expire(&mut kept, t0 + Duration::from_secs(60) + KEPT_AFTER / 2),
        None
    );
    assert!(path.exists());
    assert_eq!(
        expire(&mut kept, t0 + Duration::from_secs(61) + KEPT_AFTER),
        Some("0123456789abcdef".to_owned())
    );
    assert!(!path.exists());
    // The privacy lease: closed when not permitted, read muted, or silent.
    let lease = MicrophonePrivacy {
        stamp: ClockStamp {
            clock_id: "c".into(),
            at_us: 1,
            sequence: 1,
        },
        session_id: "0".repeat(16),
        controller_boot: "1".repeat(32),
        microphone_generation: 1,
        observed_us: 1,
        expires_at_us: 2,
        permitted: true,
        physical_muted: Some(false),
        no_slide: false,
    };
    assert!(!closed(&lease, false, 0));
    assert!(!closed(&lease, true, 40), "a renewal a moment late");
    assert!(closed(&lease, true, 5_000), "no longer renewed");
    assert!(closed(
        &MicrophonePrivacy {
            permitted: false,
            ..lease.clone()
        },
        false,
        0
    ));
    assert!(closed(
        &MicrophonePrivacy {
            physical_muted: Some(true),
            ..lease
        },
        false,
        0
    ));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn only_lamp_clouds_message_for_a_file_in_its_folder_is_taken() {
    let root = std::env::temp_dir().join(format!("voice-attach-bus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut heard = bus
        .subscribe_typed(AttachRef::TOPIC, SOURCE, AttachRef::TYPE)
        .unwrap();
    let inbox_path = Path::new(AttachRef::DIR).join("0123456789abcdef");
    for (source, path, taken_it) in [
        (CLOUD, inbox_path.as_path(), true),
        ("skills", inbox_path.as_path(), false),
        (CLOUD, Path::new("/etc/0123456789abcdef"), false),
    ] {
        let mut out = bus
            .publisher_declared(AttachRef::TOPIC, &AttachRef::declaration(), source)
            .unwrap();
        out.publish_json(pai_ipc::monotonic_us(), &attach(path, "photo"))
            .unwrap();
        let message = heard.recv(Duration::from_secs(2)).unwrap().unwrap();
        assert_eq!(taken(&message).is_some(), taken_it, "{source} {path:?}");
    }
    let _ = std::fs::remove_dir_all(root);
}
