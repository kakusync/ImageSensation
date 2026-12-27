/** @type {import('tailwindcss').Config} */
import animate from "tailwindcss-animate";

export default {
  darkMode: ["class"],
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        canvas: "#0D0F13",
        sidebar: "#111318",
        surface: {
          DEFAULT: "#15181E",
          elevated: "#1B1E26",
          input: "#20232C",
        },
        border: {
          DEFAULT: "#2A2E38",
          active: "#494364",
        },
        text: {
          primary: "#F1F3F7",
          secondary: "#A0A7B4",
          muted: "#80899A",
        },
        accent: {
          DEFAULT: "#8B7CF6",
          hover: "#A294FF",
          subtle: "rgba(139, 124, 246, 0.14)",
          border: "rgba(139, 124, 246, 0.38)",
        },
        status: {
          success: "#4ADE80",
          warning: "#FBBF24",
          error: "#F87171",
          info: "#60A5FA",
        },
        // shadcn semantic aliases mapped to Design System tokens
        background: "#0D0F13",
        foreground: "#F1F3F7",
        card: {
          DEFAULT: "#1B1E26",
          foreground: "#F1F3F7",
        },
        popover: {
          DEFAULT: "#1B1E26",
          foreground: "#F1F3F7",
        },
        primary: {
          DEFAULT: "#8B7CF6",
          foreground: "#0D0F13",
        },
        secondary: {
          DEFAULT: "#15181E",
          foreground: "#F1F3F7",
        },
        muted: {
          DEFAULT: "#20232C",
          foreground: "#80899A",
        },
        destructive: {
          DEFAULT: "#F87171",
          foreground: "#0D0F13",
        },
        input: "#20232C",
        ring: "#8B7CF6",
      },
      fontFamily: {
        sans: ["Inter", "Segoe UI Variable", "Segoe UI", "system-ui", "sans-serif"],
        mono: ["JetBrains Mono", "Cascadia Code", "Consolas", "monospace"],
      },
      borderRadius: {
        sm: "6px",
        md: "8px",
        lg: "10px",
        xl: "12px",
      },
      transitionDuration: {
        fast: "150ms",
        normal: "200ms",
        smooth: "250ms",
      },
    },
  },
  plugins: [animate],
};
