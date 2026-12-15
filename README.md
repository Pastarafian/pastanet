<div align="center">
  <img src="./assets/pastanet-hero.svg" alt="PastaNet — A P2P E2E tool for hosting private web servers through Docker" width="100%">
</div>

# PastaNet

> **A P2P E2E tool for hosting private web servers through Docker.**

PastaNet lets you host private websites, documentation previews, encrypted chat rooms, and local databases straight from your machine inside rootless Docker containers—tunneling traffic peer-to-peer with **hybrid classical + post-quantum end-to-end encryption (`X25519 + ML-KEM-768`)**, **zero public listening ports**, and **zero central file storage**.

---

## Architecture Overview

<div align="center">
  <img src="./assets/pastanet-topology.svg" alt="PastaNet 3-Stage End-to-End Encrypted Docker Mesh Topology" width="100%">
</div>

```mermaid
sequenceDiagram
  autonumber
  participant Visitor as Visitor Browser (WASM + SW)
  participant Mesh as 5-Zone P2P Mesh (16 KB Cells)
  participant Host as Docker Gateway (127.0.0.1:4190)

  Visitor->>Host: Single-use 6-Char Argon2id PAKE exchange
  Host-->>Visitor: X25519 + ML-KEM-768 hybrid session + Signed .pasta URI
  Visitor->>Visitor: Verify Ed25519 + ML-DSA-65 URI & unlock Service Worker
  loop Every 25-35s (Jittered Rekey)
    Visitor<<->>Mesh: Order-0 rANS compressed 16 KB XChaCha20-Poly1305 frames
    Mesh<<->>Host: Rotated ephemeral keys (prior epoch keys zeroized)
  end
```

---

## Quickstart with Docker

### 1. Build the Self-Contained Image

Stage 1 compiles `pastanet-httpd` and the browser WASM bundle automatically inside `rust:1-alpine`, then packages them into a minimal rootless `alpine:3.21` runtime (`UID 10001`, ~14.2 MB):

```bash
git clone https://github.com/Pastarafian/pastanet.git
cd pastanet
docker build -f docker/Dockerfile -t pastarafian/pastanet:latest .
```

### 2. Run on Loopback Only

```bash
docker run --rm -p 127.0.0.1:4190:4190 pastarafian/pastanet:latest
```

To mount a local static directory (`http://127.0.0.1:4190/site`) with a custom PAKE access code or proxy an internal app container (`/upstream`):

```bash
docker run --rm -p 127.0.0.1:4190:4190 \
  -e PASTANET_ACCESS_CODE=YOUR6C \
  -v ./site:/srv/www:ro \
  pastarafian/pastanet:latest
```

| Gateway Route / Env Var | Purpose |
| :--- | :--- |
| `POST /api/pake/verify` & `PASTANET_ACCESS_CODE` | Constant-time `Argon2id` PAKE code verification returning an `HKDF-SHA384` session proof |
| `/site/*` & `PASTANET_SITE_DIR` (default `/srv/www`) | Serves mounted read-only static sites with canonical path traversal locking |
| `/upstream/*` & `PASTANET_UPSTREAM` | Reverse-proxies internal Docker app containers (`app:3000`, `static-showcase:80`) |
| `POST /api/qr/svg` & `/robots.txt` | Server-side ISO 18004 SVG QR synthesis and `Disallow: /` crawl lock (opt-in `--discoverable`) |

Open **http://127.0.0.1:4190** locally. Self-hosted containers lock `User-agent: * / Disallow: /` and `X-Robots-Tag: noindex, nofollow, noarchive` by default so private previews stay invisible to search crawlers until you explicitly opt in with `PASTANET_DISCOVERABLE=true` or `--discoverable`.

### 3. Host Any Static Site or Existing Container App

Four hardened Docker Compose stacks live under [`templates/`](./templates):

| Template Directory | Loopback Port | Upstream Stack | Use Case |
| :--- | :--- | :--- | :--- |
| [`templates/static-showcase`](./templates/static-showcase) | `127.0.0.1:4190` | `httpd:2.4-alpine` (`./site` mounted `:ro`) | Private static websites, portfolios, and documentation previews |
| [`templates/pastadb-vault`](./templates/pastadb-vault) | `127.0.0.1:4191` | Local `rusqlite-fts5`, `redb`, `loro-crdt` | Encrypted local database & collaborative CRDT workspace |
| [`templates/pastachat-mls-irc`](./templates/pastachat-mls-irc) | `127.0.0.1:4192` | `OpenMLS (RFC 9420)` + `127.0.0.1:11434/v1` | E2E encrypted group chat & local/BYO LLM gateway |
| [`templates/universal-sidecar`](./templates/universal-sidecar) | `127.0.0.1:4193` | Any app container (`app:3000`) | Drop-in E2E encrypted tunnel sidecar in front of any web service |

Launch any template in one command:

```bash
docker compose -f templates/static-showcase/docker-compose.yml up -d
```

All templates drop Linux capabilities (`cap_drop: [ALL]`), enforce `read_only: true` and `no-new-privileges:true`, isolate app containers on `internal: true` bridge networks, and bind strictly to `127.0.0.1`.

---

## Performance, Anti-Fingerprinting & DDoS Telemetry

<div align="center">
  <img src="./assets/pastanet-telemetry-graphs.svg" alt="PastaNet Fano Burstiness DDoS Shield and Uniform 16 KB Cell Packing Graphs" width="100%">
</div>

