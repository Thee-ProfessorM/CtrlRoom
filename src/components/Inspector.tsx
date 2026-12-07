import { useEffect, useMemo, useState } from "react";
import { Star, RotateCcw, ImagePlus, Globe, ImageOff, FolderOpen, ArrowRight, X, Plus } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import type { CategoryRules, Collection, LibraryItem, Mode, Patch } from "../api";
import { SOURCE_LABEL } from "../api";
import { Thumb, Pill, confidenceTone, CategoryIcon } from "./ui";

interface Props {
  items: LibraryItem[];
  all: LibraryItem[];
  rules: CategoryRules | null;
  extraCategories: { effect: string[]; generator: string[] };
  mode: Mode;
  collections: Collection[];
  onPatch: (ids: string[], patch: Patch) => void;
  onReset: (ids: string[]) => void;
  onArtwork: (id: string, path: string | null) => void;
  onFindArt: (ids: string[]) => void;
  onCollection: (id: number, add: string[], remove: string[]) => void;
  artVersion: Record<string, number>;
}

function useDraft(value: string) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  return [v, setV] as const;
}

export function Inspector({ items, all, rules, extraCategories, mode, collections, onPatch, onReset, onArtwork, onFindArt, onCollection, artVersion }: Props) {
  const ids = useMemo(() => items.map((i) => i.entry_id), [items]);
  const first = items[0];
  const kinds = new Set(items.map((i) => i.kind));
  const kind = kinds.size === 1 ? first?.kind : null;
  const same = <T,>(f: (i: LibraryItem) => T): T | undefined => (first && items.every((i) => f(i) === f(first)) ? f(first) : undefined);

  const manufacturers = useMemo(() => [...new Set(all.map((i) => i.manufacturer).filter(Boolean) as string[])].sort(), [all]);
  const catDefs = kind ? (kind === "effect" ? rules?.effect_categories : rules?.generator_categories) ?? [] : [];
  const categories = kind ? [...new Set([...catDefs.map((c) => c.name), ...extraCategories[kind]])] : [];
  const category = same((i) => i.category);
  const subs = catDefs.find((c) => c.name === category)?.subcategories ?? [];

  const [maker, setMaker] = useDraft(same((i) => i.manufacturer) ?? "");
  const [sub, setSub] = useDraft(same((i) => i.subcategory) ?? "");
  const [notes, setNotes] = useDraft(items.length === 1 ? first.notes : "");
  const [folder, setFolder] = useDraft(items.length === 1 ? first.custom_folder ?? "" : "");
  const [newCat, setNewCat] = useState<string | null>(null);
  const [tag, setTag] = useState("");

  if (items.length === 0) {
    return (
      <aside className="w-[320px] flex-none bg-side border-l border-line p-8 flex flex-col items-center justify-center gap-2 text-center">
        <span className="text-fg">Nothing selected</span>
        <span className="text-mute leading-5">Click a plugin to see and edit its details. Hold Ctrl or Shift to pick several.</span>
      </aside>
    );
  }

  const multi = items.length > 1;
  const fav = items.every((i) => i.favorite);
  const tags = multi ? [...new Set(items.flatMap((i) => i.tags))] : first.tags;

  return (
    <aside className="w-[320px] flex-none bg-side border-l border-line overflow-y-auto">
      {!multi ? (
        <div className="aspect-[16/10] bg-bg border-b border-line">
          <Thumb id={first.entry_id} name={first.display_name} category={first.category} hasArt={first.has_thumbnail || first.has_custom_artwork} version={artVersion[first.entry_id] ?? 0} big />
        </div>
      ) : (
        <div className="h-28 bg-bg border-b border-line flex items-center justify-center gap-2 text-mute">
          <span className="font-mono text-2xl tabular-nums text-fg">{items.length}</span> plugins selected
        </div>
      )}
      <div className="p-5 flex flex-col gap-5">
        <div className="flex items-start gap-3">
          <div className="flex-1 min-w-0">
            <h2 className="text-[17px] font-medium leading-6 break-words">{multi ? "Edit several plugins" : first.display_name}</h2>
            {!multi && (
              <div className="text-xs text-dim mt-1 leading-4 break-words">
                {first.kind === "generator" ? "Instrument" : "Effect"} · FL name: {first.stem}
              </div>
            )}
          </div>
          <button
            className={`btn !w-9 !h-9 !px-0 justify-center ${fav ? "!text-accent" : ""}`}
            onClick={() => onPatch(ids, { favorite: !fav })}
            title={fav ? "Remove from favorites" : "Add to favorites"}
            aria-label={fav ? "Remove from favorites" : "Add to favorites"}
            aria-pressed={fav}
          >
            <Star size={16} strokeWidth={1.5} fill={fav ? "currentColor" : "none"} />
          </button>
        </div>

        {!multi && (
          <div className="flex flex-wrap gap-1.5 -mt-2">
            <Pill tone={confidenceTone(first.confidence, first.overridden)}>
              {first.category ? `${Math.round(first.confidence * 100)}% sure` : "Not identified"}
            </Pill>
            {first.format && <Pill>{first.format}</Pill>}
            {first.prefix && <Pill>Prefix {first.prefix}</Pill>}
            {first.is_new && <Pill tone="accent">New</Pill>}
          </div>
        )}

        <div>
          <label className="label">Manufacturer</label>
          <input
            className="field"
            list="makers"
            value={maker}
            placeholder={same((i) => i.manufacturer) === undefined ? "Several" : "Unknown"}
            onChange={(e) => setMaker(e.target.value)}
            onBlur={() => maker !== (same((i) => i.manufacturer) ?? "") && onPatch(ids, { manufacturer: maker })}
            onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
          />
          <datalist id="makers">{manufacturers.map((m) => <option key={m} value={m} />)}</datalist>
          {!multi && <div className="text-xs text-dim mt-1.5">Source: {SOURCE_LABEL[first.manufacturer_source]}</div>}
        </div>

        <div>
          <label className="label">Category</label>
          {kind ? (
            newCat === null ? (
              <select
                className="field"
                value={category === undefined ? "__several" : category ?? ""}
                onChange={(e) => {
                  if (e.target.value === "__new") setNewCat("");
                  else onPatch(ids, { category: e.target.value });
                }}
              >
                {category === undefined && <option value="__several">Several</option>}
                <option value="">Uncategorized</option>
                {categories.map((c) => <option key={c} value={c}>{c}</option>)}
                <option value="__new">New category…</option>
              </select>
            ) : (
              <div className="flex gap-1.5">
                <input
                  autoFocus
                  className="field"
                  placeholder="For example: 808 Processing"
                  value={newCat}
                  onChange={(e) => setNewCat(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && newCat.trim()) {
                      onPatch(ids, { category: newCat.trim() });
                      setNewCat(null);
                    }
                    if (e.key === "Escape") setNewCat(null);
                  }}
                />
                <button className="btn" onClick={() => { if (newCat.trim()) onPatch(ids, { category: newCat.trim() }); setNewCat(null); }}>Add</button>
              </div>
            )
          ) : (
            <div className="text-xs text-mute">Select only effects or only instruments to change the category.</div>
          )}
          {!multi && <div className="text-xs text-dim mt-1.5">Source: {SOURCE_LABEL[first.category_source]}</div>}
        </div>

        <div>
          <label className="label">Subcategory</label>
          <input
            className="field"
            list="subs"
            value={sub}
            placeholder="Optional, for example FET"
            onChange={(e) => setSub(e.target.value)}
            onBlur={() => sub !== (same((i) => i.subcategory) ?? "") && onPatch(ids, { subcategory: sub })}
            onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
          />
          <datalist id="subs">{subs.map((s) => <option key={s} value={s} />)}</datalist>
        </div>

        <div>
          <label className="label">Tags</label>
          <div className="flex flex-wrap gap-1.5 mb-2">
            {tags.length === 0 && <span className="text-xs text-dim">No tags yet</span>}
            {tags.map((t) => (
              <span key={t} className="inline-flex items-center gap-1 h-6 pl-2 pr-1 rounded-md bg-card-hi text-xs">
                {t}
                <button className="text-dim hover:text-bad" onClick={() => onPatch(ids, { tags_remove: [t] })} aria-label={`Remove ${t}`}>
                  <X size={12} strokeWidth={1.5} />
                </button>
              </span>
            ))}
          </div>
          <div className="flex gap-1.5">
            <input
              className="field"
              value={tag}
              placeholder="Add tags, separated by commas"
              onChange={(e) => setTag(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && tag.trim()) {
                  onPatch(ids, { tags_add: tag.split(",").map((s) => s.trim()).filter(Boolean) });
                  setTag("");
                }
              }}
            />
            <button className="btn !w-8 !px-0 justify-center" disabled={!tag.trim()} onClick={() => { onPatch(ids, { tags_add: tag.split(",").map((s) => s.trim()).filter(Boolean) }); setTag(""); }} aria-label="Add tag">
              <Plus size={16} strokeWidth={1.5} />
            </button>
          </div>
        </div>

        {collections.length > 0 && (
          <div>
            <label className="label">Collections</label>
            <div className="flex flex-wrap gap-1.5">
              {collections.map((c) => {
                const inIt = items.every((i) => c.members.includes(i.entry_id));
                return (
                  <button
                    key={c.id}
                    className={`h-7 px-2.5 rounded-md border text-xs ${inIt ? "border-accent/50 text-accent bg-accent/10" : "border-line text-mute hover:text-fg hover:border-line-hi"}`}
                    aria-pressed={inIt}
                    onClick={() => onCollection(c.id, inIt ? [] : ids, inIt ? ids : [])}
                  >
                    {c.name}
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {mode === "custom" && !multi && (
          <div>
            <label className="label">Custom folder (Custom mode)</label>
            <input
              className="field"
              value={folder}
              placeholder="For example: Mixing/Drum Bus"
              onChange={(e) => setFolder(e.target.value)}
              onBlur={() => folder !== (first.custom_folder ?? "") && onPatch(ids, { custom_folder: folder })}
              onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
            />
          </div>
        )}

        {!multi && (
          <>
            <div>
              <label className="label">Notes</label>
              <textarea className="field min-h-16 resize-y" value={notes} placeholder="Anything you want to remember" onChange={(e) => setNotes(e.target.value)} onBlur={() => notes !== first.notes && onPatch(ids, { notes })} />
            </div>

            <div className="rounded-xl border border-line bg-bg/50 p-4 flex flex-col gap-2 text-xs leading-5">
              <div className="text-mute">Location in FL Studio</div>
              <div className="flex items-start gap-2 font-mono">
                <FolderOpen size={14} strokeWidth={1.5} className="mt-0.5 flex-none text-dim" />
                <span className="break-all">{first.rel_dir}</span>
              </div>
              {first.proposed_dir && first.proposed_dir !== first.rel_dir && (
                <div className="flex items-start gap-2 font-mono text-accent">
                  <ArrowRight size={14} strokeWidth={1.5} className="mt-0.5 flex-none" />
                  <span className="break-all">
                    {first.proposed_dir}
                    {first.proposed_name && first.proposed_name !== first.stem ? ` (as "${first.proposed_name}")` : ""}
                  </span>
                </div>
              )}
              {first.proposed_dir === first.rel_dir && <div className="text-ok">Already in the right folder</div>}
              <div className="text-dim">{first.files.length} file{first.files.length === 1 ? "" : "s"}: {first.files.map((f) => f.split("/").pop()).join(", ")}</div>
            </div>

            {first.reasons.length > 0 && (
              <div className="text-xs text-mute leading-5">
                <div className="label">Why CtrlRoom thinks this</div>
                <ul className="list-disc pl-4 space-y-1 marker:text-dim">{first.reasons.map((r) => <li key={r}>{r}</li>)}</ul>
              </div>
            )}

            <div className="flex flex-wrap gap-2 pt-1">
              <button
                className="btn"
                onClick={async () => {
                  const p = await open({ multiple: false, filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "bmp", "gif", "webp"] }] });
                  if (typeof p === "string") onArtwork(first.entry_id, p);
                }}
              >
                <ImagePlus size={16} strokeWidth={1.5} /> Use my own image
              </button>
              <button className="btn" onClick={() => onFindArt([first.entry_id])}>
                <Globe size={16} strokeWidth={1.5} /> Find a picture online
              </button>
              {first.has_custom_artwork && (
                <button className="btn" onClick={() => onArtwork(first.entry_id, null)}>
                  <ImageOff size={16} strokeWidth={1.5} /> Remove my image
                </button>
              )}
            </div>
          </>
        )}

        <button className="btn btn-ghost self-start -ml-3" disabled={!items.some((i) => i.overridden)} onClick={() => onReset(ids)}>
          <RotateCcw size={16} strokeWidth={1.5} /> Restore automatic classification
        </button>
        {!multi && first.category && (
          <div className="flex items-center gap-2 text-xs text-dim -mt-2">
            <CategoryIcon category={first.category} size={14} /> Folder name follows your Settings (numbering and mode).
          </div>
        )}
      </div>
    </aside>
  );
}
