import { useEffect, useRef, useState } from "react";
import { Globe, ExternalLink } from "lucide-react";
import type { LibraryItem, LookupResult } from "../api";
import { api, errText } from "../api";
import { Modal, Spinner, CategoryIcon } from "./ui";

type Row = { item: LibraryItem; state: "waiting" | "searching" | "done" | "error"; result?: LookupResult; error?: string; pick: string; use: boolean };

/**
 * Look up unknown plugins on the web, one by one, and suggest a category for each.
 * Nothing changes until the user clicks "Use checked categories". Even then, the plugins
 * only become pending changes. Files move only after Preview and Apply.
 */
export function LookupDialog({
  items,
  categories,
  onClose,
  onUse,
}: {
  items: LibraryItem[];
  categories: { effect: string[]; generator: string[] };
  onClose: () => void;
  onUse: (picks: { id: string; category: string }[]) => Promise<void>;
}) {
  const [rows, setRows] = useState<Row[]>(() => items.map((item) => ({ item, state: "waiting", pick: "", use: false })));
  const [saving, setSaving] = useState(false);
  const stop = useRef(false);

  useEffect(() => {
    stop.current = false;
    (async () => {
      for (let i = 0; i < items.length; i++) {
        if (stop.current) return;
        setRows((r) => r.map((x, j) => (j === i ? { ...x, state: "searching" } : x)));
        try {
          const res = await api.lookupCategory(items[i].entry_id);
          const cat = res.suggestion?.category ?? "";
          setRows((r) => r.map((x, j) => (j === i ? { ...x, state: "done", result: res, pick: cat, use: !!cat } : x)));
        } catch (e) {
          setRows((r) => r.map((x, j) => (j === i ? { ...x, state: "error", error: errText(e) } : x)));
        }
        // Go easy on the search site.
        await new Promise((ok) => setTimeout(ok, 1200));
      }
    })();
    return () => {
      stop.current = true;
    };
  }, [items]);

  const finished = rows.filter((r) => r.state === "done" || r.state === "error").length;
  const found = rows.filter((r) => r.result?.suggestion).length;
  const chosen = rows.filter((r) => r.use && r.pick);
  const running = finished < rows.length;

  return (
    <Modal
      title="Look up unknown plugins"
      onClose={onClose}
      width={980}
      footer={
        <>
          <span className="text-xs text-mute mr-auto flex items-center gap-2">
            {running && <Spinner size={13} />}
            Looked up {finished} of {rows.length}. Found a likely category for {found}.
          </span>
          <button className="btn" onClick={onClose}>
            Close
          </button>
          <button
            className="btn btn-primary"
            disabled={chosen.length === 0 || saving}
            onClick={async () => {
              setSaving(true);
              try {
                await onUse(chosen.map((r) => ({ id: r.item.entry_id, category: r.pick })));
                onClose();
              } finally {
                setSaving(false);
              }
            }}
          >
            {saving ? <Spinner size={14} /> : null} Use {chosen.length} checked categor{chosen.length === 1 ? "y" : "ies"}
          </button>
        </>
      }
    >
      <p className="text-xs text-mute flex items-start gap-2 mb-4">
        <Globe size={13} className="flex-none mt-0.5" />
        CtrlRoom searches the web for each plugin's name and reads what the results say it does. Check the ones that look right. They become pending changes, so nothing moves in FL Studio until you Preview and Apply.
      </p>
      <div className="flex flex-col divide-y divide-line border border-line rounded-lg">
        {rows.map((r, i) => {
          const opts = r.item.kind === "effect" ? categories.effect : categories.generator;
          const s = r.result?.suggestion;
          let host = "";
          try {
            host = s ? new URL(s.source_url).hostname.replace(/^www\./, "") : "";
          } catch {
            /* keep empty */
          }
          return (
            <div key={r.item.entry_id} className="grid grid-cols-[24px_minmax(160px,1fr)_200px_minmax(240px,2fr)] gap-3 items-start px-3 py-2.5">
              <input
                type="checkbox"
                className="mt-1.5"
                checked={r.use && !!r.pick}
                disabled={!r.pick}
                onChange={(e) => setRows((x) => x.map((y, j) => (j === i ? { ...y, use: e.target.checked } : y)))}
                aria-label={`Use category for ${r.item.display_name}`}
              />
              <div className="min-w-0">
                <div className="font-medium truncate">{r.item.display_name}</div>
                <div className="text-xs text-mute truncate">
                  {r.item.manufacturer ?? "Unknown maker"} · {r.item.kind === "effect" ? "Effect" : "Instrument"}
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                <CategoryIcon category={r.pick || null} size={14} />
                <select
                  className="field !h-8 !py-0"
                  value={r.pick}
                  disabled={r.state === "waiting" || r.state === "searching"}
                  onChange={(e) => setRows((x) => x.map((y, j) => (j === i ? { ...y, pick: e.target.value, use: !!e.target.value } : y)))}
                >
                  <option value="">Leave uncategorized</option>
                  {opts.map((c) => (
                    <option key={c} value={c}>
                      {c}
                    </option>
                  ))}
                </select>
              </div>
              <div className="text-xs text-mute min-w-0">
                {r.state === "waiting" && <span className="text-dim">Waiting…</span>}
                {r.state === "searching" && (
                  <span className="flex items-center gap-2">
                    <Spinner size={12} /> Searching…
                  </span>
                )}
                {r.state === "error" && <span className="text-warn">Could not search. {r.error}</span>}
                {r.state === "done" && !s && <span>No clear answer online. You can pick a category yourself.</span>}
                {r.state === "done" && s && (
                  <div className="flex flex-col gap-1">
                    <span className="text-fg">
                      Results mention {s.words.map((w) => `"${w}"`).join(", ")}
                      {s.other ? `. Could also be ${s.other}.` : "."}
                    </span>
                    <span className="line-clamp-2">“{s.evidence}”</span>
                    {host && (
                      <span className="flex items-center gap-1 text-dim">
                        <ExternalLink size={11} /> {host}
                      </span>
                    )}
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </Modal>
  );
}
