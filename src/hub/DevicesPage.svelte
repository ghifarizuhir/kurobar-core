<script lang="ts">
  import { onMount } from "svelte";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import { Icon, safeListen } from "kurobar-ui";
  import * as AlertDialog from "$lib/components/ui/alert-dialog/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import * as Card from "$lib/components/ui/card/index.js";
  import * as Field from "$lib/components/ui/field/index.js";
  import { Input } from "$lib/components/ui/input/index.js";
  import { Separator } from "$lib/components/ui/separator/index.js";
  import { cn } from "$lib/utils.js";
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
  let revokeOpen = $state(false);
  let revokeTarget = $state<DeviceView | null>(null);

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

  function askRevoke(device: DeviceView) {
    revokeTarget = device;
    revokeOpen = true;
  }

  async function confirmRevoke() {
    const device = revokeTarget;
    if (!device) return;
    revokeOpen = false;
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

  const badgeBase = "px-2 text-[11px] font-semibold tracking-wide";
  const successBadge = `${badgeBase} border-success/30 bg-success/15 text-success`;
  const mutedBadge = `${badgeBase} border-border bg-secondary text-muted-foreground`;
  const warningBadge = `${badgeBase} border-warning/30 bg-warning/15 text-warning`;
</script>

{#snippet pairingCard(p: PairingStartView, ps: PairingStatusView | null)}
  <Card.Root class="gap-0 py-0">
    <Card.Header class="px-3.5 py-2.5">
      <Card.Title class="text-[11px] font-normal text-muted-foreground">PAIR A NEW DEVICE</Card.Title>
    </Card.Header>
    <Separator />
    <Card.Content class="px-3.5 py-3">
      <div class="grid grid-cols-[236px_minmax(0,1fr)] items-start gap-[18px]">
        <div class="grid size-[236px] place-items-center rounded-[14px] bg-white p-2.5 [&_svg]:size-full">
          {@html p.qr_svg}
        </div>
        <div class="flex min-w-0 flex-col gap-3">
          <div class="flex flex-col gap-2">
            <code class="rounded-md border border-border bg-background p-2.5 font-mono text-[11px] leading-relaxed break-all text-muted-foreground">{p.uri}</code>
            <Button
              variant="outline"
              size="sm"
              class="h-7 self-start px-2.5 text-xs [&_svg]:size-3!"
              onclick={copyUri}
            >
              <Icon name={copied ? "check" : "copy"} size={12} /> {copied ? "Copied" : "Copy"}
            </Button>
          </div>
          {#if ps?.pending_device}
            <div class="flex flex-col gap-2.5 rounded-xl border border-border bg-white/[0.03] p-3">
              <div>
                <div class="text-[13px] font-semibold">{ps.pending_device.device_name}</div>
                <div class="mt-0.5 text-[11px] text-muted-foreground">
                  {ps.pending_device.platform} · {shortId(ps.pending_device.device_id)}
                </div>
              </div>
              {#if ps.sas}
                <div class="flex items-center gap-2.5 text-[11px] text-muted-foreground">
                  <span>Verification code</span>
                  <strong class="font-mono text-[22px] tracking-[0.18em] text-foreground">{ps.sas}</strong>
                </div>
              {/if}
              <Button size="sm" class="self-start text-xs" disabled={busy} onclick={approve}>
                Approve device
              </Button>
            </div>
          {:else if ps?.status === "approved"}
            <div>
              <Badge variant="outline" class={successBadge}>Device approved</Badge>
            </div>
          {:else}
            <p class="text-[11px] leading-snug text-muted-foreground">
              Waiting for another device to scan the QR code or paste the pairing link…
            </p>
          {/if}
        </div>
      </div>
    </Card.Content>
  </Card.Root>
{/snippet}

<div class="mb-4">
  <h1 class="m-0 text-2xl font-semibold tracking-[-0.02em]">Devices & Sync</h1>
  <p class="mt-1 text-[13px] text-muted-foreground">
    Pair your phone or another computer, check sync status, and manage device access. Your data stays encrypted end to end.
  </p>
</div>

{#if error}
  <p class="mb-3 text-xs text-destructive">{error}</p>
{/if}

{#if !status}
  <div class="py-6 text-center text-xs text-muted-foreground">Loading sync state…</div>
{:else if !status.paired}
  <div class="flex flex-col gap-4">
    <Card.Root class="gap-0 py-0">
      <Card.Header class="px-3.5 py-2.5">
        <Card.Title class="text-[11px] font-normal text-muted-foreground">CREATE A SPACE</Card.Title>
      </Card.Header>
      <Separator />
      <Card.Content class="gap-2.5 px-3.5 py-3">
        <Field.Field class="gap-1.5">
          <Field.Label for="relay-url" class="text-[11px] leading-snug font-normal text-muted-foreground">
            Relay URL
          </Field.Label>
          <Input id="relay-url" bind:value={relayUrl} spellcheck="false" />
        </Field.Field>
        <Button size="sm" class="self-start text-xs" disabled={busy} onclick={beginPairing}>
          {busy ? "Creating…" : "Create space and pair"}
        </Button>
        <p class="text-[11px] leading-snug text-muted-foreground">
          Enter the address of your self-hosted relay server. This device becomes the host, and you can pair a phone or another computer next.
        </p>
      </Card.Content>
    </Card.Root>

    <Card.Root class="gap-0 py-0">
      <Card.Header class="px-3.5 py-2.5">
        <Card.Title class="text-[11px] font-normal text-muted-foreground">JOIN AN EXISTING SPACE</Card.Title>
      </Card.Header>
      <Separator />
      <Card.Content class="gap-2.5 px-3.5 py-3">
        <Field.Field class="gap-1.5">
          <Field.Label for="join-uri" class="text-[11px] leading-snug font-normal text-muted-foreground">
            Pairing link
          </Field.Label>
          <Input
            id="join-uri"
            bind:value={joinUri}
            placeholder="kurobar://pair?relay=…&pair=…&token=…"
            spellcheck="false"
          />
        </Field.Field>
        <Button
          variant="outline"
          size="sm"
          class="self-start text-xs"
          disabled={busy || !joinUri.trim()}
          onclick={beginJoin}
        >
          {busy ? "Joining…" : "Join a space"}
        </Button>
        {#if join}
          <div class="flex flex-col gap-1">
            <div class="flex items-center gap-2.5 text-[11px] text-muted-foreground">
              <span>Verification code</span>
              <strong class="font-mono text-[22px] tracking-[0.18em] text-foreground">{join.sas}</strong>
            </div>
            <p class="text-[11px] leading-snug text-muted-foreground">
              Compare this code with the host device, then wait for approval.
            </p>
          </div>
        {/if}
      </Card.Content>
    </Card.Root>

    {#if pairing}
      {@render pairingCard(pairing, pairingStatus)}
    {/if}
  </div>
{:else}
  <div class="flex flex-col gap-4">
    <Card.Root class="gap-0 py-0">
      <Card.Header class="px-3.5 py-2.5">
        <Card.Title class="text-[11px] font-normal text-muted-foreground">STATUS</Card.Title>
      </Card.Header>
      <Separator />
      <Card.Content class="px-3.5 py-3">
        <div class="grid grid-cols-3 gap-x-[18px] gap-y-3.5">
          <div>
            <div class="text-[11px] text-muted-foreground">Connection</div>
            <div class="mt-1">
              <Badge variant="outline" class={status.connected ? successBadge : mutedBadge}>
                {status.connected ? "Online" : "Offline"}
              </Badge>
            </div>
          </div>
          <div>
            <div class="text-[11px] text-muted-foreground">Space ID</div>
            <div class="mt-1 font-mono text-[11px]">{shortId(status.space_id)}</div>
          </div>
          <div>
            <div class="text-[11px] text-muted-foreground">This device</div>
            <div class="mt-1 text-[13px]">{status.device_name ?? "Not set"}</div>
          </div>
          <div>
            <div class="text-[11px] text-muted-foreground">Queued changes</div>
            <div class="mt-1 text-[13px]">{status.pending_outbox}</div>
          </div>
          <div>
            <div class="text-[11px] text-muted-foreground">Last sync</div>
            <div class="mt-1 text-[13px]">{formatTs(status.last_sync_at)}</div>
          </div>
          <div>
            <div class="text-[11px] text-muted-foreground">Sync position</div>
            <div class="mt-1 text-[13px]">{status.cursor}</div>
          </div>
          <div>
            <div class="text-[11px] text-muted-foreground">Key protection</div>
            <div class="mt-1 text-[13px]">{protectionLabel(status.protection)}</div>
          </div>
        </div>
        {#if status.error}
          <p class="mt-3 text-xs text-destructive">{status.error}</p>
        {/if}
        <div class="mt-4 flex items-center gap-2.5">
          <Button size="sm" class="text-xs" disabled={busy} onclick={runSync}>
            {busy ? "Syncing…" : "Sync now"}
          </Button>
          <Button variant="outline" size="sm" class="text-xs" disabled={busy} onclick={beginPairing}>
            Pair a new device
          </Button>
          {#if report}<span class="text-xs text-success">{report}</span>{/if}
        </div>
      </Card.Content>
    </Card.Root>

    {#if pairing}
      {@render pairingCard(pairing, pairingStatus)}
    {/if}

    <Card.Root class="gap-0 py-0">
      <Card.Header class="px-3.5 py-2.5">
        <Card.Title class="text-[11px] font-normal text-muted-foreground">DEVICES</Card.Title>
      </Card.Header>
      <Separator />
      {#if devices.length === 0}
        <Card.Content class="px-3.5 py-6 text-center text-xs text-muted-foreground">
          No devices found.
        </Card.Content>
      {:else}
        <Card.Content class="flex flex-col gap-1.5 px-3.5 py-3">
          {#each devices as device (device.id)}
            <div
              class={cn(
                "flex items-center justify-between gap-3 rounded-xl border border-border bg-background px-3 py-2.5",
                device.revoked_at && "opacity-55",
              )}
            >
              <div class="flex min-w-0 items-center gap-2.5">
                <span
                  class={cn(
                    "size-2 shrink-0 rounded-full bg-muted-foreground/70",
                    device.id === status.device_id &&
                      status.connected &&
                      "bg-success shadow-[0_0_8px_color-mix(in_srgb,var(--success)_35%,transparent)]",
                  )}
                ></span>
                <div class="min-w-0">
                  <div class="flex items-center gap-2 text-[13px] font-semibold">
                    {device.name}
                    {#if device.id === status.device_id}
                      <Badge variant="outline" class={mutedBadge}>This device</Badge>
                    {/if}
                    {#if device.revoked_at}
                      <Badge variant="outline" class={warningBadge}>Revoked</Badge>
                    {/if}
                  </div>
                  <div class="mt-0.5 text-[11px] text-muted-foreground">
                    {device.platform} · {shortId(device.id)} · Last seen {device.last_seen_at ?? "Never"}
                  </div>
                </div>
              </div>
              {#if device.id !== status.device_id && !device.revoked_at}
                <Button
                  variant="outline"
                  size="sm"
                  class="h-7 px-2.5 text-xs"
                  disabled={busy}
                  onclick={() => askRevoke(device)}
                >
                  Revoke
                </Button>
              {/if}
            </div>
          {/each}
        </Card.Content>
      {/if}
    </Card.Root>
  </div>
{/if}

<AlertDialog.Root bind:open={revokeOpen}>
  <AlertDialog.Content size="sm">
    <AlertDialog.Header>
      <AlertDialog.Media class="bg-destructive/10 text-destructive dark:bg-destructive/20 dark:text-destructive">
        <Trash2Icon />
      </AlertDialog.Media>
      <AlertDialog.Title class="text-base">Revoke this device?</AlertDialog.Title>
      <AlertDialog.Description class="text-[13px]">
        {revokeTarget
          ? `Revoke access for ${revokeTarget.name}? This device will no longer be able to sync.`
          : "This device will no longer be able to sync."}
      </AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel variant="outline" size="sm" class="text-xs" disabled={busy}>
        Cancel
      </AlertDialog.Cancel>
      <AlertDialog.Action
        variant="destructive"
        size="sm"
        class="text-xs"
        disabled={busy}
        onclick={() => void confirmRevoke()}
      >
        Revoke device
      </AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>
