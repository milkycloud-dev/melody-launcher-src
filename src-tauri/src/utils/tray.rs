use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

/// Значок уже создан.
///
/// Одинаковый идентификатор Tauri не считает поводом отказать — второй вызов
/// добавил бы в трей второй значок. Именно так у игроков и появилась пара:
/// один создавался объявлением в tauri.conf.json, второй здесь. Объявление
/// убрано, а этот замок закрывает повтор со стороны кода.
static INSTALLED: AtomicBool = AtomicBool::new(false);

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    if INSTALLED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let open = MenuItem::with_id(app, "tray_open", "Открыть лаунчер", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "tray_hide", "Свернуть в трей", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "tray_quit", "Выйти", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&open, &hide, &separator, &quit])?;

    TrayIconBuilder::with_id("notebuns")
        .icon(app.default_window_icon().cloned().ok_or_else(|| {
            tauri::Error::Anyhow(anyhow::anyhow!("нет иконки приложения"))
        })?)
        .tooltip("NoteBuns")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray_open" => crate::show_main_window(app),
            "tray_hide" => crate::stash_to_tray(app),
            "tray_quit" => crate::shutdown_launcher(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                // Щелчок по значку всегда показывает окно и никогда не прячет:
                // спрятать можно только осознанно, пунктом меню.
                crate::show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}
