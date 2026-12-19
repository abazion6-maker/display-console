package com.displayconsole.viewer;

/**
 * Self-contained Base64 decoder (works on every Android API level and on a
 * desktop JVM) that tolerates missing padding and whitespace.
 */
public final class Base64Codec {
    private Base64Codec() {}

    private static final int[] TABLE = new int[256];
    private static final char[] ENC = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".toCharArray();

    public static String encode(byte[] data) {
        if (data == null || data.length == 0) return "";
        StringBuilder sb = new StringBuilder(((data.length + 2) / 3) * 4);
        for (int i = 0; i < data.length; i += 3) {
            int b0 = data[i] & 0xFF;
            int b1 = (i + 1 < data.length) ? (data[i + 1] & 0xFF) : 0;
            int b2 = (i + 2 < data.length) ? (data[i + 2] & 0xFF) : 0;
            int n = (b0 << 16) | (b1 << 8) | b2;
            sb.append(ENC[(n >> 18) & 63]);
            sb.append(ENC[(n >> 12) & 63]);
            sb.append((i + 1 < data.length) ? ENC[(n >> 6) & 63] : '=');
            sb.append((i + 2 < data.length) ? ENC[n & 63] : '=');
        }
        return sb.toString();
    }

    static {
        for (int i = 0; i < 256; i++) TABLE[i] = -1;
        String alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        for (int i = 0; i < alphabet.length(); i++) TABLE[alphabet.charAt(i)] = i;
        TABLE['-'] = 62;
        TABLE['_'] = 63;
    }

    public static byte[] decode(String text) {
        if (text == null || text.isEmpty()) return new byte[0];
        int len = text.length();
        byte[] out = new byte[(len / 4) * 3 + 3];
        int o = 0;
        int acc = 0;
        int bits = 0;
        for (int i = 0; i < len; i++) {
            char c = text.charAt(i);
            if (c == '=' || c == '\r' || c == '\n' || c == ' ' || c == '\t') continue;
            int v = c < 256 ? TABLE[c] : -1;
            if (v < 0) continue;
            acc = (acc << 6) | v;
            bits += 6;
            if (bits >= 8) {
                bits -= 8;
                if (o < out.length) out[o++] = (byte) ((acc >> bits) & 0xFF);
            }
        }
        if (o == out.length) return out;
        byte[] trimmed = new byte[o];
        System.arraycopy(out, 0, trimmed, 0, o);
        return trimmed;
    }
}
