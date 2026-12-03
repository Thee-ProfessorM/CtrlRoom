import { Copy } from "lucide-react";
import type { DuplicateGroup, LibraryItem } from "../api";
import { bytes } from "../api";
import { Pill } from "./ui";

export function DuplicatesView({ groups, items, onSelect }: { groups: DuplicateGroup[]; items: LibraryItem[]; onSelect: (ids: string[]) => void }) {
  const byId = new Map(items.map((i) => [i.entry_id, i]));
  return (
    <div className="flex-1 overflow-auto p-6">
      <div className="max-w-5xl">
        <div className="flex items-center gap-3 mb-1">
          <Copy size={20} className="text-accent" />
          <h1 className="text-lg font-semibold">Possible duplicates</h1>
        </div>
        <p className="text-mute mb-5 max-w-2xl">
          These entries look alike. They may be the same plugin in two formats (VST2 and VST3), mono and stereo versions, or copies. CtrlRoom never deletes anything. Compare them here and give the ones you don't need a category such as "Duplicates" to move them out of the way.
        </p>
        {groups.length === 0 && <div className="rounded-lg border border-line p-6 text-mute">No duplicates found.</div>}
        <div className="flex flex-col gap-3">
          {groups.map((g) => (
            <div key={g.key + g.members[0].entry_id} className="rounded-lg border border-line overflow-hidden">
              <div className="flex items-center gap-3 px-4 h-10 bg-card">
                <span className="font-medium">{byId.get(g.members[0].entry_id)?.display_name ?? g.members[0].name}</span>
                <Pill tone={g.identical ? "warn" : "mute"}>{g.reason}</Pill>
                <button className="btn ml-auto !h-7" onClick={() => onSelect(g.members.map((m) => m.entry_id))}>Select these</button>
              </div>
              {g.members.map((m) => {
                const it = byId.get(m.entry_id);
                return (
                  <div key={m.entry_id} className="grid grid-cols-[1.5fr_1.5fr_1fr_80px_90px] gap-3 px-4 py-2 border-t border-line text-sm items-center">
                    <span className="truncate">{m.name}</span>
                    <span className="truncate text-mute">{m.folder}</span>
                    <span className="truncate text-mute">{it?.category ?? "Uncategorized"}</span>
                    <span className="text-mute">{m.format ?? "?"}</span>
                    <span className="text-mute tabular-nums">{bytes(m.size)}</span>
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
