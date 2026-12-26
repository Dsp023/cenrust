import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import Settings from "./Settings";
import "./index.css";

const params = new URLSearchParams(window.location.search);
const isSettingsWindow = params.get("window") === "settings";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{isSettingsWindow ? <Settings /> : <App />}</React.StrictMode>,
);
