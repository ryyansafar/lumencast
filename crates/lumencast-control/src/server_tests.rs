use std::io::{BufReader, Cursor, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use super::*;

const TIMEOUT: Duration = Duration::from_secs(5);

/// A fake player: echoes commands, fails on "bad", answers "multi" with several lines.
fn fake_server() -> ControlServer {
    let handler: Handler = Arc::new(|line: &str| match line.trim() {
        "bad" => "error: unknown command 'bad'".to_string(),
        "multi" => "first\n.dotted\nlast".to_string(),
        other => format!("ok {other}"),
    });
    ControlServer::spawn("127.0.0.1:0", handler).expect("bind localhost")
}

fn connect(server: &ControlServer) -> (TcpStream, BufReader<TcpStream>) {
    let stream = TcpStream::connect(server.addr).expect("connect");
    stream.set_read_timeout(Some(TIMEOUT)).expect("timeout");
    let reader = BufReader::new(stream.try_clone().expect("clone"));
    (stream, reader)
}

fn read_reply(reader: &mut BufReader<TcpStream>) -> Vec<String> {
    let mut out = Vec::new();
    loop {
        match read_line_capped(reader, MAX_LINE).expect("read") {
            Line::Text(l) if l == "." => return out,
            Line::Text(l) => out.push(l),
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[test]
fn replies_end_with_a_dot_line() {
    let server = fake_server();
    let (mut s, mut r) = connect(&server);
    s.write_all(b"status\n").unwrap();
    assert_eq!(read_reply(&mut r), vec!["ok status"]);
    s.write_all(b"bad\r\nopacity 2 0.5\n").unwrap();
    assert_eq!(read_reply(&mut r), vec!["error: unknown command 'bad'"]);
    assert_eq!(read_reply(&mut r), vec!["ok opacity 2 0.5"]);
}

#[test]
fn reply_lines_starting_with_a_dot_are_stuffed() {
    let server = fake_server();
    let (mut s, mut r) = connect(&server);
    s.write_all(b"multi\n").unwrap();
    assert_eq!(read_reply(&mut r), vec!["first", "..dotted", "last"]);
    let lines = request(&server.addr.to_string(), "multi", TIMEOUT).unwrap();
    assert_eq!(lines, vec!["first", ".dotted", "last"]);
}

#[test]
fn oversized_line_is_rejected_and_connection_survives() {
    let server = fake_server();
    let (mut s, mut r) = connect(&server);
    let mut big = vec![b'x'; MAX_LINE + 10];
    big.push(b'\n');
    s.write_all(&big).unwrap();
    let reply = read_reply(&mut r);
    assert_eq!(reply.len(), 1);
    assert!(reply[0].starts_with("error: line too long"), "{reply:?}");
    s.write_all(b"status\n").unwrap();
    assert_eq!(read_reply(&mut r), vec!["ok status"]);
}

#[test]
fn line_of_exactly_max_length_is_accepted() {
    let server = fake_server();
    let (mut s, mut r) = connect(&server);
    let line = "y".repeat(MAX_LINE - 3);
    s.write_all(format!("{line}\n").as_bytes()).unwrap();
    assert_eq!(read_reply(&mut r), vec![format!("ok {line}")]);
}

#[test]
fn invalid_utf8_gets_an_error_reply() {
    let server = fake_server();
    let (mut s, mut r) = connect(&server);
    s.write_all(&[0xff, 0xfe, b'\n']).unwrap();
    assert_eq!(read_reply(&mut r), vec!["error: command is not valid UTF-8 text"]);
}

#[test]
fn several_clients_are_served_at_once() {
    let server = fake_server();
    let (mut a, mut ra) = connect(&server);
    let (mut b, mut rb) = connect(&server);
    b.write_all(b"from b\n").unwrap();
    assert_eq!(read_reply(&mut rb), vec!["ok from b"]);
    a.write_all(b"from a\n").unwrap();
    assert_eq!(read_reply(&mut ra), vec!["ok from a"]);
    let addr = server.addr.to_string();
    let threads: Vec<_> = (0..8)
        .map(|i| {
            let addr = addr.clone();
            std::thread::spawn(move || request(&addr, &format!("n{i}"), TIMEOUT).unwrap())
        })
        .collect();
    for (i, t) in threads.into_iter().enumerate() {
        assert_eq!(t.join().unwrap(), vec![format!("ok n{i}")]);
    }
}

#[test]
fn client_disconnect_mid_line_does_not_break_server() {
    let server = fake_server();
    {
        let mut s = TcpStream::connect(server.addr).unwrap();
        s.write_all(b"half a comm").unwrap();
    }
    assert_eq!(request(&server.addr.to_string(), "still alive", TIMEOUT).unwrap(), vec!["ok still alive"]);
}

#[test]
fn request_rejects_multi_line_commands() {
    let server = fake_server();
    assert!(request(&server.addr.to_string(), "a\nb", TIMEOUT).is_err());
}

#[test]
fn capped_reader_handles_eof_and_partial_lines() {
    let mut r = BufReader::with_capacity(4, Cursor::new(b"abcdefgh\nlast".to_vec()));
    assert_eq!(read_line_capped(&mut r, 100).unwrap(), Line::Text("abcdefgh".into()));
    assert_eq!(read_line_capped(&mut r, 100).unwrap(), Line::Text("last".into()));
    assert_eq!(read_line_capped(&mut r, 100).unwrap(), Line::Eof);
    let mut r = BufReader::with_capacity(4, Cursor::new(b"0123456789\nok\n".to_vec()));
    assert_eq!(read_line_capped(&mut r, 5).unwrap(), Line::TooLong);
    assert_eq!(read_line_capped(&mut r, 5).unwrap(), Line::Text("ok".into()));
    let mut rest = String::new();
    r.read_to_string(&mut rest).unwrap();
    assert!(rest.is_empty());
}

#[test]
fn encode_reply_formats_wire_text() {
    assert_eq!(encode_reply(""), ".\n");
    assert_eq!(encode_reply("a\n.b"), "a\n..b\n.\n");
}

#[test]
fn channel_handler_lets_the_owner_thread_answer() {
    let (handler, rx) = channel_handler(|| {}, TIMEOUT);
    let server = ControlServer::spawn("127.0.0.1:0", handler).expect("bind localhost");
    let owner = std::thread::spawn(move || {
        for _ in 0..2 {
            let req = rx.recv().unwrap();
            let text = format!("owner saw {}", req.line);
            req.reply(text);
        }
    });
    let addr = server.addr.to_string();
    assert_eq!(request(&addr, "one", TIMEOUT).unwrap(), vec!["owner saw one"]);
    assert_eq!(request(&addr, "two", TIMEOUT).unwrap(), vec!["owner saw two"]);
    owner.join().unwrap();
    assert_eq!(request(&addr, "three", TIMEOUT).unwrap(), vec!["error: the program is shutting down"]);
}

#[test]
fn channel_handler_times_out_when_nobody_answers() {
    let (handler, _rx) = channel_handler(|| {}, Duration::from_millis(50));
    assert!(handler("status").starts_with("error: no answer in time"));
}

#[test]
fn request_tells_no_connection_timeout_and_success_apart() {
    let slow: Handler = Arc::new(|line: &str| {
        if line.trim() == "slow" {
            std::thread::sleep(Duration::from_millis(1500));
        }
        format!("ok {line}")
    });
    let server = ControlServer::spawn("127.0.0.1:0", slow).expect("bind localhost");
    let addr = server.addr.to_string();
    let short = Duration::from_millis(300);
    assert_eq!(request_checked(&addr, "status", TIMEOUT).unwrap(), vec!["ok status"]);
    assert!(matches!(request_checked(&addr, "slow", short), Err(RequestError::NoAnswer(t)) if t == short));
    // A port nothing listens on: bind one, note it, let it go.
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    assert!(matches!(request_checked(&free, "status", short), Err(RequestError::Connect(_))));
    assert!(matches!(request_checked("not an address", "status", short), Err(RequestError::Connect(_))));
}
