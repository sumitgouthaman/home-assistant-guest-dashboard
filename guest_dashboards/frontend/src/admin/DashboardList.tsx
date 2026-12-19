import { Globe, Lock, Pencil, Plus, QrCode, ShieldCheck, Trash2 } from 'lucide-react';
import type { DashboardSummary } from '../shared/types';

interface DashboardListProps {
  dashboards: DashboardSummary[];
  onCreate: () => void;
  onEdit: (id: string) => void;
  onToggleEnabled: (d: DashboardSummary) => void;
  onShowQr: (d: DashboardSummary) => void;
  onDelete: (d: DashboardSummary) => void;
}

export function DashboardList({
  dashboards,
  onCreate,
  onEdit,
  onToggleEnabled,
  onShowQr,
  onDelete,
}: DashboardListProps) {
  if (dashboards.length === 0) {
    return (
      <div className="rounded-3xl border border-dashed border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 p-12 text-center">
        <div className="w-14 h-14 mx-auto rounded-2xl bg-sky-50 dark:bg-sky-500/15 text-sky-600 dark:text-sky-400 flex items-center justify-center mb-4">
          <Globe className="w-7 h-7" />
        </div>
        <h2 className="text-lg font-semibold">No guest dashboards yet</h2>
        <p className="text-sm text-slate-500 dark:text-slate-400 mt-1 max-w-md mx-auto">
          Create your first dashboard, pick lamps, smart plugs, or Motionblinds, and assign a
          hostname like <code className="font-mono">guest.home.sumitgt.com</code>.
        </p>
        <button
          type="button"
          onClick={onCreate}
          className="mt-6 inline-flex items-center gap-2 px-5 py-2.5 rounded-xl text-sm font-medium bg-slate-900 text-white hover:bg-slate-800 dark:bg-slate-100 dark:text-slate-900"
        >
          <Plus className="w-4 h-4" /> Create Dashboard
        </button>
      </div>
    );
  }

  return (
    <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
      {dashboards.map((d) => (
        <div
          key={d.id}
          className="rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-5 shadow-soft dark:shadow-soft-dark flex flex-col gap-4"
        >
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0">
              <div className="flex items-center gap-2 flex-wrap">
                <h3 className="text-base font-semibold truncate">{d.name}</h3>
                <span
                  className={`px-2 py-0.5 text-[11px] font-medium rounded-full ${
                    d.enabled
                      ? 'bg-emerald-50 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-300'
                      : 'bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400'
                  }`}
                >
                  {d.enabled ? 'Active' : 'Paused'}
                </span>
              </div>
              <div className="flex flex-wrap gap-1.5 mt-2">
                {d.hostnames.map((h) => (
                  <span
                    key={h}
                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-xs font-mono bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-300"
                  >
                    <Globe className="w-3 h-3 text-slate-400" />
                    {h}
                  </span>
                ))}
              </div>
            </div>

            <button
              type="button"
              role="switch"
              aria-checked={d.enabled}
              aria-label={`Toggle ${d.name}`}
              onClick={() => onToggleEnabled(d)}
              className={`relative inline-flex h-7 w-12 shrink-0 cursor-pointer rounded-full border-2 border-transparent transition-colors ${
                d.enabled ? 'bg-emerald-500' : 'bg-slate-300 dark:bg-slate-700'
              }`}
            >
              <span
                className={`pointer-events-none inline-block h-6 w-6 transform rounded-full bg-white shadow transition ${
                  d.enabled ? 'translate-x-5' : 'translate-x-0'
                }`}
              />
            </button>
          </div>

          <div className="flex items-center gap-3 text-xs text-slate-500 dark:text-slate-400 flex-wrap">
            <span>
              {d.section_count} {d.section_count === 1 ? 'section' : 'sections'}
            </span>
            <span>·</span>
            <span>
              {d.device_count} {d.device_count === 1 ? 'device' : 'devices'}
            </span>
            {d.has_pin && (
              <>
                <span>·</span>
                <span className="inline-flex items-center gap-1 text-amber-600 dark:text-amber-400">
                  <Lock className="w-3 h-3" /> PIN
                </span>
              </>
            )}
            {d.has_proxy_secret && (
              <>
                <span>·</span>
                <span className="inline-flex items-center gap-1 text-sky-600 dark:text-sky-400">
                  <ShieldCheck className="w-3 h-3" /> Proxy Secret
                </span>
              </>
            )}
          </div>

          <div className="flex items-center gap-2 pt-2 border-t border-slate-100 dark:border-slate-800">
            <button
              type="button"
              onClick={() => onEdit(d.id)}
              className="flex-1 inline-flex items-center justify-center gap-1.5 px-3 py-2 rounded-xl text-xs font-medium bg-slate-900 text-white hover:bg-slate-800 dark:bg-slate-100 dark:text-slate-900 dark:hover:bg-white"
            >
              <Pencil className="w-3.5 h-3.5" /> Edit
            </button>
            <button
              type="button"
              onClick={() => onShowQr(d)}
              className="inline-flex items-center justify-center gap-1.5 px-3 py-2 rounded-xl text-xs font-medium bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700"
            >
              <QrCode className="w-3.5 h-3.5" /> QR Code
            </button>
            <button
              type="button"
              onClick={() => onDelete(d)}
              className="p-2 rounded-xl text-slate-400 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10"
              aria-label={`Delete ${d.name}`}
            >
              <Trash2 className="w-4 h-4" />
            </button>
          </div>
        </div>
      ))}
    </div>
  );
}
