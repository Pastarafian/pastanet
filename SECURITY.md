# Security Policy

## Cryptographic Architecture (`Suite 0x01 — AGILE_HYBRID_PQC`)

PastaNet uses a strict cleanroom **Suite 0x01** hybrid classical + post-quantum profile across all Rust crates (`crates/pastanet-core`, `crates/pastanet-wasm`) and TypeScript helpers:

- **Key Encapsulation:** Hybrid `X25519 + ML-KEM-768` (FIPS 203) combined via `HKDF-SHA384`.
- **Authentication & `.pasta` Vanity URIs:** Composite `Ed25519 + ML-DSA-65` (FIPS 204) verified via constant-time bitwise AND (both signatures must validate).
- **Stateless Release & Manifest Signing:** Stateless `SLH-DSA-SHA2-128f` (FIPS 205) via `pastanet-cli sign-manifest`.
- **Authenticated Encryption & PAKE:** `XChaCha20-Poly1305` (uniform `16 KB` padded transport cells with `25–35s` jittered ephemeral ratcheting) and `Argon2id` PAKE key derivation.
- **Memory & Language Safety:** Core crates enforce `#![forbid(unsafe_code)]` (`#![deny(unsafe_code)]` in `pastanet-wasm`), `zeroize::ZeroizeOnDrop` for secret key material, `subtle` constant-time comparisons, and zero custom lattice arithmetic.

---

## Network & Container Isolation Invariants

1. **Loopback-Only Listeners:** `pastanet-httpd` calls `validate_loopback_bind()` at startup and refuses to bind non-loopback addresses (`0.0.0.0` is strictly blocked at runtime).
2. **Hardened Docker Defaults:** Compose stacks in `templates/` and `docker/` drop all Linux capabilities (`cap_drop: [ALL]`), set `no-new-privileges:true`, run rootless (`USER 10001`), mount static content `:ro`, and place upstream application containers on `internal: true` bridge networks.
3. **Disallowed-by-Default Crawl Control:** `pastanet-httpd` serves `User-agent: * / Disallow: /` and `X-Robots-Tag: noindex, nofollow, noarchive` unless an operator explicitly enables `--discoverable` (`PASTANET_DISCOVERABLE=true`).
4. **Zero-Telemetry Static Bootstrap:** Web portal bundles load zero external fonts, scripts, pixels, or analytics, keeping `#<hash>` room secrets strictly in client-side browser memory.

---

## Verification & Automated Audits

All changes are continuously checked against:

- `npm run test:rust` — workspace unit and integration tests (`pastanet-core`, `pastanet-algos`, `pastanet-httpd`, `pastanet-cli`, `pasta-ui`, `pasta-gui`).
- `npm run test:testnet` — simulated multi-ASN Sybil `/24` filtering, 3-of-3 hybrid PQC quorum checkpoints, `16 KB` ratchet frames, `RFC 9577` Privacy Passes, and `.pasta` spoof rejection.
- `npm run audit:polyglot` — verifies `#![forbid(unsafe_code)]`, zero wildcard binds, zero legacy classical-only tokens, cleanroom dependencies, and zero host path/PII leakage inside source files and compiled `.wasm` binaries.

---

## Reporting a Vulnerability

Please **do not** disclose security vulnerabilities in public issues or pull requests.

Report vulnerabilities privately through GitHub Security Advisories:

- **https://github.com/Pastarafian/pastanet/security/advisories/new**

Include reproduction steps, affected crate or template version, and expected vs. observed behavior.
