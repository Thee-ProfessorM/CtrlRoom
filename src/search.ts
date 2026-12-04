import type { LibraryItem } from "./api";

// Words people type that mean the same thing as category or subcategory names.
const SYNONYMS: Record<string, string[]> = {
  compressor: ["dynamics", "compressor", "comp"],
  compressors: ["dynamics", "compressor", "comp"],
  comp: ["dynamics", "compressor", "comp"],
  limiter: ["limiter", "mastering", "limit"],
  verb: ["reverb", "verb"],
  reverb: ["reverb", "verb"],
  delay: ["delay", "echo"],
  echo: ["delay", "echo"],
  eq: ["eq", "equalizer"],
  equalizer: ["eq", "equalizer"],
  synth: ["synthesizers", "synth"],
  synthesizer: ["synthesizers", "synth"],
  synthesizers: ["synthesizers", "synth"],
  sampler: ["samplers", "sampler"],
  piano: ["keys and pianos", "piano"],
  keys: ["keys and pianos", "keys"],
  drums: ["drums and percussion", "drum"],
  drum: ["drums and percussion", "drum"],
  vocal: ["vocal", "vox", "voice"],
  vox: ["vocal", "vox"],
  saturation: ["saturation", "saturator", "drive"],
  distortion: ["distortion", "saturation"],
  tape: ["tape"],
  tube: ["tube"],
  analog: ["analog", "analogue"],
  master: ["mastering", "master"],
  mastering: ["mastering", "master"],
  fx: ["fx", "creative fx", "effect"],
  stereo: ["stereo imaging", "stereo", "width"],
  width: ["stereo imaging", "width"],
  meter: ["metering", "meter"],
  tuning: ["pitch correction", "tune"],
  autotune: ["pitch correction", "tune"],
  strip: ["channel strips", "strip"],
  lofi: ["lo-fi", "lofi"],
};

/** Every word must match somewhere. "fet compressor" finds FET dynamics plugins. */
export function matches(item: LibraryItem, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  const hay = [
    item.display_name,
    item.stem,
    item.manufacturer ?? "",
    item.category ?? "uncategorized",
    item.subcategory ?? "",
    item.tags.join(" "),
    item.notes,
    item.format ?? "",
    item.kind === "generator" ? "instrument generator" : "effect",
    item.favorite ? "favorite" : "",
  ]
    .join(" | ")
    .toLowerCase();
  const compact = hay.replace(/[^a-z0-9|]/g, "");
  return q.split(/\s+/).every((word) => {
    const options = SYNONYMS[word] ?? [word];
    return options.some((o) => hay.includes(o) || compact.includes(o.replace(/[^a-z0-9]/g, "")));
  });
}

export type SortKey = "name" | "manufacturer" | "category" | "format" | "status" | "lastused" | "added" | "favorites";

/** True when applying would move or rename this entry. */
export function isPending(i: LibraryItem): boolean {
  return i.proposed_dir !== null && (i.proposed_dir !== i.rel_dir || (i.proposed_name !== null && i.proposed_name !== i.stem));
}

function statusRank(i: LibraryItem): number {
  if (!i.category) return 0;
  if (i.overridden) return 4;
  return i.confidence >= 0.85 ? 3 : i.confidence >= 0.5 ? 2 : 1;
}

export function sortItems(items: LibraryItem[], key: SortKey, desc = false): LibraryItem[] {
  const out = sortAsc(items, key);
  return desc ? out.reverse() : out;
}

function sortAsc(items: LibraryItem[], key: SortKey): LibraryItem[] {
  const s = [...items];
  const name = (a: LibraryItem, b: LibraryItem) => a.display_name.localeCompare(b.display_name, undefined, { sensitivity: "base", numeric: true });
  switch (key) {
    case "manufacturer":
      return s.sort((a, b) => (a.manufacturer ?? "~").localeCompare(b.manufacturer ?? "~") || name(a, b));
    case "category":
      return s.sort((a, b) => (a.category ?? "~").localeCompare(b.category ?? "~") || name(a, b));
    case "format":
      return s.sort((a, b) => (a.format ?? "~").localeCompare(b.format ?? "~") || name(a, b));
    case "status":
      return s.sort((a, b) => statusRank(a) - statusRank(b) || name(a, b));
    case "lastused":
      return s.sort((a, b) => (b.last_used ?? "").localeCompare(a.last_used ?? "") || name(a, b));
    case "added":
      return s.sort((a, b) => (b.first_seen ?? "").localeCompare(a.first_seen ?? "") || name(a, b));
    case "favorites":
      return s.sort((a, b) => Number(b.favorite) - Number(a.favorite) || name(a, b));
    default:
      return s.sort(name);
  }
}
