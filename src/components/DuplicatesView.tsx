import { Copy, Trash2, Undo2, Star } from "lucide-react";
import type { DuplicateGroup, LibraryItem } from "../api";
import { bytes, day } from "../api";
import { Pill } from "./ui";

const FORMAT_RANK: Record<string, number> = { VST3: 4, CLAP: 3, Native: 3, VST: 2 };

/** Which copy to keep: the one you use most recently, then one with a category, then VST3,
 * then one without a "(2)" copy number, then the shortest name. */
export function bestOf(ids: string[], byId: Map<string, LibraryItem>): string {
  const score = (id: string) => {
    const i = byId.get(id);
    if (!i) return [-1, 0, 0, 0, 0] as const;
    return [i.last_used ? Date.parse(i.last_used) : 0, i.category ? 1 : 0, FORMAT_RANK[i.format ?? ""] ?? 1, /\(\d+\)\s*$/.test(i.stem) ? 0 : 1, -i.stem.length] as const;
  };
  return [...ids].sort((a, b) => {
    const x = score(a);
    const y = score(b);
    for (let k = 0; k < x.length; k++) if (x[k] !== y[k]) return y[k] - x[k];
    return a.localeCompare(b);
  })[0];
}

export function DuplicatesView({
  groups,
  items,
  onSelect,
  onMark,
  notify,
}: {
  groups: DuplicateGroup[];
  items: LibraryItem[];
  onSelect: (ids: string[]) => void;
  onMark: (ids: string[], remove: boolean) => Promise<void>;
  notify: (m: string, tone?: "ok" | "bad") => void;
}) {
  const byId = new Map(items.map((i) => [i.entry_id, i]));
  const extras = (g: DuplicateGroup) => {
    const ids = g.members.map((m) => m.entry_id);
    const keep = bestOf(ids, byId);
    return ids.filter((id) => id !== keep && !byId.get(id)?.hidden);
  };
  const exact = groups.filter((g) => g.identical);
  const allExtras = exact.flatMap(extras);
  return (
    <div className="flex-1 overflow-auto p-6">
      <div className="max-w-5xl">
        <div className="flex items-center gap-3 mb-1">
          <Copy size={20} className="text-accent" />
          <h1 className="text-lg font-semibold">Possible duplicates</h1>
        </div>
        <p className="text-mute mb-4 max-w-3xl">
          These entries look alike. Some are exact copies. Others may be the same plugin in two formats (VST and VST3), or mono and stereo versions. CtrlRoom marks a <Star size={11} className="inline -mt-0.5 text-accent" /> copy to keep: the one you used most recently, then the one with a category, then VST3. Removing takes the rest out of FL Studio after Preview and Apply. CtrlRoom keeps a copy of each and never deletes your plugins.
        </p>
        {allExtras.length > 0 && (
          <div className="rounded-lg border border-line p-3 mb-4 flex items-center gap-3">
            <span className="text-sm flex-1">
              {exact.length} group{exact.length === 1 ? " is" : "s are"} exact copies, with {allExtras.length} extra cop{allExtras.length === 1 ? "y" : "ies"}.
            </span>
            <button
              className="btn btn-danger"
              onClick={async () => {
                await onMark(allExtras, true);
                notify(`${allExtras.length} extra copies marked to remove. Use Preview Changes, then Apply.`);
              }}
            >
              <Trash2 size={14} /> Remove all extra copies
            </button>
          </div>
        )}
        {groups.length === 0 && <div className="rounded-lg border border-line p-6 text-mute">No duplicates found.</div>}
        <div className="flex flex-col gap-3">
          {groups.map((g) => {
            const keep = bestOf(g.members.map((m) => m.entry_id), byId);
            const rest = extras(g);
            return (
              <div key={g.key + g.members[0].entry_id} className="rounded-lg border border-line overflow-hidden">
                <div className="flex items-center gap-3 px-4 h-10 bg-card">
                  <span className="font-medium">{byId.get(g.members[0].entry_id)?.display_name ?? g.members[0].name}</span>
                  <Pill tone={g.identical ? "warn" : "mute"}>{g.reason}</Pill>
                  <span className="flex-1" />
                  <button className="btn !h-7" onClick={() => onSelect(g.members.map((m) => m.entry_id))}>
                    Select these
                  </button>
                  <button className="btn btn-danger !h-7" disabled={rest.length === 0} onClick={() => onMark(rest, true)} title="Keep the starred one, remove the others">
                    <Trash2 size={13} /> Keep one, remove {rest.length || "the rest"}
                  </button>
                </div>
                {g.members.map((m) => {
                  const it = byId.get(m.entry_id);
                  return (
                    <div key={m.entry_id} className="grid grid-cols-[18px_1.5fr_1.5fr_1fr_70px_110px_80px_120px] gap-3 px-4 py-2 border-t border-line text-sm items-center">
                      <span>{m.entry_id === keep && <Star size={13} className="text-accent" fill="currentColor" />}</span>
                      <span className="truncate">{m.name}</span>
                      <span className="truncate text-mute">{m.folder}</span>
                      <span className="truncate text-mute">{it?.category ?? "Uncategorized"}</span>
                      <span className="text-mute">{m.format ?? "?"}</span>
                      <span className="text-mute" title={it?.last_project ? `Last in "${it.last_project}"` : ""}>{it?.last_used ? day(it.last_used) : "—"}</span>
                      <span className="text-mute tabular-nums">{bytes(m.size)}</span>
                      <span className="flex items-center gap-2">
                        {it?.hidden ? (
                          <>
                            <Pill tone="bad">Removing</Pill>
                            <button className="text-mute hover:text-fg" onClick={() => onMark([m.entry_id], false)} title="Keep this one" aria-label="Keep this one">
                              <Undo2 size={13} />
                            </button>
                          </>
                        ) : null}
                      </span>
                    </div>
                  );
                })}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
