package com.displayconsole.viewer;

import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Minimal JSON helper for the flat JSON objects used by the HKM DISPLAY CONSOLE
 * protocol. Pure Java (no Android or org.json dependency) so it can be tested
 * on a desktop JVM.
 */
public final class Json {
    private Json() {}

    public static String escape(String s) {
        if (s == null) return "";
        StringBuilder sb = new StringBuilder(s.length() + 8);
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"': sb.append("\\\""); break;
                case '\\': sb.append("\\\\"); break;
                case '\b': sb.append("\\b"); break;
                case '\f': sb.append("\\f"); break;
                case '\n': sb.append("\\n"); break;
                case '\r': sb.append("\\r"); break;
                case '\t': sb.append("\\t"); break;
                default:
                    if (c < 0x20) {
                        sb.append(String.format("\\u%04x", (int) c));
                    } else {
                        sb.append(c);
                    }
            }
        }
        return sb.toString();
    }

    /** Build a flat JSON object from alternating key/value pairs. */
    public static String obj(Object... kv) {
        StringBuilder sb = new StringBuilder("{");
        for (int i = 0; i + 1 < kv.length; i += 2) {
            if (i > 0) sb.append(',');
            sb.append('"').append(escape(String.valueOf(kv[i]))).append("\":");
            Object v = kv[i + 1];
            if (v == null) {
                sb.append("null");
            } else if (v instanceof Number || v instanceof Boolean) {
                sb.append(v.toString());
            } else {
                sb.append('"').append(escape(String.valueOf(v))).append('"');
            }
        }
        sb.append('}');
        return sb.toString();
    }

    private static final class Parser {
        final String s;
        int i;
        Parser(String s) { this.s = s; }

        void ws() {
            while (i < s.length()) {
                char c = s.charAt(i);
                if (c == ' ' || c == '\t' || c == '\r' || c == '\n') i++;
                else break;
            }
        }

        Object value() {
            ws();
            if (i >= s.length()) return null;
            char c = s.charAt(i);
            if (c == '"') return string();
            if (c == '{') return object();
            if (c == '[') { skipCompound('[', ']'); return null; }
            int start = i;
            while (i < s.length()) {
                char d = s.charAt(i);
                if (d == ',' || d == '}' || d == ']' || d == ' ' || d == '\t' || d == '\r' || d == '\n') break;
                i++;
            }
            String tok = s.substring(start, i);
            if (tok.equals("true")) return Boolean.TRUE;
            if (tok.equals("false")) return Boolean.FALSE;
            if (tok.equals("null") || tok.isEmpty()) return null;
            try {
                return Double.valueOf(tok);
            } catch (NumberFormatException e) {
                return tok;
            }
        }

        void skipCompound(char open, char close) {
            int depth = 0;
            boolean inStr = false;
            while (i < s.length()) {
                char c = s.charAt(i++);
                if (inStr) {
                    if (c == '\\') i++;
                    else if (c == '"') inStr = false;
                } else if (c == '"') {
                    inStr = true;
                } else if (c == open) {
                    depth++;
                } else if (c == close) {
                    depth--;
                    if (depth <= 0) return;
                }
            }
        }

        String string() {
            // assumes s.charAt(i) == '"'
            i++;
            StringBuilder sb = new StringBuilder();
            while (i < s.length()) {
                char c = s.charAt(i++);
                if (c == '"') break;
                if (c != '\\') {
                    sb.append(c);
                    continue;
                }
                if (i >= s.length()) break;
                char e = s.charAt(i++);
                switch (e) {
                    case '"': sb.append('"'); break;
                    case '\\': sb.append('\\'); break;
                    case '/': sb.append('/'); break;
                    case 'b': sb.append('\b'); break;
                    case 'f': sb.append('\f'); break;
                    case 'n': sb.append('\n'); break;
                    case 'r': sb.append('\r'); break;
                    case 't': sb.append('\t'); break;
                    case 'u':
                        if (i + 4 <= s.length()) {
                            try {
                                sb.append((char) Integer.parseInt(s.substring(i, i + 4), 16));
                            } catch (NumberFormatException ignored) { }
                            i += 4;
                        }
                        break;
                    default:
                        sb.append(e);
                }
            }
            return sb.toString();
        }

        Map<String, Object> object() {
            Map<String, Object> out = new LinkedHashMap<>();
            if (i >= s.length() || s.charAt(i) != '{') return out;
            i++;
            while (true) {
                ws();
                if (i >= s.length()) break;
                char c = s.charAt(i);
                if (c == '}') { i++; break; }
                if (c == ',') { i++; continue; }
                if (c != '"') { i++; continue; }
                String key = string();
                ws();
                if (i < s.length() && s.charAt(i) == ':') i++;
                Object val = value();
                out.put(key, val);
            }
            return out;
        }
    }

    /** Parse a flat JSON object from text. Returns an empty map if invalid. */
    public static Map<String, Object> parseObject(String text) {
        if (text == null) return new LinkedHashMap<>();
        String trimmed = text.trim();
        if (trimmed.isEmpty() || trimmed.charAt(0) != '{') return new LinkedHashMap<>();
        return new Parser(trimmed).object();
    }

    public static String str(Map<String, Object> m, String key, String def) {
        if (m == null) return def;
        Object v = m.get(key);
        if (v == null) return def;
        return String.valueOf(v);
    }

    public static long num(Map<String, Object> m, String key, long def) {
        if (m == null) return def;
        Object v = m.get(key);
        if (v instanceof Number) return ((Number) v).longValue();
        if (v instanceof String) {
            try { return (long) Double.parseDouble((String) v); }
            catch (NumberFormatException ignored) { return def; }
        }
        return def;
    }

    public static double dbl(Map<String, Object> m, String key, double def) {
        if (m == null) return def;
        Object v = m.get(key);
        if (v instanceof Number) return ((Number) v).doubleValue();
        if (v instanceof String) {
            try { return Double.parseDouble((String) v); }
            catch (NumberFormatException ignored) { return def; }
        }
        return def;
    }

    public static boolean bool(Map<String, Object> m, String key, boolean def) {
        if (m == null) return def;
        Object v = m.get(key);
        if (v instanceof Boolean) return (Boolean) v;
        if (v instanceof String) return Boolean.parseBoolean((String) v);
        return def;
    }
}
