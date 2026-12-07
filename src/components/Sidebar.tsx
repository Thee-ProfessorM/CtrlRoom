import { useMemo, useState, type ReactNode } from "react";
import {
  Archive,
  ChevronDown,
  ChevronRight,
  Clock,
  Hourglass,
  Copy,
  Factory,
  FolderTree,
  Layers,
  ListMusic,
  Piano,
  Plus,
  Star,
  CircleHelp,
  AudioLines,
} from "lucide-react";
import type { Collection, LibraryItem, Kind } from "../api";
import { CategoryIcon } from "./ui";
import { DRAG_TYPE } from "./Gallery";

export type Section =
  | { type: "all" }
  | { type: "favorites" }
  | { type: "recent" }
  | { type: "uncategorized" }
  | { type: "kind"; kind: Kind }
  | { type: "maker"; name: string }
  | { type: "category"; kind: Kind; name: string }
  | { type: "collection"; id: number }
  | { type: "duplicates" }
  | { type: "unused" }
  | { type: "backups" };

export function sameSection(a: Section, b: Section) {
  return JSON.stringify(a) === JSON.stringify(b);
}

interface Props {
  items: LibraryItem[];
  section: Section;
  onSection: (s: Section) => void;
  collections: Collection[];
  categoryOrder: { effect: string[]; generator: string[] };
  onDrop: (ids: string[], target: Section) => void;
  onNewCollection: () => void;
  duplicateCount: number;
}

function Row({
  icon,
  label,
  count,
  active,
  onClick,
  drop,
  onDrop,
  indent = 0,
}: {
  icon: ReactNode;
  label: string;
  count?: number;
  active: boolean;
  onClick: () => void;
  drop?: boolean;
  onDrop?: (ids: string[]) => void;
  indent?: number;
}) {
  const [over, setOver] = useState(false);
  return (
    <button
      onClick={onClick}
      onDragOver={(e) => {
        if (drop && e.dataTransfer.types.includes(DRAG_TYPE)) {
          e.preventDefault();
          setOver(true);
        }
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        setOver(false);
        const raw = e.dataTransfer.getData(DRAG_TYPE);
        if (raw && onDrop) onDrop(JSON.parse(raw));
      }}
      aria-current={active ? "page" : undefined}
      className={`w-full flex items-center gap-2.5 h-8 pr-2.5 rounded-lg text-left ${
        over ? "bg-accent/20 ring-1 ring-accent" : active ? "bg-card-hi text-fg shadow-[inset_0_1px_0_rgb(255_255_255/0.05)]" : "text-mute hover:text-fg hover:bg-card"
      }`}
      style={{ paddingLeft: 10 + indent * 16 }}
    >
      <span className={`flex-none w-4 flex justify-center ${active ? "text-accent" : "text-dim"}`}>{icon}</span>
      <span className="truncate flex-1">{label}</span>
      {count !== undefined && <span className={`meta ${active ? "!text-mute" : ""}`}>{count}</span>}
    </button>
  );
}

function Group({ title, open, onToggle, children, action }: { title: string; open: boolean; onToggle: () => void; children: ReactNode; action?: ReactNode }) {
  return (
    <div className="mt-5">
      <div className="flex items-center h-7 pl-2.5 pr-1.5 mb-1 text-xs text-dim">
        <button className="flex items-center gap-1.5 flex-1 h-full text-left hover:text-mute" onClick={onToggle} aria-expanded={open}>
          {open ? <ChevronDown size={12} strokeWidth={1.5} /> : <ChevronRight size={12} strokeWidth={1.5} />}
          {title}
        </button>
        {action}
      </div>
      {open && <div className="flex flex-col gap-0.5">{children}</div>}
    </div>
  );
}

