import { useEffect, useState } from 'react';

const TOUCH_OR_PHONE_QUERY =
  '(max-width: 639px), (pointer: coarse), (any-pointer: coarse), (hover: none)';

function detectTouchOrMobile(): boolean {
  if (typeof window === 'undefined') return false;
  const mediaMatch =
    typeof window.matchMedia === 'function' &&
    window.matchMedia(TOUCH_OR_PHONE_QUERY).matches;
  const touchPoints =
    typeof navigator !== 'undefined' && (navigator.maxTouchPoints ?? 0) > 0;
  return mediaMatch || touchPoints;
}

/**
 * Returns true on phone-sized viewports (< 640px) or any touchscreen device
 * (phones, tablets, wall-mounted touch panels), where compact blind tiles +
 * a dedicated manipulation modal prevent scroll-vs-drag conflicts.
 */
export function useTouchOrMobile(): boolean {
  const [isTouchOrMobile, setIsTouchOrMobile] = useState<boolean>(detectTouchOrMobile);

  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
      return;
    }
    const mql = window.matchMedia(TOUCH_OR_PHONE_QUERY);
    const update = () => setIsTouchOrMobile(detectTouchOrMobile());
    update();

    if (typeof mql.addEventListener === 'function') {
      mql.addEventListener('change', update);
      window.addEventListener('resize', update);
      return () => {
        mql.removeEventListener('change', update);
        window.removeEventListener('resize', update);
      };
    }

    // Fallback for older iOS Safari wall-mounted tablets
    mql.addListener(update);
    window.addEventListener('resize', update);
    return () => {
      mql.removeListener(update);
      window.removeEventListener('resize', update);
    };
  }, []);

  return isTouchOrMobile;
}
