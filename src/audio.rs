//! Ultra-low-latency system audio loopback capture (Windows WASAPI) and
//! playback (`winmm.dll` `waveOut`), using zero extra third-party crates.
//!
//! Captured audio is packed into 5 ms (240-frame, 960 B PCM) UDP datagrams
//! prefixed with the 12-byte `HKMA` header from [`crate::protocol`].

use crate::crypto::{AudioCipher, ReplayWindow};
use crate::protocol::{
    encode_audio_packet, AUDIO_CHANNELS, AUDIO_PACKET_FRAMES, AUDIO_SAMPLE_RATE,
};
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone)]
struct AudioTarget {
    addr: SocketAddr,
    cipher: Option<Arc<AudioCipher>>,
}

/// Shared registry of viewers subscribing to live UDP audio from the console.
pub struct AudioHub {
    targets: Arc<Mutex<HashMap<String, AudioTarget>>>,
    enabled: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    capturing: Arc<AtomicBool>,
    #[cfg(windows)]
    worker_started: std::sync::atomic::AtomicBool,
}

impl AudioHub {
    pub fn new(initial_enabled: bool) -> Self {
        let hub = Self {
            targets: Arc::new(Mutex::new(HashMap::new())),
            enabled: Arc::new(AtomicBool::new(initial_enabled)),
            stop: Arc::new(AtomicBool::new(false)),
            capturing: Arc::new(AtomicBool::new(false)),
            #[cfg(windows)]
            worker_started: std::sync::atomic::AtomicBool::new(false),
        };
        if initial_enabled {
            hub.start_worker();
        }
        hub
    }

    fn start_worker(&self) {
        #[cfg(windows)]
        {
            if self.stop.load(Ordering::Relaxed)
                || self
                    .worker_started
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
                    .is_err()
            {
                return;
            }
            let targets = self.targets.clone();
            let enabled = self.enabled.clone();
            let stop = self.stop.clone();
            let capturing = self.capturing.clone();
            if thread::Builder::new()
                .name("hkm-audio-loopback".into())
                .spawn(move || win_capture::capture_loop(targets, enabled, stop, capturing))
                .is_err()
            {
                self.worker_started.store(false, Ordering::Release);
            }
        }
    }

