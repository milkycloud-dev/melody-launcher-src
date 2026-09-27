import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open as openFile } from "@tauri-apps/plugin-dialog";
import { Portal } from "../Portal";
import { NewsDeck } from "../../design/ds";
import { uiText, useUiText } from "../../context/UiTextContext";
import { useLaunch } from "../../context/LaunchContext";
import {
  blankCard,
  buildPages,
  EMPTY_NEWS,
  type NewsCard,
  type NewsV6Data,
} from "./NewsV6";

type Props = {
  open: boolean;
  onClose: () => void;
  onPublished: () => void;
};

type PublishResult = { ok: boolean; status: string; detail: string };
type UploadResult = { ok: boolean; status: string; url: string; detail: string };

const UPLOAD_ERRORS: Record<string, string> = {
  not_editor: "Нет прав на загрузку картинок",
  rate_limited: "Слишком много загрузок за час, подождите",
  banned: "Загрузки временно закрыты",
  not_an_image: "Это не картинка",
  too_big: "Картинка тяжелее 6 МиБ",
  no_file: "Файл не читается",
  network: "Сервер загрузки недоступен",
};

function uploadError(status: string): string {
  const known = UPLOAD_ERRORS[status];
  return known
    ? uiText(`editor.upload.${status}`, known)
    : uiText("editor.upload.failed", "Не загрузилось ({status})", { status });
}

const KINDS: { value: string; label: string }[] = [
  { value: "wide", label: "editor.kind.wide|Широкая" },
  { value: "square", label: "editor.kind.square|Квадратная" },
];

const field =
  "w-full rounded-xl bg-black/30 border border-white/10 px-3 py-2 text-[13px] " +
  "text-white outline-none focus:border-emerald-400/60 transition-colors";

