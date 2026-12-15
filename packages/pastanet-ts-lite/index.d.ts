export function parseRoomFragment(hashStr: string): { meshId: string; roomKeyHex: string } | null;
export function parseVanityPastaUri(uri: string): { label: string; fingerprint12: string; vanityUri: string } | null;
export function resolvePortalMirror(mode: 'static' | 'ipfs' | 'sdp', fragment: string): string;
export function encodeManualSdpToken(meshId: string, suiteCode?: string): string;