    pub fn set_enabled(&self, on: bool) {
        let was_enabled = self.enabled.swap(on, Ordering::AcqRel);
        if on && !was_enabled {
            self.start_worker();
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn is_capturing(&self) -> bool {
        self.capturing.load(Ordering::Relaxed)
    }

    pub fn register_target(
        &self,
        client_id: &str,
        addr: SocketAddr,
        cipher: Option<Arc<AudioCipher>>,
    ) {
        let mut map = self.targets.lock().unwrap();
        map.insert(client_id.to_string(), AudioTarget { addr, cipher });
    }

    pub fn remove_target(&self, client_id: &str) {
        let mut map = self.targets.lock().unwrap();
        map.remove(client_id);
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.targets.lock().unwrap().clear();
    }
}

impl Drop for AudioHub {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Low-latency UDP audio receiver + PCM playback engine for desktop `HKM Display Viewer`.
pub struct UdpAudioReceiver {
    stop: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    cipher: Arc<Mutex<Option<Arc<AudioCipher>>>>,
    local_port: u16,
    thread: Option<thread::JoinHandle<()>>,
}

impl UdpAudioReceiver {
    pub fn start(initial_muted: bool) -> Result<Self, String> {
        let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("bind audio udp: {e}"))?;
        let local_port = sock
            .local_addr()
            .map_err(|e| format!("audio local_addr: {e}"))?
            .port();
        sock.set_read_timeout(Some(Duration::from_millis(500))).ok();
        let stop = Arc::new(AtomicBool::new(false));
        let muted = Arc::new(AtomicBool::new(initial_muted));
        let cipher: Arc<Mutex<Option<Arc<AudioCipher>>>> = Arc::new(Mutex::new(None));
        let stop_bg = stop.clone();
        let muted_bg = muted.clone();
        let cipher_bg = cipher.clone();
        let handle = thread::Builder::new()
            .name("viewer-audio-rx".into())
            .spawn(move || {
                #[cfg(windows)]
                let mut player = None;
                #[cfg(windows)]
                let mut playback_attempted = false;
                let mut replay = ReplayWindow::default();
                let mut buf = [0u8; 2048];
                while !stop_bg.load(Ordering::Relaxed) {
                    #[cfg(windows)]
                    if muted_bg.load(Ordering::Relaxed) {
                        player = None;
                        playback_attempted = false;
                    }
                    match sock.recv_from(&mut buf) {
                        Ok((n, _)) => {
                            if muted_bg.load(Ordering::Relaxed) {
                                continue;
                            }
                            let maybe_cipher = cipher_bg.lock().unwrap().clone();
                            let decoded = if let Some(c) = maybe_cipher {
                                c.open_packet(&buf[..n]).and_then(|(seq, rate, ch, pcm)| {
                                    if replay.check_and_mark(seq) {
                                        Some((rate, ch, pcm))
                                    } else {
                                        None
                                    }
                                })
                            } else {
                                // Refuse unencrypted audio unless explicitly unencrypted.
                                None
                            };
                            if let Some((rate, ch, pcm)) = decoded {
                                if rate == AUDIO_SAMPLE_RATE
                                    && ch == AUDIO_CHANNELS
                                    && !pcm.is_empty()
                                {
                                    #[cfg(windows)]
                                    {
                                        if player.is_none() && !playback_attempted {
                                            playback_attempted = true;
                                            player = win_playback::WaveOutPlayer::open(
                                                AUDIO_SAMPLE_RATE,
                                                AUDIO_CHANNELS,
                                            )
                                            .ok();
                                        }
                                        if let Some(p) = player.as_mut() {
                                            p.push(&pcm);
                                        }
                                    }
                                }
                            }
                        }
                        Err(e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut => {}
                        Err(_) => break,
                    }
                }
            })
            .map_err(|e| format!("spawn audio rx: {e}"))?;
        Ok(Self {
            stop,
            muted,
            cipher,
            local_port,
            thread: Some(handle),
        })
    }

    pub fn set_cipher(&self, cipher: Arc<AudioCipher>) {
        *self.cipher.lock().unwrap() = Some(cipher);
    }

    pub fn local_port(&self) -> u16 {
        self.local_port
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(jh) = self.thread.take() {
            let _ = jh.join();
        }
    }
}

impl Drop for UdpAudioReceiver {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Convert captured interleaved IEEE-float or PCM16 samples to 48 kHz stereo i16 PCM bytes.
#[allow(dead_code)]
fn convert_to_48k_stereo_pcm16(
    data: &[u8],
    frames: usize,
    src_rate: u32,
    src_channels: u16,
    bits_per_sample: u16,
    is_float: bool,
    out: &mut Vec<u8>,
) {
    if frames == 0 || src_channels == 0 || src_rate == 0 {
        return;
    }
    let ch = src_channels as usize;
    let bps_sample = (bits_per_sample / 8) as usize;
    if bps_sample == 0 {
        return;
    }
    let frame_bytes = ch * bps_sample;
    let available_frames = (data.len() / frame_bytes).min(frames);
    if available_frames == 0 {
        return;
    }

    let read_sample = |frame_idx: usize, chan: usize| -> f32 {
        let c = chan.min(ch - 1);
        let off = frame_idx * frame_bytes + c * bps_sample;
        if is_float && bps_sample == 4 {
            f32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
        } else if !is_float && bps_sample == 2 {
            i16::from_le_bytes([data[off], data[off + 1]]) as f32 / 32768.0
        } else if !is_float && bps_sample == 4 {
            i32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]) as f32
                / 2_147_483_648.0
        } else {
            0.0
        }
    };

    let dst_frames = if src_rate == AUDIO_SAMPLE_RATE {
        available_frames
    } else {
        ((available_frames as u64 * AUDIO_SAMPLE_RATE as u64) / src_rate as u64).max(1) as usize
    };
    out.reserve(dst_frames * 4);
    for i in 0..dst_frames {
        let pos = if src_rate == AUDIO_SAMPLE_RATE {
            i as f32
        } else {
            i as f32 * (src_rate as f32 / AUDIO_SAMPLE_RATE as f32)
        };
        let i0 = (pos as usize).min(available_frames - 1);
        let i1 = (i0 + 1).min(available_frames - 1);
        let frac = pos - i0 as f32;
        let l = read_sample(i0, 0) * (1.0 - frac) + read_sample(i1, 0) * frac;
        let r = if ch > 1 {
            read_sample(i0, 1) * (1.0 - frac) + read_sample(i1, 1) * frac
        } else {
            l
        };
        let ls = (l.clamp(-1.0, 1.0) * 32767.0) as i16;
        let rs = (r.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&ls.to_le_bytes());
        out.extend_from_slice(&rs.to_le_bytes());
    }
}

#[cfg(windows)]
mod win_capture {
    use super::*;
    use std::ffi::c_void;
    use std::ptr;

    type HResult = i32;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    // Verified from Windows SDK 10.0.26100.0 mmdeviceapi.h & Audioclient.h
    const CLSID_MM_DEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xBCDE_0395,
        data2: 0xE52F,
        data3: 0x467C,
        data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
    };
    const IID_IMM_DEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xA956_64D2,
        data2: 0x9614,
        data3: 0x4F35,
        data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
    };
    const IID_IAUDIO_CLIENT: Guid = Guid {
        data1: 0x1CB9_AD4C,
        data2: 0xDBFA,
        data3: 0x4C32,
        data4: [0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2],
    };
    const IID_IAUDIO_CAPTURE_CLIENT: Guid = Guid {
        data1: 0xC8AD_BD64,
        data2: 0xE71E,
        data3: 0x48A0,
        data4: [0xA4, 0xDE, 0x18, 0x5C, 0x39, 0x5C, 0xD3, 0x17],
    };
    const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: Guid = Guid {
        data1: 0x0000_0003,
        data2: 0x0000,
        data3: 0x0010,
        data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
    };

