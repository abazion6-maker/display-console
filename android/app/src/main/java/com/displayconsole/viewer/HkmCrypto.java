package com.displayconsole.viewer;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.MessageDigest;
import java.security.PublicKey;
import java.security.SecureRandom;
import java.security.interfaces.ECPublicKey;
import java.security.spec.ECGenParameterSpec;
import java.security.spec.ECParameterSpec;
import java.security.spec.ECPoint;
import java.security.spec.ECPublicKeySpec;
import java.util.Arrays;

import javax.crypto.Cipher;
import javax.crypto.KeyAgreement;
import javax.crypto.Mac;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.SecretKeySpec;

/**
 * Authenticated transport encryption matching Rust `src/crypto.rs` bit-for-bit:
 *   - Ephemeral ECDH over NIST P-256 (`secp256r1`)
 *   - RFC 5869 HKDF-SHA256 bound to the handshake transcript
 *   - AES-256-GCM record framing (`0x03`) with strictly sequential 96-bit nonces
 *   - AES-256-GCM UDP audio datagrams (`HKME`) with a 64-packet anti-replay window
 */
public final class HkmCrypto {
    public static final int FRAME_TAG_ENC = 0x03;
    public static final int GCM_TAG_BITS = 128;
    public static final int GCM_TAG_BYTES = 16;

    private static final byte DIR_S2C_TCP = 1;
    private static final byte DIR_C2S_TCP = 2;

    private final KeyPair keyPair;
    public final String publicB64;

    private HkmCrypto(KeyPair keyPair, String publicB64) {
        this.keyPair = keyPair;
        this.publicB64 = publicB64;
    }

    public static HkmCrypto generate() throws GeneralSecurityException {
        KeyPairGenerator kpg = KeyPairGenerator.getInstance("EC");
        kpg.initialize(new ECGenParameterSpec("secp256r1"), new SecureRandom());
        KeyPair kp = kpg.generateKeyPair();
        ECPublicKey pub = (ECPublicKey) kp.getPublic();
        ECPoint w = pub.getW();
        byte[] raw = new byte[65];
        raw[0] = 0x04;
        copyFixed32(w.getAffineX(), raw, 1);
        copyFixed32(w.getAffineY(), raw, 33);
        return new HkmCrypto(kp, Base64Codec.encode(raw));
    }

    private static void copyFixed32(BigInteger v, byte[] dst, int offset) {
        byte[] b = v.toByteArray();
        int srcStart = b.length > 32 ? b.length - 32 : 0;
        int copyLen = Math.min(32, b.length);
        int dstStart = offset + (32 - copyLen);
        System.arraycopy(b, srcStart, dst, dstStart, copyLen);
    }

    public static String randomNonceHex() {
        byte[] b = new byte[16];
        new SecureRandom().nextBytes(b);
        StringBuilder sb = new StringBuilder(32);
        for (byte x : b) sb.append(String.format("%02x", x & 0xFF));
        return sb.toString();
    }

    public static String channelBoundProof(String salt, String password, String serverPubB64, String clientPubB64) {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            md.update(salt.getBytes(StandardCharsets.UTF_8));
            md.update((password == null ? "" : password).getBytes(StandardCharsets.UTF_8));
            md.update(serverPubB64.getBytes(StandardCharsets.UTF_8));
            md.update(clientPubB64.getBytes(StandardCharsets.UTF_8));
            byte[] out = md.digest();
            StringBuilder sb = new StringBuilder(out.length * 2);
            for (byte x : out) sb.append(String.format("%02x", x & 0xFF));
            return sb.toString();
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }

