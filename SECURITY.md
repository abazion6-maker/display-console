# Security policy

## Supported versions

Use the newest release published from the official repository. The v1.1.0 Android APK signer has been retired. Do not install that APK or accept an update signed with that key. Devices with v1.1.0 installed must uninstall it before installing an APK signed by the replacement key (`4C:0A:B3:FD:02:58:75:1A:DB:B1:DB:8F:1D:81:22:20:4A:C4:28:69:34:29:36:87:AA:29:8D:8E:A6:99:D7:58`).

## Reporting a vulnerability

Please report vulnerabilities through **Security → Advisories → Report a vulnerability** on the GitHub repository. If private reporting is unavailable, contact the repository maintainer privately through GitHub. Do not publish exploit details in a public issue before the maintainer has had a chance to respond.

## Transport security & device trust (`v1.1.1`)

- All TCP control and video traffic is encrypted end-to-end with ephemeral **ECDH P-256** key agreement, transcript-bound **HKDF-SHA256** key derivation, and **AES-256-GCM** records (`0x03`) using strictly sequential 96-bit nonces and directional AAD. Plaintext viewers are rejected by default.
- Access-code authentication uses a **channel-bound SHA-256 proof** over `(salt, access_code, server_pub, client_pub)` inside the encrypted channel. Saved access codes on Windows are protected with current-user **DPAPI** and redacted from settings exports.
- UDP audio datagrams (`HKME`) are encrypted with **AES-256-GCM** and verified with a 64-packet sliding anti-replay window.
- **Important limitation:** Ephemeral ECDH does not include a persistent pinned server certificate yet. Compare the **6-character SAS code** shown during pairing/streaming on both devices to guard against an active man-in-the-middle on untrusted networks.
