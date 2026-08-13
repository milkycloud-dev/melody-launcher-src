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

import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { PlayButton, ServerStatus } from "../../design/ds";
import NicknamePill from "./NicknamePill";
import { useLaunch } from "../../context/LaunchContext";
import { useUiText } from "../../context/UiTextContext";
import { useUpdateAccess } from "../../context/UpdateAccessContext";
import MaintenanceNotice from "./MaintenanceNotice";
import { formatBanEndShort, isPermanentBan } from "../ban/BanNoticeModal";

type Status = {
  state: string;
  players: number;
  max: number;
  /// Объявление администрации: on | tech | off.
  /// The administration announcement: on | tech | off.
  mode: string;
  note: string;
  /// Плагин защиты отвечает и подтверждает, что сервер принимает игроков.
  /// The protection plugin answers and confirms the server admits players.
  guard: boolean;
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
    ban, openBanNotice,
  } = useLaunch();
  const [server, setServer] = useState<Status | null>(null);
  const [asked, setAsked] = useState(false);
  const [warning, setWarning] = useState<"tech" | "off" | "unreachable" | null>(null);
  const { t, mirrors } = useUiText();

  // Пока лаунчер не получил свои данные — настройки и сведения о версии, — игра
  // не запускается ни при каких условиях. Обойти проверку, нажав «Играть»
  // быстрее, чем она закончится, было бы ровно тем же, чем она и создана
  // предотвращать.
  const { state: accessState, dataReady, openNotice: openAccessNotice } = useUpdateAccess();
  const checkingAccess = accessState === "checking";

  const askStatus = useCallback(async (): Promise<Status | null> => {
    try {
      return await invoke<Status>("server_status", { sources: mirrors("status") });
    } catch {
      return null;
    }
  }, [mirrors]);

  useEffect(() => {
    let alive = true;
    const ask = () => {
      askStatus()
        .then((s) => { if (alive) setServer(s); })
        .finally(() => { if (alive) setAsked(true); });
    };
    ask();
    const id = setInterval(ask, POLL_MS);
    return () => { alive = false; clearInterval(id); };
  }, [askStatus]);

  const mode = server?.mode ?? "on";
  const down = mode === "off";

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

  // Связь с сервером есть и плагин защиты подтвердил, что тот принимает
  // игроков. Молчание статуса — это НЕ разрешение: на старте лаунчер ещё ничего
  // не знает, и раньше в эту щель успевали нажать «Играть».
  //
  // The server answers and the protection plugin confirms it admits players. A
  // silent status is NOT permission: at startup the launcher knows nothing yet,
  // and that gap used to be enough to press "Play" through.
  const linked = Boolean(asked && server && server.guard && server.state === "online");

  // Жёлтый статус вход не закрывает: работы объявлены, но зайти можно осознанно.
  // Красный закрывает, и недоступность закрывает — это разные причины, поэтому
  // и объясняются разными окнами.
  //
  // A yellow status does not close entry: works are announced, but one may still
  // go in knowingly. Red closes it, and being unreachable closes it too — these
  // are different reasons, so they are explained by different windows.
  const serverReady = linked && mode !== "off";

  // Бан гасит только запуск игры: лаунчер остаётся рабочим, а кнопка говорит,
  // до какого числа ждать, вместо того чтобы гонять человека в чат.
  const banned = Boolean(ban);
  const banUntil = isPermanentBan(ban)
    ? t("dock.play.banForever", "никогда")
    : formatBanEndShort(ban?.date_end);

  const state = banned
    ? "banned"
    : isLoading
      ? "loading"
      : isLaunched
        ? "launched"
        : serverReady && canPlay && dataReady
          ? "idle"
          : "disabled";
  const label = banned
    ? `${t("dock.play.ban", "Бан")} · ${t("dock.play.banUntil", "истекает")} ${banUntil || "—"}`
    : isLaunched
      ? t("dock.play.launched", "В игре")
      : isLoading
        ? t("dock.play.loading", "Загрузка")
        : checkingAccess
          ? t("dock.play.checking", "Проверка")
          : t("dock.play.idle", "Играть");

  // Нажатие при объявлении не запускает игру сразу: на техработах спрашиваем
  // согласие, при недоступности — объясняем, почему запускать нечего.
  //
  // A press during an announcement does not launch at once: during maintenance
  // we ask for consent, and when unavailable we explain why there is nothing to
  // launch.
  // Нажатие при закрытом входе не запускает игру, а объясняет причину. Пока
  // статус не получен, показываем недоступность: чаще всего это и есть правда —
  // сеть или VPN не пускают запрос к серверу.
  //
  // A press while entry is closed explains the reason instead of launching.
  // Until the status arrives we report unavailability: most of the time that is
  // the truth — the network or a VPN is blocking the request to the server.
  // Состояние перечитывается ПЕРЕД решением, а не берётся из опроса раз в
  // полминуты. Объявление могли включить только что, и человек должен увидеть
  // предупреждение, а не запустить игру в разгар работ.
  //
  // Объявление старше достижимости: во время работ плагин может не отвечать
  // «принимаю игроков», и без этого порядка вместо жёлтого окна показывалось
  // «сервер не отвечает».
  const onPlay = async () => {
    if (banned) return openBanNotice();
    // Проверка ещё идёт — запускать нечего: настроек и сведений о версии у
    // лаунчера пока нет.
    if (checkingAccess) return;
    // Данных нет вовсе — вместо запуска показываем, почему.
    if (!dataReady) return openAccessNotice();

    const fresh = await askStatus();
    if (fresh) setServer(fresh);
    const freshMode = fresh?.mode ?? mode;
    const reachable = Boolean(fresh && fresh.guard && fresh.state === "online");

    if (freshMode === "off") return setWarning("off");
    if (freshMode === "tech") return setWarning("tech");
    if (!reachable) return setWarning("unreachable");
    void play();
  };

  // Подсказка под кнопкой говорит о ближайшем препятствии, а не обо всех сразу:
  // человеку нужно знать следующий шаг, а не список.
  // The hint under the button names the nearest obstacle rather than all of
  // them: a person needs the next step, not a list.
  const hint = banned
    ? t("dock.hint.banned", "Играть нельзя — нажмите, чтобы посмотреть причину и срок")
    : isLaunched
      ? t("dock.hint.keepOpen", "Не закрывайте лаунчер, пока играете — иначе сервер отключит вас")
      : isLoading
        ? progress?.status || t("dock.hint.preparing", "Готовим сборку")
        : checkingAccess
          ? t("dock.hint.checkingUpdates", "Проверяем связь с сервером обновлений...")
          : !dataReady
            ? t("dock.hint.noData", "Данные не получены — нажмите, чтобы узнать почему")
            : nickError
          ? nickError
          : !userConfig.username.trim()
            ? t("dock.hint.needNick", "Введите никнейм")
            : !asked
              ? t("dock.hint.checking", "Проверяем сервер...")
              : !linked
                ? t("dock.hint.unreachable", "Сервер не отвечает — нажмите, чтобы узнать почему")
                : down
                  ? t("dock.hint.closed", "Вход закрыт администрацией — нажмите для подробностей")
                  : mode === "tech"
                    ? t("dock.hint.tech", "Идут технические работы — нажмите для подробностей")
                    : "";

  // Подсказка — не просто текст: там, где есть что объяснить, по ней можно
  // нажать. Раньше она предлагала нажать, но нажималась только кнопка.
  const onHintClick = banned
    ? openBanNotice
    : checkingAccess
      ? undefined
      : !dataReady
        ? openAccessNotice
        : isLaunched || isLoading || !asked || nickError || !userConfig.username.trim()
      ? undefined
      : !linked
        ? () => setWarning("unreachable")
        : down
          ? () => setWarning("off")
          : mode === "tech"
            ? () => setWarning("tech")
            : undefined;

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
          onClick={
            asked && !linked
              ? () => setWarning("unreachable")
              : mode === "on"
                ? undefined
                : () => setWarning(mode as "tech" | "off")
          }
        />
      </div>

      <PlayButton
        data-splash-origin=""
        data-pulse={state === "idle" ? "on" : "off"}
        state={state}
        progress={progress?.progress ?? 0}
        label={label}
        hint={hint}
        onHintClick={onHintClick}
        onClick={onPlay}
        // Кнопка выглядит погашенной, но остаётся нажимаемой: иначе игрок
        // ткнул бы в мёртвую кнопку и не узнал, почему его не пускают.
        // Отключаем её только там, где объяснять нечего — нет ника, идёт
        // загрузка, игра уже запущена.
        // Кнопка мертва там, где объяснять нечего: идёт загрузка, игра уже
        // запущена, нет ника — или проверка связи ещё не закончилась. В
        // последнем случае нажимать просто рано, а не бесполезно.
        disabled={!banned && (isLoading || isLaunched || checkingAccess || !canPlay)}
        data-cursor={serverReady && canPlay && dataReady ? "link" : "unavailable"}
      />

      {warning ? (
        <MaintenanceNotice
          mode={warning}
          note={server?.note}
          onClose={() => setWarning(null)}
          // Запуск из окна возможен только при жёлтом статусе. Красный и
          // недоступность вход не открывают ни при каком согласии и ни для
          // кого: в это время игра запускаться не должна, а кнопка обхода
          // ровно этому и мешала.
          //
          // Во время самой игры окно остаётся объяснением и ничего не
          // запускает: второй проход по файлам сборки ломал запись в занятые
          // JVM файлы и заканчивался жалобой на нехватку прав.
          onAccept={
            warning === "tech" && !banned && !isLaunched && !isLoading
              ? () => {
                  setWarning(null);
                  void play();
                }
              : undefined
          }
        />
      ) : null}

    </div>
  );
};

export default Dock;
