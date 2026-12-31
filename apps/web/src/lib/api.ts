export type Mode = "watch" | "clips" | "read";
export type Theme = "after-dark" | "neutral" | "stealth";

export interface Tag {
  namespace: string;
  value: string;
}

export interface ItemKey {
  source_id: string;
  item_id: string;
}

export interface MediaItem {
  key: ItemKey;
  mode: Mode;
  title: string;
  duration_sec: number | null;
  thumbnail_url: string | null;
  creators: string[];
  tags: Tag[];
}

export interface SourceSummary {
  id: string;
  name: string;
  version: string;
  author: string;
  modes: Mode[];
  enabled: boolean;
}

export interface SourceStatus {
  source_id: string;
  ok: boolean;
  error: string | null;
  next_cursor: string | null;
}

export interface ItemCluster {
  primary: MediaItem;
  alternates: MediaItem[];
  taste_score: number;
}

export interface BrowseResponse {
  mode: Mode;
  items: MediaItem[];
  clusters: ItemCluster[];
  sources: SourceStatus[];
}

export interface Creator {
  id: string;
  display_name: string;
  followed: boolean;
}

export interface PairedDeviceSummary {
  device_id: string;
  label: string;
  created_at: string;
  last_seen_at: string | null;
  revoked: boolean;
}

export interface PairingChallenge {
  code: string;
  expires_at: string;
}

export interface VaultSearchResponse {
  item_keys: string[];
  marker_ids: string[];
  items: MediaItem[];
  markers: Marker[];
}

export interface StreamCandidate {
  url: string;
  kind: "direct" | "hls";
  quality: string | null;
  carry_required: boolean;
}

export interface ResolvedStream {
  item_key: ItemKey;
  streams: StreamCandidate[];
  storyboard_vtt: string | null;
}

export interface Marker {
  id: string;
  item_key: ItemKey;
  start_sec: number;
  end_sec: number | null;
  label: string;
  tags: Tag[];
  created_at: string;
}

export interface HealthResponse {
  status: string;
  version: string;
  vault_mode: "primary" | "decoy";
  sources_count: number;
}

function detectApiBase(): string {
  if (typeof window === "undefined") return "";
  const { origin, protocol } = window.location;
  if (
    "__TAURI_INTERNALS__" in window ||
    protocol === "tauri:" ||
    origin === "http://tauri.localhost" ||
    origin === "https://tauri.localhost"
  ) {
    return "http://127.0.0.1:8420";
  }
  return "";
}

export const API_BASE = detectApiBase();

export function apiUrl(path: string): string {
  if (API_BASE && path.startsWith("/")) {
    return `${API_BASE}${path}`;
  }
  return path;
}

async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(apiUrl(path), {
    headers: { "Content-Type": "application/json", ...(init?.headers ?? {}) },
    ...init
  });
  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error(err.error ?? `Request failed (${res.status})`);
  }
  return res.json() as Promise<T>;
}

