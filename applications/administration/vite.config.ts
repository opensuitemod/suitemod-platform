import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    dedupe: ["react", "react-dom", "lucide-react", "@suitemod/guidance"],
  },
  publicDir: false,
  base: "/build/",
  build: {
    outDir: "public/build",
    manifest: "manifest.json",
    rollupOptions: { input: "resources/admin/app.tsx" },
  },
});
