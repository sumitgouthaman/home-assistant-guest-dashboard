import { useEffect, useState } from 'react';
import QRCode from 'qrcode';
import { Check, Copy, Download, ExternalLink, Printer, X } from 'lucide-react';
import type { DashboardSummary } from '../shared/types';

interface QrCodeModalProps {
  dashboard: DashboardSummary;
  defaultScheme: string;
  guestPort: number;
  /** Internal hostname of this app on the Supervisor network (null outside HA). */
  internalHostname: string | null;
  onClose: () => void;
}

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

export function QrCodeModal({
  dashboard,
  defaultScheme,
  guestPort,
  internalHostname,
  onClose,
}: QrCodeModalProps) {
  const [selectedHost, setSelectedHost] = useState(dashboard.hostnames[0] ?? 'localhost');
  const [scheme, setScheme] = useState<'https' | 'http'>(
    defaultScheme === 'http' ? 'http' : 'https'
  );
  const [qrDataUrl, setQrDataUrl] = useState('');
  const [copied, setCopied] = useState(false);
  const [copiedHost, setCopiedHost] = useState(false);

  const isLocal = selectedHost === 'localhost' || selectedHost === '127.0.0.1';
  const url = `${scheme}://${selectedHost}${isLocal && scheme === 'http' ? `:${guestPort}` : ''}`;

  useEffect(() => {
    QRCode.toDataURL(url, {
      width: 320,
      margin: 2,
      color: { dark: '#0f172a', light: '#ffffff' },
    })
      .then(setQrDataUrl)
      .catch(() => setQrDataUrl(''));
  }, [url]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  const copyUrl = async () => {
    await navigator.clipboard.writeText(url);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const downloadPng = () => {
    if (!qrDataUrl) return;
    const a = document.createElement('a');
    a.href = qrDataUrl;
    a.download = `${dashboard.name.toLowerCase().replace(/[^a-z0-9]+/g, '-')}-qr.png`;
    a.click();
  };

  const copyHost = async () => {
    if (!internalHostname) return;
    await navigator.clipboard.writeText(internalHostname);
    setCopiedHost(true);
    setTimeout(() => setCopiedHost(false), 1800);
  };

  const printCard = () => {
    const w = window.open('', '_blank', 'width=480,height=600');
    if (!w) return;
    const name = escapeHtml(dashboard.name);
    const safeUrl = escapeHtml(url);
    w.document.write(`<!doctype html><html><head><title>${name} QR</title>
      <style>body{font-family:system-ui,sans-serif;text-align:center;padding:48px 24px;color:#0f172a}
      h1{font-size:26px;margin-bottom:8px}p{color:#475569;margin:0 0 24px;font-size:14px}
      img{width:260px;height:260px;border:1px solid #e2e8f0;border-radius:16px;padding:12px}
      .url{font-family:monospace;font-size:13px;color:#0f172a;margin-top:20px}</style></head>
      <body><h1>${name}</h1><p>Scan to control lights, plugs, and blinds</p>
      <img src="${escapeHtml(qrDataUrl)}" /><div class="url">${safeUrl}</div>
      <script>window.onload=()=>window.print()</script></body></html>`);
    w.document.close();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/50 backdrop-blur-sm p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between px-5 py-4 border-b border-slate-200 dark:border-slate-800">
          <div>
            <h3 className="text-base font-semibold">{dashboard.name}</h3>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Shareable QR code & Nginx Proxy Manager info
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-2 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-500"
            aria-label="Close QR modal"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="p-5 space-y-4">
          {dashboard.hostnames.length > 1 && (
            <div className="flex gap-2">
              <select
                value={selectedHost}
                onChange={(e) => setSelectedHost(e.target.value)}
                className="flex-1 px-3 py-2 text-xs rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-950"
              >
                {dashboard.hostnames.map((h) => (
                  <option key={h} value={h}>
                    {h}
                  </option>
                ))}
              </select>
              <select
                value={scheme}
                onChange={(e) => setScheme(e.target.value as 'https' | 'http')}
                className="px-2.5 py-2 text-xs rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-950"
              >
                <option value="https">https</option>
                <option value="http">http</option>
              </select>
            </div>
          )}

          <div className="flex flex-col items-center p-5 rounded-2xl bg-white border border-slate-200">
            {qrDataUrl ? (
              <img src={qrDataUrl} alt={`QR code for ${url}`} className="w-52 h-52" />
            ) : (
              <div className="w-52 h-52 bg-slate-100 rounded-xl animate-pulse" />
            )}
            <code className="mt-3 text-xs text-slate-700 break-all">{url}</code>
          </div>

          <div className="grid grid-cols-3 gap-2">
            <button
              type="button"
              onClick={copyUrl}
              className="flex items-center justify-center gap-1.5 px-3 py-2 rounded-xl text-xs font-medium bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700"
            >
              {copied ? <Check className="w-3.5 h-3.5 text-emerald-500" /> : <Copy className="w-3.5 h-3.5" />}
              {copied ? 'Copied' : 'Copy'}
            </button>
            <button
              type="button"
              onClick={downloadPng}
              className="flex items-center justify-center gap-1.5 px-3 py-2 rounded-xl text-xs font-medium bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700"
            >
              <Download className="w-3.5 h-3.5" /> PNG
            </button>
            <button
              type="button"
              onClick={printCard}
              className="flex items-center justify-center gap-1.5 px-3 py-2 rounded-xl text-xs font-medium bg-slate-900 text-white hover:bg-slate-800 dark:bg-slate-100 dark:text-slate-900"
            >
              <Printer className="w-3.5 h-3.5" /> Print
            </button>
          </div>

          <div className="rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 p-3 text-xs space-y-1">
            <div className="font-medium text-slate-700 dark:text-slate-200 flex items-center justify-between">
              <span>Nginx Proxy Manager</span>
              <a
                href={url}
                target="_blank"
                rel="noreferrer"
                className="text-sky-600 dark:text-sky-400 inline-flex items-center gap-1 hover:underline"
              >
                Open <ExternalLink className="w-3 h-3" />
              </a>
            </div>
            <p className="text-slate-500 dark:text-slate-400">
              Domain: <code className="font-mono text-slate-700 dark:text-slate-300">{selectedHost}</code>
            </p>
            <p className="pt-1 font-medium text-slate-600 dark:text-slate-300">
              NPM running as a Home Assistant app (recommended)
            </p>
            <p className="text-slate-500 dark:text-slate-400">
              Scheme: <code className="font-mono text-slate-700 dark:text-slate-300">http</code>
              {' · '}Port: <code className="font-mono text-slate-700 dark:text-slate-300">{guestPort}</code>
            </p>
            <p className="text-slate-500 dark:text-slate-400 flex items-center gap-1.5 flex-wrap">
              Forward Hostname:{' '}
              <code className="font-mono text-slate-700 dark:text-slate-300 break-all">
                {internalHostname ?? '<app hostname>'}
              </code>
              {internalHostname && (
                <button
                  type="button"
                  onClick={copyHost}
                  className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800"
                  aria-label="Copy internal hostname"
                >
                  {copiedHost ? (
                    <Check className="w-3 h-3 text-emerald-500" />
                  ) : (
                    <Copy className="w-3 h-3" />
                  )}
                </button>
              )}
            </p>
            <p className="text-slate-500 dark:text-slate-400">
              Enable <strong>SSE</strong> (<code className="font-mono">proxy_buffering off;</code> on <code className="font-mono">/api/guest/stream</code>). See the app's Documentation tab for the Advanced snippet.
            </p>
            <p className="pt-1 text-slate-500 dark:text-slate-400">
              <span className="font-medium text-slate-600 dark:text-slate-300">Proxy on another machine?</span>{' '}
              Set port {guestPort} in this app's Network settings, forward to{' '}
              <code className="font-mono text-slate-700 dark:text-slate-300">http://&lt;HA-IP&gt;:{guestPort}</code>,
              add the proxy's IP to <code className="font-mono">trusted_proxies</code>, and set a Proxy Secret on each dashboard.
            </p>
          </div>
        </div>
      </div>
    </div>
  );
}
