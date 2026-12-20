import { useEffect, useRef, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { SlidersHorizontal, X } from 'lucide-react';

export type BlindMiniPreview =
  | { kind: 'tdbu'; top: number; bottom: number }
  | { kind: 'roller'; coveredPct: number };

interface BlindTileProps {
  displayName: string;
  subtitle: string;
  badgeLabel: 'TDBU' | 'Roller';
  badgeTone?: 'sky' | 'slate';
  available: boolean;
  preview: BlindMiniPreview;
  onOpen: () => void;
}

export function BlindTile({
  displayName,
  subtitle,
  badgeLabel,
  badgeTone = 'slate',
  available,
  preview,
  onOpen,
}: BlindTileProps) {
  const badgeClasses =
    badgeTone === 'sky'
      ? 'bg-sky-50 text-sky-700 dark:bg-sky-500/15 dark:text-sky-300'
      : 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300';

  return (
    <button
      type="button"
      disabled={!available}
      onClick={onOpen}
      aria-haspopup="dialog"
      className={`w-full text-left rounded-3xl p-4 border transition-all active:scale-[0.98] flex items-center justify-between gap-3.5 min-h-[80px] ${
        !available
          ? 'opacity-50 cursor-not-allowed bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800'
          : 'bg-white dark:bg-slate-900 border-slate-200/80 dark:border-slate-800 shadow-soft dark:shadow-soft-dark hover:border-slate-300 dark:hover:border-slate-700'
      }`}
    >
      <div className="flex items-center gap-3.5 min-w-0 flex-1">
        {/* Non-interactive live mini window preview */}
        <div
          aria-hidden="true"
          className="relative w-12 h-12 rounded-2xl overflow-hidden border-2 border-slate-300 dark:border-slate-700 shrink-0 bg-gradient-to-b from-sky-300 via-sky-100 to-amber-50 dark:from-slate-800 dark:via-indigo-950 dark:to-slate-900"
        >
          <div className="pointer-events-none absolute inset-0 flex justify-center">
            <div className="w-px h-full bg-white/45 dark:bg-white/10" />
          </div>
          <div className="pointer-events-none absolute inset-0 flex items-center">
            <div className="h-px w-full bg-white/45 dark:bg-white/10" />
          </div>

          {preview.kind === 'tdbu' ? (
            <>
              <div
                className="absolute left-0 right-0 shade-pleats-light dark:shade-pleats-dark"
                style={{
                  bottom: `calc(3px + (100% - 6px) * ${preview.bottom / 100})`,
                  height: `calc((100% - 6px) * ${Math.max(0, preview.top - preview.bottom) / 100})`,
                }}
              />
              <div
                className="absolute left-0 right-0 h-[3px] bg-slate-800 dark:bg-slate-100"
                style={{
                  bottom: `calc(3px + (100% - 6px) * ${preview.top / 100})`,
                }}
              />
              <div
                className="absolute left-0 right-0 h-[3px] bg-sky-600 dark:bg-sky-400"
                style={{
                  bottom: `calc((100% - 6px) * ${preview.bottom / 100})`,
                }}
              />
            </>
          ) : (
            <div
              className="absolute left-0 right-0 top-0 shade-pleats-light dark:shade-pleats-dark"
              style={{
                height: `calc(3px + (100% - 3px) * ${Math.max(0, Math.min(100, preview.coveredPct)) / 100})`,
              }}
            >
              <div className="absolute left-0 right-0 bottom-0 h-[3px] bg-slate-700 dark:bg-slate-200" />
            </div>
          )}
        </div>

        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2 min-w-0">
            <span className="font-semibold text-[15px] text-slate-900 dark:text-slate-100 truncate">
              {displayName}
            </span>
            <span
              className={`px-1.5 py-0.5 rounded-full text-[10px] font-semibold uppercase tracking-wide shrink-0 ${badgeClasses}`}
            >
              {badgeLabel}
            </span>
          </div>
          <div className="text-xs font-medium text-slate-500 dark:text-slate-400 mt-0.5 tabular-nums truncate">
            {subtitle}
          </div>
        </div>
      </div>

      <div
        aria-hidden="true"
        className="w-9 h-9 rounded-xl bg-slate-100 dark:bg-slate-800 text-slate-500 dark:text-slate-400 flex items-center justify-center shrink-0"
      >
        <SlidersHorizontal className="w-4 h-4" />
      </div>
    </button>
  );
}

interface BlindControlModalProps {
  displayName: string;
  subtitle: string;
  badgeLabel: 'TDBU' | 'Roller';
  badgeTone?: 'sky' | 'slate';
  available: boolean;
  onClose: () => void;
  children: ReactNode;
}

export function BlindControlModal({
  displayName,
  subtitle,
  badgeLabel,
  badgeTone = 'slate',
  available,
  onClose,
  children,
}: BlindControlModalProps) {
  const backdropPointerDown = useRef(false);

  useEffect(() => {
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';

    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);

    return () => {
      document.body.style.overflow = prevOverflow;
      window.removeEventListener('keydown', onKey);
    };
  }, [onClose]);

  if (typeof document === 'undefined') return null;

  const badgeClasses =
    badgeTone === 'sky'
      ? 'bg-sky-50 text-sky-700 dark:bg-sky-500/15 dark:text-sky-300'
      : 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300';

  return createPortal(
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 backdrop-blur-sm p-4 overscroll-contain"
      onPointerDown={(e) => {
        backdropPointerDown.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        if (backdropPointerDown.current && e.target === e.currentTarget) {
          onClose();
        }
        backdropPointerDown.current = false;
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={`${displayName} controls`}
        className={`w-full max-w-sm rounded-3xl bg-white dark:bg-slate-900 border border-slate-200/80 dark:border-slate-800 shadow-2xl p-5 flex flex-col gap-4 ${
          !available ? 'opacity-75' : ''
        }`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2 min-w-0">
              <h3 className="font-semibold text-base text-slate-900 dark:text-slate-100 truncate">
                {displayName}
              </h3>
              <span
                className={`px-2 py-0.5 rounded-full text-[10px] font-semibold uppercase tracking-wide shrink-0 ${badgeClasses}`}
              >
                {badgeLabel}
              </span>
            </div>
            <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5 tabular-nums">
              {subtitle}
            </p>
          </div>

          <button
            type="button"
            onClick={onClose}
            aria-label={`Close ${displayName} controls`}
            className="w-9 h-9 -mr-1 -mt-1 rounded-full flex items-center justify-center bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-600 dark:text-slate-300 shrink-0 transition-colors"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {children}
      </div>
    </div>,
    document.body
  );
}