- **Hybrid Post-Quantum Key Exchange:** Combines classical `X25519` ECDH with NIST `ML-KEM-768` (FIPS 203) through `HKDF-SHA384`, paired with composite `Ed25519 + ML-DSA-65` authentication (FIPS 204), `XChaCha20-Poly1305` authenticated encryption, and stateless `SLH-DSA-SHA2-128f` release manifest signing (FIPS 205).
- **6-Char `Argon2id` PAKE & Instant 404 Tombstone:** Visitors unlock tunnels with a short one-time access code; hosts can revoke shares immediately via `tombstone_404` or toggle `--collab`, `--obfuscate`, and `--discoverable` live from the local Presenter Console.
- **5-Zone Transport & Zero-Relay Fallbacks:** Routes across WebRTC (`0x01`), Blind Mesh + Dandelion++ (`0x02`), Tor v3 `.onion` (`0x03`), I2P `.b32.i2p` (`0x04`), and Headscale CGNAT (`0x05`), with `IPFS CIDv1` static portal mirrors and manual copy/paste SDP signaling.
- **Self-Certifying `.pasta` Vanity URIs:** Resolve `<label>.<fingerprint_12>.pasta` directly inside the browser Service Worker (`src/portal/sw.mjs`) using `Ed25519 + ML-DSA-65` signatures—zero central registrar or name server needed.
- **Zero-CAPTCHA DDoS Shield:** Statistical Fano burstiness analysis scales client WASM puzzles smoothly from silent `~22 ms` baseline verification up to adaptive `RFC 9577` Privacy Passes only during traffic spikes.
- **Pure-Rust + TypeScript Parity:** Audited `#![forbid(unsafe_code)]` Rust crates mirrored cleanly to zero-dependency TypeScript/ESM packages (`Suurballe` residual disjoint paths, recursive `van Emde Boas` search layout, `Order-0 rANS`, `Keyed FastCDC`, `GF(256)` Shamir secret sharing, `Reed-Solomon`, and Fano burstiness).

---

## Repository Structure

```text
assets/             # Vector architecture diagrams and telemetry charts for documentation
crates/
  pastanet-core     # Hybrid E2EE primitives, 5-zone mesh, 16 KB ratchet, .pasta vanity URIs
  pastanet-algos    # Suurballe, vEB B-tree, Order-0 rANS, Keyed FastCDC, Shamir, RS, Fano
  pastanet-wasm     # #[deny(unsafe_code)] wasm32-unknown-unknown JSON ABI bridge
  pastanet-httpd    # Pure-Rust Axum loopback server, Fano DDoS API, discoverable toggle, 404 Tombstone
  pastanet-cli      # Airgapped mesh lab simulator (--testnet-sim), vanity-mint, SLH-DSA sign-manifest
  pasta-ui          # WCAG 2.2 AAA (>= 7:1) pure-Rust SSR components & ISO 18004 SVG QR engine
  pasta-gui         # Collapsible workbench controller & 16 KB content-addressed self-repair engine
packages/
  pastanet-algos-ts # ESM/TypeScript algorithm parity implementations + tests
  pasta-ui-ts       # ESM/TypeScript UI helpers
  pastanet-ts-lite  # Lightweight browser/Node SDK & .pasta vanity URI parser
src/portal/         # Static portal UI, offline SVG QR generator, Service Worker & WASM bridge
templates/          # 4 Docker Compose hosting templates
docker/             # Self-contained rootless Dockerfile, airgap testnet & private Git Forge Compose
scripts/            # Deterministic stage builders, airgap runner & polyglot security/OpSec auditors
```

---

## Building, Testing & Auditing Locally

Requires **Rust** (with `wasm32-unknown-unknown` via `rustup target add wasm32-unknown-unknown`) and **Node.js `>= 22`**:

```bash
# Run all 7 Rust workspace crate tests & TypeScript parity tests
npm run test:rust
npm run test:ts

# Run the airgapped multi-ASN Sybil, MeshQuorum, Ratchet & Vanity simulation
npm run test:testnet

# Run memory-safety, PQC hygiene, loopback-only & zero-PII binary audits
npm run audit:polyglot

# Build production & live bundles
npm run build:prod
npm run build:live
```

Run the local Rust Axum gateway directly outside Docker:

```bash
PASTANET_STATIC_DIR=./dist-prod PASTANET_PORT=4190 node ./scripts/run_cargo.mjs run --release -p pastanet-httpd
```

Pass `--discoverable` (or set `PASTANET_DISCOVERABLE=true`) only when serving intentionally crawlable public content.

---

## Security & Privacy

PastaNet is built around strict isolation and zero-telemetry defaults:

- **Zero Central Custody:** Static portal room keys (`#<hash>`) stay inside browser memory and never touch upstream servers.
- **Zero Telemetry or External Requests:** No third-party fonts, CDN scripts, cookies, or tracking beacons are loaded at runtime.
- **Loopback & Container Isolation:** `pastanet-httpd` enforces `127.0.0.1` loopback binding at startup and ships hardened, rootless `internal: true` Docker templates.
- **Private by Default:** Self-hosted instances serve `Disallow: /` and `X-Robots-Tag: noindex, nofollow, noarchive` unless `--discoverable` is explicitly enabled.

For cryptographic specifications and private vulnerability reporting, see **[SECURITY.md](./SECURITY.md)**. For cleanroom contribution rules and pre-PR checks, see **[CONTRIBUTING.md](./CONTRIBUTING.md)**.

---

## Support & License

Licensed under the **[Apache License, Version 2.0](./LICENSE)**.

Optional maintainer support is accepted via **[GitHub Sponsors](https://github.com/sponsors/Pastarafian)** (`https://github.com/sponsors/Pastarafian`) and the self-custody addresses in [`src/portal/donations.config.mjs`](./src/portal/donations.config.mjs).
