<script lang="ts">
  import { onMount } from "svelte";
  import { Icon, safeListen } from "kurobar-ui";
  import type {
    DeviceView,
    JoinStartView,
    PairingStartView,
    PairingStatusView,
    SyncStatusView,
  } from "./types";
  import {
    approvePairing,
    fetchDevices,
    fetchPairingStatus,
    fetchSyncStatus,
    joinSpace,
    revokeDevice,
    startPairing,
    syncNow,
  } from "./api";

  let status = $state<SyncStatusView | null>(null);
  let devices = $state<DeviceView[]>([]);
  let error = $state("");
  let busy = $state(false);
  let relayUrl = $state("http://127.0.0.1:8787");
  let pairing = $state<PairingStartView | null>(null);
  let pairingStatus = $state<PairingStatusView | null>(null);
  let joinUri = $state("");
  let join = $state<JoinStartView | null>(null);
  let report = $state("");
  let copied = $state(false);

  let pairingTimer: ReturnType<typeof setInterval> | null = null;
  let joinTimer: ReturnType<typeof setInterval> | null = null;

  function stopPairingPoll() {
    if (pairingTimer) {
      clearInterval(pairingTimer);
      pairingTimer = null;
    }
  }

  function stopJoinPoll() {
    if (joinTimer) {
      clearInterval(joinTimer);
      joinTimer = null;
    }
  }

  async function load() {
    try {
      status = await fetchSyncStatus();
      if (status.paired) {
        devices = await fetchDevices();
      } else {
        devices = [];
      }
      error = "";
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function loadDevices() {
    try {
      devices = await fetchDevices();
    } catch {
      // status event may arrive before pairing completes
    }
  }

  onMount(() => {
    void load();
    let unlistenStatus: (() => void) | undefined;
    let unlistenPaired: (() => void) | undefined;
    void (async () => {
      unlistenStatus = await safeListen<SyncStatusView>("sync-status", (next) => {
        status = next;
        if (next.paired) void loadDevices();
      });
      unlistenPaired = await safeListen("sync-paired", () => {
        join = null;
        stopJoinPoll();
        void load();
      });
    })();
    return () => {
      unlistenStatus?.();
      unlistenPaired?.();
      stopTimers();
    };
  });

  function stopTimers() {
    stopPairingPoll();
    stopJoinPoll();
  }

  async function beginPairing() {
    busy = true;
    error = "";
    pairing = null;
    pairingStatus = null;
    try {
      pairing = await startPairing(relayUrl.trim());
      stopPairingPoll();
      pairingTimer = setInterval(() => void pollPairing(), 1500);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function pollPairing() {
    if (!pairing) return;
    try {
      const next = await fetchPairingStatus(pairing.pairing_id, pairing.token);
      pairingStatus = next;
      if (next.status === "approved") {
        stopPairingPoll();
        await load();
      } else if (next.status === "expired" || next.status === "used") {
        stopPairingPoll();
      }
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      stopPairingPoll();
    }
  }

  async function approve() {
    if (!pairing) return;
    busy = true;
    error = "";
    try {
      await approvePairing(pairing.pairing_id);
      await pollPairing();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function beginJoin() {
    busy = true;
    error = "";
    join = null;
    try {
      join = await joinSpace(joinUri.trim());
      stopJoinPoll();
      joinTimer = setInterval(async () => {
        try {
          const next = await fetchSyncStatus();
          status = next;
          if (next.paired) {
            stopJoinPoll();
            await load();
          }
        } catch {
          // keep waiting
        }
      }, 2000);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function runSync() {
    busy = true;
    error = "";
    try {
      const result = await syncNow();
      report = `Sync complete: ${result.pushed} uploaded, ${result.pulled} received, ${result.applied} updated.`;
      await load();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function revoke(device: DeviceView) {
    if (
      !confirm(
        `Revoke access for ${device.name}? This device will no longer be able to sync.`
      )
    ) {
      return;
    }
    busy = true;
    error = "";
    try {
      await revokeDevice(device.id);
      await load();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function copyUri() {
    const value = pairing?.uri ?? joinUri;
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      copied = true;
      setTimeout(() => (copied = false), 1400);
    } catch {
      error = "Couldn't copy the pairing link. Check clipboard permissions and try again.";
    }
  }

  function formatTs(ts: number | null): string {
    if (!ts) return "Never";
    return new Date(ts * 1000).toLocaleTimeString();
  }

  function shortId(value: string | null): string {
    if (!value) return "Not set";
    return value.length > 18 ? `${value.slice(0, 12)}…${value.slice(-4)}` : value;
  }

  function protectionLabel(value: string | null | undefined): string {
    switch (value) {
      case "os-keyring":
        return "System keychain";
      case "device-key-file":
        return "Local key file";
      case "android-keystore":
        return "Android Keystore";
      default:
        return "Unencrypted file";
    }
  }
</script>

<div class="hub-page-head">
  <h1 class="hub-page-title">Devices & Sync</h1>
  <p class="hub-page-desc">
    Pair your phone or another computer, check sync status, and manage device access. Your data stays encrypted end to end.
  </p>
</div>

{#if error}
  <p class="hub-error">{error}</p>
{/if}

{#if !status}
  <div class="hub-empty">Loading sync state…</div>
{:else if !status.paired}
  <section class="hub-section">
    <div class="hub-section-head">CREATE A SPACE</div>
    <div class="sync-setup">
      <label class="sync-field">
        <span>Relay URL</span>
        <input class="hub-input" bind:value={relayUrl} spellcheck="false" />
      </label>
      <button class="hub-btn-primary" disabled={busy} onclick={beginPairing}>
        {busy ? "Creating…" : "Create space and pair"}
      </button>
      <p class="hub-setting-hint">
        Enter the address of your self-hosted relay server. This device becomes the host, and you can pair a phone or another computer next.
      </p>
    </div>
  </section>

  <section class="hub-section">
    <div class="hub-section-head">JOIN AN EXISTING SPACE</div>
    <div class="sync-setup">
      <label class="sync-field">
        <span>Pairing link</span>
        <input
          class="hub-input"
          bind:value={joinUri}
          placeholder="kurobar://pair?relay=…&pair=…&token=…"
          spellcheck="false"
        />
      </label>
      <button class="hub-btn" disabled={busy || !joinUri.trim()} onclick={beginJoin}>
        {busy ? "Joining…" : "Join a space"}
      </button>
      {#if join}
        <div class="sync-sas">
          <span>Verification code</span>
          <strong>{join.sas}</strong>
          <p>Compare this code with the host device, then wait for approval.</p>
        </div>
      {/if}
    </div>
  </section>

  {#if pairing}
    <section class="hub-section">
      <div class="hub-section-head">PAIR A NEW DEVICE</div>
      <div class="sync-pair-grid">
        <div class="sync-qr">{@html pairing.qr_svg}</div>
        <div class="sync-pair-info">
          <div class="sync-uri-row">
            <code class="sync-uri">{pairing.uri}</code>
            <button class="hub-btn hub-btn-sm" onclick={copyUri}>
              <Icon name={copied ? "check" : "copy"} size={12} /> {copied ? "Copied" : "Copy"}
            </button>
          </div>
          {#if pairingStatus?.pending_device}
            <div class="sync-pending">
              <div>
                <div class="sync-pending-name">{pairingStatus.pending_device.device_name}</div>
                <div class="hub-setting-hint">
                  {pairingStatus.pending_device.platform} · {shortId(pairingStatus.pending_device.device_id)}
                </div>
              </div>
              {#if pairingStatus.sas}
                <div class="sync-sas">
                  <span>Verification code</span>
                  <strong>{pairingStatus.sas}</strong>
                </div>
              {/if}
              <button class="hub-btn-primary" disabled={busy} onclick={approve}>
                Approve device
              </button>
            </div>
          {:else if pairingStatus?.status === "approved"}
            <p class="hub-badge success">Device approved</p>
          {:else}
            <p class="hub-setting-hint">Waiting for another device to scan the QR code or paste the pairing link…</p>
          {/if}
        </div>
      </div>
    </section>
  {/if}
{:else}
  <section class="hub-section">
    <div class="hub-section-head">STATUS</div>
    <div class="sync-status-grid">
      <div>
        <div class="hub-setting-label">Connection</div>
        <div class="sync-value">
          <span class="hub-badge" class:success={status.connected}>
            {status.connected ? "Online" : "Offline"}
          </span>
        </div>
      </div>
      <div>
        <div class="hub-setting-label">Space ID</div>
        <div class="sync-value mono">{shortId(status.space_id)}</div>
      </div>
      <div>
        <div class="hub-setting-label">This device</div>
        <div class="sync-value">{status.device_name ?? "Not set"}</div>
      </div>
      <div>
        <div class="hub-setting-label">Queued changes</div>
        <div class="sync-value">{status.pending_outbox}</div>
      </div>
      <div>
        <div class="hub-setting-label">Last sync</div>
        <div class="sync-value">{formatTs(status.last_sync_at)}</div>
      </div>
      <div>
        <div class="hub-setting-label">Sync position</div>
        <div class="sync-value">{status.cursor}</div>
      </div>
      <div>
        <div class="hub-setting-label">Key protection</div>
        <div class="sync-value">{protectionLabel(status.protection)}</div>
      </div>
    </div>
    {#if status.error}
      <p class="hub-error">{status.error}</p>
    {/if}
    <div class="sync-actions">
      <button class="hub-btn-primary" disabled={busy} onclick={runSync}>
        {busy ? "Syncing…" : "Sync now"}
      </button>
      <button class="hub-btn" disabled={busy} onclick={beginPairing}>
        Pair a new device
      </button>
      {#if report}<span class="hub-saved">{report}</span>{/if}
    </div>
  </section>

  {#if pairing}
    <section class="hub-section">
      <div class="hub-section-head">PAIR A NEW DEVICE</div>
      <div class="sync-pair-grid">
        <div class="sync-qr">{@html pairing.qr_svg}</div>
        <div class="sync-pair-info">
          <div class="sync-uri-row">
            <code class="sync-uri">{pairing.uri}</code>
            <button class="hub-btn hub-btn-sm" onclick={copyUri}>
              <Icon name={copied ? "check" : "copy"} size={12} /> {copied ? "Copied" : "Copy"}
            </button>
          </div>
          {#if pairingStatus?.pending_device}
            <div class="sync-pending">
              <div>
                <div class="sync-pending-name">{pairingStatus.pending_device.device_name}</div>
                <div class="hub-setting-hint">
                  {pairingStatus.pending_device.platform} · {shortId(pairingStatus.pending_device.device_id)}
                </div>
              </div>
              {#if pairingStatus.sas}
                <div class="sync-sas">
                  <span>Verification code</span>
                  <strong>{pairingStatus.sas}</strong>
                </div>
              {/if}
              <button class="hub-btn-primary" disabled={busy} onclick={approve}>
                Approve device
              </button>
            </div>
          {:else if pairingStatus?.status === "approved"}
            <p class="hub-badge success">Device approved</p>
          {:else}
            <p class="hub-setting-hint">Waiting for another device to scan the QR code or paste the pairing link…</p>
          {/if}
        </div>
      </div>
    </section>
  {/if}

  <section class="hub-section">
    <div class="hub-section-head">DEVICES</div>
    {#if devices.length === 0}
      <div class="hub-empty">No devices found.</div>
    {:else}
      <div class="sync-device-list">
        {#each devices as device (device.id)}
          <div class="sync-device-row" class:muted={device.revoked_at}>
            <div class="sync-device-main">
              <span class="sync-device-dot" class:online={device.id === status.device_id && status.connected}></span>
              <div>
                <div class="sync-device-name">
                  {device.name}
                  {#if device.id === status.device_id}<span class="hub-badge muted">This device</span>{/if}
                  {#if device.revoked_at}<span class="hub-badge amber">Revoked</span>{/if}
                </div>
                <div class="hub-setting-hint">
                  {device.platform} · {shortId(device.id)} · Last seen {device.last_seen_at ?? "Never"}
                </div>
              </div>
            </div>
            {#if device.id !== status.device_id && !device.revoked_at}
              <button class="hub-btn hub-btn-sm" disabled={busy} onclick={() => revoke(device)}>
                Revoke
              </button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </section>
{/if}

<style>
  .sync-setup {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .sync-field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 11px;
    color: var(--ink-dim);
  }

  .sync-pair-grid {
    display: grid;
    grid-template-columns: 236px minmax(0, 1fr);
    gap: 18px;
    align-items: start;
  }

  .sync-qr {
    width: 236px;
    height: 236px;
    padding: 10px;
    border-radius: 14px;
    background: #fff;
    display: grid;
    place-items: center;
  }

  .sync-qr :global(svg) {
    width: 100%;
    height: 100%;
  }

  .sync-pair-info {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }

  .sync-uri-row {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .sync-uri {
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 10px;
    line-height: 1.5;
    color: var(--ink-soft);
    background: rgba(0, 0, 0, 0.22);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 9px 11px;
    word-break: break-all;
  }

  .sync-pending {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.03);
  }

  .sync-pending-name {
    font-size: 13px;
    font-weight: 600;
  }

  .sync-sas {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 11px;
    color: var(--ink-dim);
  }

  .sync-sas strong {
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 22px;
    letter-spacing: 0.18em;
    color: var(--ink);
  }

  .sync-sas p {
    margin: 0;
    font-size: 11px;
    color: var(--ink-dim);
  }

  .sync-status-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 14px 18px;
  }

  .sync-value {
    margin-top: 4px;
    font-size: 13px;
  }

  .mono {
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 11px;
  }

  .sync-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 16px;
  }

  .sync-device-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .sync-device-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.16);
  }

  .sync-device-row.muted {
    opacity: 0.55;
  }

  .sync-device-main {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .sync-device-dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: var(--ink-faint, #666);
    flex: none;
  }

  .sync-device-dot.online {
    background: var(--status-green, #00ff88);
    box-shadow: 0 0 8px rgba(0, 255, 136, 0.35);
  }

  .sync-device-name {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;
  }
</style>