    const COINIT_MULTITHREADED: u32 = 0x0;
    const CLSCTX_ALL: u32 = 0x1 | 0x2 | 0x4 | 0x10;
    const E_RENDER: u32 = 0;
    const E_CONSOLE: u32 = 0;
    const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
    const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 0x0002_0000;
    const AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY: u32 = 0x0800_0000;
    const AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM: u32 = 0x8000_0000;
    const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 0x2;
    const WAVE_FORMAT_PCM: u16 = 1;
    const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
    const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct WaveFormatEx {
        w_format_tag: u16,
        n_channels: u16,
        n_samples_per_sec: u32,
        n_avg_bytes_per_sec: u32,
        n_block_align: u16,
        w_bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct WaveFormatExtensible {
        format: WaveFormatEx,
        w_valid_bits_per_sample: u16,
        dw_channel_mask: u32,
        sub_format: Guid,
    }

    #[repr(C)]
    struct ImmDeviceEnumeratorVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        enum_audio_endpoints: usize,
        get_default_audio_endpoint:
            unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> HResult,
    }

    #[repr(C)]
    struct ImmDeviceVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        activate: unsafe extern "system" fn(
            *mut c_void,
            *const Guid,
            u32,
            *mut c_void,
            *mut *mut c_void,
        ) -> HResult,
    }

    #[repr(C)]
    struct IAudioClientVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        initialize: unsafe extern "system" fn(
            *mut c_void,
            u32,
            u32,
            i64,
            i64,
            *const WaveFormatEx,
            *const Guid,
        ) -> HResult,
        get_buffer_size: unsafe extern "system" fn(*mut c_void, *mut u32) -> HResult,
        get_stream_latency: usize,
        get_current_padding: usize,
        is_format_supported: usize,
        get_mix_format: unsafe extern "system" fn(*mut c_void, *mut *mut WaveFormatEx) -> HResult,
        get_device_period: usize,
        start: unsafe extern "system" fn(*mut c_void) -> HResult,
        stop: unsafe extern "system" fn(*mut c_void) -> HResult,
        reset: usize,
        set_event_handle: usize,
        get_service:
            unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HResult,
    }

    #[repr(C)]
    struct IAudioCaptureClientVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_buffer: unsafe extern "system" fn(
            *mut c_void,
            *mut *mut u8,
            *mut u32,
            *mut u32,
            *mut u64,
            *mut u64,
        ) -> HResult,
        release_buffer: unsafe extern "system" fn(*mut c_void, u32) -> HResult,
        get_next_packet_size: unsafe extern "system" fn(*mut c_void, *mut u32) -> HResult,
    }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_coinit: u32) -> HResult;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> HResult;
        fn CoTaskMemFree(pv: *mut c_void);
    }

    unsafe fn vtbl<T>(obj: *mut c_void) -> &'static T {
        let ptr = *(obj as *const *const T);
        &*ptr
    }

    unsafe fn release_com(obj: *mut c_void) {
        if !obj.is_null() {
            let v: &ImmDeviceVtbl = vtbl(obj);
            (v.release)(obj);
        }
    }

    pub fn capture_loop(
        targets: Arc<Mutex<HashMap<String, AudioTarget>>>,
        enabled: Arc<AtomicBool>,
        stop: Arc<AtomicBool>,
        capturing: Arc<AtomicBool>,
    ) {
        unsafe {
            let hr = CoInitializeEx(ptr::null_mut(), COINIT_MULTITHREADED);
            let need_uninit = hr >= 0;
            let sock = UdpSocket::bind("0.0.0.0:0").ok();
            let mut seq = 0u32;

            while !stop.load(Ordering::Relaxed) {
                let has_targets =
                    enabled.load(Ordering::Relaxed) && !targets.lock().unwrap().is_empty();
                if !has_targets || sock.is_none() {
                    capturing.store(false, Ordering::Relaxed);
                    thread::sleep(Duration::from_secs(1));
                    continue;
                }
                if run_session(
                    &targets,
                    &enabled,
                    &stop,
                    &capturing,
                    sock.as_ref().unwrap(),
                    &mut seq,
                )
                .is_err()
                {
                    capturing.store(false, Ordering::Relaxed);
                    thread::sleep(Duration::from_millis(400));
                }
            }

            capturing.store(false, Ordering::Relaxed);
            if need_uninit {
                CoUninitialize();
            }
        }
    }

    unsafe fn run_session(
        targets: &Arc<Mutex<HashMap<String, AudioTarget>>>,
        enabled: &Arc<AtomicBool>,
        stop: &Arc<AtomicBool>,
        capturing: &Arc<AtomicBool>,
        sock: &UdpSocket,
        seq: &mut u32,
    ) -> Result<(), ()> {
        let mut enumerator: *mut c_void = ptr::null_mut();
        if CoCreateInstance(
            &CLSID_MM_DEVICE_ENUMERATOR,
            ptr::null_mut(),
            CLSCTX_ALL,
            &IID_IMM_DEVICE_ENUMERATOR,
            &mut enumerator,
        ) < 0
            || enumerator.is_null()
        {
            return Err(());
        }

        let mut device: *mut c_void = ptr::null_mut();
        let ev: &ImmDeviceEnumeratorVtbl = vtbl(enumerator);
        let hr = (ev.get_default_audio_endpoint)(enumerator, E_RENDER, E_CONSOLE, &mut device);
        release_com(enumerator);
        if hr < 0 || device.is_null() {
            return Err(());
        }

        let mut client: *mut c_void = ptr::null_mut();
        let dv: &ImmDeviceVtbl = vtbl(device);
        let hr = (dv.activate)(
            device,
            &IID_IAUDIO_CLIENT,
            CLSCTX_ALL,
            ptr::null_mut(),
            &mut client,
        );
        release_com(device);
        if hr < 0 || client.is_null() {
            return Err(());
        }

        let cv: &IAudioClientVtbl = vtbl(client);
        let want = WaveFormatEx {
            w_format_tag: WAVE_FORMAT_PCM,
            n_channels: AUDIO_CHANNELS,
            n_samples_per_sec: AUDIO_SAMPLE_RATE,
            n_avg_bytes_per_sec: AUDIO_SAMPLE_RATE * AUDIO_CHANNELS as u32 * 2,
            n_block_align: AUDIO_CHANNELS * 2,
            w_bits_per_sample: 16,
            cb_size: 0,
        };

        let mut src_rate = AUDIO_SAMPLE_RATE;
        let mut src_ch = AUDIO_CHANNELS;
        let mut src_bits = 16u16;
        let mut src_float = false;

        let buffer_hns: i64 = 200_000; // 20 ms loopback ring
        let mut hr_init = (cv.initialize)(
            client,
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            buffer_hns,
            0,
            &want,
            ptr::null(),
        );

        if hr_init < 0 {
            // Fallback: use endpoint native mix format and convert to 48kHz stereo i16 in Rust.
            let mut mix: *mut WaveFormatEx = ptr::null_mut();
            if (cv.get_mix_format)(client, &mut mix) < 0 || mix.is_null() {
                release_com(client);
                return Err(());
            }
            let fmt = *mix;
            src_rate = fmt.n_samples_per_sec;
            src_ch = fmt.n_channels;
            src_bits = fmt.w_bits_per_sample;
            src_float = fmt.w_format_tag == WAVE_FORMAT_IEEE_FLOAT;
            if fmt.w_format_tag == WAVE_FORMAT_EXTENSIBLE && fmt.cb_size >= 22 {
                let ext = *(mix as *const WaveFormatExtensible);
                let sub = ext.sub_format;
                src_float = sub.data1 == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT.data1
                    && sub.data2 == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT.data2
                    && sub.data3 == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT.data3
                    && sub.data4 == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT.data4;
            }
            hr_init = (cv.initialize)(
                client,
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                buffer_hns,
                0,
                mix,
                ptr::null(),
            );
            CoTaskMemFree(mix as *mut c_void);
            if hr_init < 0 {
                release_com(client);
                return Err(());
            }
        }

        let mut capture_ptr: *mut c_void = ptr::null_mut();
        if (cv.get_service)(client, &IID_IAUDIO_CAPTURE_CLIENT, &mut capture_ptr) < 0
            || capture_ptr.is_null()
        {
            release_com(client);
            return Err(());
        }

        if (cv.start)(client) < 0 {
            release_com(capture_ptr);
            release_com(client);
            return Err(());
        }

        capturing.store(true, Ordering::Relaxed);
        let capv: &IAudioCaptureClientVtbl = vtbl(capture_ptr);
        let mut pcm_accum: Vec<u8> = Vec::with_capacity(4096);
        let chunk_bytes = AUDIO_PACKET_FRAMES * 4;

        while !stop.load(Ordering::Relaxed)
            && enabled.load(Ordering::Relaxed)
            && !targets.lock().unwrap().is_empty()
        {
            let mut pkt_frames = 0u32;
            if (capv.get_next_packet_size)(capture_ptr, &mut pkt_frames) < 0 {
                break;
            }
            if pkt_frames == 0 {
                thread::sleep(Duration::from_millis(3));
                continue;
            }
            while pkt_frames > 0 {
                let mut data_ptr: *mut u8 = ptr::null_mut();
                let mut num_frames = 0u32;
                let mut flags = 0u32;
                let mut dev_pos = 0u64;
                let mut qpc_pos = 0u64;
                if (capv.get_buffer)(
                    capture_ptr,
                    &mut data_ptr,
                    &mut num_frames,
                    &mut flags,
                    &mut dev_pos,
                    &mut qpc_pos,
                ) < 0
                {
                    break;
                }
                if (flags & AUDCLNT_BUFFERFLAGS_SILENT) == 0
                    && !data_ptr.is_null()
                    && num_frames > 0
                {
                    let frame_bytes = (src_ch as usize) * ((src_bits / 8) as usize);
                    let raw_len = (num_frames as usize) * frame_bytes;
                    let raw = std::slice::from_raw_parts(data_ptr, raw_len);
                    if src_rate == AUDIO_SAMPLE_RATE
                        && src_ch == AUDIO_CHANNELS
                        && src_bits == 16
                        && !src_float
                    {
                        pcm_accum.extend_from_slice(raw);
                    } else {
                        convert_to_48k_stereo_pcm16(
                            raw,
                            num_frames as usize,
                            src_rate,
                            src_ch,
                            src_bits,
                            src_float,
                            &mut pcm_accum,
                        );
                    }
                }
                let _ = (capv.release_buffer)(capture_ptr, num_frames);

                if pcm_accum.len() >= chunk_bytes {
                    let dests: Vec<AudioTarget> =
                        targets.lock().unwrap().values().cloned().collect();
                    let mut consumed = 0usize;
                    while pcm_accum.len() - consumed >= chunk_bytes {
                        let pcm = &pcm_accum[consumed..consumed + chunk_bytes];
                        let mut plain_pkt: Option<Vec<u8>> = None;
                        for d in &dests {
                            if let Some(c) = &d.cipher {
                                if let Ok(enc) =
                                    c.seal_packet(AUDIO_SAMPLE_RATE, AUDIO_CHANNELS, pcm)
                                {
                                    let _ = sock.send_to(&enc, d.addr);
                                }
                            } else {
                                let pkt = plain_pkt.get_or_insert_with(|| {
                                    encode_audio_packet(
                                        *seq,
                                        AUDIO_SAMPLE_RATE,
                                        AUDIO_CHANNELS,
                                        pcm,
                                    )
                                });
                                let _ = sock.send_to(pkt, d.addr);
                            }
                        }
                        *seq = seq.wrapping_add(1);
                        consumed += chunk_bytes;
                    }
                    if consumed > 0 {
                        pcm_accum.drain(0..consumed);
                    }
                }
                if (capv.get_next_packet_size)(capture_ptr, &mut pkt_frames) < 0 {
                    break;
                }
            }
        }

        let _ = (cv.stop)(client);
        release_com(capture_ptr);
        release_com(client);
        capturing.store(false, Ordering::Relaxed);
        Ok(())
    }
}

