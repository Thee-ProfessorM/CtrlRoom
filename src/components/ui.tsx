import { useEffect, useState, type ReactNode } from "react";
import {
  Activity,
  AudioWaveform,
  Boxes,
  Cable,
  CircleHelp,
  Disc3,
  Drum,
  Flame,
  Gauge,
  Guitar,
  Library,
  Loader2,
  Mic,
  MoveHorizontal,
  Music,
  Music2,
  Piano,
  Repeat,
  Rows3,
  Settings2,
  SlidersHorizontal,
  Sparkles,
  Waves,
  Wrench,
  X,
  type LucideIcon,
} from "lucide-react";
import { api } from "../api";

const ICONS: Record<string, LucideIcon> = {
  EQ: SlidersHorizontal,
  Dynamics: Gauge,
  Saturation: Flame,
  Reverb: Waves,
  Delay: Repeat,
  Modulation: AudioWaveform,
  "Pitch Correction": Music2,
  "Stereo Imaging": MoveHorizontal,
  Mastering: Disc3,
  "Creative FX": Sparkles,
  Restoration: Wrench,
  Metering: Activity,
  Utility: Settings2,
  "Vocal Processing": Mic,
  "Channel Strips": Rows3,
  Synthesizers: AudioWaveform,
  Samplers: Disc3,
  "Keys and Pianos": Piano,
  "Drums and Percussion": Drum,
  Bass: Guitar,
  Guitars: Guitar,
  Orchestral: Music,
  Modular: Cable,
  Romplers: Library,
  "Instrument Suites": Boxes,
};

export function CategoryIcon({ category, size = 16, className }: { category: string | null; size?: number; className?: string }) {
  const I = (category && ICONS[category]) || CircleHelp;
  return <I size={size} className={`flex-none ${className ?? ""}`} strokeWidth={1.5} />;
}

const cache = new Map<string, Promise<string | null>>();
export function invalidateThumb(id: string) {
  cache.delete(id);
}

function useThumb(id: string, enabled: boolean, version: number) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    if (!enabled) {
      setSrc(null);
      return;
    }
    let p = cache.get(id);
    if (!p) {
      p = api.thumbnail(id).catch(() => null);
      cache.set(id, p);
    }
    p.then((s) => live && setSrc(s));
    return () => {
      live = false;
    };
  }, [id, enabled, version]);
  return src;
}

/** Plugin artwork from FL Studio's database, or a clearly generic placeholder. */
export function Thumb({
  id,
  name,
  category,
  hasArt,
  version = 0,
  big = false,
  tiny = false,
}: {
  id: string;
  name: string;
  category: string | null;
  hasArt: boolean;
  version?: number;
  big?: boolean;
  tiny?: boolean;
}) {
  const src = useThumb(id, hasArt, version);
  if (src) {
    return <img src={src} alt="" className="w-full h-full object-contain" style={{ imageRendering: "auto" }} draggable={false} />;
  }
  // No artwork: a quiet neutral tile with the category icon. Color stays for real artwork.
  if (tiny) {
    return (
      <div className="w-full h-full flex items-center justify-center bg-card-hi text-dim" title="No artwork in FL Studio for this entry">
        <CategoryIcon category={category} size={16} />
      </div>
    );
  }
  return (
    <div
      className="w-full h-full flex items-center justify-center bg-[radial-gradient(ellipse_at_50%_40%,#25272b,#1a1b1e_70%)] text-dim"
      title={`No artwork in FL Studio for ${name}. This is a CtrlRoom placeholder.`}
    >
      <CategoryIcon category={category} size={big ? 40 : 28} />
    </div>
  );
}

export function Toggle({ on, onChange, label, hint }: { on: boolean; onChange: (v: boolean) => void; label: string; hint?: string }) {
  return (
    <button type="button" className="flex items-start gap-3 text-left w-full py-1.5" onClick={() => onChange(!on)}>
      <span className="toggle mt-0.5" data-on={on} />
      <span>
        <span className="block text-fg">{label}</span>
        {hint && <span className="block text-xs text-mute mt-1">{hint}</span>}
      </span>
    </button>
  );
}

export function Spinner({ size = 16 }: { size?: number }) {
  return <Loader2 size={size} className="spin text-accent" />;
}

export function Modal({
  title,
  onClose,
  children,
  footer,
  width = 760,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  width?: number;
}) {
  useEffect(() => {
    const k = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [onClose]);
  return (
    <div className="fixed inset-0 z-40 bg-black/65 flex items-center justify-center p-6" onMouseDown={onClose}>
      <div
        className="bg-side border border-line-hi rounded-2xl shadow-[0_24px_64px_rgb(0_0_0/0.5)] flex flex-col max-h-full w-full overflow-hidden"
        style={{ maxWidth: width }}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between pl-6 pr-3 h-14 border-b border-line flex-none">
          <h2 className="text-[15px] font-medium">{title}</h2>
          <button className="btn btn-ghost !px-2" onClick={onClose} aria-label="Close">
            <X size={16} />
          </button>
        </div>
        <div className="overflow-auto p-6 min-h-0">{children}</div>
        {footer && <div className="flex items-center justify-end gap-2 px-6 py-4 border-t border-line flex-none bg-bg/40">{footer}</div>}
      </div>
    </div>
  );
}

export function Pill({ children, tone = "mute" }: { children: ReactNode; tone?: "mute" | "ok" | "warn" | "bad" | "accent" }) {
  const c = {
    mute: "text-mute bg-card-hi",
    ok: "text-ok bg-ok/10",
    warn: "text-warn bg-warn/10",
    bad: "text-bad bg-bad/10",
    accent: "text-accent bg-accent/10",
  }[tone];
  return <span className={`inline-flex items-center gap-1 text-xs px-2 h-5 rounded-[4px] whitespace-nowrap ${c}`}>{children}</span>;
}

export function confidenceTone(c: number, overridden: boolean): "ok" | "warn" | "bad" | "accent" {
  if (overridden) return "accent";
  if (c >= 0.85) return "ok";
  if (c >= 0.5) return "warn";
  return "bad";
}
