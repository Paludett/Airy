import { lazy, Suspense } from "react";
import { createRoot } from "react-dom/client";
import "./tema.css";
import "./ui/ui.css";
import App from "./App";

// catálogo só em dev: o bloco inteiro some do build de produção
const Catalogo = import.meta.env.DEV ? lazy(() => import("./ui/Catalogo")) : null;
const Barras = import.meta.env.DEV ? lazy(() => import("./dev/Barras")) : null;
const raiz = Barras && location.hash === "#barras" ? <Suspense><Barras /></Suspense> :
  Catalogo && location.hash === "#catalogo" ? <Suspense><Catalogo /></Suspense> : <App />;

createRoot(document.getElementById("root")!).render(raiz);
