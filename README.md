# PastaNet

> **A P2P E2E tool for hosting private web servers through Docker.**

PastaNet lets you host private websites, documentation previews, encrypted chat rooms, and local databases directly from your machine inside rootless Docker containers—tunneling traffic peer-to-peer with **Suite 0x01 Hybrid Post-Quantum Cryptography (`X25519 + ML-KEM-768`)** and leaving **zero public ports open** and **zero user files stored on any central server**.

---

## Architecture Overview

```text
  Visitor Browser (Static Portal / IPFS CIDv1 / Offline SDP)
        │
        ├─ 1. Enters 6-Char Argon2id PAKE Access Code (in-browser WASM)
        ├─ 2. Derives ~30s Jittered Suite 0x01 Ratchet (X25519 + ML-KEM-768)
        ├─ 3. Verifies <label>.<fp12>.pasta Vanity URI (Ed25519 + ML-DSA-65)
        ▼
  Encrypted 16 KB Cell P2P Mesh (WebRTC / Blind Mesh / Tor v3 / I2P / Headscale)
        │
        ▼
  Local Rootless Docker Container (127.0.0.1:4190 ONLY · 0 ports on 0.0.0.0)
        ├─ pastanet-httpd (Rust Axum Gateway + Fano DDoS Shield)
        └─ Upstream on internal Docker network (static site, chat, DB, or any app)
```

---

## Quickstart with Docker

### 1. Build the Self-Contained Image

No pre-built assets are needed—Stage 1 compiles `pastanet-httpd` and the `pastanet-wasm` bundle automatically, then packages them into a minimal rootless `alpine:3.21` runtime (`UID 10001`):

```bash
git clone https://github.com/Pastarafian/pastanet.git
cd pastanet
docker build -f docker/Dockerfile -t pastarafian/pastanet:latest .
```

### 2. Run the Gateway on Loopback Only

```bash
docker run --rm -p 127.0.0.1:4190:4190 pastarafian/pastanet:latest
```

Open **http://127.0.0.1:4190** in your browser. By default, self-hosted instances serve `User-agent: * / Disallow: /` and `X-Robots-Tag: noindex, nofollow, noarchive` so search engines never index private hosts unless you explicitly opt in (`PASTANET_DISCOVERABLE=true` or `--discoverable`).

### 3. Host Your Own Static Site or Existing Web App

Pick any of the four hardened Compose stacks in `templates/`:

| Template Directory | Port (Loopback) | Upstream Stack | Purpose |
| :--- | :--- | :--- | :--- |
| `templates/static-showcase` | `127.0.0.1:4190` | `httpd:2.4-alpine` (`./site` mounted `:ro`) | Private static websites & documentation previews |
| `templates/pastadb-vault` | `127.0.0.1:4191` | Encrypted local storage (`rusqlite-fts5`, `redb`, `loro-crdt`) | Local encrypted database & collaborative CRDT workspace |
| `templates/pastachat-mls-irc` | `127.0.0.1:4192` | `OpenMLS (RFC 9420)` + `127.0.0.1:11434/v1` | End-to-end encrypted group chat & local/BYO LLM gateway |
| `templates/universal-sidecar` | `127.0.0.1:4193` | Any container (`app:3000`, Node/Python/Rust) | Drop-in E2EE P2P sidecar in front of any Docker web service |

Example: launching the static showcase gateway on an `internal: true` Compose bridge:

```bash
docker compose -f templates/static-showcase/docker-compose.yml up -d
```

Every Compose template sets `read_only: true`, `cap_drop: [ALL]`, `no-new-privileges:true`, `internal: true` upstream isolation, and binds strictly to `127.0.0.1`.

---

## Core Features

