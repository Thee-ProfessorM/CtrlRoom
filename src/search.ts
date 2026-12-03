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

export type SortKey = "name" | "manufacturer" | "category" | "added" | "favorites";

export function sortItems(items: LibraryItem[], key: SortKey): LibraryItem[] {
  const s = [...items];
  const name = (a: LibraryItem, b: LibraryItem) => a.display_name.localeCompare(b.display_name, undefined, { sensitivity: "base", numeric: true });
  switch (key) {
    case "manufacturer":
      return s.sort((a, b) => (a.manufacturer ?? "~").localeCompare(b.manufacturer ?? "~") || name(a, b));
    case "category":
      return s.sort((a, b) => (a.category ?? "~").localeCompare(b.category ?? "~") || name(a, b));
    case "added":
      return s.sort((a, b) => (b.first_seen ?? "").localeCompare(a.first_seen ?? "") || name(a, b));
    case "favorites":
      return s.sort((a, b) => Number(b.favorite) - Number(a.favorite) || name(a, b));
    default:
      return s.sort(name);
  }
}
