/** Clamp TDBU rails safely so 0 <= bottom <= top <= 100. */
export function clampTdbu(top: number, bottom: number): { top: number; bottom: number } {
  const b = Math.round(Math.max(0, Math.min(100, bottom)));
  const t = Math.round(Math.max(b, Math.min(100, top)));
  return { top: t, bottom: b };
}

/** Human-readable status summary for a TDBU blind. */
export function describeTdbu(top: number, bottom: number): string {
  const width = Math.max(0, top - bottom);
  if (width === 0) {
    return top >= 98 ? 'Open' : bottom <= 2 ? 'Open (Top)' : `Stacked at ${top}%`;
  }
  if (width >= 98) return 'Closed';
  if (bottom <= 2 && top >= 45 && top <= 55) return 'Privacy';
  return `${width}% covered`;
}
