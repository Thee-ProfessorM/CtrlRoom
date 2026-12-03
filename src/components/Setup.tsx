import { useEffect, useState } from "react";
import { FolderOpen, Search, CircleCheck } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import type { Candidate } from "../api";
import { api, errText } from "../api";
import { Spinner } from "./ui";

/** First launch: find FL Studio's plugin database. Nothing is changed here. */
export function Setup({ onReady }: { onReady: () => void }) {
  const [list, setList] = useState<Candidate[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.detect().then(setList).catch((e) => setError(errText(e)));
  }, []);

  const choose = async (path?: string) => {
    setError(null);
    try {
      const p = path ?? (await open({ directory: true, multiple: false, title: "Choose your FL Studio Plugin database folder" }));
      if (typeof p !== "string") return;
      setBusy(true);
      await api.setDbPath(p);
      await api.scan();
      onReady();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="h-full flex items-center justify-center p-8">
      <div className="w-full max-w-xl">
        <div className="flex items-center gap-3 mb-6">
          <img src="/app-icon.png" alt="" className="w-12 h-12" />
          <div>
            <h1 className="text-2xl font-semibold">Welcome to CtrlRoom</h1>
            <p className="text-mute">Let's find your FL Studio plugins. This only reads. Nothing changes yet.</p>
          </div>
        </div>
        <div className="rounded-xl border border-line bg-side p-5">
          <div className="flex items-center gap-2 mb-3 font-medium">
            <Search size={16} className="text-accent" /> Plugin databases found on this computer
          </div>
          {list === null && <Spinner />}
          {list?.length === 0 && (
            <p className="text-mute mb-2">
              None found in the usual places. Click "Choose folder" and pick the folder called <b className="text-fg">Plugin database</b>. It is usually in Documents &gt; Image-Line &gt; FL Studio &gt; Presets.
            </p>
          )}
          <div className="flex flex-col gap-2">
            {list?.map((c) => (
              <button key={c.path} disabled={busy} className="text-left rounded-lg border border-line p-3 hover:border-accent bg-card" onClick={() => choose(c.path)}>
                <div className="flex items-center gap-2">
                  <CircleCheck size={15} className="text-ok flex-none" />
                  <span className="truncate font-medium">{c.path}</span>
                </div>
                <div className="text-xs text-mute mt-1 ml-6">
                  {c.source} · {[c.has_effects && "Effects", c.has_generators && "Generators", c.has_installed && "Installed"].filter(Boolean).join(", ")}
                </div>
              </button>
            ))}
          </div>
          <div className="flex items-center gap-2 mt-4">
            <button className="btn" disabled={busy} onClick={() => choose()}>
              <FolderOpen size={14} /> Choose folder…
            </button>
            {busy && (
              <span className="flex items-center gap-2 text-mute">
                <Spinner /> Reading your plugins…
              </span>
            )}
          </div>
          {error && <div className="mt-3 text-bad">{error}</div>}
        </div>
      </div>
    </div>
  );
}
