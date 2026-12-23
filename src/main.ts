import { mount } from "svelte";
import "./app.css";
import { api } from "./lib/api";
import { app } from "./lib/app.svelte";
import App from "./ui/App.svelte";

const report = (e: unknown) => void api.logProblem(e instanceof Error ? (e.stack ?? e.message) : String(e)).catch(() => {});
addEventListener("error", (e) => report(e.error ?? e.message));
addEventListener("unhandledrejection", (e) => report(e.reason));

// This is an app, not a web page: no reloading, no browser menu outside text boxes.
addEventListener("keydown", (e) => {
  const key = e.key.toLowerCase();
  if (e.key === "F5" || e.key === "F7" || (e.ctrlKey && ["r", "p", "f", "g", "j", "u"].includes(key))) e.preventDefault();
}, true);
addEventListener("contextmenu", (e) => {
  if (!(e.target as Element).closest("input, textarea")) e.preventDefault();
});

app.startColours();
mount(App, { target: document.getElementById("app")! });
