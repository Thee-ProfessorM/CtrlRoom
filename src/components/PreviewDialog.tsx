import { useState } from "react";
import { ArrowRight, CircleAlert, CircleCheck, ChevronDown, ChevronRight, Folder, FileText, ShieldCheck, TriangleAlert } from "lucide-react";
import type { Plan, TreeNode, TxnReport } from "../api";
import { api, bytes, errText } from "../api";
import { Modal, Spinner } from "./ui";

function Tree({ node, depth = 0, highlight }: { node: TreeNode; depth?: number; highlight?: (path: string) => boolean }) {
  const [open, setOpen] = useState(depth < 2);
  const count = countEntries(node);
  return (
    <div>
      <button className="flex items-center gap-1.5 h-6 w-full text-left hover:bg-card/60 rounded" style={{ paddingLeft: depth * 14 }} onClick={() => setOpen(!open)}>
        {node.children.length || node.entries.length ? open ? <ChevronDown size={12} className="text-dim" /> : <ChevronRight size={12} className="text-dim" /> : <span className="w-3" />}
        <Folder size={13} className="text-accent/80" />
        <span className="truncate">{node.name}</span>
        <span className="text-[11px] text-dim ml-1">{count}</span>
      </button>
      {open && (
        <>
          {node.children.map((c) => <Tree key={c.name} node={c} depth={depth + 1} highlight={highlight} />)}
          {node.entries.slice(0, 200).map((e, i) => (
            <div key={e + i} className="flex items-center gap-1.5 h-[22px] text-mute truncate" style={{ paddingLeft: (depth + 1) * 14 + 18 }}>
              <FileText size={11} className="flex-none text-dim" />
              <span className="truncate">{e}</span>
            </div>
          ))}
          {node.entries.length > 200 && <div className="text-dim text-xs" style={{ paddingLeft: (depth + 1) * 14 + 18 }}>…and {node.entries.length - 200} more</div>}
        </>
      )}
    </div>
  );
}

function countEntries(n: TreeNode): number {
  return n.entries.length + n.children.reduce((a, c) => a + countEntries(c), 0);
}

