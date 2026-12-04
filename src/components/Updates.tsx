import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { Download, RefreshCw, X } from "lucide-react";
import { errText } from "../api";
import { Spinner } from "./ui";

type State =
  | { s: "idle" }
  | { s: "checking" }
  | { s: "none" }
  | { s: "ready"; update: Update }
  | { s: "downloading"; got: number; total: number | null }
  | { s: "restarting" }
  | { s: "error"; text: string };

/** Shared update logic: check GitHub, then download, verify the signature, install and restart. */
export function useUpdates(busy: boolean) {
  const [st, setSt] = useState<State>({ s: "idle" });
  const [version, setVersion] = useState("");
  useEffect(() => {
    getVersion().then(setVersion).catch(() => {});
  }, []);

  const runCheck = async (quiet: boolean) => {
    setSt({ s: "checking" });
    try {
      const u = await check({ timeout: 20000 });
      setSt(u ? { s: "ready", update: u } : { s: "none" });
    } catch (e) {
      setSt(quiet ? { s: "idle" } : { s: "error", text: `Could not check for updates. ${errText(e)}` });
    }
  };

  const install = async () => {
    if (st.s !== "ready" || busy) return;
    const u = st.update;
    let got = 0;
    let total: number | null = null;
    setSt({ s: "downloading", got, total });
    try {
      await u.downloadAndInstall((ev) => {
        if (ev.event === "Started") total = ev.data.contentLength ?? null;
        if (ev.event === "Progress") got += ev.data.chunkLength;
        setSt({ s: "downloading", got, total });
      });
      setSt({ s: "restarting" });
      await relaunch();
    } catch (e) {
      setSt({ s: "error", text: `The update did not install. Your current version still works. ${errText(e)}` });
    }
  };

  return { st, version, runCheck, install };
}

export type Updates = ReturnType<typeof useUpdates>;

function pct(got: number, total: number | null) {
  return total ? ` ${Math.min(100, Math.round((got / total) * 100))}%` : "";
}

/** Thin bar at the top of the window when a new version is out. */
export function UpdateBanner({ u, busy }: { u: Updates; busy: boolean }) {
  const [hidden, setHidden] = useState(false);
  const { st } = u;
  if (hidden || !(st.s === "ready" || st.s === "downloading" || st.s === "restarting")) return null;
  return (
    <div className="flex-none flex items-center gap-3 px-4 h-9 bg-accent/10 border-b border-accent/30 text-xs">
      <Download size={14} className="text-accent" />
      {st.s === "ready" && (
        <>
          <span>
            CtrlRoom {st.update.version} is ready. You have {u.version}.
          </span>
          <button className="btn btn-primary !h-6 text-xs" disabled={busy} onClick={u.install} title={busy ? "Wait for CtrlRoom to finish first" : "Download, install and restart"}>
            Update now
          </button>
          <span className="flex-1" />
          <button className="text-mute hover:text-fg" onClick={() => setHidden(true)} aria-label="Later">
            <X size={14} />
          </button>
        </>
      )}
      {st.s === "downloading" && (
        <span className="flex items-center gap-2">
          <Spinner size={13} /> Downloading the update{pct(st.got, st.total)}…
        </span>
      )}
      {st.s === "restarting" && (
        <span className="flex items-center gap-2">
          <Spinner size={13} /> Installing. CtrlRoom will open again in a moment.
        </span>
      )}
    </div>
  );
}

/** Updates section for the Settings window. */
export function UpdatesSection({ u, busy }: { u: Updates; busy: boolean }) {
  const { st } = u;
  return (
    <section className="mb-6">
      <h3 className="font-semibold mb-2">Updates</h3>
      <div className="text-sm text-mute mb-3">
        You have CtrlRoom {u.version || "…"}. CtrlRoom checks for a new version when it opens. Updates are checked for a CtrlRoom signature before they install, and your settings, pictures and backups stay.
      </div>
      <div className="flex items-center gap-3 flex-wrap">
        <button className="btn" onClick={() => u.runCheck(false)} disabled={st.s === "checking" || st.s === "downloading" || st.s === "restarting"}>
          {st.s === "checking" ? <Spinner size={14} /> : <RefreshCw size={14} />} Check for updates
        </button>
        {st.s === "none" && <span className="text-sm text-ok">You have the newest version.</span>}
        {st.s === "ready" && (
          <button className="btn btn-primary" onClick={u.install} disabled={busy}>
            <Download size={14} /> Install {st.update.version} and restart
          </button>
        )}
        {st.s === "downloading" && <span className="text-sm flex items-center gap-2"><Spinner size={13} /> Downloading{pct(st.got, st.total)}…</span>}
        {st.s === "restarting" && <span className="text-sm">Installing. CtrlRoom will open again.</span>}
        {st.s === "error" && <span className="text-sm text-warn">{st.text}</span>}
      </div>
      {st.s === "ready" && st.update.body && <div className="mt-3 text-xs text-mute whitespace-pre-wrap">{st.update.body}</div>}
    </section>
  );
}
