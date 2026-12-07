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
  ArrowDownWideNarrow,
  ArrowUpWideNarrow,
} from "lucide-react";
import type { CategoryRules, Collection, DuplicateGroup, Library, LibraryItem, Patch, Plan, Status, TxnReport } from "./api";
import { api, errText, when } from "./api";
import { isPending, matches, sortItems, type SortKey } from "./search";
import { Gallery } from "./components/Gallery";
import { Sidebar, type Section } from "./components/Sidebar";
import { Inspector } from "./components/Inspector";
import { PreviewDialog } from "./components/PreviewDialog";
import { BackupsView } from "./components/BackupsView";
import { DuplicatesView } from "./components/DuplicatesView";
import { SettingsDialog } from "./components/SettingsDialog";
import { Setup } from "./components/Setup";
import { ArtFinder } from "./components/ArtFinder";
import { UpdateBanner, useUpdates } from "./components/Updates";
import { LookupDialog } from "./components/LookupDialog";
import { UnusedView } from "./components/UnusedView";
import { Modal, Spinner, invalidateThumb } from "./components/ui";

const IS_MAC = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform || navigator.userAgent);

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
          onReady={async () => {
            await refreshStatus();
            afterLibrary(await api.library());
          }}
        />
      );
    }
    return (
      <div className="h-full flex items-center justify-center gap-3 text-mute">
        <Spinner size={20} /> Reading your plugins
      </div>
    );
  }

  const flRunning = status.fl_running;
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
      <header className="h-14 flex-none flex items-center gap-2 pl-4 pr-3 bg-side border-b border-line">
        <div className="flex items-center gap-2.5 w-[232px] flex-none">
          <img src="/app-icon.png" alt="" className="w-7 h-7" />
          <span className="text-[15px] font-semibold">
            Ctrl<span className="text-accent">Room</span>
          </span>
        </div>
        <div className="relative flex-1 max-w-[440px] min-w-[200px]">
          <Search size={16} strokeWidth={1.5} className="absolute left-3 top-1/2 -translate-y-1/2 text-dim pointer-events-none" />
          <input
            ref={searchRef}
            className="field !pl-9 !pr-16 !h-9 !bg-bg"
            placeholder="Search plugins"
            aria-label="Search plugins. For example FabFilter EQ or tape saturation"
            title='Try "FabFilter EQ" or "tape saturation"'
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          {query ? (
            <button className="absolute right-1.5 top-1/2 -translate-y-1/2 w-7 h-7 flex items-center justify-center rounded-md text-dim hover:text-fg hover:bg-card" onClick={() => setQuery("")} aria-label="Clear search">
              <X size={14} strokeWidth={1.5} />
            </button>
          ) : (
            <span className="keycap absolute right-2 top-1/2 -translate-y-1/2 pointer-events-none">{IS_MAC ? "⌘ F" : "Ctrl F"}</span>
          )}
        </div>
        <div className="flex-1" />
        <button className="btn btn-ghost" onClick={scan} disabled={!!busy} title="Read your FL Studio plugin database again (read only)">
          {busy === "scan" ? <Spinner /> : <ScanLine size={16} strokeWidth={1.5} />} Scan Library
        </button>
        <button
          className="btn btn-ghost"
          disabled={!!busy}
          title="Re-run automatic identification. Your own corrections are kept."
          onClick={async () => {
            await scan();
            notify("Plugins identified again. Your own corrections were kept.");
          }}
        >
          <Wand2 size={16} strokeWidth={1.5} /> Auto-Organize
        </button>
        <span className="w-px h-6 bg-line mx-1" aria-hidden />
        <button className="btn" onClick={preview} disabled={!!busy}>
          {busy === "plan" ? <Spinner /> : <Eye size={16} strokeWidth={1.5} />} Preview Changes
        </button>
        <button className="btn btn-primary" onClick={preview} disabled={!!busy || lib.pending_changes === 0} title="Preview first, then apply">
          <HardDriveDownload size={16} strokeWidth={1.75} /> Apply to FL Studio
          {lib.pending_changes > 0 && <span className="font-mono text-xs tabular-nums px-1.5 h-5 leading-5 rounded-[4px] bg-black/15">{lib.pending_changes}</span>}
        </button>
        <button className="btn btn-ghost !w-9 !px-0 justify-center" onClick={() => setShowSettings(true)} aria-label="Settings" title="Settings">
          <Settings size={18} strokeWidth={1.5} />
        </button>
      </header>

      <UpdateBanner u={updates} busy={!!busy || !!plan} />
      {flRunning.length > 0 && (
        <div className="flex-none flex items-center gap-2 px-4 h-9 bg-warn/10 border-b border-warn/25 text-warn text-xs" role="status">
          <TriangleAlert size={14} strokeWidth={1.5} /> FL Studio is open. You can browse and plan, but close FL Studio before applying changes.
        </div>
      )}
      {blockingProblems.length > 0 && (
        <div className="flex-none flex items-center gap-2 px-4 h-9 bg-bad/10 border-b border-bad/25 text-bad text-xs truncate" role="alert">
          <CircleAlert size={14} strokeWidth={1.5} className="flex-none" /> {blockingProblems.length} item(s) in your database need attention before CtrlRoom can apply changes: {blockingProblems[0].path}. {blockingProblems[0].message}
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
        />

        <main className="flex-1 flex flex-col min-w-0">
          {showMain && (
            <div className="h-14 flex-none flex items-center gap-2 px-6 border-b border-line">
              <h1 className="text-[15px] font-medium whitespace-nowrap truncate min-w-0">{sectionTitle(section, collections)}</h1>
              <span className="meta whitespace-nowrap ml-1">{visible.length}</span>
              {only !== "all" && (
                <button className="ml-2 flex items-center gap-1.5 h-6 pl-2 pr-1.5 rounded-md bg-accent/10 text-xs text-accent whitespace-nowrap hover:bg-accent/20" onClick={() => setOnly("all")} title="Show everything again">
                  Only {only === "pending" ? "pending changes" : "uncategorized"} <X size={12} strokeWidth={1.5} />
                </button>
              )}
              {selected.size > 0 && (
                <span className="ml-2 flex items-center gap-1 h-6 pl-2 pr-1 rounded-md bg-card-hi text-xs whitespace-nowrap">
                  <span className="font-mono tabular-nums text-accent">{selected.size}</span> selected
                  <button className="w-5 h-5 flex items-center justify-center rounded text-dim hover:text-fg" onClick={() => setSelected(new Set())} aria-label="Clear selection" title="Clear selection">
                    <X size={12} strokeWidth={1.5} />
                  </button>
                </span>
              )}
              {section.type === "recent" && visible.length > 0 && (
                <button className="btn !h-8 ml-2" onClick={() => api.markReviewed(visible.map((i) => i.entry_id)).then(afterLibrary)}>
                  Mark all as reviewed
                </button>
              )}
              <div className="flex-1" />
              {visible.some((i) => !i.category && !i.overridden) && (
                <button className="btn btn-ghost !h-8 !px-2.5" onClick={openLookup} title="Search the web to work out what unknown plugins do">
                  <Globe size={16} strokeWidth={1.5} /> Look up unknown
                </button>
              )}
              <button className="btn btn-ghost !h-8 !px-2.5" onClick={openArtFinder} title="Find a picture for each plugin that has none">
                <ImageIcon size={16} strokeWidth={1.5} /> Find pictures
              </button>
              <span className="w-px h-5 bg-line mx-1" aria-hidden />
              <div className="flex items-center">
                <select
                  className="field !w-auto !h-8 !rounded-r-none"
                  aria-label="Sort by"
                  value={sort}
                  onChange={(e) => {
                    setSort(e.target.value as SortKey);
                    setDesc(false);
                  }}
                >
                  <option value="name">Name</option>
                  <option value="manufacturer">Manufacturer</option>
                  <option value="category">Category</option>
                  <option value="format">Format</option>
                  <option value="status">Status</option>
                  <option value="lastused">Last used</option>
                  <option value="added">Date added</option>
                  <option value="favorites">Favorites first</option>
                </select>
                <button
                  className="btn !h-8 !w-8 !px-0 justify-center !rounded-l-none -ml-px"
                  onClick={() => setDesc((d) => !d)}
                  title={desc ? "Reversed order. Click to flip back." : "Normal order. Click to flip."}
                  aria-label="Flip the order"
                  aria-pressed={desc}
                >
                  {desc ? <ArrowUpWideNarrow size={16} strokeWidth={1.5} /> : <ArrowDownWideNarrow size={16} strokeWidth={1.5} />}
                </button>
              </div>
              <div className="flex p-0.5 rounded-lg bg-bg border border-line" role="group" aria-label="View">
                {(["grid", "list"] as const).map((v) => (
                  <button
                    key={v}
                    className={`w-8 h-7 flex items-center justify-center rounded-md ${view === v ? "bg-card-hi text-fg" : "text-dim hover:text-fg"}`}
                    onClick={() => {
                      setView(v);
                      api.setView(v).catch(() => {});
                    }}
                    aria-label={v === "grid" ? "Gallery view" : "List view"}
                    aria-pressed={view === v}
                    title={v === "grid" ? "Gallery view" : "List view"}
                  >
                    {v === "grid" ? <LayoutGrid size={16} strokeWidth={1.5} /> : <List size={16} strokeWidth={1.5} />}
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
      <footer className="h-8 flex-none flex items-center gap-4 px-4 bg-side border-t border-line text-xs text-mute">
        <span>Total <b className="font-mono font-normal tabular-nums text-fg">{items.length}</b></span>
        <FootFilter on={only === "all"} onClick={() => setOnly("all")} label="Matching" count={matching.length} title="Show everything that matches your search" />
        <FootFilter on={only === "pending"} onClick={() => setOnly(only === "pending" ? "all" : "pending")} label="Pending changes" count={pendingCount} tone={pendingCount ? "text-accent" : ""} title="Show only plugins that will move or be renamed" />
        <FootFilter on={only === "uncategorized"} onClick={() => setOnly(only === "uncategorized" ? "all" : "uncategorized")} label="Uncategorized" count={uncatCount} tone={uncatCount ? "text-warn" : ""} title="Show only plugins with no category yet" />
        <span className="text-dim">Last scan {when(lib.last_scan)}</span>
        <span className="flex-1" />
        <span className="flex items-center gap-1.5 truncate max-w-[45%] text-dim" title={status.db_path ?? ""}>
          <Database size={14} strokeWidth={1.5} className="flex-none" />
          {status.db_ok ? <CircleCheck size={14} strokeWidth={1.5} className="text-ok flex-none" aria-label="Found" /> : <CircleAlert size={14} strokeWidth={1.5} className="text-bad flex-none" aria-label="Problem" />}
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

      <div className="fixed bottom-12 right-4 z-50 flex flex-col gap-2 items-end" aria-live="polite">
        {toasts.map((t) => (
          <div key={t.id} className="max-w-md flex items-start gap-2.5 rounded-xl border border-line-hi px-4 py-3 shadow-[0_12px_32px_rgb(0_0_0/0.45)] bg-card-hi leading-5" role={t.tone === "bad" ? "alert" : "status"}>
            {t.tone === "bad" ? <CircleAlert size={16} strokeWidth={1.5} className="text-bad flex-none mt-0.5" /> : <CircleCheck size={16} strokeWidth={1.5} className="text-ok flex-none mt-0.5" />}
            <span>{t.text}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

function FootFilter({ on, onClick, label, count, tone = "", title }: { on: boolean; onClick: () => void; label: string; count: number; tone?: string; title: string }) {
  return (
    <button
      className={`h-6 px-2 rounded-md flex items-center gap-1.5 ${on ? "bg-card-hi text-fg" : "hover:bg-card hover:text-fg"}`}
      onClick={onClick}
      title={title}
      aria-pressed={on}
    >
      {label} <b className={`font-mono font-normal tabular-nums ${tone || "text-fg"}`}>{count}</b>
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
