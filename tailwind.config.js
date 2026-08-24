/** @type {import('tailwindcss').Config} */
export default {
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  darkMode: false, // Force light mode for Win32 classic look
  theme: {
    extend: {
      colors: {
        win32: {
          bg: '#F0F0F0',
          surface: '#FFFFFF',
          text: '#000000',
          highlight: '#0078D7',
          highlightText: '#FFFFFF',
          borderLight: '#FFFFFF',
          borderDark: '#A0A0A0',
          borderDarker: '#696969',
        }
      },
      fontFamily: {
        sans: ['"Segoe UI"', 'Tahoma', 'sans-serif'],
        mono: ['Consolas', 'monospace'],
      },
      fontSize: {
        'win32': ['12px', '1.2'], // Standard 9pt Windows font size
      },
      spacing: {
        '0': '0px',
        'px': '1px',
        '1': '2px',
        '2': '4px',
        '3': '8px',
        '4': '12px',
      }
    },
  },
  plugins: [],
}