#[cfg(windows)]
mod win_playback {
    use std::ffi::c_void;
    use std::ptr;

    const WAVE_MAPPER: u32 = u32::MAX;
    const WAVE_FORMAT_PCM: u16 = 1;
    const WHDR_DONE: u32 = 0x0000_0001;
    const WHDR_PREPARED: u32 = 0x0000_0002;
    const CALLBACK_NULL: u32 = 0;

    const RING_SLOTS: usize = 8;
    const SLOT_BYTES: usize = 1920; // up to 10 ms @ 48 kHz stereo i16

    #[repr(C, packed)]
    struct WaveFormatEx {
        w_format_tag: u16,
        n_channels: u16,
        n_samples_per_sec: u32,
        n_avg_bytes_per_sec: u32,
        n_block_align: u16,
        w_bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        lp_data: *mut u8,
        dw_buffer_length: u32,
        dw_bytes_recorded: u32,
        dw_user: usize,
        dw_flags: u32,
        dw_loops: u32,
        lp_next: *mut WaveHdr,
        reserved: usize,
    }

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(
            phwo: *mut *mut c_void,
            u_device_id: u32,
            pwfx: *const WaveFormatEx,
            dw_callback: usize,
            dw_instance: usize,
            fdw_open: u32,
        ) -> u32;
        fn waveOutPrepareHeader(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutUnprepareHeader(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutWrite(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutReset(hwo: *mut c_void) -> u32;
        fn waveOutClose(hwo: *mut c_void) -> u32;
    }

    pub struct WaveOutPlayer {
        handle: *mut c_void,
        headers: Vec<Box<WaveHdr>>,
        buffers: Vec<Box<[u8; SLOT_BYTES]>>,
        next_slot: usize,
    }

    impl WaveOutPlayer {
        pub fn open(sample_rate: u32, channels: u16) -> Result<Self, u32> {
            let fmt = WaveFormatEx {
                w_format_tag: WAVE_FORMAT_PCM,
                n_channels: channels,
                n_samples_per_sec: sample_rate,
                n_avg_bytes_per_sec: sample_rate * channels as u32 * 2,
                n_block_align: channels * 2,
                w_bits_per_sample: 16,
                cb_size: 0,
            };
            let mut handle: *mut c_void = ptr::null_mut();
            let rc = unsafe { waveOutOpen(&mut handle, WAVE_MAPPER, &fmt, 0, 0, CALLBACK_NULL) };
            if rc != 0 || handle.is_null() {
                return Err(rc);
            }
            let mut buffers = Vec::with_capacity(RING_SLOTS);
            let mut headers = Vec::with_capacity(RING_SLOTS);
            for _ in 0..RING_SLOTS {
                let mut buf = Box::new([0u8; SLOT_BYTES]);
                let hdr = Box::new(WaveHdr {
                    lp_data: buf.as_mut_ptr(),
                    dw_buffer_length: 0,
                    dw_bytes_recorded: 0,
                    dw_user: 0,
                    dw_flags: WHDR_DONE,
                    dw_loops: 0,
                    lp_next: ptr::null_mut(),
                    reserved: 0,
                });
                buffers.push(buf);
                headers.push(hdr);
            }
            Ok(Self {
                handle,
                headers,
                buffers,
                next_slot: 0,
            })
        }

        pub fn push(&mut self, pcm: &[u8]) {
            if pcm.is_empty() {
                return;
            }
            let mut off = 0usize;
            while off < pcm.len() {
                let n = (pcm.len() - off).min(SLOT_BYTES);
                let idx = self.next_slot;
                let hdr = &mut self.headers[idx];
                // Drop packet rather than letting audio queue grow if the ring is full.
                if (hdr.dw_flags & WHDR_PREPARED) != 0 && (hdr.dw_flags & WHDR_DONE) == 0 {
                    return;
                }
                unsafe {
                    if (hdr.dw_flags & WHDR_PREPARED) != 0 {
                        let _ = waveOutUnprepareHeader(
                            self.handle,
                            hdr.as_mut(),
                            std::mem::size_of::<WaveHdr>() as u32,
                        );
                    }
                    self.buffers[idx][..n].copy_from_slice(&pcm[off..off + n]);
                    hdr.lp_data = self.buffers[idx].as_mut_ptr();
                    hdr.dw_buffer_length = n as u32;
                    hdr.dw_flags = 0;
                    if waveOutPrepareHeader(
                        self.handle,
                        hdr.as_mut(),
                        std::mem::size_of::<WaveHdr>() as u32,
                    ) == 0
                    {
                        let _ = waveOutWrite(
                            self.handle,
                            hdr.as_mut(),
                            std::mem::size_of::<WaveHdr>() as u32,
                        );
                    }
                }
                self.next_slot = (self.next_slot + 1) % RING_SLOTS;
                off += n;
            }
        }
    }

    impl Drop for WaveOutPlayer {
        fn drop(&mut self) {
            unsafe {
                let _ = waveOutReset(self.handle);
                for hdr in &mut self.headers {
                    if (hdr.dw_flags & WHDR_PREPARED) != 0 {
                        let _ = waveOutUnprepareHeader(
                            self.handle,
                            hdr.as_mut(),
                            std::mem::size_of::<WaveHdr>() as u32,
                        );
                    }
                }
                let _ = waveOutClose(self.handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_float_mono_to_48k_stereo_pcm16() {
        let mut raw = Vec::new();
        for s in [0.0f32, 0.5, -0.5, 1.0] {
            raw.extend_from_slice(&s.to_le_bytes());
        }
        let mut out = Vec::new();
        convert_to_48k_stereo_pcm16(&raw, 4, 48_000, 1, 32, true, &mut out);
        assert_eq!(out.len(), 16);
        let l1 = i16::from_le_bytes([out[4], out[5]]);
        let r1 = i16::from_le_bytes([out[6], out[7]]);
        assert_eq!(l1, r1);
        assert!(l1 > 15_000 && l1 < 17_000);
    }
}
