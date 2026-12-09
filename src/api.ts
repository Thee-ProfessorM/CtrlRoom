// Typed bridge to the Rust engine. Every call goes through Tauri's invoke.
import { invoke } from "@tauri-apps/api/core";

export type Kind = "effect" | "generator";
export type Source =
  | "user_override"
  | "user_prefix"
  | "bundled_rule"
  | "installed_metadata"
  | "entry_metadata"
  | "existing_folder"
  | "keyword"
  | "unknown";

export interface LibraryItem {
  /** Programs CtrlRoom only browses: where the plugin file lives. */
  location?: string | null;
  /** Pro Tools: plugin is in the Plug-Ins (Unused) folder. */
  turned_off?: boolean;
  entry_id: string;
  kind: Kind;
  display_name: string;
  plugin_key: string;
  prefix: string | null;
  manufacturer: string | null;
  manufacturer_source: Source;
  category: string | null;
  subcategory: string | null;
  category_source: Source;
  confidence: number;
  tags: string[];
  format: string | null;
  reasons: string[];
  favorite: boolean;
  notes: string;
  custom_folder: string | null;
  hidden: boolean;
  overridden: boolean;
  stem: string;
  rel_dir: string;
  files: string[];
  has_thumbnail: boolean;
  last_used: string | null;
  used_in: number;
  last_project: string | null;
  has_custom_artwork: boolean;
  first_seen: string | null;
  is_new: boolean;
  proposed_dir: string | null;
  proposed_name: string | null;
  collections: number[];
}

export interface Problem {
  path: string;
  message: string;
  blocking: boolean;
}

export interface Library {
  root: string;
  items: LibraryItem[];
  problems: Problem[];
  installed_count: number;
  loose_files: number;
  diff: { new_entries: string[]; removed_entries: string[]; first_scan: boolean };
  last_scan: string | null;
  pending_changes: number;
}

export type Mode = "category" | "manufacturer" | "hybrid" | "custom";
export interface FolderDef {
  name: string;
  number: number;
}
export interface LayoutSettings {
  mode: Mode;
  numbered: boolean;
  effect_categories: FolderDef[];
  generator_categories: FolderDef[];
  uncategorized: FolderDef;
  unknown_manufacturer: string;
  strip_prefixes: boolean;
  subcategory_folders: boolean;
  include_empty: boolean;
  custom_paths: Record<string, string>;
  icons: boolean;
  keep_folders: string[];
}

/** Same icons the engine puts in folder names (crates/ctrlroom-core/src/plan.rs icon_for). */
export const FOLDER_ICONS: Record<string, string> = {
  EQ: "🎛️", Dynamics: "🧱", Saturation: "🔥", Reverb: "🌊", Delay: "⏱️", Modulation: "🌀",
  "Pitch Correction": "🎵", "Stereo Imaging": "🔊", Mastering: "💿", "Creative FX": "✨", Restoration: "🩹",
  Metering: "📊", Utility: "🧠", "Vocal Processing": "🎤", "Channel Strips": "🎚️", Synthesizers: "🎹",
  Samplers: "🎼", "Keys and Pianos": "🎶", "Drums and Percussion": "🥁", Bass: "🔉", Guitars: "🎸",
  Orchestral: "🎻", Modular: "🔌", Romplers: "💽", "Instrument Suites": "🧰", Uncategorized: "❓",
};

export type Daw = "fl_studio" | "pro_tools" | "reason";

export const DAWS: { key: Daw; label: string }[] = [
  { key: "fl_studio", label: "FL Studio" },
  { key: "pro_tools", label: "Pro Tools" },
  { key: "reason", label: "Reason" },
];

export const dawLabel = (d: Daw | undefined) => DAWS.find((x) => x.key === d)?.label ?? "FL Studio";

