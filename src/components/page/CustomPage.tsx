import type { CustomPage as Page } from "../../live/schema";
import { openExternalSafely } from "../../utils/safeOpen";

export default function CustomPage({ page }: { page: Page }) {
  return (
    <article
      className="flex-1 min-h-0 overflow-y-auto rounded-3xl px-7 py-6 flex flex-col gap-3"
      style={{
        background: "var(--glass-regular)",
        backdropFilter: "var(--glass-blur)",
        WebkitBackdropFilter: "var(--glass-blur)",
        border: "1px solid var(--glass-hairline)",
      }}
    >
      <h1 className="text-xl font-bold text-white tracking-tight">{page.title}</h1>
      {page.blocks.map((block, i) =>
        block.type === "heading" ? (
          <h2 key={i} className="text-[15px] font-semibold text-white mt-2">
            {block.text}
          </h2>
        ) : block.type === "link" ? (
          <button
            key={i}
            type="button"
            onClick={() => openExternalSafely(block.url)}
            className="self-start text-[13px] text-sky-300 hover:text-sky-200 underline underline-offset-2 cursor-pointer"
          >
            {block.text}
          </button>
        ) : (
          <p key={i} className="text-[13px] leading-[1.7] text-gray-200 whitespace-pre-line">
            {block.text}
          </p>
        ),
      )}
    </article>
  );
}
