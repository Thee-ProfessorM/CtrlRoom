import { useEffect, useState } from "react";
import { Archive, CircleCheck, CircleAlert, FolderOpen, RotateCcw, ShieldCheck, Trash2, Undo2 } from "lucide-react";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { ask } from "@tauri-apps/plugin-dialog";
import type { BackupSummary, TxnReport } from "../api";
import { api, bytes, errText, when } from "../api";
import { Spinner, Pill } from "./ui";

export function BackupsView({ flRunning, onChanged, notify }: { flRunning: string[]; onChanged: (r?: TxnReport) => void; notify: (msg: string, tone?: "ok" | "bad") => void }) {
  const [list, setList] = useState<BackupSummary[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [checked, setChecked] = useState<Record<string, boolean>>({});

  const load = () => api.backups().then(setList).catch((e) => notify(errText(e), "bad"));
  useEffect(() => {
    load();
  }, []);

  const run = async (key: string, f: () => Promise<unknown>) => {
    setBusy(key);
    try {
      await f();
    } catch (e) {
      notify(errText(e), "bad");
    } finally {
      setBusy(null);
      load();
    }
  };

  const flBlock = flRunning.length > 0;

  return (
    <div className="flex-1 overflow-auto p-6">
      <div className="max-w-5xl">
        <div className="flex items-center gap-3 mb-1">
          <Archive size={20} className="text-accent" />
          <h1 className="text-lg font-semibold">Backups</h1>
        </div>
        <p className="text-mute mb-5 max-w-2xl">
          CtrlRoom backs up your whole Plugin database before every change. Backups are kept until you delete them. Restoring puts your Effects and Generators folders back exactly as they were. The Installed folder is never changed.
        </p>
        {flBlock && <div className="mb-4 rounded-lg border border-warn/50 bg-warn/10 text-warn px-3 py-2">Close FL Studio to undo or restore.</div>}
        <div className="flex gap-2 mb-5">
          <button
            className="btn btn-primary"
            disabled={!!busy || flBlock}
            onClick={async () => {
              if (!(await ask("Put your FL Studio folders back the way they were before the last change? A backup of the current state is made first.", { title: "Undo last organization", kind: "warning" }))) return;
              run("undo", async () => {
                const r = await api.undo();
                notify("Undone. Your previous folders are back.", "ok");
                onChanged(r);
              });
            }}
          >
            {busy === "undo" ? <Spinner /> : <Undo2 size={15} />} Undo last organization
          </button>
          <button className="btn" disabled={!!busy} onClick={() => run("backup", async () => { await api.createBackup(); notify("Backup created and checked.", "ok"); })}>
            {busy === "backup" ? <Spinner /> : <ShieldCheck size={15} />} Back up now
          </button>
        </div>

        {list === null ? (
          <Spinner />
        ) : list.length === 0 ? (
          <div className="rounded-lg border border-line p-6 text-mute">No backups yet. One is made automatically the first time you apply changes.</div>
        ) : (
          <div className="rounded-lg border border-line overflow-hidden">
            <div className="grid grid-cols-[1.3fr_1.6fr_80px_90px_100px_auto] gap-3 px-4 h-9 items-center bg-card text-[11px] text-mute">
              <span>Date</span>
              <span>Reason</span>
              <span>Files</span>
              <span>Size</span>
              <span>Check</span>
              <span />
            </div>
            {list.map((b) => (
              <div key={b.id} className="grid grid-cols-[1.3fr_1.6fr_80px_90px_100px_auto] gap-3 px-4 py-2 items-center border-t border-line">
                <span>{when(b.created_at)}</span>
                <span className="text-mute truncate" title={b.source_root}>{b.reason}</span>
                <span className="tabular-nums">{b.file_count}</span>
                <span className="tabular-nums text-mute">{bytes(b.total_bytes)}</span>
                <span>
                  {checked[b.id] === false ? (
                    <Pill tone="bad"><CircleAlert size={11} />Damaged</Pill>
                  ) : (
                    <Pill tone="ok"><CircleCheck size={11} />{checked[b.id] ? "Re-checked" : "Verified"}</Pill>
                  )}
                </span>
                <span className="flex gap-1.5 justify-end">
                  <button
                    className="btn"
                    disabled={!!busy || flBlock}
                    onClick={async () => {
                      if (!(await ask(`Restore the folders from ${when(b.created_at)}? Your current folders are backed up first.`, { title: "Restore backup", kind: "warning" }))) return;
                      run(b.id, async () => {
                        const r = await api.restoreBackup(b.id);
                        notify("Restored.", "ok");
                        onChanged(r);
                      });
                    }}
                  >
                    {busy === b.id ? <Spinner /> : <RotateCcw size={14} />} Restore
                  </button>
                  <button className="btn" disabled={!!busy} title="Check that every file in this backup is intact" onClick={() => run("v" + b.id, async () => setChecked({ ...checked, [b.id]: await api.verifyBackup(b.id) }))}>
                    {busy === "v" + b.id ? <Spinner /> : <ShieldCheck size={14} />}
                  </button>
                  <button className="btn" title="Show the backup folder" onClick={() => revealItemInDir(b.location).catch((e) => notify(errText(e), "bad"))}>
                    <FolderOpen size={14} />
                  </button>
                  <button
                    className="btn btn-danger"
                    disabled={!!busy}
                    title="Delete this backup"
                    onClick={async () => {
                      if (!(await ask("Delete this backup for good? This cannot be undone.", { title: "Delete backup", kind: "warning" }))) return;
                      run("d" + b.id, () => api.deleteBackup(b.id));
                    }}
                  >
                    <Trash2 size={14} />
                  </button>
                </span>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
