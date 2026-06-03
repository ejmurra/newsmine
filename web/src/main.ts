// Entry point. Bootstraps the Pixi app, the wasm bridge, the input layer,
// and the render layer, then hands control to the frame loop.

import { startApp } from "./app";

const appHost = document.getElementById("app");
const uiHost = document.getElementById("ui");
if (!appHost || !uiHost) throw new Error("missing #app or #ui in index.html");

startApp({ appHost, uiHost }).catch((err) => {
  console.error("NewsMine failed to start:", err);
});
