import { useCallback, useEffect, useState } from 'react';
import {
  Activity,
  LayoutGrid,
  Moon,
  Plus,
  Sun,
  Wifi,
  WifiOff,
} from 'lucide-react';
import { adminApi } from '../shared/api';
import { useTheme } from '../shared/theme';
import type {
  ActivityEntry,
  AdminStatus,
  Dashboard,
  DashboardSummary,
  PickerEntity,
  SaveDashboardRequest,
} from '../shared/types';
import { DashboardList } from './DashboardList';
import { DashboardEditor } from './DashboardEditor';
import { QrCodeModal } from './QrCodeModal';
import { ActivityLog } from './ActivityLog';

type View = 'dashboards' | 'activity' | 'edit';

export function AdminApp() {
  const { theme, toggleTheme } = useTheme();
  const [view, setView] = useState<View>('dashboards');
  const [status, setStatus] = useState<AdminStatus | null>(null);
  const [dashboards, setDashboards] = useState<DashboardSummary[]>([]);
  const [entities, setEntities] = useState<PickerEntity[]>([]);
  const [editingDashboard, setEditingDashboard] = useState<Dashboard | null>(null);
  const [qrDashboard, setQrDashboard] = useState<DashboardSummary | null>(null);
  const [activity, setActivity] = useState<ActivityEntry[]>([]);
  const [activityFilter, setActivityFilter] = useState('');
  const [loadingActivity, setLoadingActivity] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refreshCore = useCallback(async () => {
    try {
      const [s, d] = await Promise.all([
        adminApi.getStatus(),
        adminApi.listDashboards(),
      ]);
      setStatus(s);
      setDashboards(d.dashboards);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to load status');
    }
  }, []);

  const refreshActivity = useCallback(async (dashId?: string) => {
    setLoadingActivity(true);
    try {
      const res = await adminApi.listActivity(dashId || undefined, 200);
      setActivity(res.entries);
    } finally {
      setLoadingActivity(false);
    }
  }, []);

  useEffect(() => {
    refreshCore();
    const t = setInterval(refreshCore, 15_000);
    return () => clearInterval(t);
  }, [refreshCore]);

  useEffect(() => {
    if (view === 'activity') {
      refreshActivity(activityFilter);
    }
  }, [view, activityFilter, refreshActivity]);

  const openCreate = async () => {
    const res = await adminApi.getEntities();
    setEntities(res.entities);
    setEditingDashboard(null);
    setView('edit');
  };

  const openEdit = async (id: string) => {
    const [dash, ent] = await Promise.all([
      adminApi.getDashboard(id),
      adminApi.getEntities(),
    ]);
    setEditingDashboard(dash);
    setEntities(ent.entities);
    setView('edit');
  };

  const handleSave = async (payload: SaveDashboardRequest, existingId?: string) => {
    if (existingId) {
      await adminApi.updateDashboard(existingId, payload);
    } else {
      await adminApi.createDashboard(payload);
    }
    await refreshCore();
    setView('dashboards');
  };

  const handleToggleEnabled = async (d: DashboardSummary) => {
    await adminApi.setEnabled(d.id, !d.enabled);
    await refreshCore();
  };

  const handleDelete = async (d: DashboardSummary) => {
    if (!window.confirm(`Delete "${d.name}"? Guests using its hostname will receive 404.`)) {
      return;
    }
    await adminApi.deleteDashboard(d.id);
    await refreshCore();
  };

  return (
    <div className="min-h-screen bg-slate-50 dark:bg-slate-950 text-slate-900 dark:text-slate-100">
      <header className="sticky top-0 z-30 border-b border-slate-200 dark:border-slate-800 bg-white/85 dark:bg-slate-900/85 backdrop-blur-md">
        <div className="max-w-5xl mx-auto px-4 sm:px-6 h-16 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-slate-800 to-sky-700 flex items-center justify-center text-white shadow-sm shrink-0">
              <LayoutGrid className="w-5 h-5" />
            </div>
            <div className="min-w-0">
              <h1 className="text-sm font-semibold leading-tight truncate">
                Guest Dashboards
              </h1>
              <p className="text-[11px] text-slate-500 dark:text-slate-400">
                Home Assistant Admin {status ? `· v${status.version}` : ''}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            {status && (
              <span
                title={
                  status.auth_mode === 'supervisor'
                    ? 'HA access: Supervisor token (admin-level)'
                    : status.auth_mode === 'token'
                      ? 'HA access: dedicated user token'
                      : undefined
                }
                className={`hidden sm:inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium border ${
                  status.ha_connected
                    ? status.mode === 'mock'
                      ? 'bg-amber-50 text-amber-700 border-amber-200 dark:bg-amber-500/15 dark:text-amber-300 dark:border-amber-500/30'
                      : 'bg-emerald-50 text-emerald-700 border-emerald-200 dark:bg-emerald-500/15 dark:text-emerald-300 dark:border-emerald-500/30'
                    : 'bg-rose-50 text-rose-700 border-rose-200 dark:bg-rose-500/15 dark:text-rose-300 dark:border-rose-500/30'
                }`}
              >
                {status.ha_connected ? (
                  <Wifi className="w-3.5 h-3.5" />
                ) : (
                  <WifiOff className="w-3.5 h-3.5" />
                )}
                {status.mode === 'mock'
                  ? 'Mock HA Mode'
                  : status.ha_connected
                    ? 'Connected to HA'
                    : 'Disconnected'}
                {status.auth_mode === 'token' && (
                  <span className="opacity-75">· user token</span>
                )}
                {status.auth_mode === 'supervisor' && (
                  <span className="opacity-75">· Supervisor</span>
                )}
              </span>
            )}

            <button
              type="button"
              onClick={toggleTheme}
              className="p-2 rounded-xl border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800"
              aria-label="Toggle theme"
            >
              {theme === 'dark' ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
            </button>
          </div>
        </div>
      </header>

      <main className="max-w-5xl mx-auto px-4 sm:px-6 py-6 space-y-6">
        {error && (
          <div className="p-3.5 rounded-xl bg-rose-50 dark:bg-rose-500/10 border border-rose-200 dark:border-rose-500/30 text-sm text-rose-700 dark:text-rose-300">
            {error}
          </div>
        )}

        {view !== 'edit' && (
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="inline-flex rounded-xl p-1 bg-slate-200/70 dark:bg-slate-900 border border-slate-200 dark:border-slate-800">
              <button
                type="button"
                onClick={() => setView('dashboards')}
                className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                  view === 'dashboards'
                    ? 'bg-white dark:bg-slate-800 shadow-sm text-slate-900 dark:text-slate-100'
                    : 'text-slate-600 dark:text-slate-400'
                }`}
              >
                <LayoutGrid className="w-3.5 h-3.5" /> Dashboards
              </button>
              <button
                type="button"
                onClick={() => setView('activity')}
                className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                  view === 'activity'
                    ? 'bg-white dark:bg-slate-800 shadow-sm text-slate-900 dark:text-slate-100'
                    : 'text-slate-600 dark:text-slate-400'
                }`}
              >
                <Activity className="w-3.5 h-3.5" /> Activity Log
              </button>
            </div>

            {view === 'dashboards' && (
              <button
                type="button"
                onClick={openCreate}
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl text-sm font-medium bg-slate-900 text-white hover:bg-slate-800 dark:bg-slate-100 dark:text-slate-900 dark:hover:bg-white shadow-sm"
              >
                <Plus className="w-4 h-4" /> New Dashboard
              </button>
            )}
          </div>
        )}

        {view === 'dashboards' && (
          <DashboardList
            dashboards={dashboards}
            onCreate={openCreate}
            onEdit={openEdit}
            onToggleEnabled={handleToggleEnabled}
            onShowQr={(d) => setQrDashboard(d)}
            onDelete={handleDelete}
          />
        )}

        {view === 'activity' && (
          <ActivityLog
            entries={activity}
            dashboards={dashboards}
            filterDashboardId={activityFilter}
            onFilterChange={setActivityFilter}
            onRefresh={() => refreshActivity(activityFilter)}
            loading={loadingActivity}
          />
        )}

        {view === 'edit' && (
          <DashboardEditor
            initial={editingDashboard}
            entities={entities}
            guestPort={status?.guest_port ?? 8124}
            onSave={handleSave}
            onCancel={() => setView('dashboards')}
          />
        )}
      </main>

      {qrDashboard && (
        <QrCodeModal
          dashboard={qrDashboard}
          defaultScheme={status?.default_guest_scheme ?? 'https'}
          guestPort={status?.guest_port ?? 8124}
          internalHostname={status?.internal_hostname ?? null}
          onClose={() => setQrDashboard(null)}
        />
      )}
    </div>
  );
}
