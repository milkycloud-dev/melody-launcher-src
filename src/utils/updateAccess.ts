// =============================================================================
// Доступность обновлений и отметка о смене версии
// Update reachability and the version-change mark
// =============================================================================
//
// Две мелкие задачи, у которых общая суть — сказать игроку то, чего он сейчас
// не видит.
//
// Первая: часть игроков годами сидит на старой сборке, потому что до GitHub у
// них нет доступа. Лаунчер об этом молчал, а обновление приходит только оттуда,
// так что сломанный лаунчер оставался сломанным навсегда.
//
// Вторая: после обновления лаунчер закрывается и открывается снова. Со стороны
// это выглядит как сбой при нажатии «Играть» — номер версии в углу замечают не
// все.
//
// Логика вынесена сюда из компонентов ради проверяемости: «показать ровно один
// раз» — обещание, которое надо уметь доказать тестом.
// =============================================================================

export type UpdateAccess = {
  /// Отвечает ли GitHub. Файл обновления лежит только там.
  github: boolean;
  /// Удалось ли вообще узнать номер свежего выпуска.
  known: boolean;
  latest: string;
  current: string;
  newer: boolean;
  detail: string;
};

/** Разбирает "6.0.3" в сравнимый набор чисел. Хвосты вроде "-beta" отбрасываются. */
function parts(version: string): number[] {
  return version
    .trim()
    .replace(/^v/i, "")
    .split(".")
    .map((piece) => {
      const digits = piece.match(/^\d+/);
      return digits ? Number(digits[0]) : 0;
    });
}

/** Строго ли `candidate` новее `base`. */
export function isNewerVersion(candidate: string, base: string): boolean {
  if (!candidate.trim() || !base.trim()) return false;
  const a = parts(candidate);
  const b = parts(base);
  const length = Math.max(a.length, b.length);
  for (let i = 0; i < length; i += 1) {
    const left = a[i] ?? 0;
    const right = b[i] ?? 0;
    if (left !== right) return left > right;
  }
  return false;
}

/// Показывать ли окно о недоступных обновлениях.
///
/// Молчание проверки — не повод для окна: пока ответа нет, `null` означает
/// «ещё не знаем», и пугать этим нельзя.
export function shouldWarnAboutUpdates(access: UpdateAccess | null): boolean {
  return Boolean(access && !access.github);
}

/// О какой версии сказать «обновились», если говорить есть о чём.
///
/// Пустая отметка — это чистая установка, а не обновление: человек и так знает,
/// что поставил лаунчер, и поздравлять его не с чем. Та же версия — обычный
/// запуск. Версия старше прежней — откат, и словом «обновлён» его называть
/// нельзя.
export function updatedVersion(seen: string | null, current: string): string {
  if (!seen || !seen.trim() || !current.trim()) return "";
  if (seen.trim() === current.trim()) return "";
  return isNewerVersion(current, seen) ? current.trim() : "";
}

/// Ключ отметки о последней запущенной версии.
export const VERSION_SEEN_KEY = "notebuns.version.seen";

/// Читает отметку, тут же перезаписывает её текущей версией и говорит, о чём
/// сообщить игроку.
///
/// Чтение и запись вместе, а не порознь: обещание «ровно один раз» держится
/// именно на том, что отметка обновляется в тот же момент, когда сообщение
/// решено показать. Разнеси их — и любой ранний выход оставит отметку старой,
/// а сообщение будет вылезать при каждом запуске.
/// `knownUser` — лаунчер у человека не первый раз (он уже принимал уведомление
/// о данных). Отметки при этом нет только по одной причине: предыдущая сборка
/// её не ставила, и такой запуск — как раз обновление с неё. Без этого признака
/// сообщение впервые появилось бы только на следующем обновлении, а именно этот
/// перезапуск — тот самый, который люди принимают за сбой.
export function markVersionSeen(
  storage: Pick<Storage, "getItem" | "setItem">,
  current: string,
  knownUser: boolean,
): string {
  let seen: string | null = null;
  try {
    seen = storage.getItem(VERSION_SEEN_KEY);
    storage.setItem(VERSION_SEEN_KEY, current);
  } catch {
    // Хранилище недоступно — промолчать лучше, чем говорить об обновлении при
    // каждом запуске.
    return "";
  }
  if (seen === null || !seen.trim()) {
    return knownUser ? current.trim() : "";
  }
  return updatedVersion(seen, current);
}
