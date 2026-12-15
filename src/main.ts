import { mount } from "svelte";
import "kurobar-ui/tokens.css";
import "./styles/base.css";

async function getWindowLabel(): Promise<string | null> {
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    return getCurrentWindow().label;
  } catch {
    return null;
  }
}

function hasHubQueryParam(): boolean {
  try {
    return new URLSearchParams(window.location.search).get("window") === "hub";
  } catch {
    return false;
  }
}

async function boot() {
  const target = document.getElementById("app")!;
  const label = await getWindowLabel();
  if (label === "hub" || (label === null && hasHubQueryParam())) {
    document.documentElement.classList.add("dark");
    await import("./hub/shadcn.css");
    await import("./hub/hub.css");
    const { default: Hub } = await import("./hub/Hub.svelte");
    mount(Hub, { target });
  } else {
    const { default: App } = await import("./App.svelte");
    mount(App, { target });
  }
}

void boot();
