export interface ShamirShare {
  x: number;
  data: Uint8Array;
}
export function gfAdd(a: number, b: number): number;
export function gfMul(a: number, b: number): number;
export function gfInv(a: number): number;
export function shamirSplit(secret: Uint8Array, k: number, n: number, entropy: Uint8Array): ShamirShare[];
export function shamirReconstruct(shares: ShamirShare[]): Uint8Array;
export function buildShardParity(shards: Uint8Array[]): Uint8Array;
export function repairMissingShard(shards: Array<Uint8Array | null>, parity: Uint8Array, missingIdx: number): Uint8Array;
export function fanoBurstiness(counts: number[]): number;
export function recommendPowBits(counts: number[]): number;
export function ransCompress(input: Uint8Array): Uint8Array;
export function ransDecompress(encoded: Uint8Array): Uint8Array;
export function vebBuild<T>(entries: Array<[string, T]>): Array<[string, T]>;
export function vebSearch<T>(tree: Array<[string, T]>, key: string): T | null;
export function keyedFastCdc(data: Uint8Array, swarmKey: Uint8Array, minSize?: number, avgSize?: number, maxSize?: number): Promise<Array<{ offset: number; len: number; keyedIdHex: string }>>;
