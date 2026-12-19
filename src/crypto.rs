//! Authenticated transport encryption for HKM DISPLAY CONSOLE and Display Viewer.
//!
//! Uses only audited primitives from `ring`:
//! - Key agreement: ephemeral ECDH over NIST P-256 (`secp256r1`)
//! - Key derivation: RFC 5869 HKDF-SHA256 bound to the handshake transcript
//! - Record protection: AES-256-GCM with per-direction strictly increasing 96-bit nonces
//!   and domain-separated AAD (`1` = server->client TCP, `2` = client->server TCP,
//!   `3` = server->client UDP audio)
//!
//! TCP encrypted envelope: `[0x03][len: u32 BE][seq: u64 BE][ciphertext || 16B tag]`
//! where inner plaintext is `[inner_tag: u8][payload]`.
//! UDP encrypted envelope: `[b"HKME"][seq: u32 BE][rate_khz: u8][channels: u8][0u16][ct || 16B tag]`.

use crate::backend::{base64_decode, base64_encode};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::agreement::{agree_ephemeral, EphemeralPrivateKey, UnparsedPublicKey, ECDH_P256};
use ring::hkdf::{KeyType, Salt, HKDF_SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU32, Ordering};

pub const FRAME_TAG_ENC: u8 = 0x03;
pub const AUDIO_ENC_MAGIC: &[u8; 4] = b"HKME";
pub const GCM_TAG_LEN: usize = 16;

const DIR_S2C_TCP: u8 = 1;
const DIR_C2S_TCP: u8 = 2;

const MAX_ENC_PAYLOAD: usize = 32 * 1024 * 1024 + 64;

struct RawKeyLen(usize);

impl KeyType for RawKeyLen {
    fn len(&self) -> usize {
        self.0
    }
}

/// Ephemeral P-256 keypair generated fresh for every TCP viewer connection.
pub struct EphemeralKeyPair {
    priv_key: EphemeralPrivateKey,
    pub public_b64: String,
}

impl EphemeralKeyPair {
    pub fn generate() -> Result<Self, String> {
        let rng = SystemRandom::new();
        let priv_key = EphemeralPrivateKey::generate(&ECDH_P256, &rng)
            .map_err(|_| "failed to generate ECDH P-256 keypair".to_string())?;
        let pub_bytes = priv_key
            .compute_public_key()
            .map_err(|_| "failed to compute ECDH P-256 public key".to_string())?;
        Ok(Self {
            priv_key,
            public_b64: base64_encode(pub_bytes.as_ref()),
        })
    }

    /// Derive session keys from the peer's base64-encoded uncompressed P-256 public key
    /// and the full handshake transcript (`challenge_salt`, `client_nonce`, pubkeys).
    pub fn derive_session(
        self,
        is_server: bool,
        challenge_salt: &str,
        client_nonce: &str,
        client_pub_b64: &str,
        server_pub_b64: &str,
    ) -> Result<SessionCrypto, String> {
        let peer_b64 = if is_server {
            client_pub_b64
        } else {
            server_pub_b64
        };
        let peer_bytes = base64_decode(peer_b64);
        if peer_bytes.len() != 65 || peer_bytes[0] != 0x04 {
            return Err("invalid peer ECDH P-256 public key".to_string());
        }
        let peer_pub = UnparsedPublicKey::new(&ECDH_P256, &peer_bytes);
        let shared = agree_ephemeral(self.priv_key, &peer_pub, |secret| secret.to_vec())
            .map_err(|_| "ECDH P-256 key agreement failed".to_string())?;

        // Domain-separated HKDF salt over handshake transcript.
        let mut h = Sha256::new();
        h.update(challenge_salt.as_bytes());
        h.update(b"|");
        h.update(client_nonce.as_bytes());
        h.update(b"|");
        h.update(client_pub_b64.as_bytes());
        h.update(b"|");
        h.update(server_pub_b64.as_bytes());
        let transcript_salt = h.finalize();

        let hkdf_salt = Salt::new(HKDF_SHA256, &transcript_salt);
        let prk = hkdf_salt.extract(&shared);

        let s2c_bytes = expand_key(&prk, b"hkm-e2ee-v1-s2c", 32)?;
        let c2s_bytes = expand_key(&prk, b"hkm-e2ee-v1-c2s", 32)?;
        let aud_bytes = expand_key(&prk, b"hkm-e2ee-v1-aud", 32)?;
        let sas_bytes = expand_key(&prk, b"hkm-e2ee-v1-sas", 3)?;

        let sas = format!(
            "{:02X}{:02X}{:02X}",
            sas_bytes[0], sas_bytes[1], sas_bytes[2]
        );

        let (tx_bytes, rx_bytes, tx_dir, rx_dir) = if is_server {
            (s2c_bytes, c2s_bytes, DIR_S2C_TCP, DIR_C2S_TCP)
        } else {
            (c2s_bytes, s2c_bytes, DIR_C2S_TCP, DIR_S2C_TCP)
        };

        Ok(SessionCrypto {
            tx: StreamCipher::new(&tx_bytes, tx_dir)?,
            rx: StreamCipher::new(&rx_bytes, rx_dir)?,
            audio: AudioCipher::new(&aud_bytes)?,
            sas,
        })
    }
}

