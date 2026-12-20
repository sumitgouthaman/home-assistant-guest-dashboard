import { useCallback, useEffect, useRef, useState, type PointerEvent } from 'react';
import { ChevronDown, ChevronUp, Square } from 'lucide-react';
import type { GuestDeviceView } from '../../shared/types';
import { useTouchOrMobile } from '../useTouchOrMobile';
import { BlindControlModal, BlindTile } from './BlindControlModal';

interface StandardBlindCardProps {
  device: GuestDeviceView;
  onAction: (action: string, params?: Record<string, unknown>) => void;
}

export function StandardBlindCard({ device, onAction }: StandardBlindCardProps) {
  const s = device.state;
  const available = s.available;
  const isCompact = useTouchOrMobile();
  const [modalOpen, setModalOpen] = useState(false);
  const trackRef = useRef<HTMLDivElement>(null);

  const [pos, setPos] = useState(s.position ?? 100);
  const [dragging, setDragging] = useState(false);
  const [tilt, setTilt] = useState(s.tilt_position ?? 50);
  const [draggingTilt, setDraggingTilt] = useState(false);

  useEffect(() => {
    if (!isCompact) {
      setModalOpen(false);
    }
  }, [isCompact]);

  useEffect(() => {
    if (!dragging && s.position !== undefined) {
      setPos(s.position);
    }
  }, [s.position, dragging]);

  useEffect(() => {
    if (!draggingTilt && s.tilt_position !== undefined) {
      setTilt(s.tilt_position);
    }
  }, [s.tilt_position, draggingTilt]);

  const closeModal = useCallback(() => setModalOpen(false), []);

  const pctFromClientY = (clientY: number) => {
    const rect = trackRef.current?.getBoundingClientRect();
    if (!rect || rect.height === 0) return pos;
    const rel = (rect.bottom - clientY) / rect.height;
    return Math.round(Math.max(0, Math.min(100, rel * 100)));
  };

  const handlePointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (!available || !s.supports_position) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
    setPos(pctFromClientY(e.clientY));
  };

  const handlePointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    setPos(pctFromClientY(e.clientY));
  };

  const handlePointerUp = (e: PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    setDragging(false);
    const finalPos = pctFromClientY(e.clientY);
    setPos(finalPos);
    onAction('set_position', { position: finalPos });
  };

  const handlePointerCancel = () => {
    if (!dragging) return;
    setDragging(false);
    if (s.position !== undefined) {
      setPos(s.position);
    }
  };

  const coveredPct = 100 - pos;
  const statusLabel = !available
    ? 'Unavailable'
    : pos >= 98
      ? 'Open'
      : pos <= 2
        ? 'Closed'
        : `${pos}% open`;
  const subtitle =
    available && s.supports_tilt ? `${statusLabel} · Tilt ${tilt}%` : statusLabel;

  const renderControls = (windowHeightClass: string) => (
    <>
      {/* Interactive vertical window frame */}
      <div
        ref={trackRef}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerCancel}
        style={{ touchAction: 'none' }}
        className={`relative ${windowHeightClass} w-full rounded-2xl overflow-hidden border-[3px] border-slate-300 dark:border-slate-700 select-none cursor-ns-resize bg-gradient-to-b from-sky-300 via-sky-100 to-amber-50 dark:from-slate-800 dark:via-indigo-950 dark:to-slate-900`}
      >
        {/* Subtle window mullions */}
        <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
          <div className="w-px h-full bg-white/40 dark:bg-white/10" />
        </div>
        <div className="pointer-events-none absolute inset-0 flex items-center">
          <div className="h-px w-full bg-white/40 dark:bg-white/10" />
        </div>

        {/* Shade fabric from top down to pos% */}
        <div
          className="absolute left-0 right-0 top-0 min-h-[12px] shade-pleats-light dark:shade-pleats-dark shadow-md transition-all"
          style={{
            height: `${coveredPct}%`,
            transitionDuration: dragging ? '0ms' : '220ms',
          }}
        >
          {/* Bottom bar handle */}
          <div className="absolute left-0 right-0 bottom-0 h-3 bg-slate-700 dark:bg-slate-200 flex items-center justify-center">
            <div className="w-10 h-1 rounded-full bg-white/80 dark:bg-slate-600" />
          </div>
        </div>
      </div>

      {s.supports_tilt && available && (
        <div className="space-y-1">
          <div className="flex items-center justify-between text-[11px] font-medium text-slate-500 dark:text-slate-400">
            <span>Tilt</span>
            <span className="font-mono">{tilt}%</span>
          </div>
          <input
            type="range"
            min={0}
            max={100}
            value={tilt}
            onPointerDown={() => setDraggingTilt(true)}
            onChange={(e) => setTilt(Number(e.target.value))}
            onPointerUp={(e) => {
              setDraggingTilt(false);
              onAction('set_tilt', {
                tilt_position: Number((e.target as HTMLInputElement).value),
              });
            }}
            className="w-full studio-slider"
            style={{
              background: `linear-gradient(to right, #0ea5e9 0%, #38bdf8 ${tilt}%, rgba(148,163,184,0.28) ${tilt}%)`,
            }}
            aria-label={`${device.display_name} tilt`}
          />
        </div>
      )}

      <div className="grid grid-cols-3 gap-2">
        <button
          type="button"
          disabled={!available}
          onClick={() => {
            setPos(100);
            onAction('open');
          }}
          className="min-h-[44px] rounded-xl text-xs font-medium bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200 inline-flex items-center justify-center gap-1"
        >
          <ChevronUp className="w-4 h-4" /> Open
        </button>
        <button
          type="button"
          disabled={!available}
          onClick={() => onAction('stop')}
          className="min-h-[44px] rounded-xl text-xs font-medium bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200 inline-flex items-center justify-center gap-1"
        >
          <Square className="w-3.5 h-3.5" /> Stop
        </button>
        <button
          type="button"
          disabled={!available}
          onClick={() => {
            setPos(0);
            onAction('close');
          }}
          className="min-h-[44px] rounded-xl text-xs font-medium bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200 inline-flex items-center justify-center gap-1"
        >
          <ChevronDown className="w-4 h-4" /> Close
        </button>
      </div>
    </>
  );

  if (isCompact) {
    return (
      <>
        <BlindTile
          displayName={device.display_name}
          subtitle={subtitle}
          badgeLabel="Roller"
          badgeTone="slate"
          available={available}
          preview={{ kind: 'roller', coveredPct }}
          onOpen={() => setModalOpen(true)}
        />
        {modalOpen && (
          <BlindControlModal
            displayName={device.display_name}
            subtitle={subtitle}
            badgeLabel="Roller"
            badgeTone="slate"
            available={available}
            onClose={closeModal}
          >
            {renderControls('h-64')}
          </BlindControlModal>
        )}
      </>
    );
  }

  return (
    <div
      className={`rounded-3xl p-4 border bg-white dark:bg-slate-900 border-slate-200/80 dark:border-slate-800 shadow-soft dark:shadow-soft-dark flex flex-col gap-3.5 ${
        !available ? 'opacity-50' : ''
      }`}
    >
      <div className="flex items-start justify-between gap-2">
        <div>
          <h3 className="font-semibold text-[15px] text-slate-900 dark:text-slate-100">
            {device.display_name}
          </h3>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5 tabular-nums">
            {subtitle}
          </p>
        </div>
        <span className="px-2 py-0.5 rounded-full text-[11px] font-medium bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300">
          Roller
        </span>
      </div>

      {renderControls('h-48')}
    </div>
  );
}