export interface Status {
  daw: Daw;
  /** False when CtrlRoom only shows the plugins and never changes files (Pro Tools, Reason). */
  can_apply: boolean;
  db_path: string | null;
  db_ok: boolean;
  fl_running: string[];
  last_scan: string | null;
  pending_recovery: string[];
  data_dir: string;
  backups_dir: string;
  layout: LayoutSettings;
  version: string;
}

export interface AppSettings {
  db_path: string | null;
  backups_dir: string | null;
  view: string | null;
}

export interface Candidate {
  path: string;
  source: string;
  has_effects: boolean;
  has_generators: boolean;
  has_installed: boolean;
  looks_valid: boolean;
}

export interface TreeNode {
  name: string;
  entries: string[];
  children: TreeNode[];
}

export type ItemStatus = "unchanged" | "move" | "rename" | "hide";
export interface PlanItem {
  entry_id: string;
  kind: Kind;
  name: string;
  from_dir: string;
  to_dir: string;
  new_stem: string;
  files: { from: string; to: string }[];
  status: ItemStatus;
  category: string | null;
  note: string | null;
}

export interface Plan {
  root: string;
  items: PlanItem[];
  kept_files: string[];
  empty_folders: string[];
  warnings: string[];
  blockers: string[];
  before: TreeNode;
  after: TreeNode;
  stats: {
    total: number;
    moved: number;
    renamed: number;
    unchanged: number;
    hidden: number;
    uncategorized: number;
    conflicts: number;
    folders_before: number;
    folders_after: number;
  };
  tree_bytes: number;
}

export interface TxnReport {
  id: string;
  action: string;
  backup_id: string | null;
  files_written: number;
  entries_moved: number;
  validated: boolean;
  log: string[];
}

export interface BackupSummary {
  id: string;
  created_at: string;
  source_root: string;
  reason: string;
  file_count: number;
  total_bytes: number;
  verified: boolean;
  transaction_id: string | null;
  location: string;
}

export interface DuplicateGroup {
  key: string;
  reason: string;
  identical: boolean;
  members: { entry_id: string; name: string; folder: string; format: string | null; size: number; preset_hash: string | null }[];
}

export interface Collection {
  id: number;
  name: string;
  members: string[];
}

export interface CategoryDef {
  name: string;
  number: number;
  aliases: string[];
  subcategories: string[];
}
export interface CategoryRules {
  effect_categories: CategoryDef[];
  generator_categories: CategoryDef[];
  uncategorized: FolderDef;
}

export interface Patch {
  manufacturer?: string;
  category?: string;
  subcategory?: string;
  notes?: string;
  favorite?: boolean;
  custom_folder?: string;
  hidden?: boolean;
  tags_add?: string[];
  tags_remove?: string[];
  tags_set?: string[];
}

