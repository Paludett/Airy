import { lazy, Suspense } from "react";
import { createRoot } from "react-dom/client";
import "./tema.css";
import "./ui/ui.css";
import App from "./App";

// catálogo só em dev: o bloco inteiro some do build de produção
const Catalogo = import.meta.env.DEV ? lazy(() => import("./ui/Catalogo")) : null;
const Hologramas = import.meta.env.DEV ? lazy(() => import("./hero/Hologramas")) : null;
const raiz = Hologramas && location.hash === "#hologramas" ? <Suspense><Hologramas /></Suspense> : Catalogo && location.hash === "#catalogo" ? <Suspense><Catalogo /></Suspense> : <App />;

createRoot(document.getElementById("root")!).render(raiz);
