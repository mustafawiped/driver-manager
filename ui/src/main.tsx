import "@fontsource-variable/atkinson-hyperlegible-next";
import "@fontsource-variable/atkinson-hyperlegible-mono";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/controls.css";
import "./styles/app.css";
import "./styles/list.css";
import "./styles/detail.css";
import "./styles/decoder.css";
import "./styles/states.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";

const container = document.getElementById("root");
if (container === null) throw new Error("index.html has no #root element.");

createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
