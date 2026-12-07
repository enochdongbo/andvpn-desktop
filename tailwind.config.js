/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{vue,ts}"],
  theme: {
    extend: {
      colors: {
        primary: "var(--andvpn-primary)",
        "primary-dark": "var(--andvpn-primary-dark)",
        "vpn-bg": "var(--andvpn-bg)",
        surface: "var(--andvpn-surface)",
        card: "var(--andvpn-card)",
        border: "var(--andvpn-border)",
        foreground: "var(--andvpn-fg)",
        muted: "var(--andvpn-muted)",
        success: "var(--andvpn-success)",
        warning: "var(--andvpn-warning)",
        destructive: "var(--andvpn-destructive)",
      },
      fontFamily: {
        display: ["var(--font-display)"],
        body: ["var(--font-body)"],
      },
    },
  },
  plugins: [],
};