- **Hybrid Post-Quantum E2EE (`Suite 0x01`):** Combines `X25519 + ML-KEM-768` (FIPS 203), composite `Ed25519 + ML-DSA-65` (FIPS 204), stateless `SLH-DSA-SHA2-128f` release signing (FIPS 205), `XChaCha20-Poly1305` AEAD, and `Argon2id` PAKE inside uniform `16 KB` cells with jittered `25–35s` key ratcheting.
- **Zero-Trust 6-Char PAKE Unlock & Local Presenter Console:** Share temporary single-use access codes or trigger instant HTTP `404` Tombstone expiry and `--collab` / `--obfuscate` toggles live on `127.0.0.1:4190`.
- **5-Zone Encrypted Transport & Offline Fallbacks:** Supports WebRTC (`Zone 0x01`), Blind Mesh + Dandelion++ (`Zone 0x02`), Tor v3 `.onion` (`Zone 0x03`), I2P `.b32.i2p` (`Zone 0x04`), and Headscale CGNAT (`Zone 0x05`), plus `IPFS CIDv1` static portal mirrors and zero-relay Offline Manual SDP copy/paste.
- **Self-Certifying `.pasta` Vanity URIs:** Resolve `<label>.<fingerprint_12>.pasta` URIs cryptographically bound via `Ed25519 + ML-DSA-65` inside the browser Service Worker (`src/portal/sw.mjs`) without central registrars or tokens.
- **Disallowed-by-Default SEO Control:** `pastanet-httpd` locks `/robots.txt` to `Disallow: /` and `X-Robots-Tag: noindex, nofollow, noarchive` out of the box; pass `--discoverable` or set `PASTANET_DISCOVERABLE=true` (or toggle it in the Presenter Console) only when intentionally publishing a public site.
- **Zero-CAPTCHA 3-Layer DDoS Shield:** Statistical Fano burstiness monitoring dynamically scales lightweight client WASM puzzles and unlinkable `RFC 9577` Privacy Passes instead of intrusive CAPTCHAs.
- **Audited Rust & TypeScript Algorithm Parity:** Seven `#![forbid(unsafe_code)]` Rust crates mirrored cleanly to zero-dependency TypeScript/ESM packages (`Suurballe` residual disjoint paths, recursive `van Emde Boas` layout, `Order-0 rANS`, `Keyed FastCDC`, `GF(256)` Shamir secret sharing, `Reed-Solomon`, and Fano burstiness).

---

## Repository Structure

```text
crates/
  pastanet-core     # Suite 0x01 Hybrid-PQC primitives, 5-zone mesh, 16 KB ratchet, .pasta vanity URIs
  pastanet-algos    # Suurballe, vEB B-tree, Order-0 rANS, Keyed FastCDC, Shamir, Reed-Solomon, Fano
  pastanet-wasm     # #[deny(unsafe_code)] wasm32-unknown-unknown JSON ABI bridge for browsers
  pastanet-httpd    # Pure-Rust Axum loopback server, Fano DDoS API, discoverable toggle, Tombstone 404
  pastanet-cli      # Airgapped mesh lab simulator (--testnet-sim), vanity-mint, FIPS 205 sign-manifest
  pasta-ui          # WCAG 2.2 AAA (>= 7:1) pure-Rust SSR components & ISO 18004 SVG QR engine
  pasta-gui         # Collapsible 68px<->600px workbench controller & 16 KB CAS self-repair engine
packages/
  pastanet-algos-ts # ESM/TypeScript parity implementations + unit tests
  pasta-ui-ts       # ESM/TypeScript UI helpers
  pastanet-ts-lite  # Lightweight browser/Node SDK & .pasta vanity URI parser
src/portal/         # Static portal UI, offline SVG QR generator, Service Worker & WASM bridge
templates/          # 4 Docker Compose hosting templates (static-showcase, pastadb, pastachat, sidecar)
docker/             # Self-contained rootless Dockerfile, airgap testnet & private Forgejo Compose specs
scripts/            # Deterministic builders (hero, dev, prod, live), airgap runner & PQC/OpSec auditors
```

---

## Building, Testing & Auditing Locally

Requires **Rust** (with `wasm32-unknown-unknown` target installed via `rustup target add wasm32-unknown-unknown`) and **Node.js `>= 22`**:

```bash
# Run all 7 Rust workspace crate tests & TypeScript parity tests
npm run test:rust
npm run test:ts

# Run the airgapped multi-ASN Sybil / MeshQuorum / Ratchet / Vanity simulation
npm run test:testnet

# Run the 6-stage polyglot PQC, zero-wildcard-port & OpSec audit
npm run audit:polyglot

# Build staged bundles (dist-hero v0.0.1 -> dist-dev v0.1.0 -> dist-prod v1.0.0 -> dist-live v1.0.1)
npm run build:prod
npm run build:live
```

Run the local Rust Axum gateway directly outside Docker:

```bash
PASTANET_STATIC_DIR=./dist-prod PASTANET_PORT=4190 node ./scripts/run_cargo.mjs run --release -p pastanet-httpd
```

Pass `--discoverable` (or `PASTANET_DISCOVERABLE=true`) when launching an intentionally public instance.

---

## Security & Privacy Model

PastaNet contains **zero** cryptocurrency miners, wallets, billing servers, external telemetry scripts, or third-party font/CDN requests. See [SECURITY.md](./SECURITY.md) for cryptographic specifications, loopback binding invariants, and vulnerability reporting, and [CONTRIBUTING.md](./CONTRIBUTING.md) before submitting pull requests.

---

## Support & License

Licensed under the **[Apache License, Version 2.0](./LICENSE)**.

If PastaNet helps your workflow, voluntary non-custodial maintainer support is accepted via **GitHub Sponsors** (`https://github.com/sponsors/Pastarafian`) and the self-custody addresses listed in `src/portal/donations.config.mjs`.
