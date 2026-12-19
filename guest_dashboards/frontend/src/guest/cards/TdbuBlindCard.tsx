import { useEffect, useRef, useState, type PointerEvent } from 'react';
import { GripHorizontal, Square } from 'lucide-react';
import { clampTdbu, describeTdbu } from '../../shared/tdbu';
import type { GuestDeviceView } from '../../shared/types';

interface TdbuBlindCardProps {
  device: GuestDeviceView;
  onAction: (action: string, params?: Record<string, unknown>) => void;
}

type DragMode = 'top' | 'bottom' | 'band' | null;

export function TdbuBlindCard({ device, onAction }: TdbuBlindCardProps) {
  const s = device.state;
  const available = s.available;
  const windowRef = useRef<HTMLDivElement>(null);

  const [rails, setRails] = useState<{ top: number; bottom: number }>(() =>
    clampTdbu(s.top_position ?? 100, s.bottom_position ?? 0)
  );
  const [dragMode, setDragMode] = useState<DragMode>(null);
  const dragOrigin = useRef<{
    startY: number;
    startTop: number;
    startBottom: number;
  }>({ startY: 0, startTop: 100, startBottom: 0 });
  const latestRails = useRef(rails);
  latestRails.current = rails;

  useEffect(() => {
    if (!dragMode && s.top_position !== undefined && s.bottom_position !== undefined) {
      setRails(clampTdbu(s.top_position, s.bottom_position));
    }
  }, [s.top_position, s.bottom_position, dragMode]);

  const pctFromClientY = (clientY: number) => {
    const rect = windowRef.current?.getBoundingClientRect();
    if (!rect || rect.height === 0) return 50;
    const rel = (rect.bottom - clientY) / rect.height;
    return Math.round(Math.max(0, Math.min(100, rel * 100)));
  };

  const beginDrag = (mode: DragMode, e: PointerEvent<HTMLElement>) => {
    if (!available || !mode) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragMode(mode);
    dragOrigin.current = {
      startY: e.clientY,
      startTop: rails.top,
      startBottom: rails.bottom,
    };
  };

  const handleMove = (e: PointerEvent<HTMLElement>) => {
    if (!dragMode) return;
    const rect = windowRef.current?.getBoundingClientRect();
    if (!rect || rect.height === 0) return;

    if (dragMode === 'top') {
      const nextTop = pctFromClientY(e.clientY);
      setRails(clampTdbu(nextTop, dragOrigin.current.startBottom));
    } else if (dragMode === 'bottom') {
      const nextBottom = pctFromClientY(e.clientY);
      setRails(clampTdbu(dragOrigin.current.startTop, nextBottom));
    } else if (dragMode === 'band') {
      const deltaPct = ((dragOrigin.current.startY - e.clientY) / rect.height) * 100;
      const width = dragOrigin.current.startTop - dragOrigin.current.startBottom;
      let nextBottom = dragOrigin.current.startBottom + deltaPct;
      nextBottom = Math.max(0, Math.min(100 - width, nextBottom));
      const b = Math.round(nextBottom);
      setRails({ bottom: b, top: b + width });
    }
  };

  const endDrag = () => {
    if (!dragMode) return;
    const final = latestRails.current;
    setDragMode(null);
    onAction('set_tdbu', { top: final.top, bottom: final.bottom });
  };

  const applyPreset = (top: number, bottom: number) => {
    setRails({ top, bottom });
    onAction('set_tdbu', { top, bottom });
  };

  const width = Math.max(0, rails.top - rails.bottom);
  const label = !available ? 'Unavailable' : describeTdbu(rails.top, rails.bottom);
  const isPrivacy = rails.bottom <= 2 && rails.top >= 45 && rails.top <= 55;
  const isOpen = width <= 2;
  const isClosed = width >= 98;

  // Handle positions inside window (visual offset clamped so handles stay reachable even at 0% or 100%)
  const visualHeightPct = Math.max(0, rails.top - rails.bottom);

  return (
    <div
      className={`rounded-3xl p-4 border bg-white dark:bg-slate-900 border-slate-200/80 dark:border-slate-800 shadow-soft dark:shadow-soft-dark flex flex-col gap-3.5 ${
        !available ? 'opacity-50' : ''
      }`}
    >
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <h3 className="font-semibold text-[15px] text-slate-900 dark:text-slate-100 truncate">
            {device.display_name}
          </h3>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5 tabular-nums">
            {available ? `${label} · Top ${rails.top}% · Bottom ${rails.bottom}%` : 'Unavailable'}
          </p>
        </div>
        <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold uppercase tracking-wide bg-sky-50 text-sky-700 dark:bg-sky-500/15 dark:text-sky-300 shrink-0">
          TDBU
        </span>
      </div>

      {/* Hero interactive dual-rail window frame */}
      <div
        ref={windowRef}
        style={{ touchAction: 'none' }}
        className="relative h-56 w-full rounded-2xl overflow-hidden border-[3px] border-slate-300 dark:border-slate-700 select-none bg-gradient-to-b from-sky-400 via-sky-200 to-amber-50 dark:from-slate-900 dark:via-indigo-950 dark:to-slate-900"
      >
        {/* Subtle sun / moon glow */}
        <div className="pointer-events-none absolute top-4 right-5 w-10 h-10 rounded-full bg-amber-100/80 blur-sm dark:bg-indigo-200/20" />

        {/* Architectural window mullions */}
        <div className="pointer-events-none absolute inset-0 flex justify-center">
          <div className="w-[2px] h-full bg-white/45 dark:bg-white/10" />
        </div>
        <div className="pointer-events-none absolute inset-0 flex items-center">
          <div className="h-[2px] w-full bg-white/45 dark:bg-white/10" />
        </div>

        {/* Draggable cellular fabric band between bottom% and top% */}
        <div
          onPointerDown={(e) => beginDrag('band', e)}
          onPointerMove={handleMove}
          onPointerUp={endDrag}
          onPointerCancel={endDrag}
          className="absolute left-0 right-0 shade-pleats-light dark:shade-pleats-dark shadow-lg cursor-grab active:cursor-grabbing flex items-center justify-center transition-all"
          style={{
            bottom: `${rails.bottom}%`,
            height: `${visualHeightPct}%`,
            transitionDuration: dragMode ? '0ms' : '240ms',
          }}
        >
          {width >= 18 && (
            <div className="px-2.5 py-1 rounded-full bg-slate-900/10 dark:bg-slate-900/25 backdrop-blur-[2px] text-[11px] font-semibold text-slate-700 flex items-center gap-1 pointer-events-none">
              <GripHorizontal className="w-3.5 h-3.5 opacity-70" />
              {width}%
            </div>
          )}
        </div>

        {/* Top Rail Handle */}
        <button
          type="button"
          aria-label={`${device.display_name} top rail`}
          onPointerDown={(e) => beginDrag('top', e)}
          onPointerMove={handleMove}
          onPointerUp={endDrag}
          onPointerCancel={endDrag}
          className="absolute left-0 right-0 h-8 -translate-y-1/2 flex items-center justify-center cursor-ns-resize z-20 transition-all group"
          style={{
            bottom: `calc(${rails.top}% - 16px)`,
            transitionDuration: dragMode ? '0ms' : '240ms',
          }}
        >
          <span className="w-full h-3 bg-slate-800 dark:bg-slate-100 shadow-md flex items-center justify-center group-active:scale-y-125 transition-transform">
            <span className="w-12 h-1 rounded-full bg-white/85 dark:bg-slate-700" />
          </span>
        </button>

        {/* Bottom Rail Handle */}
        <button
          type="button"
          aria-label={`${device.display_name} bottom rail`}
          onPointerDown={(e) => beginDrag('bottom', e)}
          onPointerMove={handleMove}
          onPointerUp={endDrag}
          onPointerCancel={endDrag}
          className="absolute left-0 right-0 h-8 translate-y-1/2 flex items-center justify-center cursor-ns-resize z-20 transition-all group"
          style={{
            bottom: `calc(${rails.bottom}% + 16px)`,
            transitionDuration: dragMode ? '0ms' : '240ms',
          }}
        >
          <span className="w-full h-3 bg-sky-700 dark:bg-sky-400 shadow-md flex items-center justify-center group-active:scale-y-125 transition-transform">
            <span className="w-12 h-1 rounded-full bg-white/90 dark:bg-slate-900" />
          </span>
        </button>

        {/* Live floating tooltip during drag */}
        {dragMode && (
          <div className="pointer-events-none absolute top-2.5 left-1/2 -translate-x-1/2 px-2.5 py-1 rounded-full bg-slate-900/85 text-white text-[11px] font-medium tabular-nums shadow z-30">
            Top {rails.top}% · Bottom {rails.bottom}%
          </div>
        )}
      </div>

      {/* One-tap presets */}
      <div className="grid grid-cols-4 gap-1.5">
        <button
          type="button"
          disabled={!available}
          onClick={() => applyPreset(100, 100)}
          className={`min-h-[44px] rounded-xl text-xs font-medium transition-colors ${
            isOpen
              ? 'bg-sky-600 text-white'
              : 'bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200'
          }`}
        >
          Open
        </button>
        <button
          type="button"
          disabled={!available}
          onClick={() => applyPreset(50, 0)}
          className={`min-h-[44px] rounded-xl text-xs font-medium transition-colors ${
            isPrivacy
              ? 'bg-sky-600 text-white'
              : 'bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200'
          }`}
        >
          Privacy
        </button>
        <button
          type="button"
          disabled={!available}
          onClick={() => applyPreset(100, 0)}
          className={`min-h-[44px] rounded-xl text-xs font-medium transition-colors ${
            isClosed
              ? 'bg-sky-600 text-white'
              : 'bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200'
          }`}
        >
          Closed
        </button>
        <button
          type="button"
          disabled={!available}
          onClick={() => onAction('stop')}
          className="min-h-[44px] rounded-xl text-xs font-medium bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200 inline-flex items-center justify-center gap-1"
          aria-label="Stop"
        >
          <Square className="w-3.5 h-3.5" /> Stop
        </button>
      </div>
    </div>
  );
}
