import { RefreshCw } from 'lucide-react';
import type { ActivityEntry, DashboardSummary } from '../shared/types';

interface ActivityLogProps {
  entries: ActivityEntry[];
  dashboards: DashboardSummary[];
  filterDashboardId: string;
  onFilterChange: (id: string) => void;
  onRefresh: () => void;
  loading: boolean;
}

function formatAction(entry: ActivityEntry): string {
  const d = entry.details ?? {};
  switch (entry.action) {
    case 'set_tdbu':
      return `Set TDBU → Top ${d.top ?? '?'}%, Bottom ${d.bottom ?? '?'}%`;
    case 'set_brightness':
      return `Brightness → ${d.brightness_pct ?? '?'}%`;
    case 'set_color_temp':
      return `Color temp → ${d.color_temp_kelvin ?? '?'}K`;
    case 'set_color':
      return `Color → RGB(${Array.isArray(d.rgb_color) ? d.rgb_color.join(', ') : '?'})`;
    case 'set_position':
      return `Position → ${d.position ?? '?'}%`;
    case 'set_tilt':
      return `Tilt → ${d.tilt_position ?? '?'}%`;
    case 'turn_on':
      return 'Turned on';
    case 'turn_off':
      return 'Turned off';
    case 'toggle':
      return 'Toggled';
    case 'open':
      return 'Opened';
    case 'close':
      return 'Closed';
    case 'privacy':
      return 'Set to privacy';
    case 'stop':
      return 'Stopped';
    case 'trigger':
      return d.skip_condition === false
        ? 'Triggered (check conditions)'
        : 'Triggered (skip conditions)';
    default:
      return entry.action.replace(/_/g, ' ');
  }
}

export function ActivityLog({
  entries,
  dashboards,
  filterDashboardId,
  onFilterChange,
  onRefresh,
  loading,
}: ActivityLogProps) {
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold">Recent Guest Activity</h2>
          <p className="text-xs text-slate-500 dark:text-slate-400">
            Latest 200 device commands across your guest dashboards.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <select
            value={filterDashboardId}
            onChange={(e) => onFilterChange(e.target.value)}
            className="px-3 py-2 text-xs rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900"
          >
            <option value="">All dashboards</option>
            {dashboards.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
              </option>
            ))}
          </select>
          <button
            type="button"
            onClick={onRefresh}
            className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-medium rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 hover:bg-slate-50 dark:hover:bg-slate-800"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin' : ''}`} />
            Refresh
          </button>
        </div>
      </div>

      <div className="rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 overflow-hidden shadow-soft dark:shadow-soft-dark">
        {entries.length === 0 ? (
          <div className="p-10 text-center text-sm text-slate-500 dark:text-slate-400">
            No guest activity recorded yet.
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="bg-slate-50 dark:bg-slate-950/60 text-xs text-slate-500 dark:text-slate-400 uppercase tracking-wide border-b border-slate-200 dark:border-slate-800">
                <tr>
                  <th className="px-4 py-3 font-medium">Time</th>
                  <th className="px-4 py-3 font-medium">Dashboard</th>
                  <th className="px-4 py-3 font-medium">Device</th>
                  <th className="px-4 py-3 font-medium">Action</th>
                  <th className="px-4 py-3 font-medium">Client IP</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
                {entries.map((entry) => (
                  <tr key={entry.id} className="hover:bg-slate-50/70 dark:hover:bg-slate-800/40">
                    <td className="px-4 py-3 text-xs text-slate-500 dark:text-slate-400 whitespace-nowrap">
                      {new Date(entry.timestamp).toLocaleString()}
                    </td>
                    <td className="px-4 py-3 text-xs font-medium">{entry.dashboard_name}</td>
                    <td className="px-4 py-3 text-xs">
                      <div className="font-medium text-slate-900 dark:text-slate-100">
                        {entry.device_name}
                      </div>
                      <div className="font-mono text-[11px] text-slate-400">{entry.entity_id}</div>
                    </td>
                    <td className="px-4 py-3 text-xs text-slate-700 dark:text-slate-300">
                      {formatAction(entry)}
                    </td>
                    <td className="px-4 py-3 text-xs font-mono text-slate-500 dark:text-slate-400">
                      {entry.client_ip || '—'}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}
