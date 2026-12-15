/**
 * PastaNet Maintainer Passive Voluntary Donation Endpoints (pastarafian.org only).
 *
 * PastaNet itself is 100% cryptocurrency-free (zero wallet, miner, swap, or billing code;
 * those components live exclusively in the separate sibling fork). This config is
 * strictly for the passive static community donation QR switcher on pastarafian.org/pastanet/.
 *
 * All six endpoints below are verified non-custodial receive addresses and GitHub Sponsors
 * (`isPlaceholder: false`) for Stage 3 (build:prod v1.0.0 / build:live v1.0.1).
 */

export const PASTANET_DONATION_METHODS = [
  {
    id: 'btc',
    ticker: 'BTC',
    name: 'Bitcoin (Native SegWit)',
    schemePrefix: 'bitcoin:',
    address: 'bc1qwnwqzj00272n0zpp598vt8cw4x7am6my7dk23k',
    qrPayload: 'bitcoin:bc1qwnwqzj00272n0zpp598vt8cw4x7am6my7dk23k',
    actionType: 'copy',
    note: 'Verified Bech32 Native SegWit address (pastarafian self-custody).',
    isPlaceholder: false
  },
  {
    id: 'eth',
    ticker: 'ETH',
    name: 'Ethereum / EVM',
    schemePrefix: 'ethereum:',
    address: '0xcB1a221FFD87247A804CF477bfB375fd49a76275',
    qrPayload: 'ethereum:0xcB1a221FFD87247A804CF477bfB375fd49a76275',
    actionType: 'copy',
    note: 'Verified Ethereum / EVM self-custody receive address.',
    isPlaceholder: false
  },
  {
    id: 'sol',
    ticker: 'SOL',
    name: 'Solana',
    schemePrefix: 'solana:',
    address: 'FxXdpcMmrwp9VasvuG1ZCbSeyYTnybrfnUXjnp7bTWom',
    qrPayload: 'solana:FxXdpcMmrwp9VasvuG1ZCbSeyYTnybrfnUXjnp7bTWom',
    actionType: 'copy',
    note: 'Verified Solana SPL / Base58 self-custody receive address.',
    isPlaceholder: false
  },
  {
    id: 'ltc',
    ticker: 'LTC',
    name: 'Litecoin (Native SegWit)',
    schemePrefix: 'litecoin:',
    address: 'ltc1qxuhlmjrn0zh5thkzgnzv894rkftxhem95lh25z',
    qrPayload: 'litecoin:ltc1qxuhlmjrn0zh5thkzgnzv894rkftxhem95lh25z',
    actionType: 'copy',
    note: 'Verified Litecoin Bech32 self-custody receive address.',
    isPlaceholder: false
  },
  {
    id: 'trx',
    ticker: 'TRX',
    name: 'Tron (TRC-20)',
    schemePrefix: 'tron:',
    address: 'TGV1C4iEBaS3w1ZJZDxrvZ1eUBpYfUMuGc',
    qrPayload: 'tron:TGV1C4iEBaS3w1ZJZDxrvZ1eUBpYfUMuGc',
    actionType: 'copy',
    note: 'Verified Tron TRC-20 self-custody receive address.',
    isPlaceholder: false
  },
  {
    id: 'sponsors',
    ticker: 'Sponsors',
    name: 'GitHub Sponsors (Card)',
    schemePrefix: '',
    address: 'https://github.com/sponsors/Pastarafian',
    qrPayload: 'https://github.com/sponsors/Pastarafian',
    actionType: 'link',
    note: 'Privacy-preserving card sponsorship via GitHub Sponsors (Merchant of Record).',
    isPlaceholder: false
  }
];
