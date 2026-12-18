package com.displayconsole.viewer;

import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.net.UnknownHostException;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Display Viewer network client. Pure Java so the same code runs on Android
 * and can be exercised from a desktop JVM test against the real console.
 *
 * Wire protocol (newline-delimited JSON over TCP 28252):
 *   viewer -> {"type":"hello","protocol":"display-console-1",...}
 *   console-> {"type":"challenge","salt":"...","server_name":"...","server_version":"..."}
 *   viewer -> {"type":"auth","proof":"sha256(salt + password) hex"}
 *   console-> {"type":"auth_result","ok":true|false,"message":"..."}
 *   console-> {"type":"session","width":W,"height":H,"fps":F}
 *   console-> {"type":"frame","seq":N,"jpeg_b64":"..."}  (repeated)
 */
public final class ViewerClient {
    public static final int TCP_PORT = 28252;
    public static final int DISCOVERY_PORT = 28253;
    public static final String PROTOCOL = "display-console-1";
    public static final String VERSION = "1.0.0";

    public interface Listener {
        /** stage is one of: connecting, waiting_challenge, waiting_auth, session, streaming */
        void onStage(String stage, String message);
        void onFrame(byte[] jpeg, long seq, int fps, long framesReceived, long bytesReceived);
        void onError(String message);
        void onClosed(String reason);
    }

    public static final class ConsoleInfo {
        public final String name;
        public final String host;
        public final String version;
        public final String ip;
        public final int port;

        public ConsoleInfo(String name, String host, String version, String ip, int port) {
            this.name = name == null ? "" : name;
            this.host = host == null ? "" : host;
            this.version = version == null || version.isEmpty() ? "-" : version;
            this.ip = ip;
            this.port = port > 0 ? port : TCP_PORT;
        }

        public String label() {
            return name + "  (v" + version + ")";
        }

        public String detail() {
            if (host == null || host.isEmpty()) return ip;
            return host + " \u2022 " + ip;
        }
    }

    private volatile boolean stopped;
    private volatile Socket socket;
    private Thread thread;

    /** Discover consoles by listening for UDP announcements on the discovery port. */
    public static List<ConsoleInfo> discover(int discoveryPort, int timeoutMs) {
        List<ConsoleInfo> found = new ArrayList<>();
        DatagramSocket sock = null;
        try {
            sock = new DatagramSocket(null);
            sock.setReuseAddress(true);
            sock.bind(new InetSocketAddress(discoveryPort));
            sock.setSoTimeout(400);
            byte[] buf = new byte[1024];
            long deadline = System.currentTimeMillis() + timeoutMs;
            while (System.currentTimeMillis() < deadline) {
                DatagramPacket pkt = new DatagramPacket(buf, buf.length);
                try {
                    sock.receive(pkt);
                } catch (SocketTimeoutException e) {
                    continue;
                }
                String text = new String(pkt.getData(), pkt.getOffset(), pkt.getLength(), StandardCharsets.UTF_8).trim();
                if (!text.startsWith("DISPLAY-CONSOLE")) continue;
                ConsoleInfo info = parseAnnouncement(text, pkt.getAddress());
                if (info == null) continue;
                boolean dup = false;
                for (ConsoleInfo c : found) {
                    if (c.ip.equals(info.ip) && c.port == info.port) { dup = true; break; }
                }
                if (!dup) found.add(info);
            }
        } catch (Exception ignored) {
            // Discovery is best-effort; manual address still works.
        } finally {
            if (sock != null) sock.close();
        }
        return found;
    }

    static ConsoleInfo parseAnnouncement(String text, InetAddress sender) {
        Map<String, String> kv = new LinkedHashMap<>();
        for (String part : text.split("\\s+")) {
            if (part.startsWith("v") && part.length() > 1 && part.indexOf('=') < 0) {
                kv.put("v", part.substring(1));
                continue;
            }
            int eq = part.indexOf('=');
            if (eq > 0) {
                kv.put(part.substring(0, eq), part.substring(eq + 1));
            }
        }
        String ip = kv.get("ip");
        int port = TCP_PORT;
        try {
            String p = kv.get("port");
            if (p != null) port = Integer.parseInt(p);
        } catch (NumberFormatException ignored) { }
        if (ip == null || ip.isEmpty()) {
            if (sender == null) return null;
            ip = sender.getHostAddress();
        }
        String host = kv.containsKey("host") ? kv.get("host") : "";
        String name = kv.get("name");
        if (name == null || name.isEmpty()) {
            name = "Console @ " + ip;
        }
        String version = kv.get("v");
        if (version == null) version = "-";
        return new ConsoleInfo(name, host, version, ip, port);
    }

