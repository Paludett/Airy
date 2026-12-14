import { useState } from "react";
import { Moon, Sun } from "lucide-react";
import Computador from "./Computador";
import { Botao } from "../ui/Botao";
import { Painel } from "../ui/Painel";

// galeria só de desenvolvimento (#hologramas): 5 variações lado a lado
const LEGENDAS = [
  "Atual refinado: mais pontos, mais finos, brilho suave",
  "Wireframe pontilhado + grade HUD no chão",
  "Notebook aberto, tela com \"código\" rolando",
  "HUD: anéis orbitando, miras e scanline horizontal",
  "Montagem: partículas se juntam e se desfazem, com glitch",
];

export default function Hologramas() {
  const [escuro, setEscuro] = useState(() => document.documentElement.dataset.tema === "escuro");
  const tema = (e: boolean) => {
    setEscuro(e);
    document.documentElement.dataset.tema = e ? "escuro" : "claro";
  };
  return (
    <main style={{ padding: "var(--e5)", display: "grid", gap: "var(--e4)", maxWidth: 1100, margin: "0 auto" }}>
      <Botao variante="fantasma" icone={escuro ? <Sun size={16} /> : <Moon size={16} />} onClick={() => tema(!escuro)}>
        {escuro ? "Tema claro" : "Tema escuro"}
      </Botao>
      <div style={{ display: "grid", gap: "var(--e4)", gridTemplateColumns: "repeat(auto-fit, minmax(300px, 1fr))" }}>
        {LEGENDAS.map((l, i) => (
          <Painel key={i}>
            <div style={{ display: "grid", justifyItems: "center", gap: "var(--e2)" }}>
              <Computador variante={i + 1} />
              <p style={{ margin: 0, textAlign: "center" }}><strong>{i + 1}.</strong> {l}</p>
            </div>
          </Painel>
        ))}
      </div>
    </main>
  );
}
