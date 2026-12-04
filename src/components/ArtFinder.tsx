import { useCallback, useEffect, useState } from "react";
import { Check, ChevronLeft, Globe, Search, SkipForward } from "lucide-react";
import type { ArtCandidate, LibraryItem } from "../api";
import { api, errText } from "../api";
import { Modal, Spinner, Thumb } from "./ui";

/**
 * Picture finder, like a box art scraper. Goes through plugins one at a time, searches
 * the web for the plugin name, and saves a picture only when the user picks one.
 */
export function ArtFinder({
  queue,
  onClose,
  onSaved,
  artVersion,
}: {
  queue: LibraryItem[];
  onClose: () => void;
  onSaved: (id: string) => void;
  artVersion: Record<string, number>;
}) {
  const [pos, setPos] = useState(0);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<ArtCandidate[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [saving, setSaving] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(0);
  const item = queue[pos];

  const search = useCallback(async (id: string, q?: string) => {
    setBusy(true);
    setError(null);
    setResults(null);
    try {
      const r = await api.artSearch(id, q);
      setQuery(r.query);
      setResults(r.candidates);
      if (r.candidates.length === 0) setError("No pictures found. Try different words, like the maker and plugin name.");
    } catch (e) {
      setResults([]);
      setError(`${errText(e)} Check your internet connection and try again.`);
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    if (item) search(item.entry_id);
  }, [item, search]);

  const next = () => setPos((p) => p + 1);

  const pick = async (c: ArtCandidate) => {
    if (!item) return;
    setSaving(c.image_url);
    setError(null);
    try {
      await api.artAccept(item.entry_id, [c.image_url, ...(c.preview_url ? [c.preview_url] : [])]);
      onSaved(item.entry_id);
      setSaved((n) => n + 1);
      next();
    } catch (e) {
      setError(`${errText(e)} Try another picture.`);
    } finally {
      setSaving(null);
    }
  };

  const done = !item;
  return (
    <Modal
      title="Find plugin pictures"
      onClose={onClose}
      width={880}
      footer={
        done ? (
          <button className="btn btn-primary" onClick={onClose}>Close</button>
        ) : (
          <>
            <span className="text-xs text-mute mr-auto">
              Plugin {pos + 1} of {queue.length}. {saved} picture{saved === 1 ? "" : "s"} saved.
            </span>
            <button className="btn" disabled={pos === 0 || !!saving} onClick={() => setPos((p) => p - 1)}>
              <ChevronLeft size={14} /> Back
            </button>
            <button className="btn" disabled={!!saving} onClick={next}>
              <SkipForward size={14} /> Skip
            </button>
          </>
        )
      }
    >
      {done ? (
        <div className="py-10 text-center">
          <Check size={28} className="mx-auto text-ok mb-3" />
          <div className="text-[15px] font-semibold">All done</div>
          <div className="text-mute mt-1">
            {saved} new picture{saved === 1 ? "" : "s"} saved. You can change any of them later in the side panel.
          </div>
        </div>
      ) : (
        <div className="flex flex-col gap-4">
          <p className="text-xs text-mute flex items-start gap-2">
            <Globe size={13} className="flex-none mt-0.5" />
            CtrlRoom searches the web for the plugin's name. Click the picture that matches. Nothing is saved until you pick one, and your plugins and FL Studio files are not touched.
          </p>
          <div className="flex items-center gap-3">
            <div className="w-16 h-16 rounded-md overflow-hidden border border-line flex-none">
              <Thumb id={item.entry_id} name={item.display_name} category={item.category} hasArt={item.has_thumbnail || item.has_custom_artwork} version={artVersion[item.entry_id] ?? 0} />
            </div>
            <div className="min-w-0">
              <div className="font-semibold truncate">{item.display_name}</div>
              <div className="text-xs text-mute truncate">
                {item.manufacturer ?? "Unknown maker"} · {item.category ?? "Uncategorized"}
              </div>
            </div>
          </div>
          <form
            className="flex gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              search(item.entry_id, query);
            }}
          >
            <input className="field flex-1" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Search words" />
            <button className="btn" type="submit" disabled={busy}>
              <Search size={14} /> Search again
            </button>
          </form>
          {error && <div className="text-xs text-warn">{error}</div>}
          {busy || !results ? (
            <div className="h-56 flex items-center justify-center gap-2 text-mute">
              <Spinner /> Searching…
            </div>
          ) : (
            <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-3">
              {results.map((c) => (
                <Choice key={c.image_url} c={c} saving={saving === c.image_url} disabled={!!saving} onPick={() => pick(c)} />
              ))}
            </div>
          )}
        </div>
      )}
    </Modal>
  );
}

function Choice({ c, saving, disabled, onPick }: { c: ArtCandidate; saving: boolean; disabled: boolean; onPick: () => void }) {
  const [src, setSrc] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let live = true;
    const urls = [c.preview_url, c.image_url].filter((u): u is string => !!u);
    (async () => {
      for (const u of urls) {
        try {
          const s = await api.artPreview(u);
          if (live) setSrc(s);
          return;
        } catch {
          /* try the next link */
        }
      }
      if (live) setFailed(true);
    })();
    return () => {
      live = false;
    };
  }, [c]);
  if (failed) return null;
  let host = "";
  try {
    host = new URL(c.page_url ?? c.image_url).hostname.replace(/^www\./, "");
  } catch {
    /* keep empty */
  }
  return (
    <button
      className="group rounded-lg border border-line hover:border-accent bg-card overflow-hidden text-left disabled:opacity-60"
      onClick={onPick}
      disabled={disabled}
      title={c.title ?? "Use this picture"}
    >
      <div className="h-[120px] bg-bg flex items-center justify-center relative">
        {src ? <img src={src} alt="" className="w-full h-full object-contain" draggable={false} /> : <Spinner />}
        {saving && (
          <div className="absolute inset-0 bg-black/50 flex items-center justify-center">
            <Spinner />
          </div>
        )}
      </div>
      <div className="px-2 py-1.5 text-[11px] text-mute truncate group-hover:text-fg">{host || c.source}</div>
    </button>
  );
}
