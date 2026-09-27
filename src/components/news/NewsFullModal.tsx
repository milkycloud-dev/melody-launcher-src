import { Portal } from "../Portal";
import { openExternalSafely } from "../../utils/safeOpen";
import { useUiText } from "../../context/UiTextContext";

export type NewsFull = {
  title: string;
  description: string;
  image: string;
  date: string;
  tag: string;
  link: string;
};

type Props = {
  news: NewsFull | null;
  onClose: () => void;
};

const NewsFullModal = ({ news, onClose }: Props) => {
  const { t } = useUiText();
  if (!news) return null;

  return (
    <Portal>
      <div
        className="fixed inset-0 z-[2100] flex items-center justify-center bg-black/80 backdrop-blur-md p-6"
        onClick={onClose}
      >
        <div
          role="dialog"
          aria-modal="true"
          onClick={(e) => e.stopPropagation()}
          className="w-full max-w-[40rem] max-h-[85vh] rounded-3xl overflow-hidden flex flex-col"
          style={{
            background: "var(--glass-tint-strong)",
            backdropFilter: "var(--glass-blur-thick)",
            WebkitBackdropFilter: "var(--glass-blur-thick)",
            border: "1px solid var(--glass-hairline)",
            boxShadow: "0 24px 64px rgba(0,0,0,.60), inset 0 1px 0 rgba(255,255,255,.20)",
          }}
        >
          {news.image ? (
            <img
              src={news.image}
              alt=""
              className="w-full h-48 object-cover shrink-0"
              onError={(e) => {
                (e.currentTarget as HTMLImageElement).style.display = "none";
              }}
            />
          ) : null}

          <div className="flex items-center gap-3 px-6 pt-5 shrink-0">
            {news.tag ? (
              <span
                className="px-2.5 py-1 rounded-full text-[11px] font-semibold"
                style={{
                  background: "var(--action-accent-soft)",
                  border: "1px solid rgba(244,114,182,.40)",
                  color: "var(--text-accent)",
                }}
              >
                {news.tag}
              </span>
            ) : null}
            {news.date ? (
              <span className="text-[12px] text-gray-400">{news.date}</span>
            ) : null}
            <div className="flex-1" />
            <button
              onClick={onClose}
              className="w-8 h-8 grid place-items-center rounded-xl bg-white/5 border border-white/10 text-gray-400 hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
            >
              ×
            </button>
          </div>

          <div className="px-6 pb-6 pt-3 overflow-y-auto">
            <h2 className="font-bold text-[19px] text-white leading-tight mb-3">
              {news.title}
            </h2>
            <p className="text-[14px] text-gray-200 leading-relaxed whitespace-pre-line">
              {news.description}
            </p>

            {news.link ? (
              <button
                onClick={() => openExternalSafely(news.link)}
                className="mt-5 px-4 py-2 rounded-xl text-[13px] font-semibold text-white transition-colors cursor-pointer"
                style={{
                  background: "rgba(74,222,128,.18)",
                  border: "1px solid rgba(74,222,128,.50)",
                }}
              >
                {t("news.open_link", "Открыть ссылку")}
              </button>
            ) : null}
          </div>
        </div>
      </div>
    </Portal>
  );
};

export default NewsFullModal;
