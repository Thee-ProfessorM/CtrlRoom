import { useEffect, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Star, CircleAlert, Sparkle, ChevronUp, ChevronDown } from "lucide-react";
import type { LibraryItem } from "../api";
import type { SortKey } from "../search";
import { Thumb, CategoryIcon, Pill, confidenceTone } from "./ui";

interface Props {
  items: LibraryItem[];
  view: "grid" | "list";
  selected: Set<string>;
  onSelect: (id: string, e: { ctrl: boolean; shift: boolean }) => void;
  onFavorite: (item: LibraryItem) => void;
  artVersion: Record<string, number>;
  sort: SortKey;
  desc: boolean;
  onSort: (k: SortKey) => void;
}

function Head({ k, label, sort, desc, onSort }: { k: SortKey; label: string; sort: SortKey; desc: boolean; onSort: (k: SortKey) => void }) {
  const on = sort === k;
  return (
    <button
      className={`flex items-center gap-1 text-left h-full ${on ? "text-fg" : "hover:text-fg"}`}
      onClick={() => onSort(k)}
      title={`Sort by ${label.toLowerCase()}. Click again to flip.`}
    >
      {label}
      {on && (desc ? <ChevronDown size={12} /> : <ChevronUp size={12} />)}
    </button>
  );
}

const CARD_W = 176;
const CARD_H = 222;
const GAP = 14;

export const DRAG_TYPE = "application/x-ctrlroom-entries";

function useWidth(ref: React.RefObject<HTMLDivElement | null>) {
  const [w, setW] = useState(800);
  useEffect(() => {
    if (!ref.current) return;
    const ro = new ResizeObserver(([e]) => setW(e.contentRect.width));
    ro.observe(ref.current);
    return () => ro.disconnect();
  }, [ref]);
  return w;
}

function dragStart(e: React.DragEvent, item: LibraryItem, selected: Set<string>) {
  const ids = selected.has(item.entry_id) ? Array.from(selected) : [item.entry_id];
  e.dataTransfer.setData(DRAG_TYPE, JSON.stringify(ids));
  e.dataTransfer.setData("text/plain", ids.length > 1 ? `${ids.length} plugins` : item.display_name);
  e.dataTransfer.effectAllowed = "move";
}

function Status({ item }: { item: LibraryItem }) {
  if (item.hidden) return <Pill tone="bad">Removing</Pill>;
  if (!item.category) return <Pill tone="bad"><CircleAlert size={11} />Uncategorized</Pill>;
  const tone = confidenceTone(item.confidence, item.overridden);
  const label = item.overridden ? "Edited" : item.confidence >= 0.85 ? "Sure" : item.confidence >= 0.5 ? "Likely" : "Guess";
  return <Pill tone={tone}>{label}</Pill>;
}

export function Gallery({ items, view, selected, onSelect, onFavorite, artVersion, sort, desc, onSort }: Props) {
  const h = { sort, desc, onSort };
  const parent = useRef<HTMLDivElement>(null);
  const width = useWidth(parent);
  const cols = view === "grid" ? Math.max(1, Math.floor((width - 32 + GAP) / (CARD_W + GAP))) : 1;
  const rows = Math.ceil(items.length / cols);
  const v = useVirtualizer({
    count: rows,
    getScrollElement: () => parent.current,
    estimateSize: () => (view === "grid" ? CARD_H + GAP : 44),
    overscan: 6,
  });
  useEffect(() => v.measure(), [view, cols, v]);

  if (items.length === 0) {
    return (
      <div ref={parent} className="flex-1 flex items-center justify-center text-mute">
        No plugins match. Try another search or section.
      </div>
    );
  }

  return (
    <div ref={parent} className="flex-1 overflow-auto px-4 pt-4" tabIndex={-1}>
      {view === "list" && (
        <div className="grid grid-cols-[36px_minmax(180px,2fr)_minmax(120px,1.2fr)_minmax(120px,1.2fr)_70px_112px_32px] gap-3 px-3 h-8 items-center text-[11px] text-mute border-b border-line sticky top-0 bg-bg z-10">
          <span />
          <Head k="name" label="Name" {...h} />
          <Head k="manufacturer" label="Manufacturer" {...h} />
          <Head k="category" label="Category" {...h} />
          <Head k="format" label="Format" {...h} />
          <Head k="status" label="Status" {...h} />
          <Head k="favorites" label="★" {...h} />
        </div>
      )}
      <div style={{ height: v.getTotalSize(), position: "relative" }}>
        {v.getVirtualItems().map((row) => {
          const slice = items.slice(row.index * cols, row.index * cols + cols);
          return (
            <div
              key={row.key}
              style={{ position: "absolute", top: 0, left: 0, right: 0, transform: `translateY(${row.start}px)` }}
              className={view === "grid" ? "flex" : ""}
            >
              {slice.map((item) =>
                view === "grid" ? (
                  <Card key={item.entry_id} item={item} {...{ selected, onSelect, onFavorite, artVersion }} />
                ) : (
                  <Row key={item.entry_id} item={item} {...{ selected, onSelect, onFavorite, artVersion }} />
                ),
              )}
            </div>
          );
        })}
      </div>
      <div className="h-6" />
    </div>
  );
}

