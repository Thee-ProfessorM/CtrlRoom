import { useState } from "react";
import type { Daw } from "../api";
import { api, DAWS, errText } from "../api";

/** Pick which music program CtrlRoom works with. Each one keeps its own sorting. */
export function DawSwitcher({ daw, onError }: { daw: Daw; onError?: (msg: string) => void }) {
  const [busy, setBusy] = useState(false);
  return (
    <select
      className="field !h-[30px] !w-auto !py-0 text-[13px]"
      value={daw}
      disabled={busy}
      aria-label="Music program"
      title="Which music program to show plugins for"
      onChange={async (e) => {
        setBusy(true);
        try {
          await api.setDaw(e.target.value as Daw);
          window.location.reload();
        } catch (err) {
          onError?.(errText(err));
          setBusy(false);
        }
      }}
    >
      {DAWS.map((d) => (
        <option key={d.key} value={d.key}>
          {d.label}
        </option>
      ))}
    </select>
  );
}
