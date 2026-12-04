import { useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Clock, FolderOpen, RefreshCw, Trash2, Undo2 } from "lucide-react";
import type { LibraryItem, Removed, UsageInfo } from "../api";
import { api, day, errText, when } from "../api";
import { CategoryIcon, Pill, Spinner } from "./ui";

const RANGES = [
  { months: 3, label: "3 months" },
  { months: 6, label: "6 months" },
  { months: 12, label: "1 year" },
  { months: 24, label: "2 years" },
  { months: 0, label: "Never used" },
];

/**
 * Plugins you haven't used lately, worked out from your FL Studio project files.
 * Removing only marks them. Files leave FL Studio after Preview and Apply, and a copy is kept.
 */
export function UnusedView({
  items,
  onMark,
  onLibrary,
  notify,
}: {
  items: LibraryItem[];
  onMark: (ids: string[], remove: boolean) => Promise<void>;
  onLibrary: () => Promise<void>;
  notify: (m: string, tone?: "ok" | "bad") => void;
}) {
  const [info, setInfo] = useState<UsageInfo | null>(null);
  const [removed, setRemoved] = useState<Removed[]>([]);
  const [busy, setBusy] = useState(false);
  const [months, setMonths] = useState(6);
  const [checked, setChecked] = useState<Set<string>>(new Set());

  const load = () => {
    api.usageInfo().then(setInfo).catch(() => {});
    api.removed().then(setRemoved).catch(() => {});
  };
  useEffect(load, []);

  const scan = async () => {
    setBusy(true);
    try {
      const r = await api.scanProjects();
      await onLibrary();
      load();
      notify(`Read ${r.projects} project${r.projects === 1 ? "" : "s"}. Your projects were not changed.`);
    } catch (e) {
      notify(errText(e), "bad");
    } finally {
      setBusy(false);
    }
  };

  const chooseFolders = async () => {
    const p = await open({ directory: true, multiple: true, title: "Choose the folders where you keep FL Studio projects" });
    const list = Array.isArray(p) ? p : typeof p === "string" ? [p] : [];
    if (list.length === 0) return;
    await api.setProjectDirs(list);
    load();
    await scan();
  };

  const scanned = !!info?.scanned_at;
  const cutoff = useMemo(() => {
    const d = new Date();
    d.setMonth(d.getMonth() - months);
    return d.toISOString();
  }, [months]);
  const list = useMemo(
    () =>
      items
        .filter((i) => (months === 0 ? !i.last_used : !i.last_used || i.last_used < cutoff))
        .sort((a, b) => (a.last_used ?? "").localeCompare(b.last_used ?? "") || a.display_name.localeCompare(b.display_name)),
    [items, months, cutoff],
  );
  const toRemove = list.filter((i) => checked.has(i.entry_id) && !i.hidden);
  const allOn = list.length > 0 && list.every((i) => checked.has(i.entry_id) || i.hidden);

  return (
    <div className="flex-1 overflow-auto p-6">
      <div className="max-w-5xl">
        <div className="flex items-center gap-3 mb-1">
          <Clock size={20} className="text-accent" />
          <h1 className="text-lg font-semibold">Not used lately</h1>
        </div>
        <p className="text-mute mb-4 max-w-3xl">
          CtrlRoom reads your FL Studio project files to see which plugins each song uses. A plugin's last use is the date of the newest project it's in. Your projects are only read, never changed.
        </p>

        <div className="rounded-lg border border-line p-4 mb-5 flex flex-wrap items-center gap-3">
          <div className="text-sm min-w-0 flex-1">
            {scanned ? (
              <>
                Based on <b>{info!.projects}</b> project{info!.projects === 1 ? "" : "s"}, checked {when(info!.scanned_at)}.
                {info!.unreadable > 0 && <span className="text-warn"> {info!.unreadable} could not be read.</span>}
              </>
            ) : (
              <>CtrlRoom hasn't read your projects yet.</>
            )}
            <div className="text-xs text-mute truncate mt-0.5" title={info?.folders.join("\n")}>
              {info?.folders.length ? `Folders: ${info.folders.join(", ")}` : "No projects folder found. Choose where you keep your projects."}
            </div>
          </div>
          <button className="btn" onClick={chooseFolders} disabled={busy}>
            <FolderOpen size={14} /> Choose folders
          </button>
          <button className="btn btn-primary" onClick={scan} disabled={busy || !info?.folders.length}>
            {busy ? <Spinner size={14} /> : <RefreshCw size={14} />} {scanned ? "Check again" : "Read my projects"}
          </button>
        </div>

        {scanned && (
          <>
            <div className="flex flex-wrap items-center gap-3 mb-3">
              <span className="text-sm">Show plugins not used in</span>
              <div className="flex rounded-md border border-line overflow-hidden">
                {RANGES.map((r) => (
                  <button key={r.months} className={`px-2.5 h-7 text-xs ${months === r.months ? "bg-card text-accent" : "text-mute hover:text-fg"}`} onClick={() => setMonths(r.months)}>
                    {r.label}
                  </button>
                ))}
              </div>
              <span className="text-xs text-mute">{list.length} plugins</span>
              <span className="flex-1" />
              <button
                className="btn btn-danger"
                disabled={toRemove.length === 0}
                onClick={async () => {
                  await onMark(toRemove.map((i) => i.entry_id), true);
                  setChecked(new Set());
                  notify(`${toRemove.length} marked to remove. Use Preview Changes, then Apply. CtrlRoom keeps a copy of each.`);
                }}
              >
                <Trash2 size={14} /> Remove {toRemove.length || ""} from FL Studio
              </button>
            </div>

            <div className="rounded-lg border border-line overflow-hidden">
              <div className="grid grid-cols-[28px_minmax(180px,2fr)_minmax(120px,1fr)_130px_90px_120px] gap-3 px-3 h-8 items-center text-[11px] text-mute bg-card">
                <input
                  type="checkbox"
                  checked={allOn}
                  onChange={(e) => setChecked(e.target.checked ? new Set(list.filter((i) => !i.hidden).map((i) => i.entry_id)) : new Set())}
                  aria-label="Check all"
                />
                <span>Plugin</span>
                <span>Category</span>
                <span>Last used</span>
                <span>Projects</span>
                <span />
              </div>
              {list.length === 0 && <div className="px-4 py-6 text-mute text-sm">Nothing here. You've used every plugin in this time.</div>}
              {list.map((i) => (
                <div key={i.entry_id} className="grid grid-cols-[28px_minmax(180px,2fr)_minmax(120px,1fr)_130px_90px_120px] gap-3 px-3 py-2 border-t border-line text-sm items-center">
                  <input
                    type="checkbox"
                    disabled={i.hidden}
                    checked={checked.has(i.entry_id) || i.hidden}
                    onChange={(e) =>
                      setChecked((s) => {
                        const n = new Set(s);
                        if (e.target.checked) n.add(i.entry_id);
                        else n.delete(i.entry_id);
                        return n;
                      })
                    }
                    aria-label={`Check ${i.display_name}`}
                  />
                  <div className="min-w-0">
                    <div className="truncate">{i.display_name}</div>
                    <div className="text-xs text-mute truncate">{i.manufacturer ?? "Unknown maker"}</div>
                  </div>
                  <span className="flex items-center gap-1.5 text-mute min-w-0">
                    <CategoryIcon category={i.category} size={12} />
                    <span className="truncate">{i.category ?? "Uncategorized"}</span>
                  </span>
                  <span className="text-mute" title={i.last_project ? `Last in "${i.last_project}"` : "Not found in any project"}>
                    {day(i.last_used)}
                  </span>
                  <span className="text-mute tabular-nums">{i.used_in}</span>
                  <span className="flex items-center gap-2">
                    {i.hidden ? (
                      <button className="text-xs text-accent hover:text-fg flex items-center gap-1" onClick={() => onMark([i.entry_id], false)} title="Keep this plugin">
                        <Undo2 size={12} /> Keep it
                      </button>
                    ) : null}
                    {i.hidden && <Pill tone="bad">Will be removed</Pill>}
                  </span>
                </div>
              ))}
            </div>
          </>
        )}

        {removed.length > 0 && (
          <details className="mt-6">
            <summary className="cursor-pointer text-sm text-mute">Removed earlier ({removed.length})</summary>
            <p className="text-xs text-mute mt-2 mb-2 max-w-3xl">
              CtrlRoom kept a copy of each. To bring them back, use Undo right after, or restore the backup from that day in Backups.
            </p>
            <div className="rounded-lg border border-line">
              {[...removed].reverse().map((r, n) => (
                <div key={n} className="grid grid-cols-[2fr_2fr_140px] gap-3 px-3 py-1.5 border-t border-line first:border-t-0 text-xs">
                  <span className="truncate">{r.name}</span>
                  <span className="truncate text-mute">{r.folder}</span>
                  <span className="text-mute">{day(r.removed_at)}</span>
                </div>
              ))}
            </div>
          </details>
        )}
      </div>
    </div>
  );
}
