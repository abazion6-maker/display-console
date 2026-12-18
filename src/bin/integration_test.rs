//! End-to-end protocol test: starts the console's TCP server with a known
//! password, connects as a viewer client, completes the handshake and reads
//! at least one JPEG frame. This verifies the viewer connection path that the
//! person asked about ("how do we connect to the viewer").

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

    // Viewer client flow
    let sock = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), display_console::protocol::tcp_port());
    let mut stream = TcpStream::connect(sock).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let client_id = "integration-client".to_string();

    // Hello
    let hello = Message::Hello {
        protocol: display_console::protocol::PROTOCOL.to_string(),
        client_id: client_id.clone(),
        description: "Integration Test".to_string(),
        os: "Windows".to_string(),
        version: backend::APP_VERSION.to_string(),
    };
    stream.write_all(&display_console::protocol::encode(&hello)).unwrap();
    stream.flush().unwrap();

    // Challenge
    let mut line = String::new();
    reader.read_line(&mut line).expect("read challenge");
    let challenge = display_console::protocol::decode(line.trim()).expect("decode challenge");
    let (salt, server_name) = match challenge {
        Message::Challenge { salt, server_name, .. } => (salt, server_name),
        _ => panic!("expected challenge, got {challenge:?}"),
    };
    assert!(!server_name.is_empty(), "server name empty");
    println!("challenge ok, server_name={server_name}");

    // Auth with the known password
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
        Message::AuthResult { ok: false, message, .. } => panic!("auth failed: {message}"),
        _ => panic!("expected auth result, got {auth:?}"),
    }

    // Session
    let mut line = String::new();
    reader.read_line(&mut line).expect("read session");
    let session = display_console::protocol::decode(line.trim()).expect("decode session");
    let (w, h, fps) = match session {
        Message::Session { width, height, fps, .. } => (width, height, fps),
        _ => panic!("expected session, got {session:?}"),
    };
    assert!(w > 0 && h > 0, "bad session geometry {w}x{h}");
    println!("session ok: {w}x{h} @ {fps} fps");

    // Read one frame
    let mut frame_line = String::new();
    reader.read_line(&mut frame_line).expect("read frame");
    let frame = display_console::protocol::decode(frame_line.trim()).expect("decode frame");
    match frame {
        Message::Frame { jpeg_b64, .. } => {
            let bytes = backend::base64_decode(&jpeg_b64);
            assert!(bytes.len() > 1000, "frame too small: {}", bytes.len());
            println!("frame ok: {} bytes", bytes.len());
        }
        _ => panic!("expected frame, got {frame:?}"),
    }

    // Bye
    stream
        .write_all(&display_console::protocol::encode(&Message::Bye {
            reason: "test done".to_string(),
        }))
        .unwrap();
    handle.stop();
    println!("INTEGRATION TEST PASSED");
}
