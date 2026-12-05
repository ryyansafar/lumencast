//! The sensor bus over real sockets on ephemeral ports: UDP JSON, WebSocket and OSC round
//! trips, garbage, and ports that are already taken.

use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use lumencast_sensors::{BusConfig, DeviceStatus, Mount, SensorBus, Snapshot, SourceKind, Transport, Vec3};

/// Polls the bus until `done` holds (or fails after 3 s).
fn wait_for(bus: &SensorBus, what: &str, done: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        let snap = bus.snapshot();
        if done(&snap) {
            return snap;
        }
        assert!(Instant::now() < until, "timed out waiting for {what}: {snap:#?}");
        thread::sleep(Duration::from_millis(5));
    }
}

fn sender() -> UdpSocket {
    UdpSocket::bind("127.0.0.1:0").unwrap()
}

#[test]
fn udp_json_round_trip() {
    let mut cfg = BusConfig::local_ephemeral();
    cfg.mounts.insert("radar-1".into(), Mount::new(Vec3::new(2.0, 1.0, 0.0), 0.0, 0.0));
    let bus = SensorBus::start(cfg);
    let addr = bus.local_addr(Transport::Udp).expect("udp listener");
    assert!(addr.ip().is_loopback(), "only this computer");
    let s = sender();
    s.send_to(br#"{"type":"hello","device":"radar-1","kind":"ld2450","fw":"0.1"}"#, addr).unwrap();
    s.send_to(
        b"{\"type\":\"people\",\"device\":\"radar-1\",\"frame\":1,\"frame_space\":\"device\",\"people\":[{\"id\":1,\"x\":0.5,\"z\":2.0}]}\n{\"type\":\"value\",\"name\":\"temp\",\"value\":21.5}\n",
        addr,
    )
    .unwrap();
    let snap = wait_for(&bus, "people and value", |s| !s.people.is_empty() && s.value("radar-1", "temp").is_some());
    let radar = snap.device("radar-1").unwrap();
    assert_eq!((radar.status.clone(), radar.source, radar.messages), (DeviceStatus::Live, SourceKind::Radar, 3));
    assert_eq!(radar.mount, Some(Mount::new(Vec3::new(2.0, 1.0, 0.0), 0.0, 0.0)));
    let p = &snap.people[0].people[0];
    assert!((p.feet - Vec3::new(2.5, 0.0, 2.0)).length() < 1e-5, "{}", p.feet);
    let events = bus.take_events();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].origin.transport, Transport::Udp);

    // Garbage, NaN-ish and oversized datagrams are counted, never trusted.
    s.send_to(b"\x00\x01\x02 garbage", addr).unwrap();
    s.send_to(br#"{"type":"value","device":"radar-1","name":"temp","value":1e999}"#, addr).unwrap();
    // macOS refuses to send datagrams over 9216 bytes by default.
    s.send_to(&vec![b'{'; 9000], addr).unwrap();
    let snap = wait_for(&bus, "bad messages", |s| s.device("radar-1").is_some_and(|d| d.bad_messages == 3));
    assert!(matches!(snap.device("radar-1").unwrap().status, DeviceStatus::Error(_)));
    assert_eq!(snap.value("radar-1", "temp"), Some(21.5), "the bad value did not replace the good one");
    // The radar goes silent a second after its last valid message (error cleared first).
    s.send_to(br#"{"type":"hello","device":"radar-1","kind":"ld2450"}"#, addr).unwrap();
    wait_for(&bus, "live again", |s| s.device("radar-1").is_some_and(|d| d.status == DeviceStatus::Live));
    wait_for(&bus, "silent", |s| s.device("radar-1").is_some_and(|d| d.status == DeviceStatus::Silent));
}

#[test]
fn websocket_round_trip() {
    let bus = SensorBus::start(BusConfig::local_ephemeral());
    let addr = bus.local_addr(Transport::WebSocket).expect("websocket listener");
    let (mut ws, _) = tungstenite::connect(format!("ws://{addr}/")).unwrap();
    ws.send(tungstenite::Message::text(r#"{"type":"hello","device":"phone","kind":"browser"}"#)).unwrap();
    ws.send(tungstenite::Message::text(r#"{"type":"touch","device":"phone","surface":0,"u":0.5,"v":0.5}"#)).unwrap();
    ws.send(tungstenite::Message::text("this is not json")).unwrap();
    ws.flush().unwrap();
    let snap = wait_for(&bus, "the phone", |s| s.device("phone").is_some_and(|d| d.bad_messages == 1));
    let phone = snap.device("phone").unwrap();
    assert_eq!((phone.transport, phone.messages), (Transport::WebSocket, 2));
    let touches = bus.take_touches();
    assert_eq!(touches.len(), 1);
    assert_eq!(touches[0].touch.surface, Some(0));
    // Too large for one message: refused and the connection closed, the bus keeps running.
    let big = format!(r#"{{"type":"hello","device":"phone","fw":"{}"}}"#, "x".repeat(70_000));
    let _ = ws.send(tungstenite::Message::text(big));
    let _ = ws.flush();
    wait_for(&bus, "the oversized message", |s| s.device("phone").is_some_and(|d| d.bad_messages == 2));
    let (mut again, _) = tungstenite::connect(format!("ws://{addr}/")).unwrap();
    again.send(tungstenite::Message::text(r#"{"type":"value","device":"phone","name":"tilt","value":0.3}"#)).unwrap();
    again.flush().unwrap();
    wait_for(&bus, "the second connection", |s| s.value("phone", "tilt") == Some(0.3));
    // Not a WebSocket at all: closed without harm.
    let mut raw = TcpStream::connect(addr).unwrap();
    std::io::Write::write_all(&mut raw, b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
}

#[test]
fn osc_round_trip() {
    let bus = SensorBus::start(BusConfig::local_ephemeral());
    let addr = bus.local_addr(Transport::Osc).expect("osc listener");
    let s = sender();
    let msg = |addr: &str, args: Vec<rosc::OscType>| {
        rosc::encoder::encode(&rosc::OscPacket::Message(rosc::OscMessage { addr: addr.into(), args })).unwrap()
    };
    let people = msg(
        "/lumencast/people",
        vec!["touchdesigner".to_string().into(), 4i32.into(), 1.0f32.into(), 0.0f32.into(), 3.0f32.into()],
    );
    s.send_to(&people, addr).unwrap();
    s.send_to(&msg("/lumencast/value/knob", vec![0.75f32.into()]), addr).unwrap();
    s.send_to(b"garbage that is not osc", addr).unwrap();
    // Wait for all three datagrams (the garbage one too), so a busy machine can't race the count.
    let snap = wait_for(&bus, "osc", |s| {
        s.people.len() == 1
            && s.value("touchdesigner", "knob").is_some()
            && s.device("touchdesigner").is_some_and(|d| d.bad_messages == 1)
    });
    let td = snap.device("touchdesigner").unwrap();
    assert_eq!((td.transport, td.messages, td.bad_messages), (Transport::Osc, 2, 1));
    assert_eq!(snap.people[0].people[0].id, 4);
}

#[test]
fn a_taken_port_is_reported_and_the_rest_still_run() {
    let taken = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let cfg = BusConfig { udp_port: port, ..BusConfig::local_ephemeral() };
    let bus = SensorBus::start(cfg);
    let snap = bus.snapshot();
    let udp = snap.listeners.iter().find(|l| l.transport == Transport::Udp).unwrap();
    assert!(udp.bound.is_none() && udp.error.as_deref().is_some_and(|e| e.contains(&port.to_string())), "{udp:?}");
    assert!(bus.local_addr(Transport::Osc).is_some());
    let ws: SocketAddr = bus.local_addr(Transport::WebSocket).unwrap();
    assert!(TcpStream::connect(ws).is_ok());
}

#[test]
fn the_bus_stops_when_dropped() {
    let bus = SensorBus::start(BusConfig::local_ephemeral());
    let addr = bus.local_addr(Transport::Udp).unwrap();
    drop(bus);
    // Once the receiver has noticed, the port is free again.
    let until = Instant::now() + Duration::from_secs(2);
    while UdpSocket::bind(addr).is_err() {
        assert!(Instant::now() < until, "port {addr} still taken");
        thread::sleep(Duration::from_millis(20));
    }
}

/// Cue triggers from a show control app (OSC) and a browser (WebSocket) reach `take_cues`.
#[test]
fn cue_triggers_over_osc_and_websocket() {
    use lumencast_sensors::CueAction;
    let bus = SensorBus::start(BusConfig::local_ephemeral());
    let osc = bus.local_addr(Transport::Osc).expect("osc listener");
    let packet = |addr: &str, args: Vec<rosc::OscType>| {
        rosc::encoder::encode(&rosc::OscPacket::Message(rosc::OscMessage { addr: addr.into(), args })).unwrap()
    };
    let s = sender();
    s.send_to(&packet("/lumencast/go", vec![1.0f32.into()]), osc).unwrap();
    s.send_to(&packet("/lumencast/go", vec![0.0f32.into()]), osc).unwrap();
    s.send_to(&packet("/lumencast/cue", vec![2.5f32.into()]), osc).unwrap();
    let ws_addr = bus.local_addr(Transport::WebSocket).expect("websocket listener");
    let (mut ws, _) = tungstenite::connect(format!("ws://{ws_addr}/")).unwrap();
    ws.send(tungstenite::Message::text(r#"{"type":"cue","action":"back"}"#)).unwrap();
    ws.flush().unwrap();
    let until = Instant::now() + Duration::from_secs(3);
    let mut got = Vec::new();
    while got.len() < 3 {
        got.extend(bus.take_cues());
        assert!(Instant::now() < until, "timed out: {got:?}");
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(50));
    got.extend(bus.take_cues());
    let mut actions: Vec<(CueAction, Option<f32>, Transport)> =
        got.iter().map(|c| (c.cue.action, c.cue.number, c.origin.transport)).collect();
    actions.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(
        actions,
        [
            (CueAction::Back, None, Transport::WebSocket),
            (CueAction::Go, None, Transport::Osc),
            (CueAction::Jump, Some(2.5), Transport::Osc)
        ],
        "the button release (0) did not fire a second GO"
    );
}
