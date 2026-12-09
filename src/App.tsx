import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Search,
  ScanLine,
  Wand2,
  Eye,
  HardDriveDownload,
  Settings,
  LayoutGrid,
  List,
  CircleAlert,
  CircleCheck,
  TriangleAlert,
  Database,
  LifeBuoy,
  X,
  Image as ImageIcon,
  Globe,
} from "lucide-react";
import type { CategoryRules, Collection, DuplicateGroup, Library, LibraryItem, Patch, Plan, Status, TxnReport } from "./api";
import { api, dawLabel, errText, when } from "./api";
import { isPending, matches, sortItems, type SortKey } from "./search";
import { Gallery } from "./components/Gallery";
import { Sidebar, type Section } from "./components/Sidebar";
import { Inspector } from "./components/Inspector";
import { PreviewDialog } from "./components/PreviewDialog";
import { BackupsView } from "./components/BackupsView";
import { DawSwitcher } from "./components/DawSwitcher";
import { DuplicatesView } from "./components/DuplicatesView";
import { SettingsDialog } from "./components/SettingsDialog";
import { Setup } from "./components/Setup";
import { ArtFinder } from "./components/ArtFinder";
import { UpdateBanner, useUpdates } from "./components/Updates";
import { LookupDialog } from "./components/LookupDialog";
import { UnusedView } from "./components/UnusedView";
import { Modal, Spinner, invalidateThumb } from "./components/ui";

type Toast = { id: number; text: string; tone: "ok" | "bad" };

