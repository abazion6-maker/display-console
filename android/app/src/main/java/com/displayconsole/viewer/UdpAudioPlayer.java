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
 * Ultra-low-latency UDP PCM audio receiver & player for Android / Smart TV.
 * Receives 12-byte-headed `HKMA` 48 kHz stereo 16-bit PCM packets and plays
 * them directly through a low-latency {@link AudioTrack}.
 */
public final class UdpAudioPlayer {
    private DatagramSocket socket;
    private Thread thread;
    private volatile boolean stopped;
    private volatile boolean muted;
    private int localPort;

    public int start(boolean initialMuted) {
        muted = initialMuted;
        stopped = false;
        try {
            socket = new DatagramSocket(0);
            socket.setSoTimeout(100);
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

    public void stop() {
        stopped = true;
        DatagramSocket s = socket;
        if (s != null) s.close();
        socket = null;
    }

    private void runLoop() {
        final int rate = 48000;
        final int channelConfig = AudioFormat.CHANNEL_OUT_STEREO;
        final int encoding = AudioFormat.ENCODING_PCM_16BIT;
        int minBuf = AudioTrack.getMinBufferSize(rate, channelConfig, encoding);
        int bufSize = Math.max(minBuf, 3840); // ~20 ms safety cap

        AudioTrack track = null;
        try {
            AudioAttributes attrs = new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                    .build();
            AudioFormat fmt = new AudioFormat.Builder()
                    .setSampleRate(rate)
                    .setChannelMask(channelConfig)
                    .setEncoding(encoding)
                    .build();
            if (Build.VERSION.SDK_INT >= 26) {
                track = new AudioTrack.Builder()
                        .setAudioAttributes(attrs)
                        .setAudioFormat(fmt)
                        .setBufferSizeInBytes(bufSize)
                        .setTransferMode(AudioTrack.MODE_STREAM)
                        .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
                        .build();
            } else {
                track = new AudioTrack(
                        AudioManager.STREAM_MUSIC,
                        rate,
                        channelConfig,
                        encoding,
                        bufSize,
                        AudioTrack.MODE_STREAM);
            }
            track.play();
        } catch (Exception e) {
            stop();
            return;
        }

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
                if (muted) continue;
                int len = pkt.getLength();
                if (len <= ViewerClient.AUDIO_HEADER_LEN) continue;
                int off = pkt.getOffset();
                if (buf[off] != 'H' || buf[off + 1] != 'K' || buf[off + 2] != 'M' || buf[off + 3] != 'A') continue;
                int pktRate = (buf[off + 8] & 0xFF) * 1000;
                int ch = buf[off + 9] & 0xFF;
                if (pktRate != rate || ch != 2) continue;
                int pcmLen = len - ViewerClient.AUDIO_HEADER_LEN;
                if (pcmLen > 0) {
                    track.write(buf, off + ViewerClient.AUDIO_HEADER_LEN, pcmLen);
                }
            }
        } finally {
            try { track.stop(); } catch (Exception ignored) { }
            try { track.release(); } catch (Exception ignored) { }
        }
    }
}