export function Sidebar({ items, section, onSection, collections, categoryOrder, onDrop, onNewCollection, duplicateCount }: Props) {
  const [open, setOpen] = useState({ makers: false, fx: true, gen: true, coll: true });
  const counts = useMemo(() => {
    const makers = new Map<string, number>();
    const cats = { effect: new Map<string, number>(), generator: new Map<string, number>() };
    for (const i of items) {
      const m = i.manufacturer ?? "Unknown";
      makers.set(m, (makers.get(m) ?? 0) + 1);
      if (i.category) cats[i.kind].set(i.category, (cats[i.kind].get(i.category) ?? 0) + 1);
    }
    return { makers, cats };
  }, [items]);
  const is = (s: Section) => sameSection(s, section);
  const n = (f: (i: LibraryItem) => boolean) => items.filter(f).length;
  const catList = (kind: Kind) => {
    const known = categoryOrder[kind].filter((c) => counts.cats[kind].has(c));
    const extra = [...counts.cats[kind].keys()].filter((c) => !categoryOrder[kind].includes(c)).sort();
    return [...known, ...extra];
  };
  const allCats = (kind: Kind) => [...new Set([...categoryOrder[kind], ...counts.cats[kind].keys()])];

  return (
    <nav className="w-[248px] flex-none bg-side border-r border-line overflow-y-auto px-3 py-4" aria-label="Plugin lists">
      <div className="flex flex-col gap-0.5">
      <Row icon={<Layers size={16} strokeWidth={1.5} />} label="All Plugins" count={items.length} active={is({ type: "all" })} onClick={() => onSection({ type: "all" })} />
      <Row
        icon={<Star size={16} strokeWidth={1.5} />}
        label="Favorites"
        count={n((i) => i.favorite)}
        active={is({ type: "favorites" })}
        onClick={() => onSection({ type: "favorites" })}
        drop
        onDrop={(ids) => onDrop(ids, { type: "favorites" })}
      />
      <Row icon={<Clock size={16} strokeWidth={1.5} />} label="Recently Added" count={n((i) => i.is_new)} active={is({ type: "recent" })} onClick={() => onSection({ type: "recent" })} />
      <Row icon={<CircleHelp size={16} strokeWidth={1.5} />} label="Uncategorized" count={n((i) => !i.category)} active={is({ type: "uncategorized" })} onClick={() => onSection({ type: "uncategorized" })} />
      <Row icon={<Piano size={16} strokeWidth={1.5} />} label="Instruments" count={n((i) => i.kind === "generator")} active={is({ type: "kind", kind: "generator" })} onClick={() => onSection({ type: "kind", kind: "generator" })} />
      <Row icon={<AudioLines size={16} strokeWidth={1.5} />} label="Effects" count={n((i) => i.kind === "effect")} active={is({ type: "kind", kind: "effect" })} onClick={() => onSection({ type: "kind", kind: "effect" })} />
      <Row icon={<Copy size={16} strokeWidth={1.5} />} label="Possible Duplicates" count={duplicateCount} active={is({ type: "duplicates" })} onClick={() => onSection({ type: "duplicates" })} />
      <Row icon={<Hourglass size={16} strokeWidth={1.5} />} label="Not Used Lately" count={unusedCount(items)} active={is({ type: "unused" })} onClick={() => onSection({ type: "unused" })} />
      <Row icon={<Archive size={16} strokeWidth={1.5} />} label="Backups" active={is({ type: "backups" })} onClick={() => onSection({ type: "backups" })} />
      </div>

      <Group title="Effect categories" open={open.fx} onToggle={() => setOpen({ ...open, fx: !open.fx })}>
        {catList("effect").map((c) => (
          <Row
            key={c}
            icon={<CategoryIcon category={c} size={16} />}
            label={c}
            count={counts.cats.effect.get(c)}
            active={is({ type: "category", kind: "effect", name: c })}
            onClick={() => onSection({ type: "category", kind: "effect", name: c })}
            drop
            onDrop={(ids) => onDrop(ids, { type: "category", kind: "effect", name: c })}
          />
        ))}
        <DropHint kind="effect" cats={allCats("effect").filter((c) => !counts.cats.effect.has(c))} onDrop={onDrop} />
      </Group>
      <Group title="Instrument categories" open={open.gen} onToggle={() => setOpen({ ...open, gen: !open.gen })}>
        {catList("generator").map((c) => (
          <Row
            key={c}
            icon={<CategoryIcon category={c} size={16} />}
            label={c}
            count={counts.cats.generator.get(c)}
            active={is({ type: "category", kind: "generator", name: c })}
            onClick={() => onSection({ type: "category", kind: "generator", name: c })}
            drop
            onDrop={(ids) => onDrop(ids, { type: "category", kind: "generator", name: c })}
          />
        ))}
        <DropHint kind="generator" cats={allCats("generator").filter((c) => !counts.cats.generator.has(c))} onDrop={onDrop} />
      </Group>
      <Group title="Manufacturers" open={open.makers} onToggle={() => setOpen({ ...open, makers: !open.makers })}>
        {[...counts.makers.entries()]
          .sort((a, b) => a[0].localeCompare(b[0]))
          .map(([m, c]) => (
            <Row
              key={m}
              icon={<Factory size={16} strokeWidth={1.5} />}
              label={m}
              count={c}
              active={is({ type: "maker", name: m })}
              onClick={() => onSection({ type: "maker", name: m })}
              drop={m !== "Unknown"}
              onDrop={(ids) => onDrop(ids, { type: "maker", name: m })}
            />
          ))}
      </Group>
      <Group
        title="Collections"
        open={open.coll}
        onToggle={() => setOpen({ ...open, coll: !open.coll })}
        action={
          <button className="w-6 h-6 flex items-center justify-center rounded-md hover:text-fg hover:bg-card" onClick={onNewCollection} aria-label="New collection" title="New collection">
            <Plus size={14} strokeWidth={1.5} />
          </button>
        }
      >
        {collections.length === 0 && <div className="px-2.5 py-1 text-xs text-dim leading-5">Group plugins any way you like, for example "Vocal Chain"</div>}
        {collections.map((c) => (
          <Row
            key={c.id}
            icon={<ListMusic size={16} strokeWidth={1.5} />}
            label={c.name}
            count={c.members.length}
            active={is({ type: "collection", id: c.id })}
            onClick={() => onSection({ type: "collection", id: c.id })}
            drop
            onDrop={(ids) => onDrop(ids, { type: "collection", id: c.id })}
          />
        ))}
      </Group>
      <div className="mt-6 mx-1 p-3 rounded-lg border border-line text-xs leading-5 text-dim flex items-start gap-2">
        <FolderTree size={14} strokeWidth={1.5} className="mt-0.5 flex-none" />
        Drag plugins onto a category, maker or collection to move them
      </div>
    </nav>
  );
}

/** Empty categories, shown only while dragging so you can drop into them. */
function DropHint({ kind, cats, onDrop }: { kind: Kind; cats: string[]; onDrop: Props["onDrop"] }) {
  const [dragging, setDragging] = useState(false);
  if (cats.length === 0) return null;
  return (
    <div
      onDragEnter={() => setDragging(true)}
      onDragLeave={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node)) setDragging(false);
      }}
      onDrop={() => setDragging(false)}
    >
      {!dragging && <div className="h-2" onDragOver={(e) => e.preventDefault()} />}
      {dragging &&
        cats.map((c) => (
          <Row key={c} icon={<CategoryIcon category={c} size={16} />} label={c} active={false} onClick={() => {}} drop onDrop={(ids) => onDrop(ids, { type: "category", kind, name: c })} />
        ))}
    </div>
  );
}

/** Plugins not used in 6 months, once projects have been read. */
function unusedCount(items: LibraryItem[]): number {
  if (!items.some((i) => i.last_used)) return 0;
  const d = new Date();
  d.setMonth(d.getMonth() - 6);
  const cut = d.toISOString();
  return items.filter((i) => !i.last_used || i.last_used < cut).length;
}
