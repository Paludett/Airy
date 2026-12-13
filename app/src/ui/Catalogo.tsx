import { useState } from "react";
import { Download, Moon, Sun } from "lucide-react";
import { Banner } from "./Banner";
import { Botao } from "./Botao";
import { Busca, Campo, Seletor } from "./Campos";
import { Checkbox } from "./Checkbox";
import { Chip } from "./Chip";
import { Numero } from "./Numero";
import { Painel } from "./Painel";
import { Passos } from "./Passos";
import { Progresso } from "./Progresso";
import { Switch } from "./Switch";
import { TagDestino, TagRisco } from "./Tags";
import "./ui.css";

export default function Catalogo() {
  const [escuro, setEscuro] = useState(false);
  const [sw, setSw] = useState(true);
  const [chip, setChip] = useState(true);
  const [num, setNum] = useState("12,4 GB");
  const tema = (e: boolean) => {
    setEscuro(e);
    document.documentElement.dataset.tema = e ? "escuro" : "claro";
  };
  return (
    <main style={{ padding: "var(--e5)", display: "grid", gap: "var(--e4)", maxWidth: 820, margin: "0 auto" }}>
      <Botao variante="fantasma" icone={escuro ? <Sun size={16} /> : <Moon size={16} />} onClick={() => tema(!escuro)}>
        {escuro ? "Tema claro" : "Tema escuro"}
      </Botao>
      <Painel regua>
        <Painel.Titulo>Botões</Painel.Titulo>
        <div className="ui-linha">
          <Botao variante="primario" icone={<Download size={16} />}>Primário</Botao>
          <Botao variante="primario" tamanho="grande">Grande</Botao>
          <Botao>Secundário</Botao>
          <Botao variante="perigo">Perigo</Botao>
          <Botao variante="fantasma">Fantasma</Botao>
          <Botao variante="primario" disabled>Desabilitado</Botao>
        </div>
      </Painel>
      <Painel>
        <Painel.Titulo>Tags</Painel.Titulo>
        <div className="ui-linha">
          {(["Seguro", "Revisar", "Cuidado", "Info"] as const).map((r) => <TagRisco key={r} risco={r} />)}
          <TagDestino destino="Lixeira" />
          <TagDestino destino="Definitivo" />
        </div>
      </Painel>
      <Painel>
        <Painel.Titulo>Seleção</Painel.Titulo>
        <div className="ui-linha">
          <label className="ui-linha"><Checkbox defaultChecked /> Marcado</label>
          <label className="ui-linha"><Checkbox /> Vazio</label>
          <label className="ui-linha"><Checkbox indeterminado /> Misto</label>
          <label className="ui-linha"><Switch marcado={sw} onChange={setSw} aria-label="Modo seguro" /> Modo seguro</label>
          <Chip ativo={chip} onClick={() => setChip(!chip)}>Seguro</Chip>
          <Chip>Revisar</Chip>
        </div>
      </Painel>
      <Painel>
        <Painel.Titulo>Campos</Painel.Titulo>
        <div style={{ display: "grid", gap: "var(--e3)" }}>
          <Campo rotulo="Pasta" ajuda="Caminho absoluto" placeholder="/home/..." />
          <Campo rotulo="Com erro" erro="Caminho inválido" defaultValue="x" />
          <Busca placeholder="Buscar" aria-label="Buscar" />
          <Seletor aria-label="Risco"><option>Todos os riscos</option><option>Seguro</option></Seletor>
        </div>
      </Painel>
      <Painel>
        <Painel.Titulo>Banners e progresso</Painel.Titulo>
        <div style={{ display: "grid", gap: "var(--e3)" }}>
          <Banner tipo="info">Informação.</Banner>
          <Banner tipo="aviso">Aviso.</Banner>
          <Banner tipo="perigo">Perigo.</Banner>
          <Progresso valor={60} rotulo="60%" />
          <Progresso rotulo="Indeterminado" />
        </div>
      </Painel>
      <Painel>
        <Painel.Titulo>Passos e número</Painel.Titulo>
        <Passos atual={2} />
        <Numero valor={num} rolar rotulo="encontrados" />
        <Botao onClick={() => setNum(num === "12,4 GB" ? "98,7 GB" : "12,4 GB")}>Trocar valor</Botao>
      </Painel>
    </main>
  );
}
