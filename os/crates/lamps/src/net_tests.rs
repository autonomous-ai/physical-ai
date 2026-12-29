use super::*;
use crate::link::{Link, Outgoing};
use std::time::Instant;

fn office() -> OnLink {
    // An office network, 198.18.20.0/23, on wlan0; a tailnet's on tailscale0.
    let table = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\n\
                 wlan0\t001412C6\t00000000\t0001\t0\t0\t0\t00FEFFFF\n\
                 tailscale0\t00004064\t00000000\t0001\t0\t0\t0\t0000C0FF\n";
    OnLink::parse(table, "", |iface| iface == "wlan0")
}

fn at(text: &str) -> SocketAddr {
    text.parse().unwrap()
}

#[test]
fn only_the_physical_lan_and_named_loopback_are_heard() {
    let real = Settings::read(None, None).unwrap();
    assert!(real.admits(at("198.18.21.7:7756"), &office()));
    for stranger in [
        "10.0.0.1:7756",
        "100.64.0.9:7756",
        "8.8.8.8:7756",
        "127.0.0.1:7756",
    ] {
        assert!(!real.admits(at(stranger), &office()), "{stranger}");
    }
    let virtual_lamp = Settings::read(Some("17801"), Some("127.0.0.1:17802")).unwrap();
    assert!(virtual_lamp.admits(at("127.0.0.1:17802"), &OnLink::default()));
    assert!(!virtual_lamp.admits(at("127.0.0.1:17803"), &OnLink::default()));
}

#[test]
fn a_message_for_all_goes_to_each_physical_network_or_the_named_lamps() {
    let real = Settings::read(Some(" 7799 "), None).unwrap();
    assert_eq!(real.targets(&office()), [at("198.18.21.255:7799")]);
    assert!(real.targets(&OnLink::default()).is_empty());
    let named = Settings::read(None, Some("127.0.0.1:17802, 127.0.0.1:17803")).unwrap();
    assert_eq!(named.port, PORT);
    assert_eq!(
        named.targets(&office()),
        [at("127.0.0.1:17802"), at("127.0.0.1:17803")]
    );
}

#[test]
fn with_only_loopback_named_it_listens_on_loopback_alone() {
    let on = |to| Settings::read(Some("17801"), to).unwrap().listens_on();
    assert_eq!(
        on(Some("127.0.0.1:17802, 127.0.0.1:17803")),
        Ipv4Addr::LOCALHOST
    );
    assert_eq!(
        on(Some("127.0.0.1:17802, 198.18.21.7:7756")),
        Ipv4Addr::UNSPECIFIED
    );
    assert_eq!(on(None), Ipv4Addr::UNSPECIFIED);
}

#[test]
fn a_port_or_address_that_cannot_be_read_stops_the_start() {
    for port in ["0", "x", "70000"] {
        assert!(Settings::read(Some(port), None).is_err(), "{port}");
    }
    assert!(Settings::read(None, Some("127.0.0.1")).is_err());
}

#[test]
fn two_lamps_on_one_host_exchange_a_message() {
    let free = || {
        UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    };
    let (a_port, b_port) = (free(), free());
    let open = |port: u16, to: u16| {
        let settings = Settings::read(Some(&port.to_string()), Some(&format!("127.0.0.1:{to}")));
        Socket::open(settings.unwrap()).unwrap()
    };
    let (a, b) = (open(a_port, b_port), open(b_port, a_port));
    let none = OnLink::default();
    let mut one = Link::new("lamp-a", "a", a.settings.targets(&none));
    let mut other = Link::new("lamp-b", "b", b.settings.targets(&none));
    let start = Instant::now();
    let message = Outgoing {
        id: "1".into(),
        to: String::new(),
        text: "hello".into(),
        data: None,
    };
    one.send(message, start).unwrap();
    let (mut heard, mut ended) = (Vec::new(), Vec::new());
    while ended.is_empty() && start.elapsed().as_secs() < 5 {
        let (out, done) = one.tick(Instant::now(), 0.0);
        ended.extend(done);
        out.iter().for_each(|d| a.send(d));
        while let Some((bytes, from)) = b.receive(&none).unwrap() {
            let (message, receipt) = other.receive(&bytes, from, Instant::now(), 0.0);
            heard.extend(message);
            receipt.iter().for_each(|d| b.send(d));
        }
        while let Some((bytes, from)) = a.receive(&none).unwrap() {
            one.receive(&bytes, from, Instant::now(), 0.0);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(heard.len(), 1);
    assert_eq!(ended[0].to, ["lamp-b"]);
}
