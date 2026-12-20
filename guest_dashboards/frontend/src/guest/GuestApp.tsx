import { useCallback, useEffect, useState } from 'react';
import { Moon, Sun } from 'lucide-react';
import { ApiError, guestApi } from '../shared/api';
import { useTheme } from '../shared/theme';
import type { GuestDashboardView, GuestDeviceState } from '../shared/types';
import { PinGate } from './PinGate';
import { SectionGroup } from './SectionGroup';

export function GuestApp() {
  const { theme, toggleTheme } = useTheme();
  const [dashboard, setDashboard] = useState<GuestDashboardView | null>(null);
  const [pinRequiredName, setPinRequiredName] = useState<string | null>(null);
  const [pausedMessage, setPausedMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [live, setLive] = useState(false);

  const loadDashboard = useCallback(async () => {
    try {
      const data = await guestApi.getDashboard();
      setDashboard(data);
      setPinRequiredName(null);
      setPausedMessage(null);
      setError(null);
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.status === 401 && err.code === 'pin_required') {
          setPinRequiredName(
            typeof err.data.dashboard_name === 'string'
              ? err.data.dashboard_name
              : 'Guest Dashboard'
          );
          return;
        }
        if (err.status === 403 && err.code === 'dashboard_disabled') {
          setPausedMessage('This guest dashboard is currently paused.');
          return;
        }
      }
      setError('Could not load dashboard. Please try again.');
    }
  }, []);

  useEffect(() => {
    loadDashboard();
  }, [loadDashboard]);

  // Subscribe to Server-Sent Events for live updates
  useEffect(() => {
    if (!dashboard) return;
    const es = new EventSource('./api/guest/stream');
    es.onopen = () => setLive(true);
    es.onerror = () => setLive(false);
    es.addEventListener('state', (evt) => {
      try {
        const payload = JSON.parse((evt as MessageEvent).data) as {
          device_id: string;
          state: GuestDeviceState;
        };
        setDashboard((prev) => {
          if (!prev) return prev;
          return {
            ...prev,
            sections: prev.sections.map((sec) => ({
              ...sec,
              devices: sec.devices.map((dev) =>
                dev.id === payload.device_id ? { ...dev, state: payload.state } : dev
              ),
            })),
          };
        });
      } catch {
        // ignore malformed event
      }
    });
    return () => {
      es.close();
      setLive(false);
    };
  }, [dashboard?.dashboard_name]);

  const handleDeviceAction = async (
    deviceId: string,
    action: string,
    params: Record<string, unknown> = {}
  ): Promise<boolean> => {
    try {
      const res = await guestApi.sendAction(deviceId, action, params);
      setDashboard((prev) => {
        if (!prev) return prev;
        return {
          ...prev,
          sections: prev.sections.map((sec) => ({
            ...sec,
            devices: sec.devices.map((dev) =>
              dev.id === deviceId ? { ...dev, state: res.state } : dev
            ),
          })),
        };
      });
      return true;
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) {
        loadDashboard();
      }
      return false;
    }
  };

  const handleSectionAction = async (sectionId: string, action: string) => {
    try {
      await guestApi.sendSectionAction(sectionId, action);
      await loadDashboard();
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) {
        loadDashboard();
      }
    }
  };

  if (pinRequiredName) {
    return <PinGate dashboardName={pinRequiredName} onUnlocked={loadDashboard} />;
  }

  if (pausedMessage) {
    return (
      <div className="min-h-screen flex items-center justify-center p-6 text-center">
        <div className="max-w-xs rounded-3xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 p-8 shadow-soft">
          <h1 className="text-lg font-semibold">Dashboard Paused</h1>
          <p className="text-sm text-slate-500 dark:text-slate-400 mt-1">{pausedMessage}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen bg-[#f6f5f1] dark:bg-[#0b1120] text-slate-900 dark:text-slate-100">
      <header className="sticky top-0 z-30 backdrop-blur-lg bg-[#f6f5f1]/85 dark:bg-[#0b1120]/85 border-b border-slate-200/70 dark:border-slate-800/70">
        <div className="max-w-2xl mx-auto px-4 h-16 flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5 min-w-0">
            <h1 className="text-lg font-bold tracking-tight truncate">
              {dashboard?.dashboard_name ?? 'Loading…'}
            </h1>
            <span
              title={live ? 'Live updates connected' : 'Connecting…'}
              className={`w-2 h-2 rounded-full shrink-0 transition-colors ${
                live ? 'bg-emerald-500' : 'bg-amber-400 animate-pulse'
              }`}
            />
          </div>

          <button
            type="button"
            onClick={toggleTheme}
            className="w-10 h-10 rounded-full flex items-center justify-center bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 shadow-sm hover:bg-slate-50 dark:hover:bg-slate-800"
            aria-label="Toggle dark mode"
          >
            {theme === 'dark' ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
          </button>
        </div>
      </header>

      <main className="max-w-2xl mx-auto px-4 py-6 pb-16 space-y-8">
        {error && (
          <div className="p-4 rounded-2xl bg-rose-50 dark:bg-rose-500/10 border border-rose-200 dark:border-rose-500/30 text-sm text-rose-700 dark:text-rose-300">
            {error}
          </div>
        )}

        {dashboard?.sections.map((section) => (
          <SectionGroup
            key={section.id}
            section={section}
            onDeviceAction={handleDeviceAction}
            onSectionAction={handleSectionAction}
          />
        ))}
      </main>
    </div>
  );
}
