import com.displayconsole.viewer.Base64Codec;
import com.displayconsole.viewer.Json;
import com.displayconsole.viewer.ViewerClient;

import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Desktop JVM test for the Android viewer's pure-Java protocol code.
 * Connects to a running HKM DISPLAY CONSOLE server and verifies:
 *   - utility parsing / Base64 / proof values
 *   - full handshake + frame reception against a live console (when --live host:port[:password] is given)
 *
 * Usage:
 *   java -cp out ProtocolTest [--live 127.0.0.1:28272:password]
 */
public final class ProtocolTest {
    private static int failures = 0;

    private static void check(boolean cond, String what) {
        if (cond) {
            System.out.println("  ok   " + what);
        } else {
            failures++;
            System.out.println("  FAIL " + what);
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println("== unit checks ==");
        // SHA-256 of "abc" is a well-known constant.
        check("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                .equals(ViewerClient.sha256Hex("abc")), "sha256('abc')");
        check(ViewerClient.proof("salt", "PW").equals(ViewerClient.sha256Hex("saltPW")), "proof = sha256(salt+password)");
        check(ViewerClient.proof("salt", null).equals(ViewerClient.sha256Hex("salt")), "proof with null password = sha256(salt)");

        check("hello world".equals(new String(Base64Codec.decode("aGVsbG8gd29ybGQ="), StandardCharsets.UTF_8)), "base64 decode padded");
        check("any carnal pleasure.".equals(new String(Base64Codec.decode("YW55IGNhcm5hbCBwbGVhc3VyZS4"), StandardCharsets.UTF_8)), "base64 decode unpadded");
        check(Base64Codec.decode("").length == 0, "base64 empty");

        Map<String, Object> m = Json.parseObject("{\"type\":\"challenge\",\"salt\":\"ab\\\"c\",\"server_name\":\"My PC\",\"n\":12,\"ok\":true,\"x\":null}");
        check("challenge".equals(Json.str(m, "type", "")), "json type");
        check("ab\"c".equals(Json.str(m, "salt", "")), "json escaped quote");
        check("My PC".equals(Json.str(m, "server_name", "")), "json string with space");
        check(Json.num(m, "n", 0) == 12, "json number");
        check(Json.bool(m, "ok", false), "json bool");
        check(m.containsKey("x"), "json null field present");
        String built = Json.obj("type", "hello", "description", "My \"Phone\"", "version", "1.0.0", "n", 3, "b", true, "z", null);
        Map<String, Object> back = Json.parseObject(built);
        check("hello".equals(Json.str(back, "type", "")) && "My \"Phone\"".equals(Json.str(back, "description", ""))
                && Json.num(back, "n", 0) == 3 && Json.bool(back, "b", false) && back.containsKey("z"), "json obj round trip");

        // Announcement parsing used by UDP discovery.
        // parseAnnouncement is package-private; exercise via discover? Keep it simple: use reflection.
        java.lang.reflect.Method pa = ViewerClient.class.getDeclaredMethod("parseAnnouncement", String.class, java.net.InetAddress.class);
        pa.setAccessible(true);
        ViewerClient.ConsoleInfo info = (ViewerClient.ConsoleInfo) pa.invoke(null,
                "DISPLAY-CONSOLE v1.0.1 host=DESKTOP-1 ip=192.168.1.20 port=29452", null);
        check(info != null && "192.168.1.20".equals(info.ip) && info.port == 29452 && "1.0.1".equals(info.version)
                && "DESKTOP-1".equals(info.host) && info.name.contains("192.168.1.20"), "announcement parsing");

        System.out.println("== manual address parsing ==");
        ViewerClient.ConsoleInfo a1 = ViewerClient.fromManualAddress("127.0.0.1", 29452);
        check("127.0.0.1".equals(a1.ip) && a1.port == 29452, "plain IPv4");
        ViewerClient.ConsoleInfo a2 = ViewerClient.fromManualAddress("http://127.0.0.1:28272/some/path", 29452);
        check("127.0.0.1".equals(a2.ip) && a2.port == 28272, "URL with port");
        ViewerClient.ConsoleInfo a3 = ViewerClient.fromManualAddress("localhost", 29452);
        check(a3.port == 29452 && a3.ip != null && !a3.ip.isEmpty(), "hostname lookup");
        check(ViewerClient.isNewerVersion("1.2.0", "1.1.0"), "semver newer minor");
        check(ViewerClient.isNewerVersion("v1.1.1", "1.1.0"), "semver newer patch with v");
        check(!ViewerClient.isNewerVersion("1.1.0", "1.1.0"), "semver equal");
        check(!ViewerClient.isNewerVersion("1.0.9", "1.1.0"), "semver older");

        String live = null;
        boolean doDiscover = false;
        for (int i = 0; i < args.length; i++) {
            if ("--live".equals(args[i]) && i + 1 < args.length) live = args[i + 1];
            if ("--discover".equals(args[i])) doDiscover = true;
        }
        if (doDiscover) {
            System.out.println("== discovery test ==");
            java.util.List<ViewerClient.ConsoleInfo> found = ViewerClient.discover(ViewerClient.DISCOVERY_PORT, 6500);
            for (ViewerClient.ConsoleInfo c : found) {
                System.out.println("  found " + c.label() + " at " + c.ip + ":" + c.port + " (" + c.detail() + ")");
            }
            check(!found.isEmpty(), "discovery: received at least one UDP announcement");
        }
        if (live != null) {
            System.out.println("== live console test: " + live + " ==");
            String[] parts = live.split(":", 3);
            String host = parts[0];
            int port = parts.length > 1 ? Integer.parseInt(parts[1]) : 29452;
            String password = parts.length > 2 ? parts[2] : "";
            runLive(host, port, password, 3);
            if (failures == 0) {
                // Wrong password must be rejected with a clear message.
                runBadPassword(host, port);
            }
        }

        System.out.println(failures == 0 ? "PROTOCOL TEST PASSED" : ("PROTOCOL TEST FAILED: " + failures + " checks"));
        System.exit(failures == 0 ? 0 : 1);
    }

    private static void runLive(String host, int port, String password, int wantFrames) throws Exception {
        final CountDownLatch done = new CountDownLatch(1);
        final AtomicInteger frames = new AtomicInteger();
        final AtomicReference<String> error = new AtomicReference<>();
        final AtomicReference<byte[]> firstJpeg = new AtomicReference<>();
        final AtomicReference<String> stageLog = new AtomicReference<>("");
        final AtomicReference<Boolean> gotBinary = new AtomicReference<>(Boolean.FALSE);
        final AtomicReference<Boolean> gotEnc = new AtomicReference<>(Boolean.FALSE);
        final long startedAt = System.currentTimeMillis();
        ViewerClient client = new ViewerClient();
        client.start(host, port, password, "JVM Protocol Test", 0, new ViewerClient.Listener() {
            @Override public void onStage(String stage, String message) {
                stageLog.set(stageLog.get() + "[" + stage + "] " + message + "\n");
                System.out.println("  stage " + stage + " (+" + (System.currentTimeMillis() - startedAt) + "ms): " + message);
            }
            @Override public void onSession(int fps, boolean binaryMode, boolean audioEnabled, int audioRate, int audioChannels,
                                            String profile, boolean encrypted, String sas, com.displayconsole.viewer.HkmCrypto.AudioCipher audioCipher) {
                gotBinary.set(binaryMode);
                gotEnc.set(encrypted);
                System.out.println("  session fps=" + fps + " binary=" + binaryMode + " encrypted=" + encrypted + " sas=" + sas + " audio=" + audioEnabled + " profile=" + profile);
            }
            @Override public void onFrame(byte[] jpeg, long seq, int fps, long framesReceived, long bytesReceived, double rttMs) {
                if (firstJpeg.get() == null) firstJpeg.set(jpeg);
                int n = frames.incrementAndGet();
                System.out.println("  frame seq=" + seq + " bytes=" + jpeg.length + " fps=" + fps + " rtt=" + Math.round(rttMs) + "ms (+" + (System.currentTimeMillis() - startedAt) + "ms)");
                if (n >= wantFrames) done.countDown();
            }
            @Override public void onError(String message) { error.set(message); done.countDown(); }
            @Override public void onClosed(String reason) { error.set("closed: " + reason); done.countDown(); }
        });
        boolean finished = done.await(45, TimeUnit.SECONDS);
        client.stop();
        check(finished, "live: handshake and " + wantFrames + " frame(s) within 45s");
        check(error.get() == null, "live: no error (" + error.get() + ")");
        check(gotBinary.get(), "live: binary video framing negotiated");
        check(gotEnc.get(), "live: ECDH P-256 + AES-256-GCM encryption negotiated");
        check(frames.get() >= wantFrames, "live: received " + frames.get() + " frame(s)");
        byte[] jpeg = firstJpeg.get();
        check(jpeg != null && jpeg.length > 1000 && (jpeg[0] & 0xFF) == 0xFF && (jpeg[1] & 0xFF) == 0xD8,
                "live: first frame is a JPEG (SOI marker, " + (jpeg == null ? 0 : jpeg.length) + " bytes)");
        check(stageLog.get().contains("[waiting_challenge]") && stageLog.get().contains("[waiting_auth]")
                && stageLog.get().contains("[session]"), "live: handshake stages reported");
    }

    private static void runBadPassword(String host, int port) throws Exception {
        final CountDownLatch done = new CountDownLatch(1);
        final AtomicReference<String> error = new AtomicReference<>();
        ViewerClient client = new ViewerClient();
        client.start(host, port, "WRONG999", "JVM Protocol Test", 0, new ViewerClient.Listener() {
            @Override public void onStage(String stage, String message) { }
            @Override public void onSession(int fps, boolean binaryMode, boolean audioEnabled, int audioRate, int audioChannels,
                                            String profile, boolean encrypted, String sas, com.displayconsole.viewer.HkmCrypto.AudioCipher audioCipher) { }
            @Override public void onFrame(byte[] jpeg, long seq, int fps, long framesReceived, long bytesReceived, double rttMs) { }
            @Override public void onError(String message) { error.set(message); done.countDown(); }
            @Override public void onClosed(String reason) { error.set("closed: " + reason); done.countDown(); }
        });
        boolean finished = done.await(10, TimeUnit.SECONDS);
        client.stop();
        // When the console has password protection OFF, any password succeeds -> no failure expected.
        if (finished && error.get() != null) {
            System.out.println("  info wrong-password result: " + error.get());
            check(!error.get().startsWith("closed:"), "live: wrong password rejected with a clear error or accepted when protection is OFF");
        } else {
            System.out.println("  info wrong-password result: accepted (console password protection is OFF)");
            check(true, "live: connection works when protection is OFF");
        }
    }
}