type ItemProps = Omit<Props, "items" | "view" | "sort" | "desc" | "onSort"> & { item: LibraryItem };

function Card({ item, selected, onSelect, onFavorite, artVersion }: ItemProps) {
  const sel = selected.has(item.entry_id);
  return (
    <div
      draggable
      onDragStart={(e) => dragStart(e, item, selected)}
      onMouseDown={(e) => onSelect(item.entry_id, { ctrl: e.ctrlKey || e.metaKey, shift: e.shiftKey })}
      className={`group flex-none rounded-lg overflow-hidden border bg-card ${sel ? "border-accent ring-1 ring-accent" : "border-line hover:border-[#4a505a]"}`}
      style={{ width: CARD_W, height: CARD_H, marginRight: GAP }}
    >
      <div className="relative h-[118px] bg-bg border-b border-line">
        <Thumb id={item.entry_id} name={item.display_name} category={item.category} hasArt={item.has_thumbnail || item.has_custom_artwork} version={artVersion[item.entry_id] ?? 0} />
        <button
          className={`absolute top-1.5 right-1.5 p-1 rounded-md bg-black/40 ${item.favorite ? "text-accent" : "text-fg/60 opacity-0 group-hover:opacity-100"}`}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => onFavorite(item)}
          aria-label={item.favorite ? "Remove from favorites" : "Add to favorites"}
        >
          <Star size={14} fill={item.favorite ? "currentColor" : "none"} />
        </button>
        {item.is_new && (
          <span className="absolute top-1.5 left-1.5"><Pill tone="accent"><Sparkle size={10} />New</Pill></span>
        )}
      </div>
      <div className="p-2.5 flex flex-col gap-1">
        <div className="font-semibold truncate" title={item.stem}>{item.display_name}</div>
        <div className="text-mute text-xs truncate">{item.manufacturer ?? "Unknown maker"}</div>
        <div className="flex items-center gap-1.5 text-xs text-mute truncate">
          <CategoryIcon category={item.category} size={12} />
          <span className="truncate min-w-0">{item.category ?? "Uncategorized"}{item.subcategory ? ` · ${item.subcategory}` : ""}</span>
        </div>
        <div className="flex items-center gap-1.5 mt-0.5">
          <Status item={item} />
          {item.format && <Pill>{item.format}</Pill>}
        </div>
      </div>
    </div>
  );
}

function Row({ item, selected, onSelect, onFavorite, artVersion }: ItemProps) {
  const sel = selected.has(item.entry_id);
  return (
    <div
      draggable
      onDragStart={(e) => dragStart(e, item, selected)}
      onMouseDown={(e) => onSelect(item.entry_id, { ctrl: e.ctrlKey || e.metaKey, shift: e.shiftKey })}
      className={`grid grid-cols-[36px_minmax(180px,2fr)_minmax(120px,1.2fr)_minmax(120px,1.2fr)_70px_112px_32px] gap-3 px-3 h-[44px] items-center border-b border-line/60 ${sel ? "bg-accent/15" : "hover:bg-card"}`}
    >
      <div className="w-8 h-8 rounded overflow-hidden bg-bg">
        <Thumb id={item.entry_id} name={item.display_name} category={item.category} hasArt={item.has_thumbnail || item.has_custom_artwork} version={artVersion[item.entry_id] ?? 0} tiny />
      </div>
      <div className="truncate">
        <span className="font-medium">{item.display_name}</span>
        {item.is_new && <span className="ml-2"><Pill tone="accent">New</Pill></span>}
      </div>
      <div className="truncate text-mute">{item.manufacturer ?? "Unknown"}</div>
      <div className="text-mute flex items-center gap-1.5 min-w-0">
        <CategoryIcon category={item.category} size={12} />
        <span className="truncate">
          {item.category ?? "Uncategorized"}
          {item.subcategory ? ` · ${item.subcategory}` : ""}
        </span>
      </div>
      <div className="text-mute text-xs">{item.format ?? ""}</div>
      <div><Status item={item} /></div>
      <button
        className={item.favorite ? "text-accent" : "text-dim hover:text-fg"}
        onMouseDown={(e) => e.stopPropagation()}
        onClick={() => onFavorite(item)}
        aria-label="Favorite"
      >
        <Star size={14} fill={item.favorite ? "currentColor" : "none"} />
      </button>
    </div>
  );
}
