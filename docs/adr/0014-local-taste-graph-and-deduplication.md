# Zero-GPU local Taste Graph and cross-source deduplication

## Decision

To create compounding value that browser tabs and standalone websites cannot match, Vesper maintains a **100% local, zero-GPU Taste Graph** and **cross-source deduplication layer** inside the Vault (`crates/core` + `crates/storage`):

1. **Unified Creator & Namespaced Tag Graph:**
   - Operators can follow a **Creator** once and link their identities across multiple Sources.
   - Tags are normalized into namespaces (`creator:`, `tag:`, `source:`, `mood:`) supporting Boolean query filtering (`tag:a -tag:b creator:c`).
2. **Local Taste Graph ("For You" & "Up Next"):**
   - Every local watch completion, replay, Marker, Save, and Creator follow updates local Bayesian/exponential-decay affinity weights per Creator and Tag inside the encrypted Vault.
   - Browse and "Up Next" use these weights to rank freshly fetched results locally with zero telemetry and zero cloud backend.
3. **Cross-Source Duplicate Collapsing:**
   - Results fetched from multiple Sources are clustered by normalized title similarity + duration tolerance + thumbnail perceptual hash (`dHash`/`pHash`).
   - Duplicate uploads collapse into one card in Browse with a source switcher ("Available on 3 Sources") so the Operator picks the highest quality or fastest Stream.
4. **Deferred Local ML (v2):**
   - Heavy on-device ML (CLIP visual semantic search, Whisper auto-chaptering) is intentionally deferred to optional v2 plugins so v1 stays fast, tiny, and GPU-free.

## Considered options

- Ship CLIP/Whisper local ML in v1 (500MB–2GB model downloads, GPU/CPU hardware friction, major launch delay).
- Stay a stateless search-only aggregator (commodity utility with no retention or reason to switch from browser tabs).