    public SessionCrypto deriveClientSession(String challengeSalt, String clientNonce,
                                             String clientPubB64, String serverPubB64) throws GeneralSecurityException {
        byte[] peerRaw = Base64Codec.decode(serverPubB64);
        if (peerRaw.length != 65 || peerRaw[0] != 0x04) {
            throw new GeneralSecurityException("invalid server ECDH P-256 public key");
        }
        BigInteger x = new BigInteger(1, Arrays.copyOfRange(peerRaw, 1, 33));
        BigInteger y = new BigInteger(1, Arrays.copyOfRange(peerRaw, 33, 65));
        ECParameterSpec params = ((ECPublicKey) keyPair.getPublic()).getParams();
        PublicKey peerPub = KeyFactory.getInstance("EC").generatePublic(new ECPublicKeySpec(new ECPoint(x, y), params));

        KeyAgreement ka = KeyAgreement.getInstance("ECDH");
        ka.init(keyPair.getPrivate());
        ka.doPhase(peerPub, true);
        byte[] shared = ka.generateSecret();

        MessageDigest sha = MessageDigest.getInstance("SHA-256");
        sha.update(challengeSalt.getBytes(StandardCharsets.UTF_8));
        sha.update((byte) '|');
        sha.update(clientNonce.getBytes(StandardCharsets.UTF_8));
        sha.update((byte) '|');
        sha.update(clientPubB64.getBytes(StandardCharsets.UTF_8));
        sha.update((byte) '|');
        sha.update(serverPubB64.getBytes(StandardCharsets.UTF_8));
        byte[] transcriptSalt = sha.digest();

        byte[] prk = hmacSha256(transcriptSalt, shared);
        byte[] s2c = hkdfExpand(prk, "hkm-e2ee-v1-s2c", 32);
        byte[] c2s = hkdfExpand(prk, "hkm-e2ee-v1-c2s", 32);
        byte[] aud = hkdfExpand(prk, "hkm-e2ee-v1-aud", 32);
        byte[] sasBytes = hkdfExpand(prk, "hkm-e2ee-v1-sas", 3);
        String sas = String.format("%02X%02X%02X", sasBytes[0] & 0xFF, sasBytes[1] & 0xFF, sasBytes[2] & 0xFF);

        return new SessionCrypto(
                new StreamCipher(c2s, DIR_C2S_TCP),
                new StreamCipher(s2c, DIR_S2C_TCP),
                new AudioCipher(aud),
                sas);
    }

