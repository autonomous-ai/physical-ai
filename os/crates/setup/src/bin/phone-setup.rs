//! Loopback-only test lamp. Real HTTP, form, join decision and settings files.
//! No host commands, services, radio, speaker, GPIO, or outbound connections.
use pai_setup::{
    http::{Shared, router},
    scan,
    serve::{self, Backend, Config, Files, Save},
    wifi::{self, Host},
};
use std::{
    fs, io,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
struct Root(PathBuf);
impl Root {
    fn config(&self, page: bool) -> Config {
        Config {
            listen: "127.0.0.1:5000".into(),
            marker: self.0.join("etc/setup-done"),
            credential: self.0.join("etc/credential"),
            policy_key: self.0.join("etc/jev.key"),
            name: self.0.join("etc/name"),
            country: "VN".into(),
            interface: "wlan0".into(),
            hotspot_address: "192.168.100.1".into(),
            page,
            zoneinfo: self.0.join("zoneinfo"),
            localtime: self.0.join("etc/localtime"),
            timezone_file: self.0.join("etc/timezone"),
            zone_env: self.0.join("etc/zone.env"),
            backend: self.0.join("etc/backend.json"),
            reports: self.0.join("etc/reports.json"),
            display_name: self.0.join("etc/display-name"),
            language: self.0.join("etc/setup/language"),
            own_keys: self.0.join("etc/own"),
            control_dropin: self.0.join("etc/pai-control.service.d/developer.conf"),
            agent_dropin: self.0.join("etc/pai-control.service.d/agent.conf"),
            agent_group_file: self.0.join("etc/group"),
            agent_folder: self.0.join("run/pai-agent"),
            auto_update_off: self.0.join("etc/auto-update-off"),
            speaker_boost_dropin: self
                .0
                .join("etc/pai-cmedia-speaker.service.d/zzz-loudness-boost.conf"),
            quiet_hours: self.0.join("etc/quiet-hours"),
            consent: self.0.join("var/consent"),
            privacy_light: self.0.join("var/light/privacy.json"),
            web_start: vec![],
            web_stop: vec![],
            free_port: vec![],
            light: false,
        }
    }
}

struct Disk<'a>(Files<'a>);
impl Save for Disk<'_> {
    fn credential(&mut self, s: &str) -> io::Result<()> {
        self.0.credential(s)
    }
    fn name(&mut self, s: &str) -> io::Result<()> {
        self.0.name(s)
    }
    fn timezone(&mut self, s: &str) -> io::Result<()> {
        self.0.timezone(s)
    }
    fn backend(&mut self, b: &Backend) -> io::Result<()> {
        self.0.backend(b)
    }
    fn reports(&mut self, v: bool) -> io::Result<()> {
        self.0.reports(v)
    }
    fn kept_reports(&self) -> bool {
        self.0.kept_reports()
    }
    fn first_meeting(&mut self) {
        self.0.first_meeting()
    }
    fn marker(&mut self) -> io::Result<()> {
        self.0.marker()
    }
}

