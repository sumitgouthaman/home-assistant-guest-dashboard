/** @type {import('tailwindcss').Config} */
export default {
  darkMode: 'class',
  content: ['./admin.html', './guest.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      fontFamily: {
        sans: [
          'ui-sans-serif',
          'system-ui',
          '-apple-system',
          'BlinkMacSystemFont',
          '"Segoe UI"',
          'Roboto',
          'sans-serif',
        ],
      },
      boxShadow: {
        soft: '0 2px 12px rgba(15, 23, 42, 0.06), 0 1px 2px rgba(15, 23, 42, 0.04)',
        'soft-dark': '0 4px 20px rgba(0, 0, 0, 0.35)',
        glow: '0 0 28px rgba(251, 191, 36, 0.28)',
      },
    },
  },
  plugins: [],
};
