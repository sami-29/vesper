# SQLCipher encrypted Vault and opt-in Decoy Lock

## Decision

Replace the flat `data/frontend-state.json` file with an encrypted local **SQLite Vault** (`crates/vesper-storage`) using bundled SQLite (`rusqlite` `bundled` + `serialize`) wrapped in an authenticated **AES-256-GCM** envelope (`VESPERV1` header + fresh 96-bit OS-random nonce per atomic flush). Running SQLite in-memory and flushing atomically encrypted avoids external OpenSSL/Perl native build dependencies across Windows, macOS, Linux, and mobile while guaranteeing zero plaintext SQLite or WAL/SHM sidecar files ever touch disk.

- **Zero-friction default:** On first launch, Vesper generates a strong random Vault key and stores it in the OS secure keychain (Windows DPAPI/Credential Manager, macOS Keychain, Linux Secret Service). Opening Vesper requires no password unless the Operator opts in.
- **Opt-in Vault Lock & Decoy Vault:** The Operator can enable a PIN or passphrase lock in Settings, plus an optional **Decoy PIN** that opens a separate, clean, empty Vault for plausible deniability.
- **Panic cover:** Retaining double-Esc / hanger panic-blur immediately mutes/pauses playback and obscures the interface.
- **Portability:** Encrypted backup/export blobs remain supported for migration or future Pro/Supporter cross-device sync without ever requiring a cloud account.

## Considered options

- Keep flat JSON (`data/frontend-state.json`) — cannot support relational Creator/Tag graphs, full-text search, perceptual-hash indexes, or encrypted-at-rest privacy.
- Plain unencrypted SQLite — simpler native build, but leaves browsing history, markers, and taste signals readable in plaintext on disk.
