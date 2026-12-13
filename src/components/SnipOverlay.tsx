import { useEffect, useState, type MouseEvent, type PointerEvent } from "react";
import { cancelSnip, submitSnipRegion } from "../ipc";

interface DragState {
  startX: number;
  startY: number;
  currX: number;
  currY: number;
}

export function SnipOverlay() {
  const [drag, setDrag] = useState<DragState | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void cancelSnip();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  function onPointerDown(e: PointerEvent<HTMLDivElement>) {
    if (e.button === 2) {
      void cancelSnip();
      return;
    }
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setDrag({
      startX: e.clientX,
      startY: e.clientY,
      currX: e.clientX,
      currY: e.clientY,
    });
  }

  function onPointerMove(e: PointerEvent<HTMLDivElement>) {
    if (!drag) return;
    setDrag((d) => (d ? { ...d, currX: e.clientX, currY: e.clientY } : null));
  }

  function onPointerUp(e: PointerEvent<HTMLDivElement>) {
    if (!drag) return;
    const x = Math.min(drag.startX, e.clientX);
    const y = Math.min(drag.startY, e.clientY);
    const width = Math.abs(e.clientX - drag.startX);
    const height = Math.abs(e.clientY - drag.startY);
    setDrag(null);
    if (width < 5 || height < 5) {
      return;
    }
    void submitSnipRegion(x, y, width, height);
  }

  function onContextMenu(e: MouseEvent<HTMLDivElement>) {
    e.preventDefault();
    void cancelSnip();
  }

  const rect = drag
    ? {
        x: Math.min(drag.startX, drag.currX),
        y: Math.min(drag.startY, drag.currY),
        w: Math.abs(drag.currX - drag.startX),
        h: Math.abs(drag.currY - drag.startY),
      }
    : null;

  const dpr = window.devicePixelRatio || 1;
  const physW = rect ? Math.round(rect.w * dpr) : 0;
  const physH = rect ? Math.round(rect.h * dpr) : 0;

  return (
    <div
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onContextMenu={onContextMenu}
      className="fixed inset-0 select-none cursor-crosshair bg-black/25"
    >
      <div className="pointer-events-none absolute top-4 left-1/2 -translate-x-1/2 rounded-full border border-white/15 bg-slate-950/85 px-3 py-1 text-xs text-slate-200 shadow-lg">
        Drag to snip &middot; Esc or Right-click to cancel
      </div>
      {rect && rect.w > 0 && rect.h > 0 && (
        <div
          style={{
            left: rect.x,
            top: rect.y,
            width: rect.w,
            height: rect.h,
            boxShadow: "0 0 0 9999px rgba(0, 0, 0, 0.38)",
          }}
          className="pointer-events-none absolute border-2 border-sky-400 bg-transparent"
        >
          <span className="absolute -top-6 left-0 whitespace-nowrap rounded bg-slate-950/90 px-1.5 py-0.5 font-mono text-[11px] text-sky-300 border border-sky-400/35">
            {physW} &times; {physH} px
          </span>
        </div>
      )}
    </div>
  );
}
