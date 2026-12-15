# Contributing to PastaNet

Thank you for helping improve **PastaNet**!

## Engineering & Licensing Guidelines

1. **Apache-2.0 Cleanroom Only:** All code and assets in this repository are licensed under `Apache-2.0`. Do not introduce GPL-licensed source code or proprietary third-party code.
2. **Memory Safety:** All Rust crates must preserve `#![forbid(unsafe_code)]` (`#![deny(unsafe_code)]` in `crates/pastanet-wasm`) with zero `unsafe` blocks.
3. **Modern Cryptography & Zero Telemetry:** Use the repository's hybrid `X25519 + ML-KEM-768`, `Ed25519 + ML-DSA-65`, `SLH-DSA`, `XChaCha20-Poly1305`, and `Argon2id` primitives—never standalone legacy `RSA` or classical-only auth, custom lattice implementations, external CDNs, or tracking beacons.
4. **Loopback & Container Hardening:** Never bind listeners to wildcard addresses (`0.0.0.0`) or relax `cap_drop: [ALL]` / `no-new-privileges:true` in Docker templates. Keep search-engine discovery disabled by default (`Disallow: /`) on self-hosted endpoints.
5. **Accessible High-Contrast Assets:** Ensure UI elements and SVG visuals maintain `>= 7.0:1` WCAG 2.2 AAA contrast with `<title>` and `<desc>` accessibility metadata.

---

## Local Verification Checklist

Before opening a pull request, confirm every check passes cleanly:

```bash
npm run test:rust
npm run test:ts
npm run test:testnet
npm run audit:polyglot
npm run build:prod
npm run build:live
```

If modifying `docker/Dockerfile` or any file under `templates/`, verify a fresh multi-stage image build:

```bash
docker build -f docker/Dockerfile -t pastarafian/pastanet:latest .
```
