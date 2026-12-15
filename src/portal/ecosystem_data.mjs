export const PASTANET_ALGO_MODULES = [
  {
    name: 'Shamir (k, n) Secret Sharing',
    crateFn: 'pastanet_algos::shamir_gf256',
    complexity: 'O(k * n) / O(k^2)',
    contract: 'ExactInt (Lean 4)',
    role: 'Threshold 3-of-5 custody recovery for Magnet CAS & room root keys'
  },
  {
    name: 'Reed-Solomon GF(256)',
    crateFn: 'pastanet_algos::reed_solomon',
    complexity: 'O(N * K)',
    contract: 'ExactInt (Syndrome Hc^T=0)',
    role: 'Erasure-coded 16 KB mesh storage shards & offline ISO 18004 SVG QR codes'
  },
  {
    name: 'Suurballe Residual Disjoint Paths',
    crateFn: 'pastanet_algos::suurballe_paths',
    complexity: 'O(E + V log V) x2',
    contract: 'InvariantTheorem (Johnson Reweight)',
    role: 'True ASN- and node-disjoint dual relay routes across Tor, I2P & Blind Mesh'
  },
  {
    name: 'Fano Burstiness & KL Divergence',
    crateFn: 'pastanet_algos::fano_burst',
    complexity: 'O(N)',
    contract: 'FloatTolerance (1e-7)',
    role: 'Stateless L7 botnet spike detection scaling accessible WASM PoW puzzles'
  },
  {
    name: 'Order-0 Asymmetric Numeral Systems (rANS)',
    crateFn: 'pastanet_algos::rans_codec',
    complexity: 'O(N)',
    contract: 'ExactInt (4096-Scale Fail-Closed)',
    role: 'True Order-0 rANS lossless entropy coding on fixed 16 KB padded virtual cells'
  },
  {
    name: 'Recursive van Emde Boas Tree',
    crateFn: 'pastanet_algos::veb_btree',
    complexity: 'O(log_B N) misses',
    contract: 'InvariantTheorem (Dedup UTF-8)',
    role: 'Cache-oblivious sqrt(N) static B-tree index inside PastaDB & vanity lookup'
  },
  {
    name: 'Secret-Seeded Keyed FastCDC',
    crateFn: 'pastanet_algos::keyed_fastcdc',
    complexity: 'O(N) streaming',
    contract: 'ExactInt (Keyed Seed + HMAC-SHA384)',
    role: 'Swarm-key-seeded content chunking for static bundle replication & Magnet CAS'
  }
];

export const PASTANET_UI_SNIPPETS = {
  css: `/* Progressive 0-JS CSS Core (Tor Safest Mode Ready) */
.pn-card {
  background: rgb(12, 19, 33);
  border: 1px solid rgb(56, 92, 138);
  color: rgb(244, 249, 255); /* 16.0:1 AAA */
}
details.pn-drawer > summary { min-height: 46px; }`,
  rust: `// crates/pasta-ui (Axum SSR + <50KB WASM Island + qr_svg.rs)
#[forbid(unsafe_code)]
pub fn render_card(title: &str, badge: StatusBadge) -> Markup {
    PastaCard::new(title)
        .with_contrast_check(ContrastLevel::WcaaAAA) // >= 7.0:1
        .with_badge(badge)
        .render_ssr()
}`,
  gui: `// crates/pasta-gui (Native tao + wry 68px->600px Pillbar + 16 KB Magnet CAS)
#[forbid(unsafe_code)]
pub fn mount_workbench(deadman: &DeadmanSwitch, cas: &MagnetCas) -> GuiResult<()> {
    let shares = pastanet_algos::shamir_gf256::split(cas.root_key(), 3, 5)?;
    WorkbenchWindow::new(68, 600).with_deadman(deadman).with_shares(shares).run()
}`,
  ts: `// packages/pasta-ui-ts (1:1 Strict TypeScript 5.5+ Parity)
export class PnCardElement extends HTMLElement {
  connectedCallback(): void {
    this.setAttribute('role', 'region');
    this.classList.add('pn-card');
  }
}`
};

export const PASTANET_TEMPLATES = {
  staticshowcase: {
    id: 'staticshowcase',
    name: 'Static & Docs Showcase (templates/static-showcase)',
    badge: 'httpd:2.4-alpine + pastanet-httpd',
    summary: 'Zero-JS-safe static websites, documentation portals, or preview builds served behind the 6-char Argon2id PAKE gate on an internal Docker bridge (0 public ports).',
    compose: 'PASTANET_UPSTREAM=static-showcase:80 // httpd:2.4-alpine + 127.0.0.1:4190'
  },
  pastachat: {
    id: 'pastachat',
    name: 'PastaChat + AI Chat (templates/pastachat-mls-irc)',
    badge: 'OpenMLS + PQXDH + Local/BYO LLM UI',
    summary: 'Cleanroom Apache-2.0 encrypted group chat (MIT OpenMLS RFC 9420 + Suite 0x01 PQXDH), ephemeral IRCv3 relay, and optional loopback BYO/local LLM chat UI (http://127.0.0.1:11434/v1).',
    compose: 'PASTANET_UPSTREAM=pastachat-irc:6697 // PASTANET_LOCAL_LLM_URL=127.0.0.1:11434/v1'
  },
  pastadb: {
    id: 'pastadb',
    name: 'PastaDB (templates/pastadb-vault)',
    badge: 'Encrypted rusqlite + redb + Loro CRDTs',
    summary: 'Zero-cloud-SDK database stack binding strictly to 127.0.0.1 / unix sockets: SQLite FTS5 with XChaCha20-Poly1305 encrypted pages, pure-Rust redb ACID KV, and Loro WASM CRDTs.',
    compose: 'PASTANET_UPSTREAM=pastadb-api:8091 // crates/pastanet-algos Recursive vEB Index'
  },
  sidecar: {
    id: 'sidecar',
    name: 'Universal Sidecar (templates/universal-sidecar)',
    badge: 'Node / Python / Rust PASTANET_UPSTREAM',
    summary: 'Drop-in reverse proxy container wrapper exposing any custom local web application over Suite 0x01 WebRTC / Tor / I2P / Headscale on an internal Docker network.',
    compose: 'PASTANET_UPSTREAM=app:3000 // internal: true (0 ports on 0.0.0.0)'
  }
};

export const PASTANET_FORGE_AND_AUDIT = {
  dualForge: '127.0.0.1:3000 Forgejo (Headscale/.onion push) -> SLH-DSA FIPS 205 static Git bundles on pastarafian.org + sanitized github.com/pastarafian/pastanet mirror (Apache-2.0, 100% crypto-free Lean Core).',
  testnetSteps: [
    'docker network create --internal pastanet-airgap-lab (0 WAN, 0 public ports)',
    '8 simulated ASN pure-Rust mesh containers (zero cryptocurrency daemons)',
    'Sybil Sim: 200 malicious same-/24 peers rejected by ASN /24 buckets (PASS)',
    'Suurballe Residual + MeshQuorum Sim: ASN-disjoint circuits & 3-of-3 quorum preserved (PASS)',
    'Self-Certifying .pasta Vanity Test: ML-DSA-65+Ed25519 binding blocks key impersonation (PASS)',
    '6-Stage Polyglot PQC + Zero-Crypto Audit: #forbid(unsafe_code) + ZeroizeOnDrop + cleanroom gate (PASS)'
  ]
};
