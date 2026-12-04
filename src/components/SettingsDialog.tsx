import { useEffect, useState } from "react";
import { FolderOpen, Plus, Trash2, Save, Upload } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type { Candidate, FolderDef, Kind, LayoutSettings, Mode, Status } from "../api";
import { api, errText, FOLDER_ICONS } from "../api";
import { Modal, Toggle, Spinner } from "./ui";
import { UpdatesSection, type Updates } from "./Updates";

const MODES: { id: Mode; title: string; text: string; example: string }[] = [
  { id: "category", title: "Category", text: "Folders by type of plugin.", example: "Effects / 02 - Dynamics / The Glue" },
  { id: "manufacturer", title: "Manufacturer", text: "Folders by the company that made it.", example: "Effects / FabFilter / Pro-Q 4" },
  { id: "hybrid", title: "Hybrid", text: "Category first, then manufacturer.", example: "Effects / 02 - Dynamics / Cytomic / The Glue" },
  { id: "custom", title: "Custom", text: "Your own folder for each category or plugin.", example: "Effects / Mixing / Drum Bus / The Glue" },
];

export function SettingsDialog({
  status,
  onClose,
  onLayout,
  onDbChanged,
  notify,
  updates,
  busy,
}: {
  status: Status;
  onClose: () => void;
  onLayout: (l: LayoutSettings) => Promise<void>;
  onDbChanged: () => void;
  notify: (m: string, tone?: "ok" | "bad") => void;
  updates: Updates;
  busy: boolean;
}) {
  const [layout, setLayout] = useState<LayoutSettings>(status.layout);
  const [kind, setKind] = useState<Kind>("effect");
  const [candidates, setCandidates] = useState<Candidate[] | null>(null);
  const [profiles, setProfiles] = useState<[string, LayoutSettings][]>([]);
  const [profileName, setProfileName] = useState("");
  const [saving, setSaving] = useState(false);
  const dirty = JSON.stringify(layout) !== JSON.stringify(status.layout);

  useEffect(() => {
    api.profiles().then(setProfiles).catch(() => {});
  }, []);

  const cats = kind === "effect" ? layout.effect_categories : layout.generator_categories;
  const setCats = (c: FolderDef[]) => setLayout(kind === "effect" ? { ...layout, effect_categories: c } : { ...layout, generator_categories: c });
  const folder = (d: FolderDef) => {
    const icon = layout.icons && FOLDER_ICONS[d.name] ? `${FOLDER_ICONS[d.name]} ` : "";
    return layout.numbered ? `${String(d.number).padStart(2, "0")} - ${icon}${d.name}` : `${icon}${d.name}`;
  };
  const keepFav = layout.keep_folders.some((k) => k.toUpperCase() === "FAVORITES");

  const save = async () => {
    setSaving(true);
    try {
      await onLayout(layout);
      notify("Settings saved. The preview now uses them.", "ok");
      onClose();
    } catch (e) {
      notify(errText(e), "bad");
    } finally {
      setSaving(false);
    }
  };

  const pickDb = async (path?: string) => {
    try {
      const p = path ?? (await open({ directory: true, multiple: false, title: "Choose your FL Studio Plugin database folder" }));
      if (typeof p !== "string") return;
      const c = await api.setDbPath(p);
      notify(`Using ${c.path}`, "ok");
      onDbChanged();
    } catch (e) {
      notify(errText(e), "bad");
    }
  };

  return (
    <Modal
      title="Settings"
      onClose={onClose}
      width={880}
      footer={
        <>
          <span className="mr-auto text-xs text-mute">Changing settings only changes the preview. Your FL Studio folders change when you apply.</span>
          <button className="btn" onClick={onClose}>Cancel</button>
          <button className="btn btn-primary" disabled={!dirty || saving} onClick={save}>
            {saving ? <Spinner /> : null} Save
          </button>
        </>
      }
    >
      <section className="mb-6">
        <h3 className="font-semibold mb-2">FL Studio plugin database</h3>
        <div className="flex gap-2 items-center">
          <div className="field flex-1 truncate !bg-card">{status.db_path ?? "Not chosen yet"}</div>
          <button className="btn" onClick={() => pickDb()}><FolderOpen size={14} /> Choose…</button>
          <button className="btn" onClick={() => api.detect().then(setCandidates)}>Find automatically</button>
        </div>
        {candidates && (
          <div className="mt-2 flex flex-col gap-1">
            {candidates.length === 0 && <div className="text-mute text-xs">No database found automatically. Use Choose… and pick the folder named "Plugin database".</div>}
            {candidates.map((c) => (
              <button key={c.path} className="text-left rounded border border-line px-3 py-2 hover:border-accent" onClick={() => pickDb(c.path)}>
                <div className="truncate">{c.path}</div>
                <div className="text-[11px] text-mute">{c.source}</div>
              </button>
            ))}
          </div>
        )}
      </section>

      <section className="mb-6">
        <h3 className="font-semibold mb-2">How to organize</h3>
        <div className="grid grid-cols-4 gap-2">
          {MODES.map((m) => (
            <button
              key={m.id}
              className={`text-left rounded-lg border p-3 ${layout.mode === m.id ? "border-accent bg-accent/10" : "border-line hover:border-[#4a505a]"}`}
              onClick={() => setLayout({ ...layout, mode: m.id })}
            >
              <div className="font-semibold">{m.title}</div>
              <div className="text-xs text-mute mt-1">{m.text}</div>
              <div className="text-[11px] text-dim mt-2 font-mono break-words">{m.example}</div>
            </button>
          ))}
        </div>
        <div className="grid grid-cols-2 gap-x-6 mt-3">
          <Toggle on={layout.numbered} onChange={(v) => setLayout({ ...layout, numbered: v })} label="Number the category folders" hint='Keeps your order in FL Studio, like "01 - EQ".' />
          <Toggle on={layout.icons} onChange={(v) => setLayout({ ...layout, icons: v })} label="Put icons on the folders" hint='Like "01 - 🎛️ EQ". Shows in FL Studio too.' />
          <Toggle
            on={keepFav}
            onChange={(v) => setLayout({ ...layout, keep_folders: v ? [...layout.keep_folders, "FAVORITES"] : layout.keep_folders.filter((k) => k.toUpperCase() !== "FAVORITES") })}
            label="Leave my FAVORITES folder alone"
            hint="Plugins in a folder called FAVORITES (with or without an icon) stay where they are."
          />
          <Toggle on={layout.strip_prefixes} onChange={(v) => setLayout({ ...layout, strip_prefixes: v })} label='Remove name prefixes like "COMP "' hint="Once a plugin sits in a category folder, the prefix is not needed. Renames the entry." />
          <Toggle on={layout.subcategory_folders} onChange={(v) => setLayout({ ...layout, subcategory_folders: v })} label="Add subcategory folders" hint="For example Dynamics / FET. Makes menus one level deeper." />
          <Toggle on={layout.include_empty} onChange={(v) => setLayout({ ...layout, include_empty: v })} label="Create empty category folders" hint="Off: only folders that have plugins." />
        </div>
      </section>

      <section className="mb-6">
        <div className="flex items-center mb-2">
          <h3 className="font-semibold">Categories and folder names</h3>
          <div className="ml-auto flex gap-1">
            {(["effect", "generator"] as Kind[]).map((k) => (
              <button key={k} className={`btn !h-7 ${kind === k ? "!border-accent text-accent" : ""}`} onClick={() => setKind(k)}>
                {k === "effect" ? "Effects" : "Instruments"}
              </button>
            ))}
          </div>
        </div>
        <div className="rounded-lg border border-line divide-y divide-line">
          {cats.map((c, i) => (
            <div key={i} className="grid grid-cols-[64px_1fr_1fr_32px] gap-2 px-3 py-1.5 items-center">
              <input className="field !py-1 tabular-nums" type="number" min={0} max={98} value={c.number} onChange={(e) => setCats(cats.map((x, j) => (j === i ? { ...x, number: Number(e.target.value) } : x)))} />
              <input className="field !py-1" value={c.name} onChange={(e) => setCats(cats.map((x, j) => (j === i ? { ...x, name: e.target.value } : x)))} />
              {layout.mode === "custom" ? (
                <input
                  className="field !py-1"
                  placeholder={`Folder, e.g. Mixing/${c.name}`}
                  value={layout.custom_paths[c.name] ?? ""}
                  onChange={(e) => setLayout({ ...layout, custom_paths: { ...layout.custom_paths, [c.name]: e.target.value } })}
                />
              ) : (
                <span className="text-xs text-dim font-mono truncate">{folder(c)}</span>
              )}
              <button className="text-dim hover:text-bad" onClick={() => setCats(cats.filter((_, j) => j !== i))} aria-label="Remove category">
                <Trash2 size={14} />
              </button>
            </div>
          ))}
          <div className="grid grid-cols-[64px_1fr_1fr_32px] gap-2 px-3 py-1.5 items-center">
            <input className="field !py-1 tabular-nums" type="number" value={layout.uncategorized.number} onChange={(e) => setLayout({ ...layout, uncategorized: { ...layout.uncategorized, number: Number(e.target.value) } })} />
            <input className="field !py-1" value={layout.uncategorized.name} onChange={(e) => setLayout({ ...layout, uncategorized: { ...layout.uncategorized, name: e.target.value } })} />
            <span className="text-xs text-dim">For anything not identified</span>
            <span />
          </div>
        </div>
        <button className="btn mt-2" onClick={() => setCats([...cats, { name: "New Category", number: Math.max(0, ...cats.map((c) => c.number)) + 1 }])}>
          <Plus size={14} /> Add category
        </button>
      </section>

      <section className="mb-6">
        <h3 className="font-semibold mb-2">Layout profiles</h3>
        <p className="text-xs text-mute mb-2">Save this setup under a name (for example "Mixing" or "Beat Production") and switch back to it later. Switching only changes the preview until you apply.</p>
        <div className="flex gap-2 mb-2">
          <input className="field" placeholder="Profile name" value={profileName} onChange={(e) => setProfileName(e.target.value)} />
          <button
            className="btn"
            disabled={!profileName.trim()}
            onClick={async () => {
              await api.saveProfile(profileName.trim(), layout);
              setProfiles(await api.profiles());
              setProfileName("");
              notify("Profile saved.", "ok");
            }}
          >
            <Save size={14} /> Save as profile
          </button>
        </div>
        {profiles.map(([name, l]) => (
          <div key={name} className="flex items-center gap-2 py-1">
            <span className="flex-1">{name}</span>
            <span className="text-xs text-dim capitalize">{l.mode}</span>
            <button className="btn !h-7" onClick={() => setLayout(l)}><Upload size={13} /> Load</button>
            <button className="btn !h-7 btn-danger" onClick={async () => { await api.deleteProfile(name); setProfiles(await api.profiles()); }}><Trash2 size={13} /></button>
          </div>
        ))}
      </section>

      <UpdatesSection u={updates} busy={busy} />

      <section>
        <h3 className="font-semibold mb-2">Backups and app data</h3>
        <div className="flex gap-2 items-center mb-2">
          <span className="w-28 text-mute">Backups</span>
          <div className="field flex-1 truncate !bg-card">{status.backups_dir}</div>
          <button
            className="btn"
            onClick={async () => {
              const p = await open({ directory: true, multiple: false, title: "Choose where CtrlRoom keeps backups" });
              if (typeof p === "string") {
                await api.setBackupsDir(p).catch((e) => notify(errText(e), "bad"));
                notify("Backup folder changed. New backups go there.", "ok");
                onDbChanged();
              }
            }}
          >
            Change…
          </button>
        </div>
        <div className="flex gap-2 items-center">
          <span className="w-28 text-mute">App data</span>
          <div className="field flex-1 truncate !bg-card">{status.data_dir}</div>
          <button className="btn" onClick={() => revealItemInDir(status.data_dir)}><FolderOpen size={14} /></button>
        </div>
        <div className="text-[11px] text-dim mt-3">CtrlRoom {status.version}. Runs fully offline. No account needed.</div>
      </section>
    </Modal>
  );
}
