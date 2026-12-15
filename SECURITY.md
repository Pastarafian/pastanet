# Security Policy

## Cryptographic Design

PastaNet pairs classical and NIST post-quantum algorithms across all Rust workspace crates (`crates/pastanet-core`, `crates/pastanet-wasm`) and TypeScript helpers:

- **Key Encapsulation:** Hybrid `X25519 + ML-KEM-768` (FIPS 203) combined via `HKDF-SHA384`.
- **Authentication & `.pasta` Vanity URIs:** Composite `Ed25519 + ML-DSA-65` (FIPS 204) verified via constant-time bitwise AND (both signatures must pass).
- **Stateless Manifest & Release Signing:** Stateless `SLH-DSA-SHA2-128f` (FIPS 205) via `pastanet-cli sign-manifest`.
- **Authenticated Encryption & PAKE:** `XChaCha20-Poly1305` (uniform `16 KB` padded transport cells with `25–35s` jittered ephemeral key rotation and zeroization) and `Argon2id` PAKE access-code derivation.
- **Memory & Language Safety:** Workspace crates enforce `#![forbid(unsafe_code)]` (`#![deny(unsafe_code)]` in `crates/pastanet-wasm`), `zeroize::ZeroizeOnDrop` on secret keys, `subtle` constant-time checks, and zero custom lattice primitives.

---

## Defense-in-Depth Boundaries

```mermaid
flowchart LR
  B["Visitor Browser\n(#hash in RAM only + WASM)"] -- "16 KB XChaCha20-Poly1305\n(25-35s Rekey)" --> M["P2P Mesh Zones\n(WebRTC / Tor / I2P / Headscale)"]
  M -- "ASN-Disjoint Routes" --> G["pastanet-httpd\n(127.0.0.1:4190 Only\nDisallow: / Default)"]
  G -- "internal: true Bridge\nUID 10001 / cap_drop ALL" --> U["Private Upstream App\n(Static / Chat / DB / Sidecar)"]
```

1. **Loopback-Only Bind Enforcement:** `pastanet-httpd` calls `validate_loopback_bind()` on startup and refuses non-loopback listener addresses (`0.0.0.0` is blocked at runtime).
2. **Hardened Container Defaults:** Docker Compose definitions under `templates/` and `docker/` drop all Linux capabilities (`cap_drop: [ALL]`), set `no-new-privileges:true`, run rootless (`USER 10001`), mount content `:ro`, and place upstream services on `internal: true` networks.
3. **Private Crawl Policy by Default:** `pastanet-httpd` serves `User-agent: * / Disallow: /` and `X-Robots-Tag: noindex, nofollow, noarchive` unless an operator explicitly passes `--discoverable` or sets `PASTANET_DISCOVERABLE=true`.
4. **Zero-Telemetry Web Assets:** Portal bundles load zero external stylesheets, fonts, scripts, or analytics beacons.

---

## Automated Security & Parity Audits

- `npm run test:rust` — Workspace unit and HTTP security tests (`pastanet-core`, `pastanet-algos`, `pastanet-httpd`, `pastanet-cli`, `pasta-ui`, `pasta-gui`).
- `npm run test:testnet` — Multi-ASN Sybil `/24` filtering, 3-of-3 PQC quorum checkpoints, `16 KB` ratchet frames, `RFC 9577` Privacy Passes, and `.pasta` spoof rejection.
- `npm run audit:polyglot` — Verifies `#![forbid(unsafe_code)]`, zero wildcard binds, PQC hygiene, zero blocklisted vendor tokens, and zero host path/PII leakage across source files, SVG assets, and compiled `.wasm` binaries.

---

## Reporting a Vulnerability

Please **do not** open public issues or pull requests for undisclosed security issues.

Submit private reports through GitHub Security Advisories:

- **https://github.com/Pastarafian/pastanet/security/advisories/new**

Include reproduction steps, affected crate or template version, and expected vs. observed behavior.