fn expand_key(prk: &ring::hkdf::Prk, info: &'static [u8], len: usize) -> Result<Vec<u8>, String> {
    let info_arr = [info];
    let okm = prk
        .expand(&info_arr, RawKeyLen(len))
        .map_err(|_| "HKDF-SHA256 expand failed".to_string())?;
    let mut out = vec![0u8; len];
    okm.fill(&mut out)
        .map_err(|_| "HKDF-SHA256 fill failed".to_string())?;
    Ok(out)
}

/// Generate a random 128-bit hex nonce for `Hello.client_nonce`.
pub fn random_nonce_hex() -> Result<String, String> {
    let mut b = [0u8; 16];
    SystemRandom::new()
        .fill(&mut b)
        .map_err(|_| "CSPRNG failed".to_string())?;
    let mut s = String::with_capacity(32);
    for x in b {
        s.push_str(&format!("{x:02x}"));
    }
    Ok(s)
}

/// Compute channel-bound authentication proof so a MITM cannot relay credentials.
pub fn channel_bound_proof(
    salt: &str,
    password: &str,
    server_pub_b64: &str,
    client_pub_b64: &str,
) -> String {
    let mut h = Sha256::new();
    h.update(salt.as_bytes());
    h.update(password.as_bytes());
    h.update(server_pub_b64.as_bytes());
    h.update(client_pub_b64.as_bytes());
    let out = h.finalize();
    let mut s = String::with_capacity(64);
    for b in out {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Full per-session cryptographic state split cleanly across TX, RX, and UDP audio threads.
pub struct SessionCrypto {
    pub tx: StreamCipher,
    pub rx: StreamCipher,
    pub audio: AudioCipher,
    pub sas: String,
}

/// One direction of AES-256-GCM TCP record framing with strict sequential nonces.
pub struct StreamCipher {
    key: LessSafeKey,
    dir: u8,
    seq: u64,
}

impl StreamCipher {
    fn new(key_bytes: &[u8], dir: u8) -> Result<Self, String> {
        let unbound = UnboundKey::new(&AES_256_GCM, key_bytes)
            .map_err(|_| "invalid AES-256-GCM key".to_string())?;
        Ok(Self {
            key: LessSafeKey::new(unbound),
            dir,
            seq: 0,
        })
    }

    fn tcp_nonce(seq: u64) -> Nonce {
        let mut n = [0u8; 12];
        n[4..12].copy_from_slice(&seq.to_be_bytes());
        Nonce::assume_unique_for_key(n)
    }

    fn tcp_aad(dir: u8, seq: u64) -> [u8; 9] {
        let mut aad = [0u8; 9];
        aad[0] = dir;
        aad[1..9].copy_from_slice(&seq.to_be_bytes());
        aad
    }

    /// Encrypt `[inner_tag][payload]` and write `[0x03][len: u32 BE][seq: u64 BE][ct + tag]`.
    pub fn write_record(
        &mut self,
        w: &mut dyn Write,
        inner_tag: u8,
        payload: &[u8],
    ) -> std::io::Result<()> {
        let seq = self.seq;
        self.seq = self
            .seq
            .checked_add(1)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "nonce exhausted"))?;
        let mut buf = Vec::with_capacity(1 + payload.len() + GCM_TAG_LEN);
        buf.push(inner_tag);
        buf.extend_from_slice(payload);
        let aad = Self::tcp_aad(self.dir, seq);
        self.key
            .seal_in_place_append_tag(Self::tcp_nonce(seq), Aad::from(&aad), &mut buf)
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "encrypt failed"))?;
        let body_len = 8 + buf.len();
        let mut hdr = [0u8; 13];
        hdr[0] = FRAME_TAG_ENC;
        hdr[1..5].copy_from_slice(&(body_len as u32).to_be_bytes());
        hdr[5..13].copy_from_slice(&seq.to_be_bytes());
        w.write_all(&hdr)?;
        w.write_all(&buf)?;
        w.flush()
    }

    /// Read and authenticate one encrypted TCP record, enforcing strict sequential `seq`.
    /// Returns `Ok(None)` on clean EOF.
    pub fn read_record(
        &mut self,
        r: &mut dyn Read,
        max_payload: usize,
    ) -> std::io::Result<Option<(u8, Vec<u8>)>> {
        let mut hdr = [0u8; 5];
        match r.read_exact(&mut hdr) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        if hdr[0] != FRAME_TAG_ENC {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("expected encrypted record tag 0x03, got {}", hdr[0]),
            ));
        }
        let body_len = u32::from_be_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]) as usize;
        let cap = max_payload.min(MAX_ENC_PAYLOAD);
        if body_len < 8 + 1 + GCM_TAG_LEN || body_len > cap {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("encrypted packet size invalid: {body_len} (limit {cap})"),
            ));
        }
        let mut seq_bytes = [0u8; 8];
        r.read_exact(&mut seq_bytes)?;
        let seq = u64::from_be_bytes(seq_bytes);
        if seq != self.seq {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "out-of-order or replayed encrypted frame (got {seq}, expected {})",
                    self.seq
                ),
            ));
        }
        let mut ct = vec![0u8; body_len - 8];
        r.read_exact(&mut ct)?;
        let aad = Self::tcp_aad(self.dir, seq);
        let plain = self
            .key
            .open_in_place(Self::tcp_nonce(seq), Aad::from(&aad), &mut ct)
            .map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "AES-256-GCM authentication failed",
                )
            })?;
        self.seq = self.seq.saturating_add(1);
        let inner_tag = plain[0];
        let payload = plain[1..].to_vec();
        Ok(Some((inner_tag, payload)))
    }
}

