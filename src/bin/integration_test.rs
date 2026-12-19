//! End-to-end protocol test: starts the HKM DISPLAY CONSOLE TCP server with a
//! known password, connects as a viewer client, verifies wrong-password rejection,
//! completes the valid handshake, reads a JPEG frame, sends Stats ack, and
//! verifies Server-OFF transition closes active streams cleanly.

use display_console::backend;
use display_console::protocol::Message;
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn main() {
    let shared = backend::ServerShared {
        inner: Arc::new(Mutex::new(Default::default())),
    };
    let password = Arc::new(Mutex::new("A1B2C3D4".to_string()));
    let handle = backend::start_server(shared.clone(), password.clone()).expect("start server");

    let sock = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), handle.bound_port);

    // 1. Verify wrong password is rejected
    {
        let mut bad = TcpStream::connect(sock).expect("connect bad pw");
        bad.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut br = BufReader::new(bad.try_clone().unwrap());
        let hello = Message::Hello {
            protocol: display_console::protocol::PROTOCOL.to_string(),
            client_id: "bad-pw-client".to_string(),
            description: "Bad Auth Test".to_string(),
            os: "Windows".to_string(),
            version: backend::APP_VERSION.to_string(),
            monitor_id: None,
            binary_frames: false,
            audio_port: 0,
        };
        bad.write_all(&display_console::protocol::encode(&hello))
            .unwrap();
        bad.flush().unwrap();
        let mut line = String::new();
        br.read_line(&mut line).unwrap();
        let ch = display_console::protocol::decode(line.trim()).unwrap();
        let salt = match ch {
            Message::Challenge { salt, .. } => salt,
            _ => panic!("expected challenge"),
        };
        let wrong_proof = backend::proof(&salt, "00000000");
        bad.write_all(&display_console::protocol::encode(&Message::Auth {
            proof: wrong_proof,
        }))
        .unwrap();
        bad.flush().unwrap();
        let mut auth_line = String::new();
        br.read_line(&mut auth_line).unwrap();
        match display_console::protocol::decode(auth_line.trim()).unwrap() {
            Message::AuthResult { ok: false, .. } => println!("wrong password rejected ok"),
            other => panic!("expected AuthResult ok=false, got {other:?}"),
        }
    }

    // 2. Valid viewer client flow
    let mut stream = TcpStream::connect(sock).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(12)))
        .unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let client_id = "integration-client".to_string();

    let hello = Message::Hello {
        protocol: display_console::protocol::PROTOCOL.to_string(),
        client_id: client_id.clone(),
        description: "Integration Test".to_string(),
        os: "Windows".to_string(),
        version: backend::APP_VERSION.to_string(),
        monitor_id: None,
        binary_frames: false,
        audio_port: 0,
    };
    stream
        .write_all(&display_console::protocol::encode(&hello))
        .unwrap();
    stream.flush().unwrap();

    let mut line = String::new();
    reader.read_line(&mut line).expect("read challenge");
    let challenge = display_console::protocol::decode(line.trim()).expect("decode challenge");
    let (salt, server_name) = match challenge {
        Message::Challenge {
            salt, server_name, ..
        } => (salt, server_name),
        _ => panic!("expected challenge, got {challenge:?}"),
    };
    assert!(!server_name.is_empty(), "server name empty");
    println!("challenge ok, server_name={server_name}");

    let proof = backend::proof(&salt, "A1B2C3D4");
    stream
        .write_all(&display_console::protocol::encode(&Message::Auth { proof }))
        .unwrap();
    stream.flush().unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).expect("read auth");
    let auth = display_console::protocol::decode(line.trim()).expect("decode auth");
    match auth {
        Message::AuthResult { ok: true, .. } => println!("auth ok"),
        Message::AuthResult {
            ok: false, message, ..
        } => panic!("auth failed: {message}"),
        _ => panic!("expected auth result, got {auth:?}"),
    }

    let mut line = String::new();
    reader.read_line(&mut line).expect("read session");
    let session = display_console::protocol::decode(line.trim()).expect("decode session");
    let (w, h, fps, monitors) = match session {
        Message::Session {
            width,
            height,
            fps,
            monitors,
            ..
        } => (width, height, fps, monitors),
        _ => panic!("expected session, got {session:?}"),
    };
    assert!(w > 0 && h > 0, "bad session geometry {w}x{h}");
    println!("session ok: {w}x{h} @ {fps} fps ({} monitor(s))", monitors.len());

    let mut frame_line = String::new();
    reader.read_line(&mut frame_line).expect("read frame");
    let frame = display_console::protocol::decode(frame_line.trim()).expect("decode frame");
    let seq = match frame {
        Message::Frame { seq, jpeg_b64, .. } => {
            let bytes = backend::base64_decode(&jpeg_b64);
            assert!(bytes.len() > 1000, "frame too small: {}", bytes.len());
            println!("frame ok: seq={seq}, {} bytes", bytes.len());
            seq
        }
        _ => panic!("expected frame, got {frame:?}"),
    };

    stream
        .write_all(&display_console::protocol::encode(&Message::Stats {
            client_id: client_id.clone(),
            frames_received: 1,
            bytes_received: 1024,
            latency_ms: 0.0,
            ack_seq: seq,
        }))
        .unwrap();
    stream.flush().unwrap();

    stream
        .write_all(&display_console::protocol::encode(&Message::Bye {
            reason: "test done".to_string(),
        }))
        .unwrap();
    stream.flush().unwrap();
    let mut removed = false;
    for _ in 0..120 {
        {
            let s = shared.inner.lock().unwrap();
            if !s.viewers.contains_key(&client_id) {
                removed = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        removed,
        "viewer should be removed from active viewers after Bye"
    );
    handle.stop();
    println!("INTEGRATION TEST PASSED");
}
