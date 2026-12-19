//! End-to-end encrypted protocol test: starts the HKM DISPLAY CONSOLE TCP server,
//! verifies plaintext viewers are rejected when encryption is required, verifies
//! wrong-password rejection inside the encrypted ECDH P-256 + AES-256-GCM channel,
//! receives an encrypted binary JPEG frame, sends encrypted Stats ack + Bye, and
//! confirms clean viewer removal.

use display_console::backend;
use display_console::crypto::{channel_bound_proof, random_nonce_hex, EphemeralKeyPair};
use display_console::protocol::{Message, FRAME_TAG_JSON, FRAME_TAG_VIDEO};
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn main() {
    let shared = backend::ServerShared {
        inner: Arc::new(Mutex::new(Default::default())),
    };
    let password = Arc::new(Mutex::new("A1B2C3D4E5F60718".to_string()));
    let handle = backend::start_server(shared.clone(), password.clone()).expect("start server");
    let sock = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), handle.bound_port);

    // 1. Plaintext viewer must be rejected by default.
    {
        let mut plain = TcpStream::connect(sock).expect("connect plain");
        plain
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut br = BufReader::new(plain.try_clone().unwrap());
        let hello = Message::Hello {
            protocol: display_console::protocol::PROTOCOL.to_string(),
            client_id: "plain-client".to_string(),
            description: "Plaintext Test".to_string(),
            os: "Windows".to_string(),
            version: backend::APP_VERSION.to_string(),
            monitor_id: None,
            binary_frames: true,
            audio_port: 0,
            e2ee: false,
            client_pub: None,
            client_nonce: None,
        };
        plain
            .write_all(&display_console::protocol::encode(&hello))
            .unwrap();
        plain.flush().unwrap();
        let mut line = String::new();
        br.read_line(&mut line).unwrap();
        match display_console::protocol::decode(line.trim()).unwrap() {
            Message::Error { message } => {
                assert!(message.to_lowercase().contains("encrypt"));
                println!("plaintext viewer rejected ok");
            }
            other => panic!("expected Error rejecting plaintext, got {other:?}"),
        }
    }

    // 2. Wrong password rejected inside encrypted ECDH P-256 + AES-256-GCM channel.
    {
        let mut bad = TcpStream::connect(sock).expect("connect bad pw");
        bad.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut br = BufReader::new(bad.try_clone().unwrap());
        let kp = EphemeralKeyPair::generate().unwrap();
        let c_pub = kp.public_b64.clone();
        let c_nonce = random_nonce_hex().unwrap();
        let hello = Message::Hello {
            protocol: display_console::protocol::PROTOCOL.to_string(),
            client_id: "bad-pw-client".to_string(),
            description: "Bad Auth Test".to_string(),
            os: "Windows".to_string(),
            version: backend::APP_VERSION.to_string(),
            monitor_id: None,
            binary_frames: true,
            audio_port: 0,
            e2ee: true,
            client_pub: Some(c_pub.clone()),
            client_nonce: Some(c_nonce.clone()),
        };
        bad.write_all(&display_console::protocol::encode(&hello))
            .unwrap();
        bad.flush().unwrap();
        let mut line = String::new();
        br.read_line(&mut line).unwrap();
        let (salt, s_pub) = match display_console::protocol::decode(line.trim()).unwrap() {
            Message::Challenge {
                salt,
                e2ee: true,
                server_pub: Some(sp),
                ..
            } => (salt, sp),
            other => panic!("expected encrypted Challenge, got {other:?}"),
        };
        let mut crypto = kp
            .derive_session(false, &salt, &c_nonce, &c_pub, &s_pub)
            .unwrap();
        let wrong_proof = channel_bound_proof(&salt, "0000000000000000", &s_pub, &c_pub);
        let auth_json = serde_json::to_vec(&Message::Auth { proof: wrong_proof }).unwrap();
        crypto
            .tx
            .write_record(&mut bad, FRAME_TAG_JSON, &auth_json)
            .unwrap();
        let (tag, payload) = crypto.rx.read_record(&mut br, 65536).unwrap().unwrap();
        assert_eq!(tag, FRAME_TAG_JSON);
        match display_console::protocol::decode(std::str::from_utf8(&payload).unwrap().trim())
            .unwrap()
        {
            Message::AuthResult { ok: false, .. } => {
                println!("wrong password rejected inside E2EE ok")
            }
            other => panic!("expected AuthResult ok=false, got {other:?}"),
        }
    }

    // 3. Valid encrypted E2EE viewer flow.
    let mut stream = TcpStream::connect(sock).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(12)))
        .unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let client_id = "integration-client".to_string();
    let kp = EphemeralKeyPair::generate().unwrap();
    let c_pub = kp.public_b64.clone();
    let c_nonce = random_nonce_hex().unwrap();

    let hello = Message::Hello {
        protocol: display_console::protocol::PROTOCOL.to_string(),
        client_id: client_id.clone(),
        description: "Integration Test".to_string(),
        os: "Windows".to_string(),
        version: backend::APP_VERSION.to_string(),
        monitor_id: None,
        binary_frames: true,
        audio_port: 0,
        e2ee: true,
        client_pub: Some(c_pub.clone()),
        client_nonce: Some(c_nonce.clone()),
    };
    stream
        .write_all(&display_console::protocol::encode(&hello))
        .unwrap();
    stream.flush().unwrap();

    let mut line = String::new();
    reader.read_line(&mut line).expect("read challenge");
    let (salt, server_name, s_pub) = match display_console::protocol::decode(line.trim()).unwrap() {
        Message::Challenge {
            salt,
            server_name,
            e2ee: true,
            server_pub: Some(sp),
            ..
        } => (salt, server_name, sp),
        other => panic!("expected encrypted challenge, got {other:?}"),
    };
    let mut crypto = kp
        .derive_session(false, &salt, &c_nonce, &c_pub, &s_pub)
        .unwrap();
    println!(
        "encrypted challenge ok, server_name={server_name}, sas={}",
        crypto.sas
    );

    let proof = channel_bound_proof(&salt, "A1B2C3D4E5F60718", &s_pub, &c_pub);
    let auth_json = serde_json::to_vec(&Message::Auth { proof }).unwrap();
    crypto
        .tx
        .write_record(&mut stream, FRAME_TAG_JSON, &auth_json)
        .unwrap();
    let (tag, payload) = crypto.rx.read_record(&mut reader, 65536).unwrap().unwrap();
    assert_eq!(tag, FRAME_TAG_JSON);
    match display_console::protocol::decode(std::str::from_utf8(&payload).unwrap().trim()).unwrap()
    {
        Message::AuthResult { ok: true, .. } => println!("auth ok"),
        other => panic!("expected auth ok, got {other:?}"),
    }

    let (tag, payload) = crypto.rx.read_record(&mut reader, 65536).unwrap().unwrap();
    assert_eq!(tag, FRAME_TAG_JSON);
    let (w, h, fps, monitors, enc, sas) =
        match display_console::protocol::decode(std::str::from_utf8(&payload).unwrap().trim())
            .unwrap()
        {
            Message::Session {
                width,
                height,
                fps,
                monitors,
                encrypted,
                sas,
                ..
            } => (width, height, fps, monitors, encrypted, sas),
            other => panic!("expected session, got {other:?}"),
        };
    assert!(enc, "session must be marked encrypted");
    assert_eq!(sas.as_deref(), Some(crypto.sas.as_str()));
    println!(
        "session ok: {w}x{h} @ {fps} fps ({} monitor(s), encrypted={enc})",
        monitors.len()
    );

    let (tag, payload) = crypto
        .rx
        .read_record(&mut reader, 32 * 1024 * 1024)
        .unwrap()
        .unwrap();
    assert_eq!(tag, FRAME_TAG_VIDEO);
    assert!(payload.len() > 1012, "frame too small: {}", payload.len());
    let seq = u64::from_be_bytes(payload[0..8].try_into().unwrap());
    let jpeg = &payload[12..];
    assert_eq!(&jpeg[0..2], &[0xFF, 0xD8]);
    println!("encrypted video frame ok: seq={seq}, {} bytes", jpeg.len());

    let stats_json = serde_json::to_vec(&Message::Stats {
        client_id: client_id.clone(),
        frames_received: 1,
        bytes_received: jpeg.len() as u64,
        latency_ms: 0.0,
        ack_seq: seq,
    })
    .unwrap();
    crypto
        .tx
        .write_record(&mut stream, FRAME_TAG_JSON, &stats_json)
        .unwrap();

    let bye_json = serde_json::to_vec(&Message::Bye {
        reason: "test done".to_string(),
    })
    .unwrap();
    crypto
        .tx
        .write_record(&mut stream, FRAME_TAG_JSON, &bye_json)
        .unwrap();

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
