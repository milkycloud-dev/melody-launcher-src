// =============================================================================
// Нижняя панель: ник, статус сервера, запуск / Bottom dock: nick, status, play
// =============================================================================
//
// По макету главное действие лежит по центру снизу, а не в углу бокового меню.
// Панель ничего не решает сама: состояние запуска общее и приходит из контекста,
// потому что о нём же знают окна бана и кика.
//
// In the layout the main action sits centred at the bottom rather than in the
// corner of the side menu. The dock decides nothing on its own: the launch state
// is shared and comes from the context, because the ban and kick windows know
// about it too.
// =============================================================================

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { PlayButton, ServerStatus } from "../../design/ds";
import NicknamePill from "./NicknamePill";
import { useLaunch } from "../../context/LaunchContext";
import { useUiText } from "../../context/UiTextContext";
import MaintenanceNotice from "./MaintenanceNotice";

type Status = {
  state: string;
  players: number;
  max: number;
  /// Объявление администрации: on | tech | off.
  /// The administration announcement: on | tech | off.
  mode: string;
  note: string;
};

/// Как часто переспрашивать сервер.
///
/// Полминуты: счётчик игроков — справочная величина, а не то, за чем следят
/// секунда в секунду. Чаще значило бы стучаться в игровой сервер с каждого
/// открытого лаунчера без всякой пользы.
///
/// How often to re-ask the server.
///
/// Half a minute: the player counter is a reference figure, not something
/// watched second by second. More often would mean knocking on the game server
/// from every open launcher to no purpose.
const POLL_MS = 30_000;

const Dock = () => {
  const {
    userConfig, nickError, isLoading, isLaunched, canPlay, progress, setNick, play,
  } = useLaunch();
  const [server, setServer] = useState<Status | null>(null);
  const [asked, setAsked] = useState(false);
  const [warning, setWarning] = useState<"tech" | "off" | null>(null);
  const { t, mirrors } = useUiText();

  useEffect(() => {
    let alive = true;
    const ask = () => {
      invoke<Status>("server_status", { sources: mirrors("status") })
        .then((s) => { if (alive) setServer(s); })
        .catch(() => { if (alive) setServer(null); })
        .finally(() => { if (alive) setAsked(true); });
    };
    ask();
    const id = setInterval(ask, POLL_MS);
    return () => { alive = false; clearInterval(id); };
  }, [mirrors]);

  const mode = server?.mode ?? "on";
  const down = mode === "off";

  // Администратор входит даже при красном статусе — ему нужно попасть на сервер
  // именно тогда, когда для остальных он закрыт.
  // The admin gets in even on a red status — that is exactly when they need to
  // reach the server while it is closed to everyone else.
  const adminNick = userConfig.username.trim().toLowerCase() === "milkydev";

  // Что показывает индикатор. Объявление старше факта: если администрация
  // сказала «техработы», сервер отвечает или нет — человеку важно именно это.
  //
  // What the indicator shows. The announcement outranks the fact: if the
  // administration said "maintenance", whether the server answers or not, that
  // is what matters to the person.
  const indicator = !server
    ? "checking"
    : down
      ? "offline"
      : mode === "tech"
        ? "maintenance"
        : server.state;

  // Пока статус сервера не получен, играть нельзя: кнопка не должна быть
  // активной до ответа — иначе игрок жмёт вслепую, не зная, работает ли сервер.
  // Until the server status arrives the button stays inactive: otherwise the
  // player clicks blind, not knowing whether the server is up.
  const state = isLoading
    ? "loading"
    : isLaunched
      ? "launched"
      : asked && canPlay && (!down || adminNick)
        ? "idle"
        : "disabled";
  const label = isLaunched
    ? t("dock.play.launched", "В игре")
    : isLoading
      ? t("dock.play.loading", "Загрузка")
      : t("dock.play.idle", "Играть");

  // Нажатие при объявлении не запускает игру сразу: на техработах спрашиваем
  // согласие, при недоступности — объясняем, почему запускать нечего.
  //
  // A press during an announcement does not launch at once: during maintenance
  // we ask for consent, and when unavailable we explain why there is nothing to
  // launch.
  const onPlay = () => {
    if (!asked) return;
    if (!adminNick && down) return setWarning("off");
    if (!adminNick && mode === "tech") return setWarning("tech");
    void play();
  };

  // Подсказка под кнопкой говорит о ближайшем препятствии, а не обо всех сразу:
  // человеку нужно знать следующий шаг, а не список.
  // The hint under the button names the nearest obstacle rather than all of
  // them: a person needs the next step, not a list.
  const hint = isLaunched
    ? t("dock.hint.keepOpen", "Не закрывайте лаунчер, пока играете — иначе сервер отключит вас")
    : isLoading
      ? progress?.status || t("dock.hint.preparing", "Готовим сборку")
      : nickError
        ? nickError
        : !userConfig.username.trim()
          ? t("dock.hint.needNick", "Введите никнейм")
          : !asked
            ? t("dock.hint.checking", "Проверяем сервер...")
            : "";

  return (
    <div className="shrink-0 flex flex-col items-center gap-3 px-6 pb-8 pt-5">
      <div className="flex items-center gap-2.5">
        <NicknamePill
          value={userConfig.username}
          onChange={setNick}
          error={nickError}
          disabled={isLoading || isLaunched}
          onSubmit={onPlay}
        />
        {/* Пока сервер не ответил, показываем «проверяем», а не «оффлайн»:
            неизвестность и недоступность — разные вещи.
            Until the server answers we show "checking" rather than "offline":
            not knowing and being unreachable are different things. */}
        <ServerStatus
          label={!asked ? t("server.loading", "Загрузка...") : undefined}
          state={indicator}
          players={server?.players}
          max={server?.max}
          onClick={mode === "on" ? undefined : () => setWarning(mode as "tech" | "off")}
        />
      </div>

      <PlayButton
        data-splash-origin=""
        data-pulse={state === "idle" ? "on" : "off"}
        state={state}
        progress={progress?.progress ?? 0}
        label={label}
        hint={hint}
        onClick={onPlay}
        disabled={!asked || (!canPlay && !down)}
        data-cursor={asked && (canPlay || down) ? "link" : "unavailable"}
      />

      {warning ? (
        <MaintenanceNotice
          mode={warning}
          note={server?.note}
          onClose={() => setWarning(null)}
          onAccept={() => {
            setWarning(null);
            void play();
          }}
        />
      ) : null}

    </div>
  );
};

export default Dock;
