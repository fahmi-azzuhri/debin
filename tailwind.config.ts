import type { Config } from "tailwindcss";

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  darkMode: "media",
  theme: {
    extend: {
      fontFamily: {
        sans: [
          "Inter",
          "ui-sans-serif",
          "system-ui",
          "-apple-system",
          "BlinkMacSystemFont",
          "Segoe UI",
          "sans-serif",
        ],
      },
      colors: {
        ink: "#20211f",
        brand: {
          50: "#eff6ff",
          100: "#dbeafe",
          500: "#3979e8",
          600: "#2865d5",
          700: "#214fb0",
        },
      },
    },
  },
  plugins: [],
} satisfies Config;