    /**
     * Resolve a manually typed address ("192.168.1.20", "192.168.1.20:28252",
     * "my-pc" or "my-pc.local"). Runs DNS resolution, so call it off the UI thread.
     */
    public static ConsoleInfo fromManualAddress(String raw, int defaultPort) throws UnknownHostException {
        String text = raw == null ? "" : raw.trim();
        int port = defaultPort;
        String cleaned = text
                .replaceFirst("^https?://", "")
                .replaceFirst("/.*$", "");
        // IPv6 in brackets is not handled specially; this protocol is IPv4/LAN.
        int colon = cleaned.lastIndexOf(':');
        if (colon > 0 && colon < cleaned.length() - 1) {
            String maybePort = cleaned.substring(colon + 1);
            if (maybePort.matches("\\d{1,5}")) {
                int p = Integer.parseInt(maybePort);
                if (p > 0 && p < 65536) {
                    port = p;
                    cleaned = cleaned.substring(0, colon);
                }
            }
        }
        String hostPart = cleaned.trim();
        if (hostPart.isEmpty()) throw new UnknownHostException("empty");
        InetAddress addr = InetAddress.getByName(hostPart);
        String ip = addr.getHostAddress();
        return new ConsoleInfo("Console at " + ip, text, "-", ip, port);
    }

    public static String sha256Hex(String text) {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] out = md.digest(text.getBytes(StandardCharsets.UTF_8));
            StringBuilder sb = new StringBuilder(out.length * 2);
            for (byte b : out) sb.append(String.format("%02x", b & 0xFF));
            return sb.toString();
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    public static String proof(String salt, String password) {
        return sha256Hex(salt + (password == null ? "" : password));
    }

    private static String randomClientId() {
        byte[] b = new byte[16];
        new SecureRandom().nextBytes(b);
        StringBuilder sb = new StringBuilder(32);
        for (byte x : b) sb.append(String.format("%02x", x & 0xFF));
        return sb.toString();
    }

    public void start(final String host, final int port, final String password,
                      final String deviceName, final Listener listener) {
        stopped = false;
        thread = new Thread(new Runnable() {
            @Override
            public void run() {
                runConnection(host, port, password, deviceName, listener);
            }
        }, "viewer-stream");
        thread.setDaemon(true);
        thread.start();
    }

    public void stop() {
        stopped = true;
        Socket s = socket;
        if (s != null) {
            try { s.close(); } catch (IOException ignored) { }
        }
    }

    public boolean isStopped() { return stopped; }

    private void closeQuietly() {
        Socket s = socket;
        if (s != null) {
            try { s.close(); } catch (IOException ignored) { }
        }
        socket = null;
    }

