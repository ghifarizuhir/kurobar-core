import { mount } from "svelte";
import { convertFileSrc } from "@tauri-apps/api/core";
import { CaptureOverlay, safeInvoke } from "kurobar-ui";
import "kurobar-ui/tokens.css";
import "./styles/base.css";

interface OverlayInfo {
  path: string;
  width: number;
  height: number;
}

interface PhysicalRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

async function boot() {
  const target = document.getElementById("app");
  if (!target) return;
  let info: OverlayInfo | null = null;
  try {
    info = await safeInvoke<OverlayInfo>("capture_overlay_info");
  } catch {
    await safeInvoke("capture_cancel");
    return;
  }
  if (!info) return;

  const imageUrl = convertFileSrc(info.path);
  let settled = false;

  async function finish(rect: PhysicalRect) {
    if (settled) return;
    settled = true;
    await safeInvoke("capture_finish", { rect });
  }

  async function cancel() {
    if (settled) return;
    settled = true;
    await safeInvoke("capture_cancel");
  }

  mount(CaptureOverlay, {
    target,
    props: {
      imageUrl,
      imageWidth: info.width,
      imageHeight: info.height,
      onFinish: (rect: PhysicalRect) => void finish(rect),
      onCancel: () => void cancel()
    }
  });

  const preload = new Image();
  preload.onload = () => {
    void safeInvoke("overlay_ready");
    void (async () => {
      try {
        const { getCurrentWindow } = await import("@tauri-apps/api/window");
        await getCurrentWindow().setFocus();
      } catch {
        // Rust already requested focus.
      }
      window.focus();
    })();
  };
  preload.onerror = () => void cancel();
  preload.src = imageUrl;
}

void boot();