export const api = {
  status: () => invoke<Status>("status"),
  setDaw: (daw: Daw) => invoke<Status>("set_daw", { daw }),
  settings: () => invoke<AppSettings>("settings"),
  detect: () => invoke<Candidate[]>("detect"),
  setDbPath: (path: string) => invoke<Candidate>("set_db_path", { path }),
  setBackupsDir: (path: string) => invoke<void>("set_backups_dir", { path }),
  setView: (view: string) => invoke<void>("set_view", { view }),
  scan: () => invoke<Library>("scan"),
  library: () => invoke<Library>("library"),
  update: (ids: string[], patch: Patch) => invoke<Library>("update_entries", { ids, patch }),
  reset: (ids: string[]) => invoke<Library>("reset_entries", { ids }),
  markReviewed: (ids: string[]) => invoke<Library>("mark_reviewed", { ids }),
  plan: () => invoke<Plan>("get_plan"),
  setLayout: (layout: LayoutSettings) => invoke<Library>("set_layout", { layout }),
  apply: () => invoke<TxnReport>("apply_plan"),
  backups: () => invoke<BackupSummary[]>("backups"),
  createBackup: () => invoke<BackupSummary>("create_backup"),
  verifyBackup: (id: string) => invoke<boolean>("verify_backup", { id }),
  restoreBackup: (id: string) => invoke<TxnReport>("restore_backup", { id }),
  undo: () => invoke<TxnReport>("undo_last"),
  deleteBackup: (id: string) => invoke<void>("delete_backup", { id }),
  recover: () => invoke<string[]>("recover"),
  duplicates: () => invoke<DuplicateGroup[]>("duplicates"),
  thumbnail: (id: string) => invoke<string | null>("thumbnail", { id }),
  setArtwork: (id: string, path: string | null) => invoke<void>("set_artwork", { id, path }),
  artSearch: (id: string, query?: string) => invoke<ArtSearch>("art_search", { id, query: query ?? null }),
  artPreview: (url: string) => invoke<string>("art_preview", { url }),
  artAccept: (id: string, urls: string[]) => invoke<void>("art_accept", { id, urls }),
  missingArt: () => invoke<string[]>("missing_art"),
  lookupCategory: (id: string) => invoke<LookupResult>("lookup_category", { id }),
  lookupTargets: () => invoke<string[]>("lookup_targets"),
  scanProjects: () => invoke<{ projects: number; unreadable: number; scanned_at: string }>("scan_projects"),
  usageInfo: () => invoke<UsageInfo>("usage_info"),
  setProjectDirs: (dirs: string[]) => invoke<void>("set_project_dirs", { dirs }),
  removed: () => invoke<Removed[]>("removed"),
  categories: () => invoke<CategoryRules>("categories"),
  collections: () => invoke<Collection[]>("collections"),
  createCollection: (name: string, ids: string[]) => invoke<Collection[]>("create_collection", { name, ids }),
  renameCollection: (id: number, name: string) => invoke<Collection[]>("rename_collection", { id, name }),
  deleteCollection: (id: number) => invoke<Collection[]>("delete_collection", { id }),
  setCollectionMembers: (id: number, add: string[], remove: string[]) =>
    invoke<Collection[]>("set_collection_members", { id, add, remove }),
  profiles: () => invoke<[string, LayoutSettings][]>("profiles"),
  saveProfile: (name: string, layout: LayoutSettings) => invoke<void>("save_profile", { name, layout }),
  deleteProfile: (name: string) => invoke<void>("delete_profile", { name }),
};

export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return JSON.stringify(e);
}

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 ** 3) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 ** 3).toFixed(2)} GB`;
}

export function when(iso: string | null): string {
  if (!iso) return "never";
  const d = new Date(iso.replace(/([+-]\d{2})(\d{2})$/, "$1:$2"));
  if (isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

export const SOURCE_LABEL: Record<Source, string> = {
  user_override: "Set by you",
  user_prefix: "From your name prefix",
  bundled_rule: "CtrlRoom plugin library",
  installed_metadata: "FL Studio plugin scan",
  entry_metadata: "Entry info file",
  existing_folder: "Existing folder",
  keyword: "Name keyword (guess)",
  unknown: "Unknown",
};

export interface ArtCandidate {
  image_url: string;
  preview_url: string | null;
  page_url: string | null;
  title: string | null;
  source: string;
}

export interface ArtSearch {
  query: string;
  candidates: ArtCandidate[];
}

export interface WebHit {
  title: string;
  snippet: string;
  url: string;
}

export interface Suggestion {
  category: string;
  confidence: number;
  words: string[];
  evidence: string;
  source_url: string;
  other: string | null;
}

export interface LookupResult {
  query: string;
  hits: WebHit[];
  suggestion: Suggestion | null;
}

export interface UsageInfo {
  folders: string[];
  scanned_at: string | null;
  projects: number;
  unreadable: number;
}

export interface Removed {
  name: string;
  folder: string;
  removed_at: string;
  backup_id: string | null;
  stored_in: string;
}

/** Date only, like "Mar 4, 2025". */
export function day(iso: string | null): string {
  if (!iso) return "Never";
  const d = new Date(iso);
  return isNaN(d.getTime()) ? iso : d.toLocaleDateString(undefined, { dateStyle: "medium" });
}
