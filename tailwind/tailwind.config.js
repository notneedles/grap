// tailwind.config.js
module.exports = {
  content: ["../templates/**/*.{html,js}"],
  theme: {
    extend: {
      colors: {
        background: '#121212',   // Deep charcoal gray for the main background
        primary: '#F5F5F7',      // White for primary text
        secondary: '#8C8C8C',     // Slightly darker gray for secondary text, providing a softer contrast
        card: '#1F1F1F',         // Darker gray for card backgrounds
        accent: '#D4AF37',       // Gold for highlights and CTAs
        error: '#C00000',        // Bold red for error messages and alerts.
        success: '#008827',      // Green for success notifications
      },
    },
  },
  plugins: [],
}
