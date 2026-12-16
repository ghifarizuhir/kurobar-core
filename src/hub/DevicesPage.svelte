<script lang="ts">
  import { onMount } from "svelte";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import { Icon, safeListen } from "kurobar-ui";
  import * as AlertDialog from "$lib/components/ui/alert-dialog/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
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
      report = `Synced: ${result.pushed} pushed, ${result.pulled} pulled, ${result.applied} applied.`;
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
</script>

{#snippet pairingCard(p: PairingStartView, ps: PairingStatusView | null)}
  <div class="rounded-[16px] border border-[#27272A] bg-[#111113] p-4">
    <div class="flex flex-col gap-5 sm:flex-row sm:items-center">
      <div class="grid size-[148px] shrink-0 place-items-center rounded-[14px] bg-white p-2.5 [&_svg]:size-full">
        {@html p.qr_svg}
      </div>
      <div class="min-w-0 flex-1">
        <div class="text-[11px] font-semibold tracking-[0.06em] text-[#71717A] uppercase">
          Pair a New Device
        </div>

        {#if ps?.sas}
          <div class="mt-1.5 font-mono text-[22px] font-bold tracking-[0.14em] text-[#FAFAFA]">
            {ps.sas}
          </div>
        {:else}
          <div class="mt-1.5 text-[16px] font-semibold text-[#FAFAFA]">
            Scan QR or copy invite link
          </div>
        {/if}

        <p class="mt-1 text-[12px] text-[#A1A1AA]">
          Scan the QR code in KuroBar mobile or copy the encrypted pairing link.
        </p>

        <div class="mt-3 flex flex-wrap items-center gap-2">
          <Button
            class="h-9 rounded-full bg-[#FAFAFA] px-4 text-[12px] font-semibold text-[#09090B] hover:bg-white"
            onclick={copyUri}
          >
            <Icon name={copied ? "check" : "copy"} size={12} />
            {copied ? "Copied Link" : "Copy Invite Link"}
          </Button>

          {#if ps?.pending_device}
            <Button
              variant="outline"
              class="h-9 rounded-full border-[#10B981]/40 bg-[#052E16]/50 px-4 text-[12px] font-semibold text-[#10B981] hover:bg-[#052E16]"
              disabled={busy}
              onclick={approve}
            >
              Approve {ps.pending_device.device_name}
            </Button>
          {:else if ps?.status === "approved"}
            <span class="rounded-full border border-[#10B981]/30 bg-[#052E16]/60 px-3 py-1 text-[11px] font-medium text-[#10B981]">
              Device Approved
            </span>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/snippet}

<div class="mb-5">
  <h1 class="m-0 text-[26px] font-bold tracking-[-0.025em] text-[#FAFAFA]">Devices & Sync</h1>
  <p class="mt-1 text-[13px] text-[#A1A1AA]">
    Pair your phone or another desktop to sync notes and reminders end-to-end encrypted.
  </p>
</div>

{#if error}
  <p class="mb-4 text-xs text-destructive">{error}</p>
{/if}

{#if !status}
  <div class="py-8 text-center text-xs text-[#71717A]">Loading sync state…</div>
{:else if !status.paired}
  <div class="flex flex-col gap-4">
    <div class="flex items-center justify-between gap-4 rounded-[16px] border border-[#27272A] bg-[#111113] p-4">
      <div class="min-w-0">
        <div class="flex flex-wrap items-center gap-2">
          <span class="inline-flex items-center gap-1.5 rounded-full border border-[#27272A] bg-[#18181B] px-2.5 py-0.5 text-[11px] font-medium text-[#A1A1AA]">
            <span class="size-1.5 rounded-full bg-[#71717A]"></span>
            Not Paired
          </span>
          <span class="rounded-full border border-[#27272A] bg-[#18181B] px-2.5 py-0.5 text-[11px] font-medium text-[#A1A1AA]">
            Zero-Knowledge E2EE
          </span>
        </div>
        <p class="mt-2 text-[12px] text-[#71717A]">
          Create a new encrypted sync space or join an existing space from another device.
        </p>
      </div>
    </div>

    <div class="rounded-[16px] border border-[#27272A] bg-[#111113] p-4">
      <div class="text-[11px] font-semibold tracking-[0.06em] text-[#71717A] uppercase">
        Create a Sync Space
      </div>
      <div class="mt-3 flex flex-col gap-2.5 sm:flex-row sm:items-center">
        <input
          id="relay-url"
          bind:value={relayUrl}
          spellcheck="false"
          class="h-9 flex-1 rounded-full border border-[#27272A] bg-[#141417] px-4 font-mono text-[12px] text-[#FAFAFA] focus:border-[#3F3F46] focus:outline-none"
          aria-label="Relay URL"
        />
        <Button
          class="h-9 rounded-full bg-[#FAFAFA] px-5 text-[12px] font-semibold text-[#09090B] hover:bg-white"
          disabled={busy}
          onclick={beginPairing}
        >
          {busy ? "Creating…" : "Create Space & Pair"}
        </Button>
      </div>
    </div>

    {#if pairing}
      {@render pairingCard(pairing, pairingStatus)}
    {/if}

    <div class="rounded-[16px] border border-[#27272A] bg-[#111113] p-4">
      <div class="text-[11px] font-semibold tracking-[0.06em] text-[#71717A] uppercase">
        Join an Existing Space
      </div>
      <div class="mt-3 flex flex-col gap-2.5 sm:flex-row sm:items-center">
        <input
          id="join-uri"
          bind:value={joinUri}
          placeholder="kurobar://pair?relay=…&pair=…&token=…"
          spellcheck="false"
          class="h-9 flex-1 rounded-full border border-[#27272A] bg-[#141417] px-4 font-mono text-[12px] text-[#FAFAFA] placeholder:text-[#71717A] focus:border-[#3F3F46] focus:outline-none"
          aria-label="Pairing link"
        />
        <Button
          variant="outline"
          class="h-9 rounded-full border-[#27272A] bg-[#1C1C20] px-5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
          disabled={busy || !joinUri.trim()}
          onclick={beginJoin}
        >
          {busy ? "Joining…" : "Join Space"}
        </Button>
      </div>
      {#if join}
        <div class="mt-3 flex items-center gap-3 text-[12px] text-[#A1A1AA]">
          <span>Verification code:</span>
          <strong class="font-mono text-[18px] tracking-[0.16em] text-[#FAFAFA]">{join.sas}</strong>
        </div>
      {/if}
    </div>
  </div>
{:else}
  <div class="flex flex-col gap-4">
    <div class="flex flex-wrap items-center justify-between gap-4 rounded-[16px] border border-[#27272A] bg-[#111113] p-4">
      <div class="min-w-0">
        <div class="flex flex-wrap items-center gap-2">
          <span
            class={cn(
              "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium",
              status.connected
                ? "border-[#10B981]/30 bg-[#052E16]/60 text-[#10B981]"
                : "border-[#F59E0B]/30 bg-[#422006]/60 text-[#F59E0B]",
            )}
          >
            <span
              class={cn(
                "size-1.5 rounded-full",
                status.connected ? "bg-[#10B981]" : "bg-[#F59E0B]",
              )}
            ></span>
            {status.connected ? "Connected" : "Offline"}
          </span>
          <span class="rounded-full border border-[#27272A] bg-[#18181B] px-2.5 py-0.5 text-[11px] font-medium text-[#D4D4D8]">
            Zero-Knowledge E2EE
          </span>
        </div>
        <p class="mt-2 text-[12px] text-[#A1A1AA]">
          Space {shortId(status.space_id)} · {protectionLabel(status.protection)} · Last sync {formatTs(status.last_sync_at)}
        </p>
        {#if report}
          <p class="mt-1 text-[11px] text-[#10B981]">{report}</p>
        {/if}
        {#if status.error}
          <p class="mt-1 text-[11px] text-destructive">{status.error}</p>
        {/if}
      </div>

      <div class="flex items-center gap-2">
        <Button
          variant="outline"
          class="h-9 rounded-full border-[#27272A] bg-[#1C1C20] px-4 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
          disabled={busy}
          onclick={runSync}
        >
          {busy ? "Syncing…" : "Sync now"}
        </Button>
        {#if !pairing}
          <Button
            class="h-9 rounded-full bg-[#FAFAFA] px-4 text-[12px] font-semibold text-[#09090B] hover:bg-white"
            disabled={busy}
            onclick={beginPairing}
          >
            Pair Device
          </Button>
        {/if}
      </div>
    </div>

    {#if pairing}
      {@render pairingCard(pairing, pairingStatus)}
    {/if}

    <div class="rounded-[16px] border border-[#27272A] bg-[#111113] p-4">
      <div class="mb-3 text-[11px] font-semibold tracking-[0.06em] text-[#71717A] uppercase">
        Paired Devices · {devices.length}
      </div>

      {#if devices.length === 0}
        <div class="py-4 text-center text-[12px] text-[#71717A]">No devices found.</div>
      {:else}
        <div class="divide-y divide-[#1F1F23]">
          {#each devices as device (device.id)}
            <div
              class={cn(
                "flex items-center justify-between gap-3 py-3 first:pt-1 last:pb-1",
                device.revoked_at && "opacity-50",
              )}
            >
              <div class="min-w-0">
                <div class="flex items-center gap-2 text-[13px] font-semibold text-[#FAFAFA]">
                  <span>{device.name}</span>
                  {#if device.id === status.device_id}
                    <span class="rounded-full border border-[#27272A] bg-[#18181B] px-2 py-0.5 text-[10px] font-medium text-[#A1A1AA]">
                      This device
                    </span>
                  {/if}
                  {#if device.revoked_at}
                    <span class="rounded-full border border-[#F59E0B]/30 bg-[#422006]/60 px-2 py-0.5 text-[10px] font-medium text-[#F59E0B]">
                      Revoked
                    </span>
                  {/if}
                </div>
                <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
                  {device.platform} · Last seen {device.last_seen_at ?? "Never"}
                </div>
              </div>

              {#if device.id !== status.device_id && !device.revoked_at}
                <Button
                  variant="outline"
                  class="h-8 rounded-full border-[#27272A] bg-[#1C1C20] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
                  disabled={busy}
                  onclick={() => askRevoke(device)}
                >
                  Revoke
                </Button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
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
