import { DeviceIcon } from '../../shared/icons';
import type { GuestDeviceView } from '../../shared/types';

interface SmartPlugCardProps {
  device: GuestDeviceView;
  onAction: (action: string, params?: Record<string, unknown>) => void;
}

export function SmartPlugCard({ device, onAction }: SmartPlugCardProps) {
  const isOn = Boolean(device.state.is_on);
  const available = device.state.available;

  return (
    <button
      type="button"
      disabled={!available}
      onClick={() => onAction('toggle')}
      className={`w-full text-left rounded-3xl p-4 border transition-all active:scale-[0.98] flex items-center justify-between gap-3 min-h-[76px] ${
        !available
          ? 'opacity-50 cursor-not-allowed bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800'
          : isOn
            ? 'bg-white dark:bg-slate-900 border-emerald-300 dark:border-emerald-500/40 shadow-soft dark:shadow-soft-dark'
            : 'bg-white/80 dark:bg-slate-900/70 border-slate-200/80 dark:border-slate-800 hover:bg-white dark:hover:bg-slate-900'
      }`}
    >
      <div className="flex items-center gap-3.5 min-w-0">
        <div
          className={`w-12 h-12 rounded-2xl flex items-center justify-center shrink-0 transition-colors ${
            isOn
              ? 'bg-emerald-500 text-white shadow-sm'
              : 'bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400'
          }`}
        >
          <DeviceIcon icon={device.icon} kind={device.kind} className="w-5 h-5" />
        </div>
        <div className="min-w-0">
          <div className="font-semibold text-[15px] text-slate-900 dark:text-slate-100 truncate">
            {device.display_name}
          </div>
          <div
            className={`text-xs font-medium mt-0.5 ${
              !available
                ? 'text-slate-400'
                : isOn
                  ? 'text-emerald-600 dark:text-emerald-400'
                  : 'text-slate-500 dark:text-slate-400'
            }`}
          >
            {!available ? 'Unavailable' : isOn ? 'On' : 'Off'}
          </div>
        </div>
      </div>

      <div
        className={`w-12 h-7 rounded-full p-0.5 transition-colors shrink-0 ${
          isOn ? 'bg-emerald-500' : 'bg-slate-200 dark:bg-slate-700'
        }`}
      >
        <div
          className={`w-6 h-6 rounded-full bg-white shadow transition-transform ${
            isOn ? 'translate-x-5' : 'translate-x-0'
          }`}
        />
      </div>
    </button>
  );
}
