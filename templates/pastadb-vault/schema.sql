-- Encrypted PastaDB relational & FTS5 vault schema (zero cloud SDKs, 127.0.0.1/unix socket only)
CREATE TABLE IF NOT EXISTS pn_encrypted_records (
  record_id TEXT PRIMARY KEY,
  lamport_clock INTEGER NOT NULL,
  aead_nonce BLOB NOT NULL,
  xchacha_ciphertext BLOB NOT NULL,
  sha384_root BLOB NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS pn_local_fts USING fts5(
  record_id UNINDEXED,
  client_decrypted_index
);
