export interface StoryboardCue {
  startSec: number;
  endSec: number;
  url: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

function parseTimestamp(raw: string): number {
  const parts = raw.trim().split(":");
  if (parts.length === 3) {
    return Number(parts[0]) * 3600 + Number(parts[1]) * 60 + Number(parts[2]);
  }
  if (parts.length === 2) {
    return Number(parts[0]) * 60 + Number(parts[1]);
  }
  return Number(raw) || 0;
}

/**
 * Parses a WebVTT storyboard file with `#xywh=x,y,w,h` sprite-sheet fragments.
 */
export function parseStoryboardVtt(vttText: string, baseUrl?: string): StoryboardCue[] {
  const cues: StoryboardCue[] = [];
  const blocks = vttText.replace(/\r\n/g, "\n").split(/\n{2,}/);

  for (const block of blocks) {
    const lines = block
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean);
    const timeIdx = lines.findIndex((l) => l.includes("-->"));
    if (timeIdx === -1 || timeIdx + 1 >= lines.length) continue;

    const [startRaw, endRaw] = lines[timeIdx].split("-->");
    const startSec = parseTimestamp(startRaw);
    const endSec = parseTimestamp(endRaw.split(/\s+/)[0]);
    const payload = lines[timeIdx + 1];

    const [rawImg, fragment] = payload.split("#xywh=");
    let url = rawImg.trim();
    if (baseUrl && !/^https?:\/\//i.test(url)) {
      try {
        url = new URL(url, baseUrl).toString();
      } catch {
        // Keep relative path if base URL is invalid.
      }
    }

    let x = 0;
    let y = 0;
    let w = 160;
    let h = 90;
    if (fragment) {
      const nums = fragment.split(",").map((n) => Number(n.trim()));
      if (nums.length === 4 && nums.every(Number.isFinite)) {
        [x, y, w, h] = nums;
      }
    }

    cues.push({ startSec, endSec, url, x, y, w, h });
  }

  return cues;
}

export function cueAtTime(cues: StoryboardCue[], sec: number): StoryboardCue | null {
  for (const cue of cues) {
    if (sec >= cue.startSec && sec <= cue.endSec) {
      return cue;
    }
  }
  return null;
}
