const BASE = "https://archive.org";

function toArray(val) {
  if (!val) return [];
  return Array.isArray(val) ? val : [val];
}

function mapDoc(doc) {
  const id = doc.identifier;
  const creators = toArray(doc.creator)
    .map((c) => String(c || "").trim())
    .filter(Boolean)
    .slice(0, 5);
  const tags = toArray(doc.subject)
    .map((t) => String(t || "").trim().toLowerCase())
    .filter(Boolean)
    .slice(0, 8)
    .map((t) => "tag:" + t);
  return {
    id,
    title: doc.title || id,
    durationSec: null,
    thumbnailUrl: `${BASE}/services/img/${encodeURIComponent(id)}`,
    creators,
    tags,
    metadata: {
      downloads: typeof doc.downloads === "number" ? doc.downloads : 0
    }
  };
}

function queryArchive(luceneQuery, page) {
  const q = encodeURIComponent(luceneQuery);
  const url =
    `${BASE}/advancedsearch.php?q=${q}` +
    `&fl[]=identifier&fl[]=title&fl[]=creator&fl[]=subject&fl[]=downloads` +
    `&sort[]=downloads+desc&rows=20&page=${page}&output=json`;
  const raw = JSON.parse(vesper.fetch(url));
  const data = JSON.parse(raw.body);
  const docs = (data.response && Array.isArray(data.response.docs)) ? data.response.docs : [];
  return {
    items: docs.map(mapDoc),
    nextCursor: docs.length === 20 ? String(page + 1) : null
  };
}

globalThis.plugin = {
  browse(req) {
    const page = req.cursor ? Number(req.cursor) : 1;
    return queryArchive('mediatype:movies AND subject:("public domain")', page);
  },

  search(req) {
    const page = req.cursor ? Number(req.cursor) : 1;
    const term = String(req.query || "").trim();
    const lucene = term
      ? `mediatype:movies AND (${term})`
      : 'mediatype:movies AND subject:("public domain")';
    return queryArchive(lucene, page);
  },

  resolveStream(req) {
    const id = encodeURIComponent(req.itemId);
    const raw = JSON.parse(vesper.fetch(`${BASE}/metadata/${id}`));
    const meta = JSON.parse(raw.body);
    const files = Array.isArray(meta.files) ? meta.files : [];
    const server = meta.server;
    const dir = meta.dir;

    const streams = files
      .filter((f) => typeof f.name === "string" && /\.mp4$/i.test(f.name))
      .map((f) => {
        const height = f.height ? `${f.height}p` : (f.format || "mp4");
        const streamUrl = (server && dir)
          ? `https://${server}${dir}/${encodeURIComponent(f.name)}`
          : `${BASE}/download/${id}/${encodeURIComponent(f.name)}`;
        return {
          url: streamUrl,
          kind: "direct",
          quality: height,
          carryRequired: false,
          _height: Number(f.height) || 0
        };
      })
      .sort((a, b) => b._height - a._height)
      .slice(0, 6)
      .map(({ _height, ...rest }) => rest);

    return { streams, storyboardVtt: null };
  }
};
