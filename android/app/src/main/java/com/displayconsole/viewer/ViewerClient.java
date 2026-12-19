package com.displayconsole.viewer;

import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.net.URL;
import java.net.UnknownHostException;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * HKM Display Viewer network client for HKM DISPLAY CONSOLE. Pure Java so the
 * same code runs on Android / Smart TV and passes desktop JVM tests.
 *
 * Supports:
 *   - Legacy newline-delimited JSON with base64 JPEG frames
 *   - High-speed binary framing (`[0x01][len][json]`, `[0x02][len][seq:u64][rtt*100:u32][jpeg]`)
 *   - UDP PCM audio subscription (`audio_port` advertised in Hello)
 *   - Built-in release update check & APK download
 */
public final class ViewerClient {
    public static final int TCP_PORT = 29452;
    public static final int DISCOVERY_PORT = 29453;
    public static final String PROTOCOL = "display-console-1";
    public static final String VERSION = "1.1.1";
    public static final String DEFAULT_UPDATE_URL =
            "https://raw.githubusercontent.com/abazion6-maker/display-console/main/version.txt";
    public static final String RELEASES_BASE_URL =
            "https://github.com/abazion6-maker/display-console/releases";
    public static final String RELEASES_API_TAGS_URL =
            "https://api.github.com/repos/abazion6-maker/display-console/releases/tags";

    public static final int FRAME_TAG_JSON = 0x01;
    public static final int FRAME_TAG_VIDEO = 0x02;
    public static final int AUDIO_HEADER_LEN = 12;

    public interface Listener {
        void onStage(String stage, String message);
        void onSession(int fps, boolean binaryMode, boolean audioEnabled, int audioRate, int audioChannels,
                       String latencyProfile, boolean encrypted, String sas, HkmCrypto.AudioCipher audioCipher);
        void onFrame(byte[] jpeg, long seq, int fps, long framesReceived, long bytesReceived, double rttMs);
        void onError(String message);
        void onClosed(String reason);
    }

    public static final class UpdateInfo {
        public final String version;
        public final String apkUrl;
        public final String apkSha256;
        public final String releaseUrl;

        public UpdateInfo(String version, String apkUrl, String apkSha256, String releaseUrl) {
            this.version = version;
            this.apkUrl = apkUrl;
            this.apkSha256 = apkSha256;
            this.releaseUrl = releaseUrl;
        }
    }

    private static final class ApkAsset {
        final String url;
        final String sha256;
        ApkAsset(String url, String sha256) { this.url = url; this.sha256 = sha256; }
    }

