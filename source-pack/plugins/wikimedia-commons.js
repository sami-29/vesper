const BASE = "https://commons.wikimedia.org";

function cleanTitle(rawTitle) {
  return String(rawTitle || "Untitled")
    .replace(/^File:/i, "")
    .replace(/\.[a-z0-9]+$/i, "")
    .replace(/_/g, " ");
}

function mapPage(page) {
  const info = Array.isArray(page.imageinfo) && page.imageinfo[0] ? page.imageinfo[0] : null;
  if (!info) return null;
  if (info.mime && !String(info.mime).startsWith("image/")) return null;
  const thumb = info.thumburl || info.url || null;
  return {
    id: String(page.pageid),
    title: cleanTitle(page.title),
    durationSec: null,
    thumbnailUrl: thumb,
    creators: ["Wikimedia Commons"],
    tags: ["tag:wikimedia", "tag:featured"],
    metadata: {
      width: info.width || 0,
      height: info.height || 0,
      sourceUrl: info.descriptionurl || null
    }
  };
}

function extractPages(body) {
  const data = JSON.parse(body);
  const pagesObj = data.query && data.query.pages ? data.query.pages : {};
  const items = Object.keys(pagesObj)
    .map((k) => mapPage(pagesObj[k]))
    .filter(Boolean);
  const nextCursor =
    data.continue && data.continue.gcmcontinue
      ? data.continue.gcmcontinue
      : data.continue && data.continue.gsroffset !== undefined
        ? String(data.continue.gsroffset)
        : null;
  return { items, nextCursor };
}

globalThis.plugin = {
  browse(req) {
    let url =
      `${BASE}/w/api.php?action=query&generator=categorymembers` +
      `&gcmtitle=Category:Featured_pictures_on_Wikimedia_Commons` +
      `&gcmtype=file&gcmlimit=20&prop=imageinfo&iiprop=url|size|mime&iiurlwidth=640&format=json`;
    if (req.cursor) {
      url += `&gcmcontinue=${encodeURIComponent(req.cursor)}`;
    }
    const raw = JSON.parse(vesper.fetch(url));
    return extractPages(raw.body);
  },

  search(req) {
    const q = encodeURIComponent(`filetype:bitmap ${req.query || "landscape"}`);
    const offset = req.cursor ? Number(req.cursor) : 0;
    const url =
      `${BASE}/w/api.php?action=query&generator=search&gsrnamespace=6` +
      `&gsrsearch=${q}&gsrlimit=20&gsroffset=${offset}` +
      `&prop=imageinfo&iiprop=url|size|mime&iiurlwidth=640&format=json`;
    const raw = JSON.parse(vesper.fetch(url));
    return extractPages(raw.body);
  },

  resolveStream(req) {
    const url =
      `${BASE}/w/api.php?action=query&pageids=${encodeURIComponent(req.itemId)}` +
      `&prop=imageinfo&iiprop=url|size|mime&iiurlwidth=1600&format=json`;
    const raw = JSON.parse(vesper.fetch(url));
    const data = JSON.parse(raw.body);
    const pages = data.query && data.query.pages ? data.query.pages : {};
    const page = pages[String(req.itemId)];
    const info = page && Array.isArray(page.imageinfo) ? page.imageinfo[0] : null;
    const streams = [];
    if (info && info.thumburl) {
      streams.push({
        url: info.thumburl,
        kind: "direct",
        quality: "preview",
        carryRequired: false
      });
    }
    if (info && info.url) {
      streams.push({
        url: info.url,
        kind: "direct",
        quality: "original",
        carryRequired: false
      });
    }
    return { streams, storyboardVtt: null };
  }
};
