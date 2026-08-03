type Props = {
  name: string;
  avatar: string;
  live?: boolean;
  onClick?: () => void;
};

const HostAvatar = ({ name, avatar, live = false, onClick }: Props) => (
  <button
    type="button"
    onClick={onClick}
    title={name}
    className="relative w-9 h-9 mx-auto shrink-0 rounded-full overflow-visible cursor-pointer"
  >
    <img
      src={avatar}
      alt={name}
      width={36}
      height={36}
      className="w-9 h-9 rounded-full object-cover"
      style={{
        border: live ? "2px solid rgba(74,222,128,.85)" : "2px solid rgba(255,255,255,.14)",
      }}
    />
    <span
      className="absolute -bottom-0.5 -right-0.5 w-2.5 h-2.5 rounded-full"
      style={{
        background: live ? "#4ade80" : "#6b7280",
        border: "2px solid rgba(9,10,15,.95)",
        boxShadow: live ? "0 0 8px rgba(74,222,128,.85)" : "none",
      }}
    />
  </button>
);

export default HostAvatar;
