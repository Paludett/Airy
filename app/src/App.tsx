import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Varredura from "./telas/Varredura";
import Historico from "./telas/Historico";
import Configuracoes, { aplicarTema } from "./telas/Configuracoes";
import type { Config } from "./bindings/Config";
import Shell, { type Tela } from "./Shell";
import Atualizacao from "./Atualizacao";
import { I18nProvider, resolver } from "./i18n";

export default function App() {
  const [idioma, setIdioma] = useState("auto");
  useEffect(() => {
    invoke<Config>("ler_config").then((c) => setIdioma(c.idioma));
  }, []);
  return (
    <I18nProvider idioma={resolver(idioma)}>
      <Conteudo onIdioma={setIdioma} />
    </I18nProvider>
  );
}

function Conteudo({ onIdioma }: { onIdioma: (i: string) => void }) {
  const [tela, setTela] = useState<Tela>("varredura");

  const [modoSeguro, setModoSeguro] = useState(false);
  const [aviso, setAviso] = useState<string | null>(null);

  useEffect(() => {
    invoke<string | null>("aviso_permissao").then(setAviso);
    invoke<Config>("ler_config").then((c) => aplicarTema(c.tema));
  }, []);
  // relê ao trocar de aba: o modo seguro pode ter mudado em Configurações
  useEffect(() => {
    invoke<Config>("ler_config").then((c) => setModoSeguro(c.modo_seguro));
  }, [tela]);

  return (
    <Shell tela={tela} onTela={setTela} modoSeguro={modoSeguro} aviso={aviso}>
      <Atualizacao />
      {tela === "config" && <Configuracoes onIdioma={onIdioma} />}
      {tela === "historico" && <Historico />}
      {/* sempre montado, só escondido: preserva seleção/filtros/revisão ao trocar de aba */}
      <div className="app-varr" hidden={tela !== "varredura"}>
        <Varredura ativa={tela === "varredura"} />
      </div>
    </Shell>
  );
}
