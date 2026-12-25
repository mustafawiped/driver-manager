import "@fontsource-variable/atkinson-hyperlegible-next";
import "@fontsource-variable/atkinson-hyperlegible-mono";
import "./styles/fonts.css";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/controls.css";
import "./styles/app.css";
import "./styles/list.css";
import "./styles/detail.css";
import "./styles/die.css";
import "./styles/updates.css";
import "./styles/decoder.css";
import "./styles/states.css";
import "./styles/search.css";
import "./styles/install.css";
import "./styles/assistant.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { setLanguage } from "./i18n";
import { api } from "./ipc/api";

const container = document.getElementById("root");
if (container === null) throw new Error("index.html has no #root element.");

// The language is set before App and its modules load: several of them copy texts into
// constants when they load (see i18n/index.ts). Turkish if the backend cannot say.
setLanguage(await api.getLanguage().catch(() => "tr" as const));
const { App } = await import("./App");

createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
