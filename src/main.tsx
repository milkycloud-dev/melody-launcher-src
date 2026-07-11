import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { RemoteConfigProvider } from "./context/RemoteConfigContext";

// Точка входа в React приложение / Entry point for the React application
// Оборачиваем всё приложение в провайдер серверных настроек, чтобы шапка,
// боковая панель и слайдер получали ОДНИ И ТЕ ЖЕ данные и обновлялись сразу.
// We wrap the whole app in the remote-config provider so the header, sidebar
// and slider all share the SAME data and update immediately.
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <RemoteConfigProvider>
      <App />
    </RemoteConfigProvider>
  </React.StrictMode>,
);
