import { useEffect, useState, type MouseEvent, type PointerEvent } from "react";
import { cancelSnip, onSnipReset, submitSnipRegion } from "../ipc";

interface DragState {
  startX: number;
  startY: number;
  currX: number;
  currY: number;
}

function clampPoint(e: PointerEvent<HTMLDivElement>) {
  return {
    x: Math.min(Math.max(e.clientX, 0), window.innerWidth),
    y: Math.min(Math.max(e.clientY, 0), window.innerHeight),
  };
}

export function SnipOverlay() {
  const [drag, setDrag] = useState<DragState | null>(null);

  function cancel() {
    setDrag(null);
    void cancelSnip().catch(() => {});
  }

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setDrag(null);
        void cancelSnip().catch(() => {});
      }
    };
    window.addEventListener("keydown", onKey);
    onSnipReset(() => setDrag(null))
      .then((u) => {
        if (cancelled) {
          u();
        } else {
          unlisten = u;
        }
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      window.removeEventListener("keydown", onKey);
      unlisten?.();
    };
  }, []);

  function onPointerDown(e: PointerEvent<HTMLDivElement>) {
    if (e.button === 2) {
      cancel();
      return;
    }
    if (e.button !== 0) return;
    const pt = clampPoint(e);
    e.currentTarget.setPointerCapture(e.pointerId);
    setDrag({
      startX: pt.x,
      startY: pt.y,
      currX: pt.x,
      currY: pt.y,
    });
  }

  function onPointerMove(e: PointerEvent<HTMLDivElement>) {
    if (!drag) return;
    const pt = clampPoint(e);
    setDrag((d) => (d ? { ...d, currX: pt.x, currY: pt.y } : null));
  }

  function onPointerUp(e: PointerEvent<HTMLDivElement>) {
    if (!drag) return;
    const pt = clampPoint(e);
    const x = Math.min(drag.startX, pt.x);
    const y = Math.min(drag.startY, pt.y);
    const width = Math.abs(pt.x - drag.startX);
    const height = Math.abs(pt.y - drag.startY);
    setDrag(null);
    if (width < 5 || height < 5) {
      return;
    }
    void submitSnipRegion(x, y, width, height).catch(() => {});
  }

  function onContextMenu(e: MouseEvent<HTMLDivElement>) {
    e.preventDefault();
    cancel();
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
      onPointerCancel={() => setDrag(null)}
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
