/**
 * Standalone Rust-WASM (pastanet_wasm.wasm) JSON ABI Bridge.
 * Zero external import shims required (pure wasm32-unknown-unknown FIPS 203/204/205 + RustCrypto).
 */

export async function initPastaWasmBridge(wasmUrl = './pastanet_wasm.wasm') {
  try {
    const res = await fetch(wasmUrl, { cache: 'no-store' });
    if (!res.ok) return null;
    const bytes = await res.arrayBuffer();
    const { instance } = await WebAssembly.instantiate(bytes, {});
    const exp = instance.exports;
    if (!exp || !exp.memory || !exp.wasm_alloc_input || !exp.wasm_invoke) return null;

    const enc = new TextEncoder();
    const dec = new TextDecoder();

    function invoke(payloadObj) {
      const jsonBytes = enc.encode(JSON.stringify(payloadObj));
      const inPtr = exp.wasm_alloc_input(jsonBytes.length);
      new Uint8Array(exp.memory.buffer, inPtr, jsonBytes.length).set(jsonBytes);
      const outLen = exp.wasm_invoke();
      const outPtr = exp.wasm_output_ptr();
      const outBytes = new Uint8Array(exp.memory.buffer, outPtr, outLen);
      return JSON.parse(dec.decode(outBytes));
    }

    const probe = invoke({ op: 'status' });
    return probe && probe.ok ? { invoke, info: probe } : null;
  } catch {
    return null;
  }
}