    public interface DownloadProgress {
        void onProgress(long downloaded, long total);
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
            if (host == null || host.isEmpty()) return ip + ":" + port;
            return host + " \u2022 " + ip + ":" + port;
        }
    }

    private volatile boolean stopped;
    private volatile boolean binaryActive;
    private volatile Socket socket;
    private volatile DataOutputStream binOut;
    private volatile HkmCrypto.StreamCipher txCipher;
    private Thread thread;

    /** Discover HKM DISPLAY CONSOLE hosts via UDP broadcast announcements. */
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
            name = "HKM Console @ " + ip;
        }
        String version = kv.get("v");
        if (version == null) version = "-";
        return new ConsoleInfo(name, host, version, ip, port);
    }

    /** Compare semver strings; returns true iff {@code remote} is strictly newer than {@code local}. */
    public static boolean isNewerVersion(String remote, String local) {
        int[] a = parseVersionParts(remote);
        int[] b = parseVersionParts(local);
        int n = Math.max(a.length, b.length);
        for (int i = 0; i < n; i++) {
            int va = i < a.length ? a[i] : 0;
            int vb = i < b.length ? b[i] : 0;
            if (va > vb) return true;
            if (va < vb) return false;
        }
        return false;
    }

    private static int[] parseVersionParts(String s) {
        if (s == null) return new int[0];
        String cleaned = s.trim();
        if (cleaned.startsWith("v") || cleaned.startsWith("V")) cleaned = cleaned.substring(1);
        String[] parts = cleaned.split("\\.");
        List<Integer> out = new ArrayList<>();
        for (String p : parts) {
            StringBuilder digits = new StringBuilder();
            for (int i = 0; i < p.length(); i++) {
                char ch = p.charAt(i);
                if (Character.isDigit(ch)) digits.append(ch);
                else break;
            }
            if (digits.length() > 0) {
                try { out.add(Integer.parseInt(digits.toString())); } catch (NumberFormatException ignored) { }
            }
        }
        int[] arr = new int[out.size()];
        for (int i = 0; i < out.size(); i++) arr[i] = out.get(i);
        return arr;
    }

    /** Check GitHub version manifest (and tag API if needed) for a newer APK release. */
    public static UpdateInfo checkForUpdate(String versionUrl, String localVersion) throws IOException {
        if (versionUrl == null || !versionUrl.startsWith("https://")) {
            throw new IOException("Update metadata requires an HTTPS URL.");
        }
        String body = httpGetString(versionUrl, 8000);
        String trimmed = body.trim();
        if (trimmed.isEmpty()) return null;
        String ver;
        String apkUrl = null;
        String apkSha256 = null;
        String releaseUrl = null;
        if (trimmed.startsWith("{")) {
            Map<String, Object> obj = Json.parseObject(trimmed);
            ver = Json.str(obj, "tag_name", Json.str(obj, "version", "")).replaceFirst("^[vV]", "");
            releaseUrl = Json.str(obj, "html_url", null);
            ApkAsset asset = findApkAssetInJson(trimmed);
            if (asset != null) {
                apkUrl = asset.url;
                apkSha256 = asset.sha256;
            }
        } else {
            ver = trimmed.split("\\s+")[0].replaceFirst("^[vV]", "");
        }
        if (ver.isEmpty() || !isNewerVersion(ver, localVersion)) return null;
        if (releaseUrl == null || releaseUrl.isEmpty()) {
            releaseUrl = RELEASES_BASE_URL + "/tag/v" + ver;
        }
        if (apkUrl == null && versionUrl.contains("githubusercontent.com")) {
            try {
                String apiBody = httpGetString(RELEASES_API_TAGS_URL + "/v" + ver, 6000);
                ApkAsset found = findApkAssetInJson(apiBody);
                if (found != null) {
                    apkUrl = found.url;
                    apkSha256 = found.sha256;
                }
            } catch (IOException ignored) { }
        }
        if (apkUrl == null || apkUrl.isEmpty()) {
            apkUrl = RELEASES_BASE_URL + "/download/v" + ver + "/DisplayViewer-" + ver + ".apk";
        }
        if (apkSha256 == null) {
            throw new IOException("Release metadata has no SHA-256 digest; APK auto-update is blocked.");
        }
        return new UpdateInfo(ver, apkUrl, apkSha256, releaseUrl);
    }

    private static ApkAsset findApkAssetInJson(String json) {
        int assetsAt = json.indexOf("\"assets\"");
        int i = assetsAt < 0 ? -1 : json.indexOf('[', assetsAt);
        if (i < 0) return null;
        i++;
        while (i < json.length()) {
            char c = json.charAt(i);
            if (Character.isWhitespace(c) || c == ',') { i++; continue; }
            if (c == ']') return null;
            if (c != '{') return null;
            int end = jsonObjectEnd(json, i);
            if (end < 0) return null;
            Map<String, Object> asset = Json.parseObject(json.substring(i, end + 1));
            String name = Json.str(asset, "name", "");
            String url = Json.str(asset, "browser_download_url", "");
            String digest = parseSha256Digest(Json.str(asset, "digest", ""));
            if (name.toLowerCase().endsWith(".apk") && !url.isEmpty() && digest != null) {
                return new ApkAsset(url, digest);
            }
            i = end + 1;
        }
        return null;
    }

    private static int jsonObjectEnd(String json, int start) {
        int depth = 0;
        boolean inString = false;
        boolean escaped = false;
        for (int i = start; i < json.length(); i++) {
            char c = json.charAt(i);
            if (inString) {
                if (escaped) escaped = false;
                else if (c == '\\') escaped = true;
                else if (c == '"') inString = false;
            } else if (c == '"') inString = true;
            else if (c == '{') depth++;
            else if (c == '}' && --depth == 0) return i;
        }
        return -1;
    }

    private static String parseSha256Digest(String digest) {
        if (digest == null || !digest.startsWith("sha256:")) return null;
        String hex = digest.substring(7).toLowerCase();
        return hex.matches("[0-9a-f]{64}") ? hex : null;
    }

    private static String httpGetString(String urlStr, int timeoutMs) throws IOException {
        HttpURLConnection conn = (HttpURLConnection) new URL(urlStr).openConnection();
        conn.setConnectTimeout(timeoutMs);
        conn.setReadTimeout(timeoutMs);
        conn.setInstanceFollowRedirects(true);
        conn.setRequestProperty("User-Agent", "HKM-Display-Viewer/" + VERSION);
        try {
            int code = conn.getResponseCode();
            if (code < 200 || code >= 300) throw new IOException("HTTP " + code);
            if (!"https".equalsIgnoreCase(conn.getURL().getProtocol())) {
                throw new IOException("Update metadata redirected to a non-HTTPS URL.");
            }
            InputStream in = conn.getInputStream();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while ((n = in.read(buf)) != -1) out.write(buf, 0, n);
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        } finally {
            conn.disconnect();
        }
    }

    /** Stream an APK and verify both its ZIP header and the release SHA-256 digest. */
    public static long downloadApk(String urlStr, File dest, String expectedSha256,
                                   DownloadProgress progress) throws IOException {
        if (urlStr == null || !urlStr.startsWith("https://")) {
            throw new IOException("APK updates require an HTTPS download URL.");
        }
        String expected = parseSha256Digest("sha256:" + (expectedSha256 == null ? "" : expectedSha256));
        if (expected == null) throw new IOException("Release has no valid SHA-256 APK digest.");
        File parent = dest.getParentFile();
        if (parent != null && !parent.exists()) parent.mkdirs();
        HttpURLConnection conn = (HttpURLConnection) new URL(urlStr).openConnection();
        conn.setConnectTimeout(15000);
        conn.setReadTimeout(120000);
        conn.setInstanceFollowRedirects(true);
        conn.setRequestProperty("User-Agent", "HKM-Display-Viewer/" + VERSION);
        try {
            int code = conn.getResponseCode();
            if (code < 200 || code >= 300) throw new IOException("HTTP " + code);
            if (!"https".equalsIgnoreCase(conn.getURL().getProtocol())) {
                throw new IOException("APK download redirected to a non-HTTPS URL.");
            }
            long total = conn.getContentLengthLong();
            byte[] buf = new byte[16384];
            byte[] magic = new byte[4];
            MessageDigest digest;
            try { digest = MessageDigest.getInstance("SHA-256"); }
            catch (Exception e) { throw new IOException("SHA-256 is unavailable.", e); }
            int magicLen = 0;
            long downloaded = 0;
            File partial = new File(dest.getParentFile(), dest.getName() + "." + java.util.UUID.randomUUID() + ".part");
            try {
                try (InputStream in = conn.getInputStream(); FileOutputStream out = new FileOutputStream(partial)) {
                    int n;
                    while ((n = in.read(buf)) != -1) {
                        if (magicLen < 4) {
                            int cp = Math.min(4 - magicLen, n);
                            System.arraycopy(buf, 0, magic, magicLen, cp);
                            magicLen += cp;
                        }
                        out.write(buf, 0, n);
                        digest.update(buf, 0, n);
                        downloaded += n;
                        if (progress != null) progress.onProgress(downloaded, total);
                    }
                    out.flush();
                }
                if (downloaded < 4 || magic[0] != 'P' || magic[1] != 'K' || magic[2] != 0x03 || magic[3] != 0x04) {
                    throw new IOException("Downloaded file is not a valid APK.");
                }
                StringBuilder actual = new StringBuilder(64);
                for (byte b : digest.digest()) actual.append(String.format(java.util.Locale.ROOT, "%02x", b & 0xFF));
                if (!expected.equals(actual.toString())) {
                    throw new IOException("Downloaded APK SHA-256 does not match release metadata.");
                }
                if (dest.exists() && !dest.delete()) {
                    throw new IOException("Could not replace the cached APK.");
                }
                if (!partial.renameTo(dest)) {
                    throw new IOException("Could not finalize the verified APK download.");
                }
                return downloaded;
            } finally {
                if (partial.exists()) partial.delete();
            }
        } finally {
            conn.disconnect();
        }
    }

    /** Resolve a manually typed address ("192.168.1.20", "192.168.1.20:29452", "my-pc"). */
    public static ConsoleInfo fromManualAddress(String raw, int defaultPort) throws UnknownHostException {
        String text = raw == null ? "" : raw.trim();
        int port = defaultPort;
        String cleaned = text
                .replaceFirst("^https?://", "")
                .replaceFirst("/.*$", "");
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
        return new ConsoleInfo("HKM Console at " + ip, text, "-", ip, port);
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
                      final String deviceName, final int audioPort, final Listener listener) {
        stopped = false;
        binaryActive = false;
        thread = new Thread(new Runnable() {
            @Override
            public void run() {
                runConnection(host, port, password, deviceName, audioPort, listener);
            }
        }, "viewer-stream");
        thread.setDaemon(true);
        thread.start();
    }

    public void sendAudioToggle(final boolean enabled) {
        final DataOutputStream out = binOut;
        final HkmCrypto.StreamCipher tx = txCipher;
        if (out == null) return;
        final String json = Json.obj("type", "set_audio", "enabled", enabled);
        Thread t = new Thread(new Runnable() {
            @Override public void run() {
                try {
                    synchronized (out) {
                        if (tx != null) tx.writeRecord(out, FRAME_TAG_JSON, json.getBytes(StandardCharsets.UTF_8));
                        else if (binaryActive) writeBinaryJson(out, json);
                        else {
                            byte[] b = (json + "\n").getBytes(StandardCharsets.UTF_8);
                            out.write(b);
                            out.flush();
                        }
                    }
                } catch (IOException ignored) { }
            }
        }, "viewer-audio-ctrl");
        t.setDaemon(true);
        t.start();
    }

    public void sendLatencyProfile(final String profileCode) {
        final DataOutputStream out = binOut;
        final HkmCrypto.StreamCipher tx = txCipher;
        if (out == null) return;
        final String json = Json.obj("type", "set_latency_profile", "profile", profileCode);
        Thread t = new Thread(new Runnable() {
            @Override public void run() {
                try {
                    synchronized (out) {
                        if (tx != null) tx.writeRecord(out, FRAME_TAG_JSON, json.getBytes(StandardCharsets.UTF_8));
                        else if (binaryActive) writeBinaryJson(out, json);
                        else {
                            byte[] b = (json + "\n").getBytes(StandardCharsets.UTF_8);
                            out.write(b);
                            out.flush();
                        }
                    }
                } catch (IOException ignored) { }
            }
        }, "viewer-prof-ctrl");
        t.setDaemon(true);
        t.start();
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
        binOut = null;
        txCipher = null;
        Socket s = socket;
        if (s != null) {
            try { s.close(); } catch (IOException ignored) { }
        }
        socket = null;
    }

    private void runConnection(String host, int port, String password, String deviceName,
                               int audioPort, Listener listener) {
        Socket s = new Socket();
        socket = s;
        try {
            listener.onStage("connecting", "Connecting to " + host + ":" + port + "...");
            try {
                s.connect(new InetSocketAddress(host, port), 5000);
            } catch (IOException e) {
                if (!stopped) {
                    listener.onError("Could not reach " + host + ":" + port + " (" + e.getMessage()
                            + "). Ensure HKM DISPLAY CONSOLE is open with Sharing ON.");
                }
                return;
            }
            s.setSoTimeout(10000);
            s.setTcpNoDelay(true);
            BufferedInputStream rawIn = new BufferedInputStream(s.getInputStream(), 65536);
            DataOutputStream out = new DataOutputStream(new BufferedOutputStream(s.getOutputStream(), 16384));
            binOut = out;

            listener.onStage("waiting_challenge", "Reached " + host + ":" + port + ". Waiting for HKM DISPLAY CONSOLE...");
            String clientId = randomClientId();
            HkmCrypto kp = HkmCrypto.generate();
            String clientNonce = HkmCrypto.randomNonceHex();
            String hello = Json.obj(
                    "type", "hello",
                    "protocol", PROTOCOL,
                    "client_id", clientId,
                    "description", deviceName == null || deviceName.isEmpty() ? "HKM Android Viewer" : deviceName,
                    "os", "android",
                    "version", VERSION,
                    "binary_frames", true,
                    "audio_port", audioPort,
                    "e2ee", true,
                    "client_pub", kp.publicB64,
                    "client_nonce", clientNonce);
            sendLineBytes(out, hello);

            String chLine = readLineUtf8(rawIn);
            Map<String, Object> challenge = chLine == null ? null : Json.parseObject(chLine.trim());
            if (challenge == null) {
                if (!stopped) listener.onError("HKM DISPLAY CONSOLE closed the connection before the handshake.");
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
            boolean chE2ee = Json.bool(challenge, "e2ee", false);
            String serverPub = Json.str(challenge, "server_pub", "");
            if (!chE2ee || serverPub.isEmpty()) {
                listener.onError("Console does not support ECDH P-256 + AES-256-GCM encryption; update HKM DISPLAY CONSOLE.");
                return;
            }

            HkmCrypto.SessionCrypto crypto = kp.deriveClientSession(salt, clientNonce, kp.publicB64, serverPub);
            txCipher = crypto.tx;
            DataInputStream din = new DataInputStream(rawIn);

            listener.onStage("waiting_auth", "Encrypted link established (SAS " + crypto.sas + "). Signing into " + serverName + " (v" + serverVersion + ")...");
            String boundProof = HkmCrypto.channelBoundProof(salt, password, serverPub, kp.publicB64);
            byte[] authBytes = Json.obj("type", "auth", "proof", boundProof).getBytes(StandardCharsets.UTF_8);
            synchronized (out) { crypto.tx.writeRecord(out, FRAME_TAG_JSON, authBytes); }

            HkmCrypto.Record authRec = crypto.rx.readRecord(din, 65536 + 64);
            if (authRec == null) {
                if (!stopped) listener.onError("The console closed the connection during sign-in.");
                return;
            }
            Map<String, Object> auth = Json.parseObject(new String(authRec.payload, StandardCharsets.UTF_8).trim());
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

            HkmCrypto.Record sessRec = crypto.rx.readRecord(din, 65536 + 64);
            Map<String, Object> session = sessRec == null ? null : Json.parseObject(new String(sessRec.payload, StandardCharsets.UTF_8).trim());
            int fps = 30;
            boolean useBinary = true;
            boolean audioEnabled = false;
            int audioRate = 48000;
            int audioChannels = 2;
            String latencyProfile = "ultra_low";
            boolean encrypted = true;
            String sas = crypto.sas;
            if (session != null) {
                if ("session".equals(Json.str(session, "type", ""))) {
                    fps = (int) Json.num(session, "fps", 30);
                    useBinary = Json.bool(session, "binary_frames", true);
                    audioEnabled = Json.bool(session, "audio_enabled", false);
                    audioRate = (int) Json.num(session, "audio_rate", 48000);
                    audioChannels = (int) Json.num(session, "audio_channels", 2);
                    latencyProfile = Json.str(session, "latency_profile", "ultra_low");
                    encrypted = Json.bool(session, "encrypted", true);
                    sas = Json.str(session, "sas", crypto.sas);
                } else if ("error".equals(Json.str(session, "type", ""))) {
                    listener.onError(Json.str(session, "message", "The console could not start a session."));
                    return;
                }
            }
            if (fps <= 0) fps = 30;
            binaryActive = useBinary;
            listener.onSession(fps, useBinary, audioEnabled, audioRate, audioChannels, latencyProfile, encrypted, sas, crypto.audio);
            listener.onStage("session", "Encrypted session (SAS " + sas + ") ready with " + serverName + " (v" + serverVersion
                    + ") at up to " + fps + " fps.");

            long frames = 0;
            long bytes = 0;
            long lastSeq = -1;
            long lastFrameAt = 0;

            while (!stopped) {
                HkmCrypto.Record rec;
                try {
                    rec = crypto.rx.readRecord(din, 32 * 1024 * 1024 + 64);
                } catch (SocketTimeoutException te) {
                    continue;
                } catch (IOException io) {
                    if (!stopped) listener.onError("Connection lost: " + io.getMessage());
                    return;
                }
                if (rec == null) {
                    if (!stopped) listener.onClosed("Disconnected by HKM DISPLAY CONSOLE.");
                    return;
                }
                if (rec.innerTag == FRAME_TAG_VIDEO) {
                    byte[] p = rec.payload;
                    if (p.length < 12) continue;
                    long seq = java.nio.ByteBuffer.wrap(p, 0, 8).getLong();
                    long rttX100 = java.nio.ByteBuffer.wrap(p, 8, 4).getInt() & 0xFFFFFFFFL;
                    byte[] jpeg = java.util.Arrays.copyOfRange(p, 12, p.length);
                    if (seq < lastSeq) continue;
                    lastSeq = seq;
                    frames++;
                    bytes += jpeg.length;
                    double rttMs = rttX100 / 100.0;
                    long now = System.currentTimeMillis();
                    if (rttMs <= 0.0 && lastFrameAt > 0) rttMs = Math.max(0L, now - lastFrameAt);
                    lastFrameAt = now;
                    listener.onFrame(jpeg, seq, fps, frames, bytes, rttMs);
                    byte[] ack = Json.obj(
                            "type", "stats",
                            "client_id", clientId,
                            "frames_received", frames,
                            "bytes_received", bytes,
                            "latency_ms", rttMs,
                            "ack_seq", seq).getBytes(StandardCharsets.UTF_8);
                    synchronized (out) { crypto.tx.writeRecord(out, FRAME_TAG_JSON, ack); }
                } else if (rec.innerTag == FRAME_TAG_JSON) {
                    Map<String, Object> msg = Json.parseObject(new String(rec.payload, StandardCharsets.UTF_8));
                    String mt = Json.str(msg, "type", "");
                    if ("session".equals(mt)) {
                        fps = Math.max(1, (int) Json.num(msg, "fps", fps));
                        audioEnabled = Json.bool(msg, "audio_enabled", audioEnabled);
                        latencyProfile = Json.str(msg, "latency_profile", latencyProfile);
                        encrypted = Json.bool(msg, "encrypted", encrypted);
                        sas = Json.str(msg, "sas", sas);
                        listener.onSession(fps, true, audioEnabled,
                                (int) Json.num(msg, "audio_rate", audioRate),
                                (int) Json.num(msg, "audio_channels", audioChannels),
                                latencyProfile, encrypted, sas, crypto.audio);
                    } else if ("bye".equals(mt)) {
                        if (!stopped) listener.onClosed(Json.str(msg, "reason", "Disconnected by HKM DISPLAY CONSOLE."));
                        return;
                    } else if ("error".equals(mt)) {
                        if (!stopped) listener.onError(Json.str(msg, "message", "The console reported an error."));
                        return;
                    }
                }
            }
            if (stopped) {
                try {
                    byte[] bye = Json.obj("type", "bye", "reason", "viewer closed").getBytes(StandardCharsets.UTF_8);
                    synchronized (out) { crypto.tx.writeRecord(out, FRAME_TAG_JSON, bye); }
                } catch (IOException ignored) { }
            }
        } catch (Exception e) {
            if (!stopped) listener.onError("Connection error: " + (e.getMessage() == null ? e.toString() : e.getMessage()));
        } finally {
            closeQuietly();
        }
    }

    private static String readLineUtf8(InputStream in) throws IOException {
        ByteArrayOutputStream bos = new ByteArrayOutputStream(256);
        while (true) {
            int b = in.read();
            if (b < 0) return bos.size() == 0 ? null : new String(bos.toByteArray(), StandardCharsets.UTF_8);
            if (b == '\n') return new String(bos.toByteArray(), StandardCharsets.UTF_8);
            if (b != '\r') bos.write(b);
        }
    }

    private static void sendLineBytes(DataOutputStream out, String json) throws IOException {
        synchronized (out) {
            out.write(json.getBytes(StandardCharsets.UTF_8));
            out.write('\n');
            out.flush();
        }
    }

    private static void writeBinaryJson(DataOutputStream out, String json) throws IOException {
        byte[] payload = json.getBytes(StandardCharsets.UTF_8);
        out.writeByte(FRAME_TAG_JSON);
        out.writeInt(payload.length);
        out.write(payload);
        out.flush();
    }
}
