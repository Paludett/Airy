import { useEffect, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { useT } from "./i18n";
import { Banner } from "./ui/Banner";
import { Botao } from "./ui/Botao";

export default function Atualizacao() {
  const { t } = useT();
  const [update, setUpdate] = useState<Update | null>(null);
  const [estado, setEstado] = useState<"instalando" | "instalada" | "erro" | null>(null);

  useEffect(() => {
    if (import.meta.env.DEV) return;
    let ativa = true;
    void check({ timeout: 15000 }).then((nova) => {
      if (ativa) setUpdate(nova);
      else return nova?.close();
    }).catch((erro: unknown) => console.warn("Updater", erro));
    return () => { ativa = false; };
  }, []);

  async function instalar(nova: Update) {
    setEstado("instalando");
    try {
      await nova.downloadAndInstall();
      setEstado("instalada");
      setUpdate(null);
      void nova.close().catch(console.warn);
    } catch (erro) {
      console.warn("Updater", erro);
      setEstado("erro");
    }
  }

  function dispensar(nova: Update) {
    setUpdate(null);
    setEstado(null);
    void nova.close().catch(console.warn);
  }

  if (!update && !estado) return null;
  return (
    <Banner tipo={estado === "erro" ? "aviso" : "info"}>
      <div role="status">
        {estado ? t(`update.${estado}`) : update && t("update.disponivel", { v: update.version })}
      </div>
      {update && estado !== "instalando" && (
        <>
          <Botao onClick={() => void instalar(update)}>{t("update.instalar")}</Botao>
          <Botao variante="fantasma" onClick={() => dispensar(update)}>
            {t("update.dispensar")}
          </Botao>
        </>
      )}
    </Banner>
  );
}
