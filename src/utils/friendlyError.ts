import { uiText } from "../context/UiTextContext";

// =============================================================================
// Перевод «сырых» ошибок в понятный текст / Friendly error translation
// =============================================================================
//
// Бэкенд на Rust возвращает ошибки строками. Иногда это системные/сетевые
// сообщения вроде "reqwest error: connection reset": они пугают обычных
// пользователей. Здесь мы сопоставляем такие сообщения с понятным русским
// текстом. Если совпадений нет, показываем общее сообщение, а оригинал
// добавляем мелким текстом (для поддержки/диагностики).
//
// The Rust backend returns errors as strings. Sometimes these are system/network
// messages like "reqwest error: connection reset" that scare regular users.
// Here we map such messages to clear Russian text. If nothing matches, we show a
// generic message and append the original in small text (for support/diagnostics).
// =============================================================================

// Правило сопоставления: если в тексте ошибки встречается любой из `match`
// (регистр не важен), показываем `message`.
// Matching rule: if the error text contains any of `match` (case-insensitive),
// show `message`.
type ErrorRule = { match: string[]; key: string; message: string };

const ERROR_RULES: ErrorRule[] = [
  {
    match: ["connection reset", "connection closed", "connection aborted", "broken pipe"],
    key: "error.connection_reset",
    message: "Связь с сервером прервалась. Проверьте интернет и попробуйте снова.",
  },
  {
    match: ["timed out", "timeout", "истек", "истёк", "тайм-аут", "operation timed out"],
    key: "error.timeout",
    message: "Сервер не отвечает (превышено время ожидания). Проверьте интернет и попробуйте позже.",
  },
  {
    match: [
      "dns",
      "failed to lookup",
      "name or service not known",
      "nodename nor servname",
      "resolve",
    ],
    key: "error.dns",
    message: "Не удалось найти сервер. Проверьте интернет-соединение.",
  },
  {
    match: ["connection refused", "connect error", "connectionreset", "tcp connect"],
    key: "error.refused",
    message: "Не удалось подключиться к серверу. Возможно, он временно недоступен.",
  },
  {
    // Ошибка приходит из игры при входе на сервер: система не дала локальный
    // адрес, к которому можно привязать сокет. Правило стоит выше общего «java»,
    // иначе оно перехватывало бы её и советовало переустановить Java.
    match: ["bindexception", "cannot assign requested address", "address already in use"],
    key: "error.bind",
    message: "Сеть не дала адрес для подключения. Чаще всего мешает VPN или "
      + "виртуальный сетевой адаптер: отключите VPN либо смените в нём сервер и попробуйте снова.",
  },
  {
    // Windows-код WSAEACCES: сокет запретила не игра и не система прав на файлы,
    // а сетевой фильтр антивируса. Правило стоит выше общего «permission denied»,
    // иначе игроку советовали бы запуск от администратора, который тут не лечит.
    match: ["getsockopt", "permission denied: connect", "socketexception: permission denied"],
    key: "error.socket_permission",
    message: "Антивирус или брандмауэр не пропустил игру в сеть. Разрешите java.exe "
      + "из папки игры в антивирусе (ESET, Kaspersky и подобные) или временно отключите "
      + "его сетевой экран и попробуйте снова.",
  },
  {
    match: ["certificate", "tls", "ssl", "invalid peer certificate"],
    key: "error.tls",
    message: "Проблема с защищённым соединением. Проверьте дату/время на компьютере и антивирус.",
  },
  {
    match: ["ошибка соединения", "http client error", "reqwest", "error sending request"],
    key: "error.http",
    message: "Не удалось связаться с сервером. Проверьте интернет и попробуйте снова.",
  },
  {
    match: ["подпись манифеста", "signature", "недействительна"],
    key: "error.signature",
    message: "Проверка подлинности файлов не прошла. Обновите лаунчер до последней версии.",
  },
  {
    match: ["расшифровать", "decrypt", "ключ шифрования", "неверный ключ"],
    key: "error.decrypt",
    message: "Не удалось прочитать данные сервера. Обновите лаунчер до последней версии.",
  },
  {
    match: ["hash mismatch", "хэш", "hash", "integrity", "целостност"],
    key: "error.hash",
    message: "Файл скачался с ошибкой. Попробуйте запустить снова, лаунчер докачает его заново.",
  },
  {
    match: ["no space", "недостаточно места", "disk full", "not enough space"],
    key: "error.disk",
    message: "На диске недостаточно места. Освободите место и попробуйте снова.",
  },
  {
    match: ["permission denied", "access is denied", "отказано в доступе", "os error 5"],
    key: "error.rights",
    message: "Недостаточно прав. Запустите лаунчер от имени администратора или проверьте антивирус.",
  },
  {
    match: ["java"],
    key: "error.java",
    message: "Проблема с Java. Лаунчер попробует скачать её заново при следующем запуске.",
  },
  {
    match: ["никнейм", "username", "имя"],
    key: "error.nick",
    message: "Проверьте никнейм: 3-16 символов, латиница, цифры и «_».",
  },
];

/** Приводит любую пойманную ошибку к строке. / Coerces any caught error into a string. */
function errorToString(error: unknown): string {
  if (error == null) return "";
  let str = "";
  if (typeof error === "string") str = error;
  else if (error instanceof Error) str = error.message;
  else {
    try {
      str = JSON.stringify(error);
    } catch {
      str = String(error);
    }
  }
  return str.replace(/\\n/g, "\n");
}

/**
 * Возвращает понятное пользователю сообщение об ошибке.
 * Returns a user-friendly error message.
 */
export function toFriendlyError(error: unknown): string {
  const raw = errorToString(error).trim();
  if (!raw) return uiText("error.unknown", "Произошла неизвестная ошибка. Попробуйте ещё раз.");

  const lower = raw.toLowerCase();
  const rule = ERROR_RULES.find((r) => r.match.some((m) => lower.includes(m.toLowerCase())));

  if (rule) {
    // Понятный текст + оригинал мелким шрифтом (в скобках) для диагностики.
    // Friendly text + the original in small text (in parentheses) for diagnostics.
    return `${uiText(rule.key, rule.message)}\n\n(${raw})`;
  }

  // Нет совпадений: если сообщение уже похоже на человеческое (русское, короткое),
  // показываем как есть; иначе общий текст с оригиналом.
  // No match: if the message already looks human (Russian, short), show it as is;
  // otherwise a generic text with the original.
  const looksHuman = /[а-яё]/i.test(raw) && raw.length < 160;
  return looksHuman ? raw : `${uiText("error.generic", "Произошла ошибка. Попробуйте ещё раз.")}\n\n(${raw})`;
}