#[derive(Clone)]
struct Radio {
    ssid: String,
    expected: String,
    path: PathBuf,
    elapsed: u64,
    delay_ms: u64,
    // On the first attempt only, the network disappears between
    // association and the internet check. The production join owns retries.
    outage_end_ms: Option<u64>,
}
impl Radio {
    fn absent(&self) -> bool {
        self.outage_end_ms
            .is_some_and(|end| (2_000..end).contains(&self.elapsed))
    }
}
impl Host for Radio {
    fn read_conf(&mut self) -> io::Result<Option<Vec<u8>>> {
        if !self.path.exists() {
            return Ok(None);
        }
        Ok(Some(fs::read(&self.path)?))
    }
    fn write_conf(&mut self, bytes: Option<&[u8]>) -> io::Result<()> {
        fs::write(&self.path, bytes.unwrap_or_default())
    }
    fn station(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn hotspot(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn internet(&mut self) -> bool {
        if self.outage_end_ms.is_some() && self.elapsed == 1_000 {
            fs::write(self.path.with_file_name("associated"), b"yes").unwrap();
        }
        if self.absent() {
            fs::write(self.path.with_file_name("lost"), self.elapsed.to_string()).unwrap();
            return false;
        }
        self.elapsed >= self.delay_ms
            && fs::read_to_string(&self.path).ok().as_ref() == Some(&self.expected)
    }
    fn current_ssid(&mut self) -> Option<String> {
        if self.outage_end_ms.is_some() && self.elapsed == 1_000 {
            return Some(self.ssid.clone());
        }
        self.internet().then(|| self.ssid.clone())
    }
    fn has_station_ip(&mut self) -> bool {
        self.internet()
    }
    fn wpa_state(&mut self) -> String {
        if self.outage_end_ms.is_some() && self.elapsed == 1_000 {
            "COMPLETED".into()
        } else {
            "SCANNING".into()
        }
    }
    fn wpa_events(&mut self) -> Vec<String> {
        if self.absent() {
            vec!["CTRL-EVENT-NETWORK-NOT-FOUND".into()]
        } else if fs::read_to_string(&self.path).ok().as_ref() == Some(&self.expected) {
            vec![]
        } else {
            vec!["wlan0: WPA: 4-Way Handshake failed - pre-shared key may be incorrect".into(); 2]
        }
    }
    fn now_ms(&mut self) -> u64 {
        self.elapsed
    }
    fn sleep(&mut self, duration: Duration) {
        self.elapsed += duration.as_millis() as u64;
        thread::sleep(duration)
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let root = Root(PathBuf::from(args.next().unwrap()).canonicalize().unwrap());
    let seed: u32 = args.next().unwrap().parse().unwrap();
    let port: u16 = args.next().unwrap().parse().unwrap();
    let ssid = format!("Fictional Lamp {seed}");
    let mut config = root.config(true);
    fs::create_dir_all(root.0.join("etc")).unwrap();
    config.zoneinfo = PathBuf::from("/usr/share/zoneinfo");
    assert!(!config.marker.exists());
    let mut radio = Radio {
        expected: wifi::wpa_conf(&config.country, &ssid, &format!("fiction-{seed}-only")).unwrap(),
        ssid: ssid.clone(),
        path: root.0.join("test-radio"),
        elapsed: 0,
        delay_ms: args.next().unwrap().parse().unwrap(),
        outage_end_ms: args.next().map(|s| s.parse().unwrap()),
    };
    let mut status = serve::start(
        &config,
        &mut radio,
        |_| unreachable!(),
        || "lamp-test".into(),
        |_| {},
    )
    .unwrap();
    status.share_reports = serve::kept_share_reports(&config.reports);
    let status = Arc::new(Mutex::new(status));
    let begin = Arc::clone(&status);
    let disk = config.clone();
    let app = router(Arc::new(Shared {
        config,
        status: Arc::clone(&status),
        scanned: Mutex::default(),
        last_good: Mutex::default(),
        scan: Box::new(move || {
            Ok(scan::parse(&format!(
                "BSS 02:00:00:00:00:01\nSSID: Test alternative\nsignal: -35.0 dBm\nBSS 02:00:00:00:00:02\nSSID: {ssid}\nsignal: -50.0 dBm\nBSS 02:00:00:00:00:03\nSSID: {ssid}\nsignal: -70.0 dBm\n"
            )))
        }),
        start: Box::new(move |accepted| {
            let (mut host, config, status) = (radio.clone(), disk.clone(), Arc::clone(&begin));
            if host.path.with_file_name("lost").exists() {
                host.outage_end_ms = None;
            }
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(2));
                serve::run(
                    &status,
                    &accepted,
                    &config.country,
                    &mut host,
                    &mut Disk(Files(&config)),
                    || None,
                );
            });
        }),
    }));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .unwrap();
    println!("{}", listener.local_addr().unwrap().port());
    axum::serve(listener, app).await.unwrap();
}