    private static byte[] hmacSha256(byte[] key, byte[] data) throws GeneralSecurityException {
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec(key, "HmacSHA256"));
        return mac.doFinal(data);
    }

    private static byte[] hkdfExpand(byte[] prk, String info, int len) throws GeneralSecurityException {
        byte[] infoBytes = info.getBytes(StandardCharsets.UTF_8);
        byte[] input = new byte[infoBytes.length + 1];
        System.arraycopy(infoBytes, 0, input, 0, infoBytes.length);
        input[infoBytes.length] = 0x01;
        byte[] block = hmacSha256(prk, input);
        return Arrays.copyOf(block, len);
    }

    public static final class SessionCrypto {
        public final StreamCipher tx;
        public final StreamCipher rx;
        public final AudioCipher audio;
        public final String sas;

        SessionCrypto(StreamCipher tx, StreamCipher rx, AudioCipher audio, String sas) {
            this.tx = tx;
            this.rx = rx;
            this.audio = audio;
            this.sas = sas;
        }
    }

    public static final class Record {
        public final int innerTag;
        public final byte[] payload;

        Record(int innerTag, byte[] payload) {
            this.innerTag = innerTag;
            this.payload = payload;
        }
    }

    public static final class StreamCipher {
        private final SecretKeySpec key;
        private final byte dir;
        private long seq = 0;

        StreamCipher(byte[] keyBytes, byte dir) {
            this.key = new SecretKeySpec(keyBytes, "AES");
            this.dir = dir;
        }

        private static byte[] tcpNonce(long seq) {
            byte[] n = new byte[12];
            ByteBuffer.wrap(n, 4, 8).putLong(seq);
            return n;
        }

        private static byte[] tcpAad(byte dir, long seq) {
            byte[] aad = new byte[9];
            aad[0] = dir;
            ByteBuffer.wrap(aad, 1, 8).putLong(seq);
            return aad;
        }

        public void writeRecord(DataOutputStream out, int innerTag, byte[] payload) throws IOException {
            try {
                long curSeq = seq++;
                byte[] plain = new byte[1 + payload.length];
                plain[0] = (byte) innerTag;
                System.arraycopy(payload, 0, plain, 1, payload.length);
                Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
                cipher.init(Cipher.ENCRYPT_MODE, key, new GCMParameterSpec(GCM_TAG_BITS, tcpNonce(curSeq)));
                cipher.updateAAD(tcpAad(dir, curSeq));
                byte[] ct = cipher.doFinal(plain);
                out.writeByte(FRAME_TAG_ENC);
                out.writeInt(8 + ct.length);
                out.writeLong(curSeq);
                out.write(ct);
                out.flush();
            } catch (GeneralSecurityException e) {
                throw new IOException("encrypt failed: " + e.getMessage(), e);
            }
        }

        public Record readRecord(DataInputStream in, int maxPayload) throws IOException {
            int tag;
            try {
                tag = in.readUnsignedByte();
            } catch (EOFException eof) {
                return null;
            }
            if (tag != FRAME_TAG_ENC) {
                throw new IOException("expected encrypted record tag 0x03, got " + tag);
            }
            int bodyLen = in.readInt();
            if (bodyLen < 8 + 1 + GCM_TAG_BYTES || bodyLen > maxPayload) {
                throw new IOException("invalid encrypted packet size: " + bodyLen);
            }
            long pktSeq = in.readLong();
            if (pktSeq != seq) {
                throw new IOException("out-of-order or replayed encrypted frame");
            }
            byte[] ct = new byte[bodyLen - 8];
            in.readFully(ct);
            try {
                Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
                cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(GCM_TAG_BITS, tcpNonce(pktSeq)));
                cipher.updateAAD(tcpAad(dir, pktSeq));
                byte[] plain = cipher.doFinal(ct);
                seq++;
                return new Record(plain[0] & 0xFF, Arrays.copyOfRange(plain, 1, plain.length));
            } catch (GeneralSecurityException e) {
                throw new IOException("AES-256-GCM authentication failed", e);
            }
        }
    }

    public static final class AudioCipher {
        private final SecretKeySpec key;
        private boolean init;
        private long maxSeq;
        private long bitmap;

        AudioCipher(byte[] keyBytes) {
            this.key = new SecretKeySpec(keyBytes, "AES");
        }

        public byte[] openAndCheckReplay(byte[] buf, int off, int len, int expectedRate, int expectedCh) {
            if (len < 12 + GCM_TAG_BYTES) return null;
            if (buf[off] != 'H' || buf[off + 1] != 'K' || buf[off + 2] != 'M' || buf[off + 3] != 'E') return null;
            long seq = ((buf[off + 4] & 0xFFL) << 24)
                    | ((buf[off + 5] & 0xFFL) << 16)
                    | ((buf[off + 6] & 0xFFL) << 8)
                    | (buf[off + 7] & 0xFFL);
            int rate = (buf[off + 8] & 0xFF) * 1000;
            int ch = buf[off + 9] & 0xFF;
            if (rate != expectedRate || ch != expectedCh) return null;

            byte[] nonce = new byte[12];
            nonce[4] = 'A';
            nonce[5] = 'U';
            nonce[6] = 'D';
            nonce[7] = 0;
            nonce[8] = buf[off + 4];
            nonce[9] = buf[off + 5];
            nonce[10] = buf[off + 6];
            nonce[11] = buf[off + 7];

            byte[] aad = Arrays.copyOfRange(buf, off, off + 12);
            byte[] ct = Arrays.copyOfRange(buf, off + 12, off + len);
            byte[] pcm;
            try {
                Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
                cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(GCM_TAG_BITS, nonce));
                cipher.updateAAD(aad);
                pcm = cipher.doFinal(ct);
            } catch (GeneralSecurityException e) {
                return null;
            }
            if (!checkAndMark(seq)) return null;
            return pcm;
        }

        private synchronized boolean checkAndMark(long seq) {
            if (!init) {
                init = true;
                maxSeq = seq;
                bitmap = 1L;
                return true;
            }
            long diff = (seq - maxSeq) & 0xFFFFFFFFL;
            if (diff == 0) return false;
            if (diff < 0x80000000L) {
                bitmap = diff >= 64 ? 1L : ((bitmap << (int) diff) | 1L);
                maxSeq = seq;
                return true;
            }
            long back = (maxSeq - seq) & 0xFFFFFFFFL;
            if (back >= 64) return false;
            long mask = 1L << (int) back;
            if ((bitmap & mask) != 0) return false;
            bitmap |= mask;
            return true;
        }
    }
}