const NewsEditor = ({ open, onClose, onPublished }: Props) => {
  const { mirrors, endpoint, t } = useUiText();
  const { userConfig } = useLaunch();
  const [pendingApproval, setPendingApproval] = useState(false);
  const [draft, setDraft] = useState<NewsV6Data>(EMPTY_NEWS);
  const [selected, setSelected] = useState(0);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<string>("");
  const [dirty, setDirty] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [published, setPublished] = useState(false);

  useEffect(() => {
    if (!open) return;
    setResult("");
    setPublished(false);
    invoke<NewsV6Data>("fetch_news_v6", { mirrors: mirrors("news") })
      .then((v) => {
        const data = v && Array.isArray(v.cards) ? v : EMPTY_NEWS;
        setDraft({ ...data, cards: data.cards.map((c) => ({ ...c })) });
        setSelected(0);
        setDirty(false);
      })
      .catch(() => setDraft({ ...EMPTY_NEWS, cards: [] }));
  }, [open, mirrors]);

  const cards = draft.cards;
  const current = cards[selected];
  const pages = useMemo(() => buildPages(cards), [cards]);

  const patch = (changes: Partial<NewsCard>) => {
    setDraft((d) => ({
      ...d,
      cards: d.cards.map((c, i) => (i === selected ? { ...c, ...changes } : c)),
    }));
    setDirty(true);
  };

  const addCard = () => {
    setDraft((d) => ({ ...d, cards: [...d.cards, blankCard()] }));
    setSelected(cards.length);
    setDirty(true);
  };

  const removeCard = (index: number) => {
    setDraft((d) => ({ ...d, cards: d.cards.filter((_, i) => i !== index) }));
    setSelected((s) => Math.max(0, s > index ? s - 1 : s));
    setDirty(true);
  };

  const move = (index: number, delta: number) => {
    const target = index + delta;
    if (target < 0 || target >= cards.length) return;
    setDraft((d) => {
      const next = [...d.cards];
      [next[index], next[target]] = [next[target], next[index]];
      return { ...d, cards: next };
    });
    setSelected(target);
    setDirty(true);
  };

  const pickImage = async () => {
    const picked = await openFile({
      multiple: false,
      filters: [{ name: t("editor.images", "Картинки"), extensions: ["png", "jpg", "jpeg", "gif", "webp"] }],
    });
    if (typeof picked !== "string") return;

    setUploading(true);
    setResult("");
    try {
      const res = await invoke<UploadResult>("upload_news_image", {
        endpoint: endpoint("pics_upload", ""),
        nick: userConfig.username || "",
        path: picked,
      });
      if (res.ok) {
        patch({ image: res.url });
        setResult(t("editor.uploaded", "Картинка загружена"));
      } else {
        setResult(uploadError(res.status));
      }
    } catch (e) {
      setResult(t("editor.upload_error", "Ошибка загрузки: {error}", { error: String(e).slice(0, 120) }));
    } finally {
      setUploading(false);
    }
  };

  const publish = async () => {
    setBusy(true);
    setResult("");
    setPublished(false);
    setPendingApproval(false);
    try {
      const res = await invoke<PublishResult>("publish_news_v6", {
        endpoint: endpoint("news_publish", ""),
        nick: userConfig.username || "",
        news: { ...draft, version: 6 },
      });
      if (res.ok && res.status === "pending") {
        setResult("");
        setPendingApproval(true);
      } else if (res.ok) {
        setResult("");
        setPublished(true);
        setDirty(false);
        onPublished();
      } else {
        setResult(t("editor.not_published", "Не опубликовано ({status}). {detail}", { status: res.status, detail: res.detail.slice(0, 160) }));
      }
    } catch (e) {
      setResult(t("editor.send_error", "Ошибка отправки: {error}", { error: String(e).slice(0, 160) }));
    } finally {
      setBusy(false);
    }
  };

  if (!open) return null;

  return (
    <Portal>
      <div className="fixed inset-0 z-[2200] flex items-center justify-center bg-black/80 backdrop-blur-md p-6">
        <div
          role="dialog"
          aria-modal="true"
          className="w-full max-w-[64rem] h-[85vh] rounded-3xl overflow-hidden flex flex-col"
          style={{
            background: "var(--glass-tint-strong)",
            backdropFilter: "var(--glass-blur-thick)",
            WebkitBackdropFilter: "var(--glass-blur-thick)",
            border: "1px solid var(--glass-hairline)",
            boxShadow: "0 24px 64px rgba(0,0,0,.60), inset 0 1px 0 rgba(255,255,255,.20)",
          }}
        >
          <header className="flex items-center gap-3 px-6 py-4 border-b border-white/10">
            <span className="text-lg">📰</span>
            <h2 className="font-bold text-[15px] text-white">{t("editor.title", "Редактор новостей")}</h2>
            <span className="text-[12px] text-gray-500">
              {cards.length === 1
                ? t("editor.cards_one", "{count} карточка", { count: cards.length })
                : t("editor.cards_many", "{count} карточек", { count: cards.length })}
              {dirty ? ` · ${t("editor.unsaved", "есть несохранённые правки")}` : ""}
            </span>
            <div className="flex-1" />
            <button
              onClick={onClose}
              className="w-8 h-8 grid place-items-center rounded-xl bg-white/5 border border-white/10 text-gray-400 hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
            >
              ×
            </button>
          </header>

          <div className="flex-1 min-h-0 flex">
            <aside className="w-56 shrink-0 border-r border-white/10 flex flex-col">
              <div className="flex-1 overflow-y-auto p-2 flex flex-col gap-1">
                {cards.map((c, i) => (
                  <button
                    key={c.id || i}
                    onClick={() => setSelected(i)}
                    className={`text-left px-3 py-2 rounded-xl text-[12px] transition-colors cursor-pointer ${
                      i === selected
                        ? "bg-emerald-400/15 text-white border border-emerald-400/40"
                        : "text-gray-400 hover:bg-white/5 border border-transparent"
                    }`}
                  >
                    <div className="truncate font-medium">
                      {c.title || t("editor.untitled", "Без заголовка")}
                    </div>
                    <div className="text-[11px] text-gray-500">
                      {c.kind === "square" ? t("editor.kind.square_short", "квадратная") : t("editor.kind.wide_short", "широкая")}
                    </div>
                  </button>
                ))}
              </div>
              <button
                onClick={addCard}
                className="m-2 py-2 rounded-xl text-[13px] text-emerald-300 bg-emerald-400/10 border border-emerald-400/35 hover:bg-emerald-400/20 transition-colors cursor-pointer"
              >
                + {t("editor.add", "Добавить карточку")}
              </button>
            </aside>

            <section className="flex-1 min-w-0 flex flex-col">
              <div className="h-[248px] shrink-0 p-4 border-b border-white/10">
                {pages.length ? (
                  <NewsDeck pages={pages} height="fill" interval={3600000} />
                ) : (
                  <div className="h-full grid place-items-center text-[13px] text-gray-500">
                    {t("editor.preview_empty", "Добавьте карточку, и здесь появится предпросмотр")}
                  </div>
                )}
              </div>

              <div className="flex-1 overflow-y-auto p-4">
                {current ? (
                  <div className="flex flex-col gap-3">
                    <div className="flex gap-2">
                      {KINDS.map((k) => (
                        <button
                          key={k.value}
                          onClick={() => patch({ kind: k.value })}
                          className={`px-3 py-1.5 rounded-lg text-[12px] border transition-colors cursor-pointer ${
                            current.kind === k.value
                              ? "bg-emerald-400/15 text-emerald-300 border-emerald-400/45"
                              : "text-gray-400 border-white/10 hover:bg-white/5"
                          }`}
                        >
                          {t(k.label.split("|")[0], k.label.split("|")[1])}
                        </button>
                      ))}
                      <div className="flex-1" />
                      <button
                        onClick={() => move(selected, -1)}
                        className="px-2.5 py-1.5 rounded-lg text-[12px] text-gray-300 border border-white/10 hover:bg-white/5 cursor-pointer"
                      >
                        ↑
                      </button>
                      <button
                        onClick={() => move(selected, 1)}
                        className="px-2.5 py-1.5 rounded-lg text-[12px] text-gray-300 border border-white/10 hover:bg-white/5 cursor-pointer"
                      >
                        ↓
                      </button>
                      <button
                        onClick={() => removeCard(selected)}
                        className="px-3 py-1.5 rounded-lg text-[12px] text-red-300 border border-red-400/30 hover:bg-red-500/10 cursor-pointer"
                      >
                        {t("editor.delete", "Удалить")}
                      </button>
                    </div>

                    <input
                      className={field}
                      value={current.title}
                      onChange={(e) => patch({ title: e.target.value })}
                      placeholder={t("editor.field.title", "Заголовок")}
                      maxLength={80}
                    />
                    <textarea
                      className={`${field} min-h-[84px] resize-none`}
                      value={current.text}
                      onChange={(e) => patch({ text: e.target.value })}
                      placeholder={t("editor.field.text", "Текст карточки")}
                      maxLength={400}
                    />
                    <div className="grid grid-cols-2 gap-3">
                      <input
                        className={field}
                        value={current.tag}
                        onChange={(e) => patch({ tag: e.target.value })}
                        placeholder={t("editor.field.tag", "Метка (например, Обновление)")}
                        maxLength={24}
                      />
                      <input
                        className={field}
                        value={current.date}
                        onChange={(e) => patch({ date: e.target.value })}
                        placeholder={t("editor.field.date", "Дата (2026-08-02)")}
                        maxLength={10}
                      />
                    </div>
                    <div className="flex gap-2">
                      <input
                        className={field}
                        value={current.image}
                        onChange={(e) => patch({ image: e.target.value })}
                        placeholder={t("editor.field.image", "Ссылка на картинку (https://...)")}
                      />
                      <button
                        onClick={pickImage}
                        disabled={uploading}
                        title={t("editor.upload_hint", "Загрузить картинку с компьютера")}
                        className="shrink-0 px-3 rounded-xl text-[12px] text-emerald-300 bg-emerald-400/10 border border-emerald-400/35 hover:bg-emerald-400/20 transition-colors cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
                      >
                        {uploading ? t("editor.uploading", "Гружу...") : t("editor.upload", "Своя")}
                      </button>
                    </div>
                    {current.image ? (
                      <img
                        src={current.image}
                        alt=""
                        className="w-full h-28 object-cover rounded-xl border border-white/10"
                        onError={(e) => {
                          (e.currentTarget as HTMLImageElement).style.display = "none";
                        }}
                      />
                    ) : null}
                    <input
                      className={field}
                      value={current.link}
                      onChange={(e) => patch({ link: e.target.value })}
                      placeholder={t("editor.field.link", "Куда ведёт нажатие (https://...)")}
                    />
                  </div>
                ) : (
                  <div className="h-full grid place-items-center text-[13px] text-gray-500">
                    {t("editor.no_cards", "Карточек нет")}
                  </div>
                )}
              </div>
            </section>
          </div>

          {published ? (
            <div
              className="mx-6 mb-1 mt-3 px-4 py-3 rounded-2xl text-[13px] text-emerald-200"
              style={{
                background: "rgba(74,222,128,.12)",
                border: "1px solid rgba(74,222,128,.40)",
              }}
            >
              {t("editor.published", "Новость опубликована. В лаунчере она появится в течение 5 минут.")}
            </div>
          ) : null}

          {pendingApproval ? (
            <div
              className="mx-6 mb-1 mt-3 px-4 py-3 rounded-2xl text-[13px] text-amber-100"
              style={{
                background: "rgba(251,191,36,.12)",
                border: "1px solid rgba(251,191,36,.40)",
              }}
            >
              {t("editor.pending", "Отправлено на подтверждение. Новость появится, когда администратор её одобрит. Черновик сохранён здесь, пока заявку не рассмотрят.")}
            </div>
          ) : null}

          <footer className="flex items-center gap-3 px-6 py-4 border-t border-white/10">
            <span className="text-[12px] text-gray-500 truncate">
              {result || (draft.updated ? t("editor.last_published", "Последняя публикация: {date}", { date: draft.updated }) : "")}
            </span>
            <div className="flex-1" />
            <button
              onClick={onClose}
              className="px-4 py-2 rounded-xl text-[13px] text-gray-300 border border-white/10 hover:bg-white/5 transition-colors cursor-pointer"
            >
              {t("common.close", "Закрыть")}
            </button>
            <button
              onClick={publish}
              disabled={busy || !cards.length}
              className="px-5 py-2 rounded-xl text-[13px] font-semibold text-white transition-colors cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
              style={{
                background: "rgba(74,222,128,.18)",
                border: "1px solid rgba(74,222,128,.50)",
              }}
            >
              {busy ? t("editor.publishing", "Публикую...") : t("editor.publish", "Опубликовать")}
            </button>
          </footer>
        </div>
      </div>
    </Portal>
  );
};

export default NewsEditor;
