import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { RemoteConfigProvider } from "./context/RemoteConfigContext";
import { LaunchProvider } from "./context/LaunchContext";
import { UiTextProvider } from "./context/UiTextContext";

// Точка входа в React приложение / Entry point for the React application
// Оборачиваем всё приложение в провайдер серверных настроек, чтобы шапка,
// боковая панель и слайдер получали ОДНИ И ТЕ ЖЕ данные и обновлялись сразу.
// We wrap the whole app in the remote-config provider so the header, sidebar
// and slider all share the SAME data and update immediately.
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <RemoteConfigProvider>
      <UiTextProvider>
        <LaunchProvider>
          <App />
        </LaunchProvider>
      </UiTextProvider>
    </RemoteConfigProvider>
  </React.StrictMode>,
);
