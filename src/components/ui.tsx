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

// Muted, distinct hues per category for placeholders.
const HUES: Record<string, number> = {
  EQ: 205, Dynamics: 28, Saturation: 8, Reverb: 260, Delay: 180, Modulation: 300, "Pitch Correction": 330,
  "Stereo Imaging": 160, Mastering: 45, "Creative FX": 280, Restoration: 120, Metering: 95, Utility: 215,
  "Vocal Processing": 345, "Channel Strips": 35, Synthesizers: 190, Samplers: 230, "Keys and Pianos": 50,
  "Drums and Percussion": 15, Bass: 250, Guitars: 25, Orchestral: 140, Modular: 170, Romplers: 210, "Instrument Suites": 60,
};

export function CategoryIcon({ category, size = 16, className }: { category: string | null; size?: number; className?: string }) {
  const I = (category && ICONS[category]) || CircleHelp;
  return <I size={size} className={`flex-none ${className ?? ""}`} strokeWidth={1.75} />;
}

export function hueFor(category: string | null): number {
  if (!category) return 220;
  if (HUES[category] !== undefined) return HUES[category];
  let h = 0;
  for (const c of category) h = (h * 31 + c.charCodeAt(0)) % 360;
  return h;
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
  const h = hueFor(category);
  const initials = name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0]?.toUpperCase())
    .join("");
  if (tiny) {
    return (
      <div
        className="w-full h-full flex items-center justify-center text-[11px] font-semibold text-fg/70"
        style={{ background: `hsl(${h} 16% 22%)` }}
        title="No artwork in FL Studio for this entry"
      >
        {initials}
      </div>
    );
  }
  return (
    <div
      className="w-full h-full flex flex-col items-center justify-center gap-2"
      style={{ background: `linear-gradient(160deg, hsl(${h} 18% 24%), hsl(${h} 14% 17%))` }}
      title="No artwork in FL Studio for this entry. This is a CtrlRoom placeholder."
    >
      <CategoryIcon category={category} size={big ? 44 : 26} className="opacity-70" />
      <span className={`${big ? "text-2xl" : "text-sm"} font-semibold tracking-wide opacity-60`}>{initials}</span>
    </div>
  );
}

export function Toggle({ on, onChange, label, hint }: { on: boolean; onChange: (v: boolean) => void; label: string; hint?: string }) {
  return (
    <button type="button" className="flex items-start gap-3 text-left w-full py-1.5" onClick={() => onChange(!on)}>
      <span className="toggle mt-0.5" data-on={on} />
      <span>
        <span className="block text-fg">{label}</span>
        {hint && <span className="block text-xs text-mute mt-0.5">{hint}</span>}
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
    <div className="fixed inset-0 z-40 bg-black/60 flex items-center justify-center p-6" onMouseDown={onClose}>
      <div
        className="bg-side border border-line rounded-xl shadow-2xl flex flex-col max-h-full w-full"
        style={{ maxWidth: width }}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between px-5 h-12 border-b border-line flex-none">
          <h2 className="text-[15px] font-semibold">{title}</h2>
          <button className="btn btn-ghost !px-2" onClick={onClose} aria-label="Close">
            <X size={16} />
          </button>
        </div>
        <div className="overflow-auto p-5 min-h-0">{children}</div>
        {footer && <div className="flex items-center justify-end gap-2 px-5 py-3 border-t border-line flex-none">{footer}</div>}
      </div>
    </div>
  );
}

export function Pill({ children, tone = "mute" }: { children: ReactNode; tone?: "mute" | "ok" | "warn" | "bad" | "accent" }) {
  const c = {
    mute: "text-mute border-line",
    ok: "text-ok border-ok/40",
    warn: "text-warn border-warn/40",
    bad: "text-bad border-bad/40",
    accent: "text-accent border-accent/40",
  }[tone];
  return <span className={`inline-flex items-center gap-1 text-[11px] px-1.5 h-5 rounded border ${c}`}>{children}</span>;
}

export function confidenceTone(c: number, overridden: boolean): "ok" | "warn" | "bad" | "accent" {
  if (overridden) return "accent";
  if (c >= 0.85) return "ok";
  if (c >= 0.5) return "warn";
  return "bad";
}
