import { useEffect, useRef, useState } from 'react';
import { Check, Play } from 'lucide-react';
import { DeviceIcon } from '../../shared/icons';
import type { GuestDeviceView } from '../../shared/types';

interface AutomationCardProps {
  device: GuestDeviceView;
  onAction: (action: string, params?: Record<string, unknown>) => Promise<boolean> | void;
}

export function AutomationCard({ device, onAction }: AutomationCardProps) {
  const available = device.state.available;
  const isRunning = Boolean(device.state.is_running);
  const [busy, setBusy] = useState(false);
  const [triggered, setTriggered] = useState(false);
  const timerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    };
  }, []);

  const handleTrigger = async () => {
    if (!available || busy) return;
    setBusy(true);
    try {
      const ok = await onAction('trigger');
      if (ok === true) {
        setTriggered(true);
        if (timerRef.current !== null) {
          window.clearTimeout(timerRef.current);
        }
        timerRef.current = window.setTimeout(() => {
          setTriggered(false);
          timerRef.current = null;
        }, 2000);
      }
    } finally {
      setBusy(false);
    }
  };

  const active = busy || isRunning;
  const subtitle = !available
    ? 'Unavailable'
    : active
      ? 'Running…'
      : triggered
        ? 'Triggered'
        : 'Tap to run';

  return (
    <button
      type="button"
      disabled={!available || busy}
      onClick={handleTrigger}
      className={`w-full h-full text-left rounded-3xl p-4 border transition-all active:scale-[0.98] flex items-center justify-between gap-3 min-h-[76px] ${
        !available
          ? 'opacity-50 cursor-not-allowed bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800'
          : active || triggered
            ? 'bg-white dark:bg-slate-900 border-violet-300 dark:border-violet-500/40 shadow-soft dark:shadow-soft-dark'
            : 'bg-white/80 dark:bg-slate-900/70 border-slate-200/80 dark:border-slate-800 hover:bg-white dark:hover:bg-slate-900'
      }`}
    >
      <div className="flex items-center gap-3 min-w-0 flex-1">
        <div
          className={`w-11 h-11 rounded-2xl flex items-center justify-center shrink-0 transition-colors ${
            active || triggered
              ? 'bg-violet-500 text-white shadow-sm'
              : 'bg-violet-50 text-violet-600 dark:bg-violet-500/15 dark:text-violet-400'
          }`}
        >
          <DeviceIcon icon={device.icon} kind={device.kind} className="w-5 h-5" />
        </div>
        <div className="min-w-0 flex-1">
          <div className="font-semibold text-[15px] leading-snug text-slate-900 dark:text-slate-100 break-words [overflow-wrap:anywhere]">
            {device.display_name}
          </div>
          <div
            className={`text-xs font-medium mt-0.5 ${
              !available
                ? 'text-slate-400'
                : active || triggered
                  ? 'text-violet-600 dark:text-violet-400'
                  : 'text-slate-500 dark:text-slate-400'
            }`}
          >
            {subtitle}
          </div>
        </div>
      </div>

      <span
        className={`inline-flex items-center gap-1 px-2.5 py-1.5 rounded-full text-xs font-medium shrink-0 transition-colors ${
          !available
            ? 'bg-slate-100 text-slate-400 dark:bg-slate-800 dark:text-slate-500'
            : triggered
              ? 'bg-violet-500 text-white'
              : active
                ? 'bg-violet-100 text-violet-700 dark:bg-violet-500/20 dark:text-violet-300'
                : 'bg-slate-100 text-slate-700 dark:bg-slate-800 dark:text-slate-200'
        }`}
      >
        {triggered ? (
          <>
            <Check className="w-3.5 h-3.5" /> Done
          </>
        ) : active ? (
          'Running…'
        ) : (
          <>
            <Play className="w-3.5 h-3.5" /> Run
          </>
        )}
      </span>
    </button>
  );
}
