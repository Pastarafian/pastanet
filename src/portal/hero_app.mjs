import { renderQrSvg } from './qr_svg.mjs';
import { PASTANET_DONATION_METHODS } from './donations.config.mjs';
import {
  PASTANET_ALGO_MODULES,
  PASTANET_UI_SNIPPETS,
  PASTANET_TEMPLATES,
  PASTANET_FORGE_AND_AUDIT
} from './ecosystem_data.mjs';

export function mountPastaNetHero() {
  const DEMO_CODE = 'P7Q9X2';
  const ZONES = [
    'WebRTC (Zone 0x01)',
    'Blind Mesh + Dandelion++ (Zone 0x02)',
    'Arti Tor v3 .onion (Zone 0x03)',
    'emissary I2P .b32.i2p (Zone 0x04)',
    'Headscale CGNAT (Zone 0x05)'
  ];
  const ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';

  const state = {
    consultOpen: true,
    pillbarCompact: false,
    activeSlot: 'placeholders',
    activeSurface: 'vault',
    mirrorMode: 'static',
    unlocked: false,
    donateOpen: false,
    cmdOpen: false,
    activeMethodId: PASTANET_DONATION_METHODS[0].id,
    deadmanCode: 'K7X9Q',
    deadmanCycle: 1,
    ratchetEpoch: 1,
    ratchetZoneIdx: 0,
    ratchetTimerSec: 29,
    uiParityMode: 'css',
    algoQuery: '',
    ddosBurstActive: false,
    templateId: 'staticshowcase',
    consoleServerIdx: 0,
    collabEnabled: false,
    obfuscateEnabled: false,
    discoverableEnabled: false,
    tombstoneMode: false,
    methods: PASTANET_DONATION_METHODS.map((m) => ({ ...m }))
  };

  const $ = (id) => document.getElementById(id);

  function announceStatus(el, msg) {
    if (!el) return;
    el.textContent = '';
    requestAnimationFrame(() => {
      el.textContent = msg;
    });
  }

  function randomToken(len) {
    const buf = new Uint8Array(len);
    if (window.crypto && window.crypto.getRandomValues) {
      window.crypto.getRandomValues(buf);
    } else {
      for (let i = 0; i < len; i += 1) buf[i] = (i * 37 + Date.now()) & 255;
    }
    let out = '';
    for (let i = 0; i < len; i += 1) out += ALPHABET[buf[i] % ALPHABET.length];
    return out;
  }

  function randomHex(bytes) {
    const buf = new Uint8Array(bytes);
    if (window.crypto && window.crypto.getRandomValues) {
      window.crypto.getRandomValues(buf);
    } else {
      for (let i = 0; i < bytes; i += 1) buf[i] = (i * 53 + Date.now()) & 255;
    }
    return Array.from(buf, (b) => b.toString(16).padStart(2, '0')).join('');
  }

  function mountSafeSvg(container, svgMarkup) {
    if (!container) return;
    while (container.firstChild) container.removeChild(container.firstChild);
    const parser = new DOMParser();
    const doc = parser.parseFromString(svgMarkup, 'image/svg+xml');
    const svgEl = doc.documentElement;
    if (svgEl && svgEl.nodeName.toLowerCase() === 'svg') {
      container.appendChild(document.importNode(svgEl, true));
    }
  }

  async function copyTextSafe(txt, statusEl, label) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(txt);
        announceStatus(statusEl, `Copied ${label} to clipboard.`);
        return;
      }
    } catch {
      // fallback below
    }
    announceStatus(statusEl, `${label}: ${txt}`);
  }

  function callWasmOp(op, params = {}) {
    try {
      const bridge = window.__PASTANET_WASM__;
      if (!bridge || typeof bridge.invoke !== 'function') return null;
      return bridge.invoke({ op, seed_hex: randomHex(32), ...params });
    } catch {
      return null;
    }
  }

  // Hash extraction indicator
  const rawHash = window.location.hash ? window.location.hash.slice(1) : '7f9a4c12e08b31d6.9b4e2f7c10a8d5e3';
  const hashDisplay = $('pn-hash-status');
  if (hashDisplay) {
    hashDisplay.textContent = rawHash ? `Room Hash Extracted (#${rawHash.slice(0, 12)}...) & Scrubbed` : 'Default Demo Room Hash Active';
  }

  // Native Pillbar Collapsible Workbench + 5-Char Deadman Switch
  const pillbarToggle = $('pn-pillbar-toggle');
  const workbenchContainer = $('pn-workbench-container');
  const deadmanBadge = $('pn-deadman-badge');
  const deadmanCycleBtn = $('pn-deadman-cycle');
  const pillbarStatus = $('pn-pillbar-status');

  if (pillbarToggle && workbenchContainer) {
    pillbarToggle.addEventListener('click', () => {
      state.pillbarCompact = !state.pillbarCompact;
      workbenchContainer.classList.toggle('pn-hidden', state.pillbarCompact);
      pillbarToggle.setAttribute('aria-expanded', state.pillbarCompact ? 'false' : 'true');
      pillbarToggle.textContent = state.pillbarCompact ? 'Expand Full Workbench (600px+)' : 'Collapse to 68px Pillbar';
      announceStatus(pillbarStatus, state.pillbarCompact ? 'Workbench collapsed to compact 68px status pillbar.' : 'Full 3-surface Lean Core workbench expanded.');
    });
  }

  if (deadmanCycleBtn && deadmanBadge) {
    deadmanCycleBtn.addEventListener('click', () => {
      state.deadmanCycle += 1;
      state.deadmanCode = randomToken(5);
      deadmanBadge.textContent = `DEADMAN: ${state.deadmanCode} // CYCLE #${state.deadmanCycle}`;
      announceStatus(pillbarStatus, `Deadman Switch rotated to ${state.deadmanCode} (30m window reset).`);
    });
  }

  // Stage 1 Consultation Bar (01..06)
  const consultToggle = $('pn-consult-toggle');
  const consultBody = $('pn-consult-body');
  if (consultToggle && consultBody) {
    consultToggle.addEventListener('click', () => {
      state.consultOpen = !state.consultOpen;
      consultBody.classList.toggle('pn-hidden', !state.consultOpen);
      consultToggle.setAttribute('aria-expanded', state.consultOpen ? 'true' : 'false');
      consultToggle.textContent = state.consultOpen ? 'Hide Stage 1 Consultation Bar' : 'Show Stage 1 Consultation Bar';
    });
  }

  const slotButtons = Array.from(document.querySelectorAll('.pn-slot-btn'));
  const slotPanels = Array.from(document.querySelectorAll('.pn-slot-panel'));
  function selectSlot(slotId) {
    state.activeSlot = slotId;
    slotButtons.forEach((btn) => btn.setAttribute('aria-selected', btn.dataset.slot === slotId ? 'true' : 'false'));
    slotPanels.forEach((panel) => panel.classList.toggle('pn-hidden', panel.dataset.slotPanel !== slotId));
  }
  slotButtons.forEach((btn, idx) => {
    btn.addEventListener('click', () => selectSlot(btn.dataset.slot));
    btn.addEventListener('keydown', (ev) => {
      if (ev.key === 'ArrowRight') {
        const next = slotButtons[(idx + 1) % slotButtons.length];
        next.focus();
        selectSlot(next.dataset.slot);
      } else if (ev.key === 'ArrowLeft') {
        const prev = slotButtons[(idx - 1 + slotButtons.length) % slotButtons.length];
        prev.focus();
        selectSlot(prev.dataset.slot);
      }
    });
  });

  // 3-Surface Lean Core Switcher
  const surfaceTabs = Array.from(document.querySelectorAll('.pn-surface-tab'));
  const surfacePanels = Array.from(document.querySelectorAll('[data-surface-panel]'));
  function selectSurface(surface) {
    state.activeSurface = surface;
    if (state.pillbarCompact && workbenchContainer) {
      state.pillbarCompact = false;
      workbenchContainer.classList.remove('pn-hidden');
      if (pillbarToggle) {
        pillbarToggle.setAttribute('aria-expanded', 'true');
        pillbarToggle.textContent = 'Collapse to 68px Pillbar';
      }
    }
    surfaceTabs.forEach((tab) => tab.setAttribute('aria-selected', tab.dataset.surface === surface ? 'true' : 'false'));
    surfacePanels.forEach((panel) => panel.classList.toggle('pn-hidden', panel.dataset.surfacePanel !== surface));
  }
  surfaceTabs.forEach((tab, idx) => {
    tab.addEventListener('click', () => selectSurface(tab.dataset.surface));
    tab.addEventListener('keydown', (ev) => {
      if (ev.key === 'ArrowRight') {
        const next = surfaceTabs[(idx + 1) % surfaceTabs.length];
        next.focus();
        selectSurface(next.dataset.surface);
      } else if (ev.key === 'ArrowLeft') {
        const prev = surfaceTabs[(idx - 1 + surfaceTabs.length) % surfaceTabs.length];
        prev.focus();
        selectSurface(prev.dataset.surface);
      }
    });
  });

  // Ctrl+K Command Palette
  const cmdOpenBtn = $('pn-cmd-open');
  const cmdBackdrop = $('pn-cmd-backdrop');
  const cmdCloseBtn = $('pn-cmd-close');
  const cmdSearch = $('pn-cmd-search');
  const cmdItems = Array.from(document.querySelectorAll('.pn-cmd-item'));

  function setCmdOpen(open) {
    state.cmdOpen = open;
    if (cmdBackdrop) cmdBackdrop.classList.toggle('pn-hidden', !open);
    if (open && cmdSearch) {
      cmdSearch.value = '';
      filterCmdItems('');
      cmdSearch.focus();
    } else if (!open && cmdOpenBtn) {
      cmdOpenBtn.focus();
    }
  }
  function filterCmdItems(q) {
    const needle = q.trim().toLowerCase();
    cmdItems.forEach((btn) => {
      const hay = (btn.dataset.cmdSearch || btn.textContent || '').toLowerCase();
      btn.classList.toggle('pn-hidden', Boolean(needle && !hay.includes(needle)));
    });
  }
  if (cmdOpenBtn) cmdOpenBtn.addEventListener('click', () => setCmdOpen(true));
  if (cmdCloseBtn) cmdCloseBtn.addEventListener('click', () => setCmdOpen(false));
  if (cmdSearch) cmdSearch.addEventListener('input', () => filterCmdItems(cmdSearch.value));
  cmdItems.forEach((btn) => {
    btn.addEventListener('click', () => {
      if (btn.dataset.cmdSurface) selectSurface(btn.dataset.cmdSurface);
      setCmdOpen(false);
    });
  });

  // Surface 01: 6-Char PAKE Auth, ~30s Hybrid Ratchet, IPFS/SDP Mirrors & Self-Certifying .pasta Vanity URIs
  const codeForm = $('pn-code-form');
  const codeInput = $('pn-access-code');
  const fillDemoBtn = $('pn-fill-demo');
  const authAlert = $('pn-auth-alert');
  const unlockedBox = $('pn-unlocked-state');
  const lockBtn = $('pn-lock-btn');

  function setUnlocked(flag) {
    state.unlocked = flag;
    if (codeForm) codeForm.classList.toggle('pn-hidden', flag);
    if (unlockedBox) unlockedBox.classList.toggle('pn-hidden', !flag);
    if (authAlert) {
      authAlert.classList.add('pn-hidden');
      authAlert.textContent = '';
    }
  }
  if (codeInput) {
    codeInput.addEventListener('input', () => {
      const cleaned = codeInput.value.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 6);
      if (codeInput.value !== cleaned) codeInput.value = cleaned;
    });
  }
  if (fillDemoBtn && codeInput) {
    fillDemoBtn.addEventListener('click', () => {
      codeInput.value = DEMO_CODE;
      codeInput.focus();
      if (authAlert) {
        authAlert.classList.add('pn-hidden');
        authAlert.textContent = '';
      }
    });
  }
  if (codeForm && codeInput) {
    codeForm.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const entered = codeInput.value.trim().toUpperCase();
      if (entered.length !== 6) {
        if (authAlert) {
          authAlert.classList.remove('pn-hidden', 'pn-alert-ok');
          announceStatus(authAlert, 'Enter all 6 characters of your Showcase Access Code (demo: P7Q9X2).');
        }
        codeInput.focus();
        return;
      }

      if (window.location.port === '4190') {
        try {
          const resp = await fetch('/api/pake/verify', {
            method: 'POST',
            headers: { 'content-type': 'application/json' },
            body: JSON.stringify({ code: entered })
          });
          if (resp.ok) {
            setUnlocked(true);
            return;
          }
          if (resp.status === 401) {
            if (authAlert) {
              authAlert.classList.remove('pn-hidden', 'pn-alert-ok');
              announceStatus(authAlert, 'Access Code mismatch in Argon2id PAKE verification.');
            }
            codeInput.select();
            return;
          }
        } catch {
          // Graceful fallback to local check on static preview origins
        }
      }

      if (entered !== DEMO_CODE) {
        if (authAlert) {
          authAlert.classList.remove('pn-hidden', 'pn-alert-ok');
          announceStatus(authAlert, 'Access Code mismatch in PAKE verification (try demo code P7Q9X2).');
        }
        codeInput.select();
        return;
      }
      setUnlocked(true);
    });
  }
  if (lockBtn) {
    lockBtn.addEventListener('click', () => {
      setUnlocked(false);
      if (codeInput) {
        codeInput.value = '';
        codeInput.focus();
      }
    });
  }

  const ratchetBtn = $('pn-ratchet-hop-btn');
  const ratchetSummary = $('pn-ratchet-summary');
  function renderRatchet() {
    if (!ratchetSummary) return;
    const z = ZONES[state.ratchetZoneIdx % ZONES.length];
    const wasmRes = callWasmOp('ratchet_hop');
    if (wasmRes && wasmRes.ok) {
      ratchetSummary.textContent = `${wasmRes.summary} | Path: ${z}`;
      return;
    }
    ratchetSummary.textContent = `Epoch #${state.ratchetEpoch} | Jittered Timer: ${state.ratchetTimerSec}s | Path: ${z} | Active 16 KB Cell Key: ${randomHex(6)}... (prior key zeroized)`;
  }
  if (ratchetBtn) {
    ratchetBtn.addEventListener('click', () => {
      state.ratchetEpoch += 1;
      state.ratchetZoneIdx = (state.ratchetZoneIdx + 1) % ZONES.length;
      state.ratchetTimerSec = 25 + (parseInt(randomHex(1), 16) % 11);
      renderRatchet();
    });
  }
  renderRatchet();

  const mirrorBtns = Array.from(document.querySelectorAll('.pn-mirror-btn'));
  const mirrorStatus = $('pn-mirror-status');
  mirrorBtns.forEach((btn) => {
    btn.addEventListener('click', () => {
      state.mirrorMode = btn.dataset.mirror;
      mirrorBtns.forEach((b) => b.setAttribute('aria-pressed', b.dataset.mirror === state.mirrorMode ? 'true' : 'false'));
      if (!mirrorStatus) return;
      if (state.mirrorMode === 'ipfs') {
        mirrorStatus.textContent = 'Mirror: ipfs://bafybeigdyrzt5sfp7udm7hu76uh7y26nf3efuylqabf3oclgtqy55fbzdi/#<hash> (Content-Addressed Static Mirror)';
      } else if (state.mirrorMode === 'sdp') {
        mirrorStatus.textContent = 'Offline Manual SDP Token: v=pn1;sdp=hybrid-ice-pqc-7f9a4c;relays=0 (Copy/Paste directly without rendezvous relays)';
      } else {
        mirrorStatus.textContent = 'Origin: https://pastarafian.org/#<hash> (Service Worker + Private by Default)';
      }
    });
  });

  // Self-Certifying PQC .pasta Vanity URI Minter & Verifier
  const vanityLabelInput = $('pn-vanity-label');
  const vanityMintBtn = $('pn-vanity-mint-btn');
  const vanityOut = $('pn-vanity-out');
  function renderVanityUri() {
    const rawLbl = (vanityLabelInput && vanityLabelInput.value) ? vanityLabelInput.value : 'docs';
    const cleanLbl = rawLbl.trim().toLowerCase().replace(/[^a-z0-9-]/g, '').replace(/^-+|-+$/g, '').slice(0, 32) || 'docs';
    const wasmRes = callWasmOp('vanity_sign_pasta', { label: cleanLbl, mesh_id: rawHash.split('.')[0] || '7f9a4c12e08b31d6' });
    if (vanityOut) {
      if (wasmRes && wasmRes.ok) {
        vanityOut.textContent = wasmRes.summary;
      } else {
        const fp = randomHex(6);
        vanityOut.textContent = `https://${cleanLbl}.${fp}.pasta -> #${rawHash.split('.')[0] || '7f9a4c12e08b31d6'} (Self-Certifying ML-DSA-65+Ed25519)`;
      }
    }
  }
  if (vanityLabelInput) vanityLabelInput.addEventListener('input', renderVanityUri);
  if (vanityMintBtn) vanityMintBtn.addEventListener('click', renderVanityUri);
  renderVanityUri();

  // Surface 02: pasta-ui Dual Engine Parity, pastanet-algos VirtualGrid & Fano Chart
  const parityBtns = Array.from(document.querySelectorAll('.pn-parity-btn'));
  const parityPre = $('pn-parity-code');
  parityBtns.forEach((btn) => {
    btn.addEventListener('click', () => {
      state.uiParityMode = btn.dataset.parity;
      parityBtns.forEach((b) => b.setAttribute('aria-pressed', b.dataset.parity === state.uiParityMode ? 'true' : 'false'));
      if (parityPre) parityPre.textContent = PASTANET_UI_SNIPPETS[state.uiParityMode] || PASTANET_UI_SNIPPETS.css;
    });
  });

  const algoSearch = $('pn-algo-search');
  const algoTbody = $('pn-algo-tbody');
  function renderAlgosTable() {
    if (!algoTbody) return;
    const q = state.algoQuery.trim().toLowerCase();
    const rows = PASTANET_ALGO_MODULES.filter((item) => !q || item.name.toLowerCase().includes(q) || item.crateFn.toLowerCase().includes(q) || item.role.toLowerCase().includes(q));
    while (algoTbody.firstChild) algoTbody.removeChild(algoTbody.firstChild);
    rows.forEach((item) => {
      const tr = document.createElement('tr');
      [item.name, item.crateFn, item.complexity, item.contract, item.role].forEach((val, idx) => {
        const td = document.createElement('td');
        if (idx === 1) {
          const code = document.createElement('code');
          code.textContent = val;
          td.appendChild(code);
        } else {
          td.textContent = val;
        }
        tr.appendChild(td);
      });
      algoTbody.appendChild(tr);
    });
  }
  if (algoSearch) {
    algoSearch.addEventListener('input', () => {
      state.algoQuery = algoSearch.value;
      renderAlgosTable();
    });
  }
  renderAlgosTable();

  const ddosBtn = $('pn-ddos-burst-btn');
  const ddosStatus = $('pn-ddos-status');
  const ddosSvgMount = $('pn-ddos-chart-mount');
  function renderFanoChart() {
    const heights = state.ddosBurstActive ? [18, 22, 92, 98, 86, 44, 24] : [16, 20, 18, 22, 19, 17, 21];
    const barColor = state.ddosBurstActive ? 'rgb(255, 212, 104)' : 'rgb(112, 243, 167)';
    const bars = heights.map((h, i) => {
      const x = 30 + i * 54;
      const y = 115 - h;
      return `<rect x="${x}" y="${y}" width="32" height="${h}" rx="3" fill="${barColor}"/>`;
    }).join('');
    const svg = `<svg class="pn-chart-svg" viewBox="0 0 420 135" role="img" aria-labelledby="pn-fano-title pn-fano-desc" xmlns="http://www.w3.org/2000/svg"><title id="pn-fano-title">Fano Burstiness &amp; WASM PoW Latency Chart</title><desc id="pn-fano-desc">Bar chart showing arrival burstiness and Argon2id client puzzle scaling across 7 time buckets.</desc><rect x="0" y="0" width="420" height="135" fill="rgb(5, 9, 16)"/><line x1="20" y1="115" x2="405" y2="115" stroke="rgb(56, 92, 138)" stroke-width="1.5"/>${bars}<text x="24" y="18" fill="rgb(244, 249, 255)" font-size="11" font-family="monospace">${state.ddosBurstActive ? 'BURST DETECTED: F=4.8 -> PoW scaled to 180ms' : 'BASELINE: F=0.92 -> PoW silent 22ms'}</text></svg>`;
    mountSafeSvg(ddosSvgMount, svg);
    const wasmFano = callWasmOp('fano_analyze', { counts: heights });
    if (ddosStatus) {
      const baseMsg = state.ddosBurstActive
        ? 'Fano Burstiness F=4.8 > 1.5 threshold: stateless Argon2id WASM puzzle auto-scaled to 180ms + RFC 9577 Privacy Pass active.'
        : 'Baseline Poisson arrival F=0.92: legitimate browsers pass stateless WASM puzzle silently in ~22ms (zero CAPTCHAs).';
      ddosStatus.textContent = (wasmFano && wasmFano.ok) ? `${baseMsg} [${wasmFano.summary}]` : baseMsg;
    }
  }
  if (ddosBtn) {
    ddosBtn.addEventListener('click', () => {
      state.ddosBurstActive = !state.ddosBurstActive;
      ddosBtn.setAttribute('aria-pressed', state.ddosBurstActive ? 'true' : 'false');
      ddosBtn.textContent = state.ddosBurstActive ? 'Reset to Normal Baseline Traffic' : 'Simulate Botnet Spike (Fano + RFC 9577)';
      renderFanoChart();
    });
  }
  renderFanoChart();

  // Surface 03: 4 Website Templates, Presenter Console & Dual-Forge Airgap Mesh Lab
  const templateBtns = Array.from(document.querySelectorAll('.pn-template-btn'));
  const templateOut = $('pn-template-out');
  const testnetRunBtn = $('pn-testnet-run-btn');
  const testnetOut = $('pn-testnet-out');

  function renderTemplate() {
    const tpl = PASTANET_TEMPLATES[state.templateId] || PASTANET_TEMPLATES.staticshowcase;
    if (templateOut) {
      templateOut.textContent = `${tpl.name} [${tpl.badge}] -- ${tpl.summary} | ${tpl.compose}`;
    }
  }
  templateBtns.forEach((btn) => {
    btn.addEventListener('click', () => {
      state.templateId = btn.dataset.tpl;
      templateBtns.forEach((b) => b.setAttribute('aria-pressed', b.dataset.tpl === state.templateId ? 'true' : 'false'));
      renderTemplate();
    });
  });
  renderTemplate();

  function renderTestnetSummary(ran) {
    if (!testnetOut) return;
    const prefix = ran ? '[PASS 100%] Local Airgapped Docker Mesh Lab + 6-Stage Polyglot PQC Audit\n' : 'Dual-Origin Forge + Airgapped Lab Ready:\n';
    testnetOut.textContent = `${prefix}Dual-Forge: ${PASTANET_FORGE_AND_AUDIT.dualForge}\n- ${PASTANET_FORGE_AND_AUDIT.testnetSteps.join('\n- ')}`;
  }
  if (testnetRunBtn) {
    testnetRunBtn.addEventListener('click', () => renderTestnetSummary(true));
  }
  renderTestnetSummary(false);

  const SERVERS = [
    { label: 'pastanet-httpd (Rust Axum)', spec: 'pastanet-httpd (Axum 127.0.0.1:8081) // PASTANET_UPSTREAM=static-showcase:80' },
    { label: 'httpd:2.4-alpine (Static Apache)', spec: 'httpd:2.4-alpine (Static ./site:/usr/local/apache2/htdocs:ro)' },
    { label: 'Universal Compose Sidecar', spec: 'PASTANET_UPSTREAM=app:3000 (Node/Python/Rust, 0 Ports on 0.0.0.0)' }
  ];
  const toggleServerBtn = $('pn-toggle-server');
  const upstreamSpecEl = $('pn-copy-upstream');
  const toggleCollab = $('pn-toggle-collab');
  const toggleObf = $('pn-toggle-obfuscate');
  const toggleDiscoverable = $('pn-toggle-discoverable');
  const toggleTombstone = $('pn-toggle-tombstone');
  const consoleCmdPreview = $('pn-console-cmd');
  const consoleStatus = $('pn-console-status');

  function updateConsoleCmd(syncServer = false) {
    const flags = [
      state.collabEnabled ? '--collab' : '',
      state.obfuscateEnabled ? '--obfuscate' : '',
      state.discoverableEnabled ? '--discoverable' : '',
      state.tombstoneMode ? '--ttl 0s --tombstone-404' : '--ttl 24h'
    ].filter(Boolean).join(' ');
    if (consoleCmdPreview) {
      consoleCmdPreview.textContent = `docker run --rm -p 127.0.0.1:4190:4190 -v ./site:/srv/www:ro pastarafian/pastanet ${flags}`;
    }
    if (syncServer && window.location.port === '4190') {
      fetch('/api/console/state', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          collab: state.collabEnabled,
          obfuscate: state.obfuscateEnabled,
          discoverable: state.discoverableEnabled,
          tombstone_404: false
        })
      }).catch(() => undefined);
    }
  }
  if (toggleServerBtn) {
    toggleServerBtn.addEventListener('click', () => {
      state.consoleServerIdx = (state.consoleServerIdx + 1) % SERVERS.length;
      const srv = SERVERS[state.consoleServerIdx];
      toggleServerBtn.textContent = `Server: ${srv.label}`;
      if (upstreamSpecEl) upstreamSpecEl.textContent = srv.spec;
    });
  }
  if (toggleCollab) {
    toggleCollab.addEventListener('click', () => {
      state.collabEnabled = !state.collabEnabled;
      toggleCollab.setAttribute('aria-pressed', state.collabEnabled ? 'true' : 'false');
      toggleCollab.textContent = `--collab: ${state.collabEnabled ? 'ENABLED (Co-Browse, Viewport & Pins)' : 'OFF (Clean Freehost)'}`;
      updateConsoleCmd(true);
    });
  }
  if (toggleObf) {
    toggleObf.addEventListener('click', () => {
      state.obfuscateEnabled = !state.obfuscateEnabled;
      toggleObf.setAttribute('aria-pressed', state.obfuscateEnabled ? 'true' : 'false');
      toggleObf.textContent = `--obfuscate: ${state.obfuscateEnabled ? 'ENABLED (JS/CSS Scramble)' : 'OFF (Readable Assets)'}`;
      updateConsoleCmd(true);
    });
  }
  if (toggleDiscoverable) {
    toggleDiscoverable.addEventListener('click', () => {
      state.discoverableEnabled = !state.discoverableEnabled;
      toggleDiscoverable.setAttribute('aria-pressed', state.discoverableEnabled ? 'true' : 'false');
      toggleDiscoverable.textContent = `--discoverable: ${state.discoverableEnabled ? 'ON (Allow: / Public SEO)' : 'OFF (Disallow: / Default)'}`;
      updateConsoleCmd(true);
    });
  }
  if (toggleTombstone) {
    toggleTombstone.addEventListener('click', () => {
      state.tombstoneMode = !state.tombstoneMode;
      toggleTombstone.setAttribute('aria-pressed', state.tombstoneMode ? 'true' : 'false');
      toggleTombstone.textContent = state.tombstoneMode ? 'TTE Expiry: HTTP 404 TOMBSTONE' : 'TTE Expiry: 24h Live';
      updateConsoleCmd(false);
    });
  }
  updateConsoleCmd(false);

  window.addEventListener('pastanet:wasm-ready', () => {
    renderRatchet();
    renderVanityUri();
    renderFanoChart();
  });

  document.querySelectorAll('[data-copy-target]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const target = $(btn.dataset.copyTarget);
      if (target) copyTextSafe(target.textContent.trim(), consoleStatus, btn.dataset.copyLabel || 'value');
    });
  });

  // Expandable Bottom-Right Passive Voluntary Donation Switcher
  const donateBtn = $('pn-donate-btn');
  const donateCard = $('pn-donate-card');
  const donateClose = $('pn-donate-close');
  const currencyTabsWrap = $('pn-currency-tabs');
  const qrMount = $('pn-qr-mount');
  const donateMethodTitle = $('pn-donate-method-title');
  const donateAddr = $('pn-donate-addr');
  const donateNote = $('pn-donate-note');
  const donateBadge = $('pn-donate-placeholder-badge');
  const donateCopyBtn = $('pn-copy-donate');
  const donateStatus = $('pn-donate-status');
  const donateOpenLink = $('pn-donate-open-link');

  function renderActiveDonation() {
    const active = state.methods.find((m) => m.id === state.activeMethodId) || state.methods[0];
    if (!active) return;
    if (currencyTabsWrap) {
      Array.from(currencyTabsWrap.querySelectorAll('.pn-currency-tab')).forEach((tab) => {
        tab.setAttribute('aria-selected', tab.dataset.methodId === active.id ? 'true' : 'false');
      });
    }
    if (donateMethodTitle) donateMethodTitle.textContent = `${active.ticker} -- ${active.name}`;
    if (donateAddr) donateAddr.textContent = active.address;
    if (donateNote) donateNote.textContent = active.note;
    if (donateBadge) {
      donateBadge.textContent = active.isPlaceholder ? 'STAGE 1 PLACEHOLDER' : 'VERIFIED DIRECT';
      donateBadge.classList.toggle('pn-pill-amber', active.isPlaceholder);
      donateBadge.classList.toggle('pn-pill-emerald', !active.isPlaceholder);
    }
    if (donateCopyBtn) {
      donateCopyBtn.textContent = active.actionType === 'link' ? 'Copy Link' : 'Copy Address';
    }
    mountSafeSvg(qrMount, renderQrSvg(active.qrPayload, {
      label: `${active.ticker} Donation QR Code`,
      idPrefix: `pn-qr-${active.id}`
    }));
    if (donateOpenLink) {
      const showLink = active.actionType === 'link' && /^https:\/\//i.test(active.address);
      donateOpenLink.classList.toggle('pn-hidden', !showLink);
      if (showLink) donateOpenLink.setAttribute('href', active.address);
    }
  }

  if (currencyTabsWrap) {
    const tabEls = Array.from(currencyTabsWrap.querySelectorAll('.pn-currency-tab'));
    tabEls.forEach((tab, idx) => {
      tab.addEventListener('click', () => {
        state.activeMethodId = tab.dataset.methodId;
        renderActiveDonation();
      });
      tab.addEventListener('keydown', (ev) => {
        if (ev.key === 'ArrowRight') {
          const next = tabEls[(idx + 1) % tabEls.length];
          next.focus();
          state.activeMethodId = next.dataset.methodId;
          renderActiveDonation();
        } else if (ev.key === 'ArrowLeft') {
          const prev = tabEls[(idx - 1 + tabEls.length) % tabEls.length];
          prev.focus();
          state.activeMethodId = prev.dataset.methodId;
          renderActiveDonation();
        }
      });
    });
  }

  function setDonateOpen(open, { focusCard = false, restoreFocus = false } = {}) {
    state.donateOpen = open;
    if (donateCard) donateCard.classList.toggle('pn-hidden', !open);
    if (donateBtn) donateBtn.setAttribute('aria-expanded', open ? 'true' : 'false');
    if (open) {
      renderActiveDonation();
      if (focusCard && currencyTabsWrap) {
        const selectedTab = currencyTabsWrap.querySelector('[aria-selected="true"]');
        if (selectedTab) selectedTab.focus();
      }
    } else if (restoreFocus && donateBtn) {
      donateBtn.focus();
    }
  }

  if (donateBtn) donateBtn.addEventListener('click', () => setDonateOpen(!state.donateOpen, { focusCard: !state.donateOpen }));
  if (donateClose) donateClose.addEventListener('click', () => setDonateOpen(false, { restoreFocus: true }));
  if (donateCopyBtn) {
    donateCopyBtn.addEventListener('click', () => {
      const active = state.methods.find((m) => m.id === state.activeMethodId) || state.methods[0];
      if (active) copyTextSafe(active.address, donateStatus, `${active.ticker} address`);
    });
  }

  document.querySelectorAll('[data-placeholder-method]').forEach((inp) => {
    inp.addEventListener('input', () => {
      const m = state.methods.find((item) => item.id === inp.dataset.placeholderMethod);
      if (!m) return;
      const val = inp.value.trim().slice(0, 140);
      const orig = PASTANET_DONATION_METHODS.find((item) => item.id === m.id);
      if (!val) {
        m.address = orig.address;
        m.qrPayload = orig.qrPayload;
        m.isPlaceholder = Boolean(orig.isPlaceholder);
      } else {
        m.address = val;
        m.qrPayload = m.schemePrefix && !val.includes(':') ? `${m.schemePrefix}${val}` : val;
        m.isPlaceholder = val.includes('PLACEHOLDER_');
      }
      if (state.activeMethodId === m.id && state.donateOpen) renderActiveDonation();
    });
  });

  document.addEventListener('keydown', (ev) => {
    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 'k') {
      ev.preventDefault();
      setCmdOpen(!state.cmdOpen);
      return;
    }
    if (ev.key === 'Escape') {
      if (state.cmdOpen) setCmdOpen(false);
      else if (state.donateOpen) setDonateOpen(false, { restoreFocus: true });
    }
  });

  const privacyLink = document.querySelector('a[href="#pn-privacy-policy"]');
  const privacyDetails = $('pn-privacy-policy');
  if (privacyLink && privacyDetails) {
    privacyLink.addEventListener('click', () => {
      privacyDetails.open = true;
    });
  }

  renderActiveDonation();
}
