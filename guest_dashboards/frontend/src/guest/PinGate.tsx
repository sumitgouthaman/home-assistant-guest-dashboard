import { useState, type FormEvent } from 'react';
import { Lock } from 'lucide-react';
import { ApiError, guestApi } from '../shared/api';

interface PinGateProps {
  dashboardName: string;
  onUnlocked: () => void;
}

export function PinGate({ dashboardName, onUnlocked }: PinGateProps) {
  const [pin, setPin] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!pin.trim()) return;
    setSubmitting(true);
    setError(null);
    try {
      await guestApi.authPin(pin.trim());
      onUnlocked();
    } catch (err) {
      const code = err instanceof ApiError ? err.code : '';
      if (code === 'pin_locked') {
        setError('Too many incorrect attempts. PIN entry is paused for a few minutes.');
      } else if (code === 'rate_limited') {
        setError('Too many attempts. Please wait a minute and try again.');
      } else {
        setError('Incorrect PIN. Please try again.');
      }
      setPin('');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="min-h-screen flex items-center justify-center p-6 bg-[#f6f5f1] dark:bg-[#0b1120]">
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-xs rounded-3xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 p-7 shadow-soft dark:shadow-soft-dark text-center space-y-5"
      >
        <div className="w-12 h-12 mx-auto rounded-2xl bg-slate-100 dark:bg-slate-800 flex items-center justify-center text-slate-700 dark:text-slate-200">
          <Lock className="w-6 h-6" />
        </div>
        <div>
          <h1 className="text-lg font-semibold">{dashboardName}</h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
            Enter the PIN to access room controls.
          </p>
        </div>

        <input
          type="password"
          inputMode="numeric"
          value={pin}
          onChange={(e) => setPin(e.target.value)}
          placeholder="PIN"
          autoFocus
          className="w-full text-center tracking-[0.4em] text-lg font-semibold py-3 rounded-2xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-950 focus:outline-none focus:ring-2 focus:ring-sky-500"
        />

        {error && (
          <p className="text-xs text-rose-600 dark:text-rose-400">{error}</p>
        )}

        <button
          type="submit"
          disabled={submitting || !pin.trim()}
          className="w-full py-3 rounded-2xl text-sm font-semibold bg-slate-900 text-white hover:bg-slate-800 dark:bg-slate-100 dark:text-slate-900 disabled:opacity-50"
        >
          {submitting ? 'Checking…' : 'Unlock'}
        </button>
      </form>
    </div>
  );
}
