import { useState } from "react";
import { Icon } from "../../design/ds";
import { useUiText } from "../../context/UiTextContext";

type Props = {
  value: string;
  onChange: (v: string) => void;
  error: string;
  disabled?: boolean;
  onSubmit?: () => void;
};

const NicknamePill = ({ value, onChange, error, disabled, onSubmit }: Props) => {
  const { t } = useUiText();
  const [broken, setBroken] = useState(false);
  const valid = !error && value.trim().length >= 3;
  const letter = value ? value[0].toUpperCase() : "?";

  return (
    <label
      className="flex items-center gap-2 h-[34px] pl-1.5 pr-3.5 rounded-full"
      style={{
        background: "rgba(255,255,255,.10)",
        backdropFilter: "blur(18px) saturate(150%)",
        WebkitBackdropFilter: "blur(18px) saturate(150%)",
        border: `1px solid ${
          error
            ? "rgba(239,68,68,.55)"
            : valid
              ? "rgba(74,222,128,.45)"
              : "rgba(255,255,255,.14)"
        }`,
        boxShadow: valid
          ? "inset 0 1px 0 rgba(255,255,255,.20), 0 2px 10px rgba(0,0,0,.28), 0 0 16px rgba(74,222,128,.14)"
          : "inset 0 1px 0 rgba(255,255,255,.20), 0 2px 10px rgba(0,0,0,.28)",
        opacity: disabled ? 0.65 : 1,
      }}
    >
      {valid && !broken ? (
        <img
          src={`https://minotar.net/helm/${encodeURIComponent(value.trim())}/24.png`}
          alt=""
          width={24}
          height={24}
          onError={() => setBroken(true)}
          className="w-6 h-6 rounded-[7px]"
          style={{ imageRendering: "pixelated", background: "rgba(0,0,0,.60)" }}
        />
      ) : (
        <span
          className="grid place-items-center w-6 h-6 rounded-[7px] text-[12px] font-bold"
          style={{ background: "rgba(0,0,0,.60)", color: "#f9a8d4" }}
        >
          {letter}
        </span>
      )}

      <input
        type="text"
        value={value}
        disabled={disabled}
        maxLength={16}
        spellCheck={false}
        placeholder={t("dock.nick_placeholder", "Никнейм")}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") onSubmit?.();
        }}
        className="w-[112px] bg-transparent border-none outline-none text-white text-[13px] font-semibold"
        style={{ letterSpacing: "-.005em" }}
      />

      {valid ? (
        <span className="flex text-[#4ade80]">
          <Icon name="check" size={14} />
        </span>
      ) : null}
    </label>
  );
};

export default NicknamePill;
