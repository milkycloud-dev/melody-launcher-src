import { useEffect, useRef, useState } from "react";
import { openExternalSafely } from "../../utils/safeOpen";
import { useRemoteConfig } from "../../context/RemoteConfigContext";
import { useUiText } from "../../context/UiTextContext";

const LOAD_TIMEOUT = 12000;

const ShopPanel = () => {
  const { config } = useRemoteConfig();
  const { t, link } = useUiText();
  const base = link("shop", config.link_shop || "https://notebuns.easydonate.ru/");

  // Прокрутка к товарам делается якорем в адресе, а не скриптом.
  //
  // Страница магазина чужая, и до её содержимого из рамки не дотянуться:
  // браузер запрещает читать документ с другого источника. Якорь же обрабатывает
  // сам сайт — он открывается сразу на нужном разделе.
  const anchor = t("shop.anchor", "#shop");
  const url = anchor.startsWith("#") ? base.split("#")[0] + anchor : base;

  const [ready, setReady] = useState(false);
  const [failed, setFailed] = useState(false);
  const [seed, setSeed] = useState(0);
  const timer = useRef(0);

  useEffect(() => {
    setReady(false);
    setFailed(false);
    timer.current = window.setTimeout(() => setFailed(true), LOAD_TIMEOUT);
    return () => clearTimeout(timer.current);
  }, [url, seed]);

  const onLoaded = () => {
    clearTimeout(timer.current);
    setReady(true);
    setFailed(false);
  };

  return (
    <section
      className="flex-1 min-h-0 flex flex-col gap-3 p-4 rounded-3xl overflow-hidden"
      style={{
        background: "var(--glass-tint)",
        backdropFilter: "var(--glass-blur)",
        WebkitBackdropFilter: "var(--glass-blur)",
        border: "1px solid var(--glass-hairline)",
        boxShadow: "inset 0 1px 0 rgba(255,255,255,.20), 0 10px 30px rgba(0,0,0,.30)",
      }}
    >
      <header className="flex items-end justify-between gap-4 shrink-0">
        <div className="flex flex-col gap-0.5 min-w-0">
          <h2 className="text-[20px] font-bold tracking-tight text-white">
            {t("nav.shop", "Магазин")}
          </h2>
        </div>
        <div className="flex gap-2 shrink-0">
          <button
            onClick={() => setSeed((n) => n + 1)}
            className="h-[30px] px-3 rounded-xl text-[12px] text-gray-300 border border-white/10 hover:bg-white/[.07] transition-colors cursor-pointer"
          >
            {t("shop.reload", "Обновить")}
          </button>
          <button
            onClick={() => openExternalSafely(url)}
            className="h-[30px] px-3 rounded-xl text-[12px] text-gray-300 border border-white/10 hover:bg-white/[.07] transition-colors cursor-pointer"
          >
            {t("shop.external", "Открыть в браузере")}
          </button>
        </div>
      </header>

      <div className="relative flex-1 min-h-0 rounded-2xl overflow-hidden bg-black/30 border border-white/[.06]">
        <iframe
          key={seed}
          src={url}
          title={t("nav.shop", "Магазин")}
          onLoad={onLoaded}
          className="w-full h-full border-0"
          sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox"
          referrerPolicy="no-referrer"
        />

        {!ready && !failed ? (
          <div className="absolute inset-0 grid place-items-center text-[13px] text-gray-400 pointer-events-none">
            {t("shop.loading", "Загружаем магазин...")}
          </div>
        ) : null}

        {failed ? (
          <div className="absolute inset-0 grid place-items-center bg-black/60 backdrop-blur-sm">
            <div className="flex flex-col items-center gap-3 px-6 text-center">
              <p className="text-[13px] text-gray-300 max-w-md">
                {t("shop.failed",
                  "Магазин не открылся. Попробуйте обновить или открыть в браузере.")}
              </p>
              <div className="flex gap-2">
                <button
                  onClick={() => setSeed((n) => n + 1)}
                  className="h-[34px] px-4 rounded-xl text-[13px] text-gray-200 border border-white/15 hover:bg-white/[.07] transition-colors cursor-pointer"
                >
                  {t("shop.retry", "Повторить")}
                </button>
                <button
                  onClick={() => openExternalSafely(url)}
                  className="h-[34px] px-4 rounded-xl text-[13px] font-semibold text-white cursor-pointer transition-colors"
                  style={{
                    background: "rgba(74,222,128,.18)",
                    border: "1px solid rgba(74,222,128,.50)",
                  }}
                >
                  {t("shop.external", "Открыть в браузере")}
                </button>
              </div>
            </div>
          </div>
        ) : null}
      </div>
    </section>
  );
};

export default ShopPanel;