export function PreviewDialog({
  plan,
  flRunning,
  onClose,
  onApplied,
}: {
  plan: Plan;
  flRunning: string[];
  onClose: () => void;
  onApplied: (r: TxnReport) => void;
}) {
  const [tab, setTab] = useState<"tree" | "changes" | "issues">("tree");
  const [confirm, setConfirm] = useState(false);
  const [closedFl, setClosedFl] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState<TxnReport | null>(null);
  const changes = plan.items.filter((i) => i.status !== "unchanged");
  const conflicts = plan.items.filter((i) => i.note);
  const blocked = plan.blockers.length > 0;
  const nothing = changes.length === 0 && plan.empty_folders.length === 0;

  const apply = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await api.apply();
      setDone(r);
      onApplied(r);
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  if (done) {
    return (
      <Modal title="Done" onClose={onClose} width={560} footer={<button className="btn btn-primary" onClick={onClose}>Close</button>}>
        <div className="flex flex-col items-center text-center gap-3 py-4">
          <CircleCheck size={44} className="text-ok" />
          <div className="text-[15px] font-semibold">Your FL Studio folders are organized.</div>
          <div className="text-mute max-w-md">
            {done.entries_moved} entries moved. A full backup was made first and every file was checked afterwards.
          </div>
          <div className="rounded-lg border border-line p-3 text-left text-mute w-full">
            <div className="text-fg font-medium mb-1">Next step in FL Studio</div>
            Open FL Studio. Your new folders show up in the Browser under Plugin database, and in the plugin menus.
          </div>
          <div className="text-xs text-dim">Changed your mind? Use Backups, then Undo last organization.</div>
        </div>
      </Modal>
    );
  }

  return (
    <Modal
      title="Preview changes"
      onClose={busy ? () => {} : onClose}
      width={980}
      footer={
        confirm ? (
          <>
            <label className="flex items-center gap-2 mr-auto text-mute">
              <input type="checkbox" checked={closedFl} onChange={(e) => setClosedFl(e.target.checked)} />
              FL Studio is closed and I saved my projects
            </label>
            <button className="btn" disabled={busy} onClick={() => setConfirm(false)}>Back</button>
            <button className="btn btn-primary" disabled={busy || !closedFl || flRunning.length > 0} onClick={apply}>
              {busy ? <Spinner /> : <ShieldCheck size={15} />} {busy ? "Backing up and applying…" : "Back up and apply"}
            </button>
          </>
        ) : (
          <>
            <span className="mr-auto text-xs text-mute">Nothing changes until you press Apply. Your FL Studio folders are untouched right now.</span>
            <button className="btn" onClick={onClose}>Close</button>
            <button className="btn btn-primary" disabled={blocked || nothing} onClick={() => setConfirm(true)}>
              Apply to FL Studio…
            </button>
          </>
        )
      }
    >
      <div className="grid grid-cols-5 gap-3 mb-4">
        {[
          ["Entries", plan.stats.total],
          ["Will move", plan.stats.moved],
          ["Renamed", plan.stats.renamed],
          ["Stay put", plan.stats.unchanged],
          ["Uncategorized", plan.stats.uncategorized],
        ].map(([k, v]) => (
          <div key={k} className="rounded-lg bg-card border border-line px-3 py-2">
            <div className="text-[11px] text-mute">{k}</div>
            <div className="text-xl font-semibold tabular-nums">{v}</div>
          </div>
        ))}
      </div>

      {flRunning.length > 0 && (
        <div className="mb-3 rounded-lg border border-warn/50 bg-warn/10 text-warn px-3 py-2 flex items-center gap-2">
          <TriangleAlert size={15} /> FL Studio is running. Close it before applying. ({flRunning.join(", ")})
        </div>
      )}
      {blocked && (
        <div className="mb-3 rounded-lg border border-bad/50 bg-bad/10 px-3 py-2">
          <div className="text-bad font-medium flex items-center gap-2 mb-1"><CircleAlert size={15} /> These must be fixed before applying</div>
          <ul className="list-disc pl-5 text-mute space-y-0.5">{plan.blockers.slice(0, 20).map((b) => <li key={b}>{b}</li>)}</ul>
        </div>
      )}
      {error && (
        <div className="mb-3 rounded-lg border border-bad/50 bg-bad/10 px-3 py-2 text-bad whitespace-pre-wrap">{error}</div>
      )}
      {confirm && (
        <div className="mb-3 rounded-lg border border-line bg-card px-4 py-3 text-mute">
          <div className="text-fg font-medium mb-1">What happens next</div>
          <ol className="list-decimal pl-5 space-y-0.5">
            <li>CtrlRoom copies your whole Plugin database to a backup ({bytes(plan.tree_bytes)} or more) and checks the copy.</li>
            <li>It builds the new Effects and Generators folders next to the old ones.</li>
            <li>It swaps them in, then checks every file. If anything fails, your original folders go straight back.</li>
            <li>The Installed folder and your plugins themselves are never touched.</li>
          </ol>
        </div>
      )}

      <div className="flex gap-1 mb-3 border-b border-line">
        {(
          [
            ["tree", "Folders"],
            ["changes", `Changes (${changes.length})`],
            ["issues", `Notes (${conflicts.length + plan.warnings.length + plan.kept_files.length})`],
          ] as const
        ).map(([k, label]) => (
          <button key={k} className={`px-3 h-8 -mb-px border-b-2 ${tab === k ? "border-accent text-fg" : "border-transparent text-mute hover:text-fg"}`} onClick={() => setTab(k)}>
            {label}
          </button>
        ))}
      </div>

      {tab === "tree" && (
        <div className="grid grid-cols-2 gap-4">
          <div className="rounded-lg border border-line bg-bg p-3 h-[46vh] overflow-auto">
            <div className="text-xs text-mute mb-2">Now ({plan.stats.folders_before} folders)</div>
            <Tree node={plan.before} />
          </div>
          <div className="rounded-lg border border-accent/40 bg-bg p-3 h-[46vh] overflow-auto">
            <div className="text-xs text-accent mb-2">After ({plan.stats.folders_after} folders)</div>
            <Tree node={plan.after} />
          </div>
        </div>
      )}

      {tab === "changes" && (
        <div className="rounded-lg border border-line bg-bg h-[46vh] overflow-auto">
          {changes.length === 0 && <div className="p-6 text-mute">Everything is already where it should be.</div>}
          {changes.map((c) => (
            <div key={c.entry_id} className="grid grid-cols-[minmax(160px,1fr)_minmax(140px,1fr)_20px_minmax(140px,1fr)] gap-2 px-3 py-1.5 border-b border-line/50 items-center">
              <span className="truncate font-medium">{c.name}</span>
              <span className="truncate text-mute">{c.from_dir}</span>
              <ArrowRight size={13} className="text-accent" />
              <span className="truncate text-fg">
                {c.to_dir}
                {c.new_stem !== c.name && <span className="text-warn"> as "{c.new_stem}"</span>}
              </span>
            </div>
          ))}
        </div>
      )}

      {tab === "issues" && (
        <div className="rounded-lg border border-line bg-bg h-[46vh] overflow-auto p-3 space-y-4">
          {conflicts.length > 0 && (
            <section>
              <div className="text-warn font-medium mb-1">Name clashes (nothing is overwritten)</div>
              <ul className="list-disc pl-5 text-mute space-y-0.5">{conflicts.map((c) => <li key={c.entry_id}>{c.note}</li>)}</ul>
            </section>
          )}
          {plan.warnings.length > 0 && (
            <section>
              <div className="text-warn font-medium mb-1">Adjusted names</div>
              <ul className="list-disc pl-5 text-mute space-y-0.5">{plan.warnings.map((w) => <li key={w}>{w}</li>)}</ul>
            </section>
          )}
          {plan.kept_files.length > 0 && (
            <section>
              <div className="text-fg font-medium mb-1">Other files kept exactly where they are</div>
              <ul className="list-disc pl-5 text-mute space-y-0.5">{plan.kept_files.map((w) => <li key={w}>{w}</li>)}</ul>
            </section>
          )}
          {conflicts.length + plan.warnings.length + plan.kept_files.length === 0 && <div className="text-mute">No notes. Everything is straightforward.</div>}
        </div>
      )}
    </Modal>
  );
}
