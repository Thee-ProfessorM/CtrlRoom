import { useEffect, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Star, CircleAlert, ChevronUp, ChevronDown } from "lucide-react";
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

const CARD_MIN = 184;
const CARD_H = 216;
const GAP = 16;
const PAD = 24;
const COLS = "grid-cols-[32px_minmax(180px,2fr)_minmax(120px,1.2fr)_minmax(140px,1.4fr)_64px_104px_32px]";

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

/** A tag only when something needs a look. Confident matches stay quiet. */
function Status({ item, quiet = true }: { item: LibraryItem; quiet?: boolean }) {
  if (item.hidden) return <Pill tone="bad">Removing</Pill>;
  if (!item.category) return <Pill tone="bad"><CircleAlert size={12} strokeWidth={1.5} />Uncategorized</Pill>;
  const tone = confidenceTone(item.confidence, item.overridden);
  const label = item.overridden ? "Edited" : item.confidence >= 0.85 ? "Sure" : item.confidence >= 0.5 ? "Likely" : "Guess";
  if (quiet && label === "Sure") return null;
  if (!quiet && label === "Sure") return <span className="text-xs text-dim">Sure</span>;
  return <Pill tone={tone}>{label}</Pill>;
}

export function Gallery({ items, view, selected, onSelect, onFavorite, artVersion, sort, desc, onSort }: Props) {
  const h = { sort, desc, onSort };
  const parent = useRef<HTMLDivElement>(null);
  const width = useWidth(parent);
  const inner = width; // content box, padding already excluded
  const cols = view === "grid" ? Math.max(1, Math.floor((inner + GAP) / (CARD_MIN + GAP))) : 1;
  const cardW = Math.floor((inner - GAP * (cols - 1)) / cols);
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
      <div ref={parent} className="flex-1 flex flex-col items-center justify-center gap-1 text-center">
        <span className="text-fg">No plugins here</span>
        <span className="text-mute">Try another search or pick a different list on the left</span>
      </div>
    );
  }

  return (
    <div ref={parent} className={`flex-1 overflow-auto ${view === "grid" ? "pt-6" : "pt-2"}`} style={{ paddingLeft: PAD, paddingRight: PAD }} tabIndex={-1}>
      {view === "list" && (
        <div className={`grid ${COLS} gap-4 px-3 h-9 items-center text-xs text-dim border-b border-line sticky top-0 bg-bg z-10`}>
          <span />
          <Head k="name" label="Name" {...h} />
          <Head k="manufacturer" label="Manufacturer" {...h} />
          <Head k="category" label="Category" {...h} />
          <Head k="format" label="Format" {...h} />
          <Head k="status" label="Status" {...h} />
          <Head k="favorites" label="Fav" {...h} />
        </div>
      )}
      <div style={{ height: v.getTotalSize(), position: "relative" }}>
        {v.getVirtualItems().map((row) => {
          const slice = items.slice(row.index * cols, row.index * cols + cols);
          return (
            <div
              key={row.key}
              style={{ position: "absolute", top: 0, left: 0, right: 0, transform: `translateY(${row.start}px)`, gap: view === "grid" ? GAP : undefined }}
              className={view === "grid" ? "flex" : ""}
            >
              {slice.map((item) =>
                view === "grid" ? (
                  <Card key={item.entry_id} item={item} width={cardW} {...{ selected, onSelect, onFavorite, artVersion }} />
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

function Card({ item, width, selected, onSelect, onFavorite, artVersion }: ItemProps & { width: number }) {
  const sel = selected.has(item.entry_id);
  return (
    <div
      draggable
      onDragStart={(e) => dragStart(e, item, selected)}
      onMouseDown={(e) => onSelect(item.entry_id, { ctrl: e.ctrlKey || e.metaKey, shift: e.shiftKey })}
      className={`group flex-none rounded-xl overflow-hidden border bg-card transition-colors ${sel ? "border-accent ring-1 ring-accent" : "border-line hover:border-line-hi hover:bg-card-hi"}`}
      style={{ width, height: CARD_H }}
    >
      <div className="relative h-[124px] bg-bg border-b border-line">
        <Thumb id={item.entry_id} name={item.display_name} category={item.category} hasArt={item.has_thumbnail || item.has_custom_artwork} version={artVersion[item.entry_id] ?? 0} />
        <button
          className={`absolute top-2 right-2 w-7 h-7 flex items-center justify-center rounded-md bg-black/50 ${item.favorite ? "text-accent" : "text-fg/70 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"}`}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => onFavorite(item)}
          aria-label={item.favorite ? "Remove from favorites" : "Add to favorites"}
          aria-pressed={item.favorite}
        >
          <Star size={14} strokeWidth={1.5} fill={item.favorite ? "currentColor" : "none"} />
        </button>
        {item.is_new && <span className="absolute top-2 left-2"><Pill tone="accent">New</Pill></span>}
      </div>
      <div className="px-3 pt-3 pb-3 flex flex-col gap-1 min-w-0">
        <div className="font-medium text-[14px] leading-5 truncate" title={item.stem}>{item.display_name}</div>
        <div className="text-mute truncate">{item.manufacturer ?? "Unknown maker"}</div>
        <div className="flex items-center gap-2 mt-1 h-5 min-w-0">
          {item.category && (
            <span className="flex items-center gap-1.5 text-xs text-dim truncate min-w-0">
              <CategoryIcon category={item.category} size={12} />
              <span className="truncate">{item.category}{item.subcategory ? ` · ${item.subcategory}` : ""}</span>
            </span>
          )}
          <span className="flex-1" />
          <span className="flex-none"><Status item={item} /></span>
          {item.format && <span className="meta flex-none">{item.format}</span>}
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
      className={`grid ${COLS} gap-4 px-3 h-11 items-center border-b border-line/70 ${sel ? "bg-accent/10 shadow-[inset_2px_0_0_var(--color-accent)]" : "hover:bg-card"}`}
    >
      <div className="w-8 h-8 rounded-md overflow-hidden bg-bg">
        <Thumb id={item.entry_id} name={item.display_name} category={item.category} hasArt={item.has_thumbnail || item.has_custom_artwork} version={artVersion[item.entry_id] ?? 0} tiny />
      </div>
      <div className="truncate">
        <span className="font-medium">{item.display_name}</span>
        {item.is_new && <span className="ml-2"><Pill tone="accent">New</Pill></span>}
      </div>
      <div className="truncate text-mute">{item.manufacturer ?? "Unknown"}</div>
      <div className="text-mute flex items-center gap-2 min-w-0">
        <CategoryIcon category={item.category} size={14} className="text-dim" />
        <span className="truncate">
          {item.category ?? "No category"}
          {item.subcategory ? <span className="text-dim">{` · ${item.subcategory}`}</span> : ""}
        </span>
      </div>
      <div className="meta">{item.format ?? ""}</div>
      <div><Status item={item} quiet={false} /></div>
      <button
        className={`w-7 h-7 flex items-center justify-center rounded-md hover:bg-card-hi ${item.favorite ? "text-accent" : "text-dim hover:text-fg"}`}
        onMouseDown={(e) => e.stopPropagation()}
        onClick={() => onFavorite(item)}
        aria-label={item.favorite ? "Remove from favorites" : "Add to favorites"}
        aria-pressed={item.favorite}
      >
        <Star size={14} strokeWidth={1.5} fill={item.favorite ? "currentColor" : "none"} />
      </button>
    </div>
  );
}