/// Shareable AES-256-GCM cipher for UDP audio datagrams (`HKME` header).
pub struct AudioCipher {
    key: LessSafeKey,
    tx_seq: AtomicU32,
}

impl AudioCipher {
    fn new(key_bytes: &[u8]) -> Result<Self, String> {
        let unbound = UnboundKey::new(&AES_256_GCM, key_bytes)
            .map_err(|_| "invalid audio AES-256-GCM key".to_string())?;
        Ok(Self {
            key: LessSafeKey::new(unbound),
            tx_seq: AtomicU32::new(0),
        })
    }

    fn audio_nonce(seq: u32) -> Nonce {
        let mut n = [0u8; 12];
        n[4..8].copy_from_slice(b"AUD\0");
        n[8..12].copy_from_slice(&seq.to_be_bytes());
        Nonce::assume_unique_for_key(n)
    }

    /// Seal PCM bytes into `[b"HKME"][seq: u32 BE][rate_khz: u8][channels: u8][0u16][ct || tag]`.
    pub fn seal_packet(
        &self,
        sample_rate: u32,
        channels: u16,
        pcm: &[u8],
    ) -> Result<Vec<u8>, String> {
        let seq = self.tx_seq.fetch_add(1, Ordering::Relaxed);
        let mut pkt = Vec::with_capacity(12 + pcm.len() + GCM_TAG_LEN);
        pkt.extend_from_slice(AUDIO_ENC_MAGIC);
        pkt.extend_from_slice(&seq.to_be_bytes());
        pkt.push((sample_rate / 1000).min(255) as u8);
        pkt.push(channels.min(255) as u8);
        pkt.extend_from_slice(&0u16.to_be_bytes());
        let aad: [u8; 12] = pkt[0..12].try_into().unwrap();
        let mut body = pcm.to_vec();
        self.key
            .seal_in_place_append_tag(Self::audio_nonce(seq), Aad::from(&aad), &mut body)
            .map_err(|_| "audio encrypt failed".to_string())?;
        pkt.extend_from_slice(&body);
        Ok(pkt)
    }