    private void runConnection(String host, int port, String password, String deviceName, Listener listener) {
        Socket s = new Socket();
        socket = s;
        try {
            listener.onStage("connecting", "Connecting to " + host + ":" + port + "...");
            try {
                s.connect(new InetSocketAddress(host, port), 5000);
            } catch (IOException e) {
                if (!stopped) {
                    listener.onError("Could not reach " + host + ":" + port + " (" + e.getMessage()
                            + "). Make sure the Console is open, the server is ON, and both devices are on the same network.");
                }
                return;
            }
            s.setSoTimeout(10000);
            s.setTcpNoDelay(true);
            BufferedReader reader = new BufferedReader(
                    new InputStreamReader(s.getInputStream(), StandardCharsets.UTF_8), 65536);
            BufferedWriter writer = new BufferedWriter(
                    new OutputStreamWriter(s.getOutputStream(), StandardCharsets.UTF_8), 8192);

            listener.onStage("waiting_challenge", "Reached " + host + ":" + port + ". Waiting for the console...");
            String clientId = randomClientId();
            String hello = Json.obj(
                    "type", "hello",
                    "protocol", PROTOCOL,
                    "client_id", clientId,
                    "description", deviceName == null || deviceName.isEmpty() ? "Android viewer" : deviceName,
                    "os", "android",
                    "version", VERSION);
            sendLine(writer, hello);

            Map<String, Object> challenge = readObject(reader);
            if (challenge == null) {
                if (!stopped) listener.onError("The console closed the connection before the handshake.");
                return;
            }
            String type = Json.str(challenge, "type", "");
            if (!"challenge".equals(type)) {
                if ("error".equals(type)) {
                    listener.onError(Json.str(challenge, "message", "The console refused the connection."));
                } else if (!stopped) {
                    listener.onError("Unexpected reply from the console (expected challenge, got '" + type + "').");
                }
                return;
            }
            String salt = Json.str(challenge, "salt", "");
            String serverName = Json.str(challenge, "server_name", host);
            String serverVersion = Json.str(challenge, "server_version", "-");

            listener.onStage("waiting_auth", "Found " + serverName + " (v" + serverVersion + "). Signing in...");
            sendLine(writer, Json.obj("type", "auth", "proof", proof(salt, password)));

            Map<String, Object> auth = readObject(reader);
            if (auth == null) {
                if (!stopped) listener.onError("The console closed the connection during sign-in.");
                return;
            }
            String authType = Json.str(auth, "type", "");
            if ("auth_result".equals(authType)) {
                if (!Json.bool(auth, "ok", false)) {
                    listener.onError("Authentication failed: " + Json.str(auth, "message", "not allowed"));
                    return;
                }
            } else if ("error".equals(authType)) {
                listener.onError("Authentication failed: " + Json.str(auth, "message", "not allowed"));
                return;
            } else {
                listener.onError("Unexpected reply during sign-in (got '" + authType + "').");
                return;
            }

            Map<String, Object> session = readObject(reader);
            int fps = 30;
            if (session != null) {
                if ("session".equals(Json.str(session, "type", ""))) {
                    fps = (int) Json.num(session, "fps", 30);
                } else if ("error".equals(Json.str(session, "type", ""))) {
                    listener.onError(Json.str(session, "message", "The console could not start a session."));
                    return;
                }
            }
            if (fps <= 0) fps = 30;
            listener.onStage("session", "Connected to " + serverName + " (v" + serverVersion
                    + ") at up to " + fps + " fps. Waiting for the first frame...");

            long frames = 0;
            long bytes = 0;
            long lastSeq = -1;
            while (!stopped) {
                String line;
                try {
                    line = reader.readLine();
                } catch (SocketTimeoutException te) {
                    continue;
                } catch (IOException io) {
                    if (!stopped) listener.onError("Connection lost: " + io.getMessage());
                    return;
                }
                if (line == null) {
                    if (!stopped) listener.onClosed("Disconnected by the console.");
                    return;
                }
                String trimmed = line.trim();
                if (trimmed.isEmpty()) continue;
                if (trimmed.charAt(0) != '{') continue;
                Map<String, Object> msg = Json.parseObject(trimmed);
                String mt = Json.str(msg, "type", "");
                if ("frame".equals(mt)) {
                    long seq = Json.num(msg, "seq", 0);
                    if (seq < lastSeq) continue; // drop stale duplicates
                    lastSeq = seq;
                    String b64 = Json.str(msg, "jpeg_b64", "");
                    if (b64.isEmpty()) continue;
                    byte[] jpeg = Base64Codec.decode(b64);
                    if (jpeg.length == 0) continue;
                    frames++;
                    bytes += jpeg.length;
                    listener.onFrame(jpeg, seq, fps, frames, bytes);
                    // The console peeks for client messages between frames
                    // (blocking up to its read timeout), so report stats after
                    // every frame just like the desktop viewer does. This
                    // keeps the stream flowing at full frame rate.
                    try {
                        sendLine(writer, Json.obj(
                                "type", "stats",
                                "client_id", clientId,
                                "frames_received", frames,
                                "bytes_received", bytes,
                                "latency_ms", 0.0));
                    } catch (IOException e) {
                        if (!stopped) listener.onError("Connection lost: " + e.getMessage());
                        return;
                    }
                } else if ("bye".equals(mt)) {
                    if (!stopped) listener.onClosed("Disconnected by the console.");
                    return;
                } else if ("error".equals(mt)) {
                    if (!stopped) listener.onError(Json.str(msg, "message", "The console reported an error."));
                    return;
                }
            }
            // Graceful close: tell the console we are leaving.
            if (stopped) {
                try {
                    sendLine(writer, Json.obj("type", "bye", "reason", "viewer closed"));
                } catch (IOException ignored) { }
            }
        } catch (Exception e) {
            if (!stopped) listener.onError("Connection error: " + (e.getMessage() == null ? e.toString() : e.getMessage()));
        } finally {
            closeQuietly();
        }
    }

    private static void sendLine(BufferedWriter writer, String json) throws IOException {
        writer.write(json);
        writer.write('\n');
        writer.flush();
    }

    private static Map<String, Object> readObject(BufferedReader reader) throws IOException {
        String line = reader.readLine();
        if (line == null) return null;
        return Json.parseObject(line.trim());
    }
}
