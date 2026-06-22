import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";

// Точка входа в React приложение / Entry point for the React application
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