    /// Authenticate and decrypt an `HKME` UDP audio packet.
    pub fn open_packet(&self, pkt: &[u8]) -> Option<(u32, u32, u16, Vec<u8>)> {
        if pkt.len() < 12 + GCM_TAG_LEN || &pkt[0..4] != AUDIO_ENC_MAGIC {
            return None;
        }
        let seq = u32::from_be_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
        let rate = (pkt[8] as u32) * 1000;
        let channels = pkt[9] as u16;
        if rate == 0 || channels == 0 {
            return None;
        }
        let aad = &pkt[0..12];
        let mut body = pkt[12..].to_vec();
        let plain = self
            .key
            .open_in_place(Self::audio_nonce(seq), Aad::from(aad), &mut body)
            .ok()?;
        Some((seq, rate, channels, plain.to_vec()))
    }
}

/// 64-packet sliding anti-replay window for UDP audio datagrams.
#[derive(Default)]
pub struct ReplayWindow {
    initialized: bool,
    max_seq: u32,
    bitmap: u64,
}

impl ReplayWindow {
    pub fn check_and_mark(&mut self, seq: u32) -> bool {
        if !self.initialized {
            self.initialized = true;
            self.max_seq = seq;
            self.bitmap = 1;
            return true;
        }
        let diff = seq.wrapping_sub(self.max_seq);
        if diff == 0 {
            return false;
        }
        if diff < 0x8000_0000 {
            // Newer packet
            self.bitmap = if diff >= 64 {
                1
            } else {
                (self.bitmap << diff) | 1
            };
            self.max_seq = seq;
            true
        } else {
            // Older packet
            let back = self.max_seq.wrapping_sub(seq);
            if back >= 64 {
                return false;
            }
            let mask = 1u64 << back;
            if (self.bitmap & mask) != 0 {
                return false;
            }
            self.bitmap |= mask;
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecdh_tcp_and_udp_roundtrip_and_replay_rejection() {
        let client_kp = EphemeralKeyPair::generate().unwrap();
        let server_kp = EphemeralKeyPair::generate().unwrap();
        let c_pub = client_kp.public_b64.clone();
        let s_pub = server_kp.public_b64.clone();
        let nonce = random_nonce_hex().unwrap();

        let mut server = server_kp
            .derive_session(true, "testsalt", &nonce, &c_pub, &s_pub)
            .unwrap();
        let mut client = client_kp
            .derive_session(false, "testsalt", &nonce, &c_pub, &s_pub)
            .unwrap();
        assert_eq!(server.sas, client.sas);
        assert_eq!(server.sas.len(), 6);

        let mut wire = Vec::new();
        client.tx.write_record(&mut wire, 0x01, b"hello").unwrap();
        let (tag, plain) = server
            .rx
            .read_record(&mut std::io::Cursor::new(wire.clone()), 1024)
            .unwrap()
            .unwrap();
        assert_eq!(tag, 0x01);
        assert_eq!(plain, b"hello");

        // Replaying the same frame fails closed because server.rx expects seq=1.
        assert!(server
            .rx
            .read_record(&mut std::io::Cursor::new(wire), 1024)
            .is_err());

        // UDP audio packet roundtrip + tamper rejection + replay window.
        let pkt = server
            .audio
            .seal_packet(48_000, 2, &[10, 20, 30, 40])
            .unwrap();
        let (seq, rate, ch, pcm) = client.audio.open_packet(&pkt).unwrap();
        assert_eq!((seq, rate, ch), (0, 48_000, 2));
        assert_eq!(pcm, vec![10, 20, 30, 40]);

        let mut tampered = pkt.clone();
        tampered[15] ^= 0xFF;
        assert!(client.audio.open_packet(&tampered).is_none());

        let mut win = ReplayWindow::default();
        assert!(win.check_and_mark(0));
        assert!(!win.check_and_mark(0));
        assert!(win.check_and_mark(2));
        assert!(win.check_and_mark(1));
        assert!(!win.check_and_mark(1));
    }
}
