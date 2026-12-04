import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Porta vem de $PORT (floor do Maestri); sem ela, 1420 (padrão do Tauri).
const port = Number(process.env.PORT) || 1420;

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port, strictPort: true, host: "127.0.0.1" },
});
