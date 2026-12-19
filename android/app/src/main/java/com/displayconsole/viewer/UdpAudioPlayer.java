package com.displayconsole.viewer;

import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;
import android.os.Build;

import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.SocketTimeoutException;

/**
 * Ultra-low-latency encrypted UDP PCM audio receiver & player for Android / Smart TV.
 * Authenticates and decrypts 12-byte-headed `HKME` 48 kHz stereo 16-bit PCM packets
 * (AES-256-GCM with 64-packet anti-replay window) and plays them via {@link AudioTrack}.
 */
public final class UdpAudioPlayer {
    private DatagramSocket socket;
    private Thread thread;
    private volatile boolean stopped;
    private volatile boolean muted;
    private volatile HkmCrypto.AudioCipher audioCipher;
    private int localPort;

    public int start(boolean initialMuted) {
        muted = initialMuted;
        stopped = false;
        try {
            socket = new DatagramSocket(0);
            socket.setSoTimeout(500);
            localPort = socket.getLocalPort();
        } catch (Exception e) {
            return 0;
        }
        thread = new Thread(new Runnable() {
            @Override public void run() { runLoop(); }
        }, "viewer-audio-rx");
        thread.setDaemon(true);
        thread.start();
        return localPort;
    }

    public int getLocalPort() { return localPort; }

    public void setMuted(boolean m) { muted = m; }

    public void setCipher(HkmCrypto.AudioCipher cipher) { this.audioCipher = cipher; }

    public void stop() {
        stopped = true;
        DatagramSocket s = socket;
        if (s != null) s.close();
        socket = null;
    }

    private void runLoop() {
        final int rate = 48000;
        AudioTrack track = null;
        byte[] buf = new byte[2048];
        try {
            while (!stopped && socket != null) {
                DatagramPacket pkt = new DatagramPacket(buf, buf.length);
                try {
                    socket.receive(pkt);
                } catch (SocketTimeoutException te) {
                    continue;
                } catch (Exception e) {
                    break;
                }
                if (muted) {
                    releaseTrack(track);
                    track = null;
                    continue;
                }
                int len = pkt.getLength();
                HkmCrypto.AudioCipher cipher = audioCipher;
                if (cipher == null || len <= ViewerClient.AUDIO_HEADER_LEN + HkmCrypto.GCM_TAG_BYTES) continue;
                byte[] pcm = cipher.openAndCheckReplay(buf, pkt.getOffset(), len, rate, 2);
                if (pcm != null && pcm.length > 0) {
                    if (track == null) {
                        track = createTrack(rate);
                        if (track == null) break;
                    }
                    track.write(pcm, 0, pcm.length);
                }
            }
        } finally {
            releaseTrack(track);
        }
    }

    private AudioTrack createTrack(int rate) {
        final int channelConfig = AudioFormat.CHANNEL_OUT_STEREO;
        final int encoding = AudioFormat.ENCODING_PCM_16BIT;
        int minBuf = AudioTrack.getMinBufferSize(rate, channelConfig, encoding);
        int bufSize = Math.max(minBuf, 3840); // ~20 ms safety cap
        try {
            AudioTrack track;
            if (Build.VERSION.SDK_INT >= 26) {
                AudioAttributes attrs = new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                        .build();
                AudioFormat fmt = new AudioFormat.Builder()
                        .setSampleRate(rate)
                        .setChannelMask(channelConfig)
                        .setEncoding(encoding)
                        .build();
                track = new AudioTrack.Builder()
                        .setAudioAttributes(attrs)
                        .setAudioFormat(fmt)
                        .setBufferSizeInBytes(bufSize)
                        .setTransferMode(AudioTrack.MODE_STREAM)
                        .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
                        .build();
            } else {
                track = new AudioTrack(AudioManager.STREAM_MUSIC, rate, channelConfig,
                        encoding, bufSize, AudioTrack.MODE_STREAM);
            }
            track.play();
            return track;
        } catch (Exception e) {
            return null;
        }
    }

    private void releaseTrack(AudioTrack track) {
        if (track == null) return;
        try { track.pause(); } catch (Exception ignored) { }
        try { track.flush(); } catch (Exception ignored) { }
        try { track.stop(); } catch (Exception ignored) { }
        try { track.release(); } catch (Exception ignored) { }
    }
}
