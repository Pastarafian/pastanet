# Contributing to PastaNet

Thank you for helping improve **PastaNet**!

## Design & Licensing Rules

1. **Apache-2.0 Cleanroom Only:** All code and assets in this repository are licensed under `Apache-2.0`. Do not introduce GPL-licensed source code or third-party proprietary code.
2. **Memory Safety:** All Rust crates must preserve `#![forbid(unsafe_code)]` (`#![deny(unsafe_code)]` in `pastanet-wasm`) with zero `unsafe` blocks.
3. **Suite 0x01 Isolation & Zero Telemetry:** Keep cryptographic primitives strictly within `Suite 0x01` (`X25519 + ML-KEM-768`, `Ed25519 + ML-DSA-65`, `SLH-DSA`, `XChaCha20-Poly1305`, `Argon2id`) and avoid any external CDN scripts, remote fonts, or tracking beacons.
4. **Loopback & Container Hardening:** Never bind listeners to wildcard addresses (`0.0.0.0`) or relax `cap_drop: [ALL]` / `no-new-privileges:true` in Docker templates. Keep search-engine discovery disabled by default (`Disallow: /`) on self-hosted endpoints.
5. **Cryptocurrency-Free Core:** Keep `PastaNet` focused strictly on encrypted P2P Docker web hosting, mesh transport, `.pasta` vanity URIs, UI/algorithm libraries, and starter templates.

---

## Local Verification Checklist

Before opening a pull request, confirm every automated gate passes cleanly:

```bash
npm run test:rust
npm run test:ts
npm run test:testnet
npm run audit:polyglot
npm run build:prod
npm run build:live
```

If modifying `docker/Dockerfile` or any file under `templates/`, also verify a clean multi-stage image build:

```bash
docker build -f docker/Dockerfile -t pastarafian/pastanet:latest .
```