export const api = {
  health: () => requestJson<HealthResponse>("/api/v1/health"),
  sources: () => requestJson<SourceSummary[]>("/api/v1/sources"),
  enableDemo: () => requestJson<SourceSummary>("/api/v1/sources/demo", { method: "POST" }),
  installPack: (manifestUrl: string) =>
    requestJson<{ pack_id: string; installed_sources: string[]; signature_verified: boolean }>(
      "/api/v1/sources/install",
      { method: "POST", body: JSON.stringify({ manifest_url: manifestUrl }) }
    ),
  browse: (mode: Mode, opts?: { source?: string; sort?: "default" | "for_you"; filter?: string }) => {
    const params = new URLSearchParams({ mode });
    if (opts?.source) params.set("source", opts.source);
    if (opts?.sort) params.set("sort", opts.sort);
    if (opts?.filter?.trim()) params.set("filter", opts.filter.trim());
    return requestJson<BrowseResponse>(`/api/v1/browse?${params.toString()}`);
  },
  search: (mode: Mode, q: string, opts?: { sort?: "default" | "for_you"; filter?: string }) => {
    const params = new URLSearchParams({ mode, q });
    if (opts?.sort) params.set("sort", opts.sort);
    if (opts?.filter?.trim()) params.set("filter", opts.filter.trim());
    return requestJson<BrowseResponse>(`/api/v1/search?${params.toString()}`);
  },
  listFollowedCreators: () => requestJson<Creator[]>("/api/v1/vault/creators"),
  followCreator: (displayName: string, sourceId: string, followed: boolean) =>
    requestJson<Creator>("/api/v1/vault/creators/follow", {
      method: "POST",
      body: JSON.stringify({ display_name: displayName, source_id: sourceId, followed })
    }),
  resolveStream: async (sourceId: string, itemId: string) => {
    const resolved = await requestJson<ResolvedStream>(
      `/api/v1/resolve/${encodeURIComponent(sourceId)}/${encodeURIComponent(itemId)}`
    );
    return {
      ...resolved,
      storyboard_vtt: resolved.storyboard_vtt ? apiUrl(resolved.storyboard_vtt) : null,
      streams: resolved.streams.map((s) => ({ ...s, url: apiUrl(s.url) }))
    };
  },
  listMarkers: (canonicalKey: string) =>
    requestJson<Marker[]>(`/api/v1/vault/markers?item=${encodeURIComponent(canonicalKey)}`),
  saveMarker: (payload: {
    id: string;
    item_key: string;
    start_sec: number;
    end_sec: number | null;
    label: string;
    tags: string[];
  }) =>
    requestJson<Marker>("/api/v1/vault/markers", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  deleteMarker: async (id: string) => {
    const res = await fetch(apiUrl(`/api/v1/vault/markers/${encodeURIComponent(id)}`), {
      method: "DELETE"
    });
    if (!res.ok) throw new Error(`Failed to delete marker (${res.status})`);
  },
  recordHistory: async (payload: {
    item_key: string;
    last_position_sec: number;
    max_position_sec: number;
    completion_ratio: number;
  }) => {
    await fetch(apiUrl("/api/v1/vault/history"), {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload)
    });
  },
  issuePairingCode: () =>
    requestJson<PairingChallenge>("/api/v1/companion/pair", { method: "POST" }),
  listCompanionDevices: () => requestJson<PairedDeviceSummary[]>("/api/v1/companion/devices"),
  revokeCompanionDevice: async (id: string) => {
    const res = await fetch(apiUrl(`/api/v1/companion/devices/${encodeURIComponent(id)}`), {
      method: "DELETE"
    });
    if (!res.ok) throw new Error(`Failed to revoke device (${res.status})`);
  },
  exportEncryptedBackup: async (passphrase: string): Promise<Blob> => {
    const res = await fetch(apiUrl("/api/v1/vault/backup"), {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ passphrase })
    });
    if (!res.ok) {
      const err = await res.json().catch(() => ({ error: res.statusText }));
      throw new Error(err.error ?? "Backup failed");
    }
    return res.blob();
  },
  restoreEncryptedBackup: async (file: File, passphrase: string) => {
    const buf = new Uint8Array(await file.arrayBuffer());
    const vaultHex = Array.from(buf, (b) => b.toString(16).padStart(2, "0")).join("");
    const res = await fetch(apiUrl("/api/v1/vault/restore"), {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ passphrase, vault_hex: vaultHex })
    });
    if (!res.ok) {
      const err = await res.json().catch(() => ({ error: res.statusText }));
      throw new Error(err.error ?? "Restore failed");
    }
  },
  vaultSearch: (q: string) =>
    requestJson<VaultSearchResponse>(`/api/v1/vault/search?q=${encodeURIComponent(q)}`)
};

export function formatDuration(seconds: number | null): string {
  if (seconds == null || seconds <= 0) return "";
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  if (h > 0) {
    return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${m}:${String(s).padStart(2, "0")}`;
}
