import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Item } from "./bindings/Item";
import type { Opcoes } from "./bindings/Opcoes";

export default function App() {
  const [itens, setItens] = useState<Item[] | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [carregando, setCarregando] = useState(false);

  async function varrer() {
    setCarregando(true);
    setErro(null);
    try {
      const opcoes = await invoke<Opcoes>("opcoes_padrao");
      setItens(await invoke<Item[]>("varrer", { opcoes: { ...opcoes, sem_projetos: true } }));
    } catch (e) {
      setErro(String(e));
    } finally {
      setCarregando(false);
    }
  }

  return (
    <main style={{ fontFamily: "sans-serif", padding: 24 }}>
      <h1>limpa-pc</h1>
      <button onClick={varrer} disabled={carregando}>
        {carregando ? "Varrendo…" : "Varrer"}
      </button>
      {erro && <p role="alert">Erro: {erro}</p>}
      {itens && (
        <>
          <p>{itens.length} itens encontrados.</p>
          <ul>
            {itens.slice(0, 20).map((i, n) => (
              <li key={n}>
                [{i.risco}] {i.nome} — {i.secao}
                {i.tamanho != null && ` (${(i.tamanho / 1048576).toFixed(0)} MB)`}
              </li>
            ))}
          </ul>
        </>
      )}
    </main>
  );
}
