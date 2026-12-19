import type {
  ActivityEntry,
  AdminStatus,
  Dashboard,
  DashboardSummary,
  GuestDashboardView,
  GuestDeviceState,
  PickerEntity,
  SaveDashboardRequest,
} from './types';

export class ApiError extends Error {
  status: number;
  code: string;
  data: Record<string, unknown>;

  constructor(status: number, message: string, code = 'error', data: Record<string, unknown> = {}) {
    super(message);
    this.status = status;
    this.code = code;
    this.data = data;
  }
}

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, {
    credentials: 'same-origin',
    headers: {
      'Content-Type': 'application/json',
      ...(init?.headers ?? {}),
    },
    ...init,
  });

  if (res.status === 204) {
    return undefined as T;
  }

  let data: Record<string, unknown> = {};
  try {
    data = (await res.json()) as Record<string, unknown>;
  } catch {
    // ignore non-JSON body
  }

  if (!res.ok) {
    const code = typeof data.error === 'string' ? data.error : `http_${res.status}`;
    throw new ApiError(res.status, code, code, data);
  }
  return data as T;
}

export const adminApi = {
  getStatus: () => request<AdminStatus>('./api/admin/status'),
  getEntities: () => request<{ entities: PickerEntity[] }>('./api/admin/entities'),
  listDashboards: () => request<{ dashboards: DashboardSummary[] }>('./api/admin/dashboards'),
  getDashboard: (id: string) => request<Dashboard>(`./api/admin/dashboards/${encodeURIComponent(id)}`),
  createDashboard: (payload: SaveDashboardRequest) =>
    request<Dashboard>('./api/admin/dashboards', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  updateDashboard: (id: string, payload: SaveDashboardRequest) =>
    request<Dashboard>(`./api/admin/dashboards/${encodeURIComponent(id)}`, {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),
  setEnabled: (id: string, enabled: boolean) =>
    request<Dashboard>(`./api/admin/dashboards/${encodeURIComponent(id)}/enabled`, {
      method: 'PATCH',
      body: JSON.stringify({ enabled }),
    }),
  deleteDashboard: (id: string) =>
    request<void>(`./api/admin/dashboards/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    }),
  listActivity: (dashboardId?: string, limit = 100) => {
    const qs = new URLSearchParams({ limit: String(limit) });
    if (dashboardId) qs.set('dashboard_id', dashboardId);
    return request<{ entries: ActivityEntry[] }>(`./api/admin/activity?${qs.toString()}`);
  },
};

export const guestApi = {
  authPin: (pin: string) =>
    request<{ ok: boolean }>('./api/guest/auth/pin', {
      method: 'POST',
      body: JSON.stringify({ pin }),
    }),
  getDashboard: () => request<GuestDashboardView>('./api/guest/dashboard'),
  sendAction: (deviceId: string, action: string, params: Record<string, unknown> = {}) =>
    request<{ ok: boolean; device_id: string; state: GuestDeviceState }>('./api/guest/action', {
      method: 'POST',
      body: JSON.stringify({ device_id: deviceId, action, params }),
    }),
  sendSectionAction: (sectionId: string, action: string) =>
    request<{ ok: boolean; applied: number }>('./api/guest/section-action', {
      method: 'POST',
      body: JSON.stringify({ section_id: sectionId, action }),
    }),
};