export default function App() {
  const [status, setStatus] = useState<Status | null>(null);
  const [lib, setLib] = useState<Library | null>(null);
  const [rules, setRules] = useState<CategoryRules | null>(null);
  const [collections, setCollections] = useState<Collection[]>([]);
  const [dupes, setDupes] = useState<DuplicateGroup[]>([]);
  const [section, setSection] = useState<Section>({ type: "all" });
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<SortKey>("name");
  const [desc, setDesc] = useState(false);
  const [only, setOnly] = useState<"all" | "pending" | "uncategorized">("all");
  const [artQueue, setArtQueue] = useState<LibraryItem[] | null>(null);
  const [lookupItems, setLookupItems] = useState<LibraryItem[] | null>(null);
  const [view, setView] = useState<"grid" | "list">("grid");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [anchor, setAnchor] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [plan, setPlan] = useState<Plan | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [newCollection, setNewCollection] = useState<string | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [artVersion, setArtVersion] = useState<Record<string, number>>({});
  const searchRef = useRef<HTMLInputElement>(null);
  // Never install an update while CtrlRoom is scanning, planning or applying.
  const updates = useUpdates(!!busy || !!plan);

  const notify = useCallback((text: string, tone: "ok" | "bad" = "ok") => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, text, tone }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), tone === "bad" ? 9000 : 4000);
  }, []);

  const refreshStatus = useCallback(() => api.status().then(setStatus).catch(() => {}), []);

  const afterLibrary = useCallback((l: Library) => {
    setLib(l);
    api.duplicates().then(setDupes).catch(() => {});
  }, []);

  const scan = useCallback(async () => {
    setBusy("scan");
    try {
      const l = await api.scan();
      afterLibrary(l);
      if (!l.diff.first_scan && l.diff.new_entries.length > 0) notify(`${l.diff.new_entries.length} new plugin entries found. See Recently Added.`);
      refreshStatus();
    } catch (e) {
      notify(errText(e), "bad");
    } finally {
      setBusy(null);
    }
  }, [afterLibrary, notify, refreshStatus]);

  // Start-up.
  useEffect(() => {
    setTimeout(() => updates.runCheck(true), 4000);
    (async () => {
      const s = await api.status();
      setStatus(s);
      api.categories().then(setRules).catch(() => {});
      api.collections().then(setCollections).catch(() => {});
      api.settings().then((st) => st.view === "list" && setView("list")).catch(() => {});
      if (s.db_path && s.db_ok && s.pending_recovery.length === 0) await scan();
    })();
    const t = setInterval(refreshStatus, 5000);
    return () => clearInterval(t);
  }, []);

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const inField = (e.target as HTMLElement)?.closest("input,textarea,select");
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchRef.current?.focus();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a" && !inField) {
        e.preventDefault();
        setSelected(new Set(visible.map((i) => i.entry_id)));
      } else if (e.key === "Escape" && !inField) {
        setSelected(new Set());
      }
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  });

  const items = lib?.items ?? [];
  const matching = useMemo(() => {
    const inSection = (i: LibraryItem) => {
      switch (section.type) {
        case "favorites":
          return i.favorite;
        case "recent":
          return i.is_new;
        case "uncategorized":
          return !i.category;
        case "kind":
          return i.kind === section.kind;
        case "maker":
          return (i.manufacturer ?? "Unknown") === section.name;
        case "category":
          return i.kind === section.kind && i.category === section.name;
        case "collection":
          return i.collections.includes(section.id);
        default:
          return true;
      }
    };
    return items.filter((i) => inSection(i) && matches(i, query));
  }, [items, section, query]);
  const pendingCount = useMemo(() => matching.filter(isPending).length, [matching]);
  const uncatCount = useMemo(() => matching.filter((i) => !i.category).length, [matching]);
  const visible = useMemo(() => {
    const keep = only === "pending" ? isPending : only === "uncategorized" ? (i: LibraryItem) => !i.category : () => true;
    return sortItems(matching.filter(keep), section.type === "recent" ? "added" : sort, section.type === "recent" ? false : desc);
  }, [matching, only, section, sort, desc]);
  const openArtFinder = () => {
    const base = selected.size > 0 ? visible.filter((i) => selected.has(i.entry_id)) : visible.filter((i) => !i.has_thumbnail && !i.has_custom_artwork);
    if (base.length === 0) {
      notify("Every plugin in this list already has a picture. Select plugins first to replace theirs.");
      return;
    }
    setArtQueue(base);
  };
  const openLookup = () => {
    const pool = selected.size > 0 ? visible.filter((i) => selected.has(i.entry_id)) : visible;
    const unknown = pool.filter((i) => !i.category && !i.overridden);
    if (unknown.length === 0) {
      notify("Every plugin here already has a category.");
      return;
    }
    setLookupItems(unknown);
  };
  const onSort = (k: SortKey) => {
    if (k === sort) setDesc((d) => !d);
    else {
      setSort(k);
      setDesc(false);
    }
  };

  const selectedItems = useMemo(() => items.filter((i) => selected.has(i.entry_id)), [items, selected]);

  const onSelect = (id: string, m: { ctrl: boolean; shift: boolean }) => {
    if (m.shift && anchor) {
      const a = visible.findIndex((i) => i.entry_id === anchor);
      const b = visible.findIndex((i) => i.entry_id === id);
      if (a >= 0 && b >= 0) {
        const [lo, hi] = a < b ? [a, b] : [b, a];
        setSelected(new Set(visible.slice(lo, hi + 1).map((i) => i.entry_id)));
        return;
      }
    }
    if (m.ctrl) {
      const s = new Set(selected);
      s.has(id) ? s.delete(id) : s.add(id);
      setSelected(s);
    } else if (!selected.has(id) || selected.size > 1) {
      setSelected(new Set([id]));
    }
    setAnchor(id);
  };

  const patch = async (ids: string[], p: Patch) => {
    try {
      afterLibrary(await api.update(ids, p));
    } catch (e) {
      notify(errText(e), "bad");
    }
  };

  const onDrop = (ids: string[], target: Section) => {
    if (target.type === "category") {
      const ok = ids.filter((id) => items.find((i) => i.entry_id === id)?.kind === target.kind);
      if (ok.length < ids.length) notify("Instruments and effects stay in their own folders. Only matching ones were moved.", "bad");
      if (ok.length) patch(ok, { category: target.name }).then(() => notify(`${ok.length} moved to ${target.name} in the plan.`));
    } else if (target.type === "maker") {
      patch(ids, { manufacturer: target.name });
    } else if (target.type === "favorites") {
      patch(ids, { favorite: true });
    } else if (target.type === "collection") {
      api.setCollectionMembers(target.id, ids, []).then(setCollections).then(() => api.library().then(afterLibrary));
    }
  };

  const preview = async () => {
    setBusy("plan");
    try {
      setPlan(await api.plan());
      refreshStatus();
    } catch (e) {
      notify(errText(e), "bad");
    } finally {
      setBusy(null);
    }
  };

  const afterTxn = async (_r?: TxnReport) => {
    try {
      afterLibrary(await api.library());
    } catch {
      /* library may need a rescan */
    }
    refreshStatus();
  };

  if (!status) {
    return (
      <div className="h-full flex items-center justify-center">
        <Spinner size={24} />
      </div>
    );
  }

  if (status.pending_recovery.length > 0) {
    return (
      <Modal title="CtrlRoom was interrupted" onClose={() => {}} width={560} footer={
        <button
          className="btn btn-primary"
          disabled={busy === "recover"}
          onClick={async () => {
            setBusy("recover");
            try {
              const msgs = await api.recover();
              msgs.forEach((m) => notify(m));
              await refreshStatus();
              await scan();
            } catch (e) {
              notify(errText(e), "bad");
            } finally {
              setBusy(null);
            }
          }}
        >
          {busy === "recover" ? <Spinner /> : <LifeBuoy size={15} />} Recover now
        </button>
      }>
        <p className="text-mute">
          The last change to your FL Studio folders did not finish (for example the computer shut down). CtrlRoom will put your original folders back, or finish the cleanup if the change had completed. Your backup is safe either way.
        </p>
      </Modal>
    );
  }

  if (!status.db_path || !status.db_ok || !lib) {
    if (!status.db_path || !status.db_ok) {
      return (
        <Setup
          daw={status.daw}
          onReady={async () => {
            await refreshStatus();
            afterLibrary(await api.library());
          }}
        />
      );
    }
    return (
      <div className="h-full flex items-center justify-center gap-3 text-mute">
        <Spinner size={20} /> Reading your plugins…
      </div>
    );
  }

  const flRunning = status.fl_running;
  const canApply = status.can_apply !== false;
  const program = dawLabel(status.daw);
  const catOrder = {
    effect: status.layout.effect_categories.map((c) => c.name),
    generator: status.layout.generator_categories.map((c) => c.name),
  };
  const extraCats = {
    effect: [...new Set(items.filter((i) => i.kind === "effect" && i.category && !catOrder.effect.includes(i.category)).map((i) => i.category!))],
    generator: [...new Set(items.filter((i) => i.kind === "generator" && i.category && !catOrder.generator.includes(i.category)).map((i) => i.category!))],
  };
  const blockingProblems = lib.problems.filter((p) => p.blocking);
  const showMain = section.type !== "backups" && section.type !== "duplicates" && section.type !== "unused";
  const markRemove = async (ids: string[], remove: boolean) => {
    try {
      afterLibrary(await api.update(ids, { hidden: remove }));
    } catch (e) {
      notify(errText(e), "bad");
    }
  };

  return (
    <div className="h-full flex flex-col">
      {/* Toolbar */}
      <header className="h-[52px] flex-none flex items-center gap-2 px-3 bg-side border-b border-line">
        <div className="flex items-center gap-2 w-[218px] flex-none">
          <img src="/app-icon.png" alt="" className="w-7 h-7" />
          <span className="text-[15px] font-bold tracking-wide">
            Ctrl<span className="text-accent">Room</span>
          </span>
        </div>
        <DawSwitcher daw={status.daw ?? "fl_studio"} onError={(m) => notify(m, "bad")} />
        <div className="relative flex-1 max-w-[460px]">
          <Search size={15} className="absolute left-2.5 top-1/2 -translate-y-1/2 text-dim" />
          <input
            ref={searchRef}
            className="field !pl-8 !h-[32px]"
            placeholder='Search, e.g. "FabFilter EQ" or "tape saturation"'
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          {query && (
            <button className="absolute right-2 top-1/2 -translate-y-1/2 text-dim hover:text-fg" onClick={() => setQuery("")} aria-label="Clear search">
              <X size={14} />
            </button>
          )}
        </div>
        <div className="flex-1" />
        <button className="btn" onClick={scan} disabled={!!busy} title={`Read your ${program} plugins again (read only)`}>
          {busy === "scan" ? <Spinner /> : <ScanLine size={15} />} Scan Library
        </button>
        <button
          className="btn"
          disabled={!!busy}
          title="Re-run automatic identification. Your own corrections are kept."
          onClick={async () => {
            await scan();
            notify("Plugins identified again. Your own corrections were kept.");
          }}
        >
          <Wand2 size={15} /> Auto-Organize
        </button>
        {canApply ? (
          <>
            <button className="btn" onClick={preview} disabled={!!busy}>
              {busy === "plan" ? <Spinner /> : <Eye size={15} />} Preview Changes
            </button>
            <button className="btn btn-primary" onClick={preview} disabled={!!busy || lib.pending_changes === 0} title="Preview first, then apply">
              <HardDriveDownload size={15} /> Apply to FL Studio
            </button>
          </>
        ) : (
          <span className="text-xs text-mute px-2" title={`CtrlRoom sorts your ${program} plugins here. It never changes files in ${program}.`}>
            Browse only. {program} is never changed.
          </span>
        )}
        <button className="btn !px-2" onClick={() => setShowSettings(true)} aria-label="Settings" title="Settings">
          <Settings size={16} />
        </button>
      </header>

      <UpdateBanner u={updates} busy={!!busy || !!plan} />
      {flRunning.length > 0 && (
        <div className="flex-none flex items-center gap-2 px-4 h-8 bg-warn/10 border-b border-warn/30 text-warn text-xs">
          <TriangleAlert size={13} /> FL Studio is open. You can browse and plan, but close FL Studio before applying changes.
        </div>
      )}
      {blockingProblems.length > 0 && (
        <div className="flex-none flex items-center gap-2 px-4 h-8 bg-bad/10 border-b border-bad/30 text-bad text-xs truncate">
          <CircleAlert size={13} /> {blockingProblems.length} item(s) in your database need attention before CtrlRoom can apply changes: {blockingProblems[0].path}. {blockingProblems[0].message}
        </div>
      )}

      <div className="flex-1 flex min-h-0">
        <Sidebar
          items={items}
          section={section}
          onSection={(s) => {
            setSection(s);
            setSelected(new Set());
          }}
          collections={collections}
          categoryOrder={catOrder}
          onDrop={onDrop}
          onNewCollection={() => setNewCollection("")}
          duplicateCount={dupes.length}
          canApply={canApply}
        />

        <main className="flex-1 flex flex-col min-w-0">
          {showMain && (
            <div className="h-11 flex-none flex items-center gap-3 px-4 border-b border-line">
              <span className="font-semibold">{sectionTitle(section, collections)}</span>
              <span className="text-mute text-xs">{visible.length} plugins</span>
              {only !== "all" && (
                <button className="flex items-center gap-1 text-xs text-accent hover:text-fg" onClick={() => setOnly("all")} title="Show everything again">
                  Only {only === "pending" ? "pending changes" : "uncategorized"} <X size={12} />
                </button>
              )}
              {selected.size > 0 && (
                <span className="text-xs text-accent">
                  {selected.size} selected
                  <button className="ml-2 text-mute hover:text-fg" onClick={() => setSelected(new Set())}>clear</button>
                </span>
              )}
              {section.type === "recent" && visible.length > 0 && (
                <button className="btn !h-7 text-xs" onClick={() => api.markReviewed(visible.map((i) => i.entry_id)).then(afterLibrary)}>
                  Mark all as reviewed
                </button>
              )}
              <div className="flex-1" />
              <label className="text-xs text-mute">Sort</label>
              <select
                className="field !w-auto !h-7 !py-0"
                value={sort}
                onChange={(e) => {
                  setSort(e.target.value as SortKey);
                  setDesc(false);
                }}
              >
                <option value="name">Name (A to Z)</option>
                <option value="manufacturer">Manufacturer</option>
                <option value="category">Category</option>
                <option value="format">Format</option>
                <option value="status">Status</option>
                <option value="lastused">Last used</option>
                <option value="added">Date added</option>
                <option value="favorites">Favorites first</option>
              </select>
              <button className="btn !h-7 !px-2 text-xs" onClick={() => setDesc((d) => !d)} title="Flip the order">
                {desc ? "Z to A" : "A to Z"}
              </button>
              {visible.some((i) => !i.category && !i.overridden) && (
                <button className="btn !h-7 text-xs" onClick={openLookup} title="Search the web to work out what unknown plugins do">
                  <Globe size={14} /> Look up unknown
                </button>
              )}
              <button className="btn !h-7 text-xs" onClick={openArtFinder} title="Find a picture for each plugin that has none">
                <ImageIcon size={14} /> Find pictures
              </button>
              <div className="flex rounded-md border border-line overflow-hidden">
                {(["grid", "list"] as const).map((v) => (
                  <button
                    key={v}
                    className={`px-2 h-7 ${view === v ? "bg-card text-accent" : "text-mute hover:text-fg"}`}
                    onClick={() => {
                      setView(v);
                      api.setView(v).catch(() => {});
                    }}
                    aria-label={v === "grid" ? "Gallery view" : "List view"}
                  >
                    {v === "grid" ? <LayoutGrid size={15} /> : <List size={15} />}
                  </button>
                ))}
              </div>
            </div>
          )}
          {section.type === "backups" ? (
            <BackupsView flRunning={flRunning} onChanged={afterTxn} notify={notify} />
          ) : section.type === "unused" ? (
            <UnusedView items={items} onMark={markRemove} onLibrary={async () => afterLibrary(await api.library())} notify={notify} />
          ) : section.type === "duplicates" ? (
            <DuplicatesView
              groups={dupes}
              items={items}
              onMark={markRemove}
              notify={notify}
              onSelect={(ids) => {
                setSection({ type: "all" });
                setQuery("");
                setSelected(new Set(ids));
              }}
            />
          ) : (
            <Gallery items={visible} view={view} sort={sort} desc={desc} onSort={onSort} selected={selected} onSelect={onSelect} onFavorite={(i) => patch([i.entry_id], { favorite: !i.favorite })} artVersion={artVersion} />
          )}
        </main>

        {showMain && (
          <Inspector
            items={selectedItems}
            all={items}
            rules={rules}
            extraCategories={extraCats}
            mode={status.layout.mode}
            collections={collections}
            onPatch={patch}
            onReset={(ids) => api.reset(ids).then(afterLibrary).catch((e) => notify(errText(e), "bad"))}
            onArtwork={async (id, path) => {
              try {
                await api.setArtwork(id, path);
                invalidateThumb(id);
                setArtVersion((v) => ({ ...v, [id]: (v[id] ?? 0) + 1 }));
                afterLibrary(await api.library());
              } catch (e) {
                notify(errText(e), "bad");
              }
            }}
            onFindArt={(ids) => setArtQueue(items.filter((i) => ids.includes(i.entry_id)))}
            onCollection={(id, add, remove) =>
              api.setCollectionMembers(id, add, remove).then(setCollections).then(() => api.library().then(afterLibrary))
            }
            artVersion={artVersion}
          />
        )}
      </div>

      {/* Status bar */}
      <footer className="h-7 flex-none flex items-center gap-5 px-4 bg-side border-t border-line text-[11px] text-mute">
        <span>Total <b className="text-fg font-medium">{items.length}</b></span>
        <FootFilter on={only === "all"} onClick={() => setOnly("all")} label="Matching" count={matching.length} title="Show everything that matches your search" />
        {canApply && <FootFilter on={only === "pending"} onClick={() => setOnly(only === "pending" ? "all" : "pending")} label="Pending changes" count={pendingCount} tone={pendingCount ? "text-accent" : ""} title="Show only plugins that will move or be renamed" />}
        <FootFilter on={only === "uncategorized"} onClick={() => setOnly(only === "uncategorized" ? "all" : "uncategorized")} label="Uncategorized" count={uncatCount} tone={uncatCount ? "text-warn" : ""} title="Show only plugins with no category yet" />
        <span>Last scan {when(lib.last_scan)}</span>
        <span className="flex-1" />
        <span className="flex items-center gap-1.5 truncate max-w-[45%]" title={status.db_path ?? ""}>
          <Database size={12} />
          {status.db_ok ? <CircleCheck size={12} className="text-ok" /> : <CircleAlert size={12} className="text-bad" />}
          <span className="truncate">{status.db_path}</span>
        </span>
      </footer>

      {artQueue && (
        <ArtFinder
          queue={artQueue}
          artVersion={artVersion}
          onSaved={(id) => {
            invalidateThumb(id);
            setArtVersion((v) => ({ ...v, [id]: (v[id] ?? 0) + 1 }));
            api.library().then(afterLibrary).catch(() => {});
          }}
          onClose={() => {
            setArtQueue(null);
            api.library().then(afterLibrary).catch(() => {});
          }}
        />
      )}
      {lookupItems && rules && (
        <LookupDialog
          items={lookupItems}
          categories={{
            effect: rules.effect_categories.map((c) => c.name),
            generator: rules.generator_categories.map((c) => c.name),
          }}
          onClose={() => setLookupItems(null)}
          onUse={async (picks) => {
            try {
              const groups = new Map<string, string[]>();
              for (const p of picks) groups.set(p.category, [...(groups.get(p.category) ?? []), p.id]);
              let l: Library | null = null;
              for (const [category, ids] of groups) l = await api.update(ids, { category });
              if (l) afterLibrary(l);
              notify(`${picks.length} plugin${picks.length === 1 ? "" : "s"} sorted. Use Preview Changes to see them before anything moves.`);
            } catch (e) {
              notify(errText(e), "bad");
            }
          }}
        />
      )}
      {plan && <PreviewDialog plan={plan} flRunning={flRunning} onClose={() => setPlan(null)} onApplied={afterTxn} />}
      {showSettings && (
        <SettingsDialog
          status={status}
          onClose={() => setShowSettings(false)}
          updates={updates}
          busy={!!busy || !!plan}
          onLayout={async (l) => {
            afterLibrary(await api.setLayout(l));
            await refreshStatus();
          }}
          onDbChanged={async () => {
            await refreshStatus();
            await scan();
          }}
          notify={notify}
        />
      )}
      {newCollection !== null && (
        <Modal
          title="New collection"
          width={440}
          onClose={() => setNewCollection(null)}
          footer={
            <>
              <button className="btn" onClick={() => setNewCollection(null)}>Cancel</button>
              <button
                className="btn btn-primary"
                disabled={!newCollection.trim()}
                onClick={async () => {
                  setCollections(await api.createCollection(newCollection.trim(), [...selected]));
                  afterLibrary(await api.library());
                  setNewCollection(null);
                }}
              >
                Create{selected.size ? ` with ${selected.size} selected` : ""}
              </button>
            </>
          }
        >
          <input autoFocus className="field" placeholder="For example: Vocal Chain" value={newCollection} onChange={(e) => setNewCollection(e.target.value)} />
          <p className="text-xs text-mute mt-2">Collections live in CtrlRoom only. They do not change your FL Studio folders.</p>
        </Modal>
      )}

      <div className="fixed bottom-10 right-4 z-50 flex flex-col gap-2 items-end">
        {toasts.map((t) => (
          <div key={t.id} className={`max-w-md rounded-lg border px-3 py-2 shadow-lg bg-side ${t.tone === "bad" ? "border-bad/60 text-bad" : "border-ok/50 text-fg"}`}>
            {t.text}
          </div>
        ))}
      </div>
    </div>
  );
}

function FootFilter({ on, onClick, label, count, tone = "", title }: { on: boolean; onClick: () => void; label: string; count: number; tone?: string; title: string }) {
  return (
    <button
      className={`h-5 px-2 -mx-1 rounded flex items-center gap-1 ${on ? "bg-accent/15 text-fg ring-1 ring-accent/50" : "hover:bg-card hover:text-fg"}`}
      onClick={onClick}
      title={title}
      aria-pressed={on}
    >
      {label} <b className={`font-medium ${tone || "text-fg"}`}>{count}</b>
    </button>
  );
}

function sectionTitle(s: Section, collections: Collection[]): string {
  switch (s.type) {
    case "all":
      return "All Plugins";
    case "favorites":
      return "Favorites";
    case "recent":
      return "Recently Added";
    case "uncategorized":
      return "Uncategorized";
    case "kind":
      return s.kind === "effect" ? "Effects" : "Instruments";
    case "maker":
      return s.name;
    case "category":
      return s.name;
    case "unused":
      return "Not Used Lately";
    case "collection":
      return collections.find((c) => c.id === s.id)?.name ?? "Collection";
    default:
      return "";
  }
}
