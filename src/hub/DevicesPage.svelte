<script lang="ts">
  import BellIcon from "@lucide/svelte/icons/bell";
  import LockIcon from "@lucide/svelte/icons/lock";
  import MonitorIcon from "@lucide/svelte/icons/monitor";
  import SmartphoneIcon from "@lucide/svelte/icons/smartphone";
  import Volume2Icon from "@lucide/svelte/icons/volume-2";

  const upcomingFeatures = [
    {
      icon: BellIcon,
      title: "Notes & reminders in your pocket",
      description:
        "Write a note or set a reminder on your computer and see it on your phone right away—or add one from your phone when you're on the go. Reminders will notify you on your phone too, so nothing slips through.",
    },
    {
      icon: MonitorIcon,
      title: "See what's playing on your computer",
      description:
        "Glance at your phone to see what's currently playing or active on your desktop, even when you've stepped away from your desk.",
    },
    {
      icon: Volume2Icon,
      title: "Control music & volume from across the room",
      description:
        "Pause a song, skip to the next track, or adjust your computer's volume right from your phone without walking back to your keyboard.",
    },
    {
      icon: LockIcon,
      title: "Private between your own devices",
      description:
        "Everything shared between your computer and phone stays locked so only the devices you link can read it. You can remove a device anytime in one click.",
    },
  ];
</script>

<div class="mb-5">
  <div class="flex flex-wrap items-center gap-2.5">
    <h1 class="m-0 text-[26px] font-bold tracking-[-0.025em] text-[#FAFAFA]">Devices & Sync</h1>
    <span
      class="inline-flex items-center gap-1.5 rounded-full border border-[#F59E0B]/30 bg-[#422006]/60 px-2.5 py-0.5 text-[11px] font-medium text-[#F59E0B]"
    >
      <span class="size-1.5 rounded-full bg-[#F59E0B]"></span>
      Coming Soon
    </span>
  </div>
  <p class="mt-1 text-[13px] text-[#A1A1AA]">
    Connect your phone to KuroBar on your computer — arriving in an upcoming update.
  </p>
</div>

<div class="flex flex-col gap-4">
  <div class="rounded-[16px] border border-[#27272A] bg-[#111113] p-5">
    <div class="flex items-start gap-3.5">
      <div
        class="grid size-10 shrink-0 place-items-center rounded-[12px] border border-[#27272A] bg-[#18181B] text-[#FAFAFA]"
      >
        <SmartphoneIcon class="size-[18px]" strokeWidth={1.75} />
      </div>
      <div class="min-w-0">
        <h2 class="m-0 text-[15px] font-semibold tracking-[-0.01em] text-[#FAFAFA]">
          Your computer and phone, working together
        </h2>
        <p class="mt-1.5 text-[13px] leading-[1.55] text-[#A1A1AA]">
          We're putting the finishing touches on the connection service that links your phone to
          KuroBar. Once it's live, you'll be able to scan a quick QR code to pair your phone—no
          account or complicated setup needed.
        </p>
      </div>
    </div>
  </div>

  <div class="rounded-[16px] border border-[#27272A] bg-[#111113] p-5">
    <h2 class="m-0 mb-3 text-[13px] font-semibold text-[#FAFAFA]">
      What you'll be able to do
    </h2>

    <div class="divide-y divide-[#1F1F23]">
      {#each upcomingFeatures as feature (feature.title)}
        {@const FeatureIcon = feature.icon}
        <div class="flex items-start gap-3.5 py-3.5 first:pt-1 last:pb-1">
          <div
            class="mt-0.5 grid size-8 shrink-0 place-items-center rounded-[10px] border border-[#27272A] bg-[#18181B] text-[#D4D4D8]"
          >
            <FeatureIcon class="size-[15px]" strokeWidth={1.75} />
          </div>
          <div class="min-w-0">
            <div class="text-[13px] font-semibold text-[#FAFAFA]">{feature.title}</div>
            <p class="mt-1 text-[12.5px] leading-[1.55] text-[#A1A1AA]">
              {feature.description}
            </p>
          </div>
        </div>
      {/each}
    </div>
  </div>

  <p class="px-1 text-[12px] leading-[1.5] text-[#71717A]">
    Everything in KuroBar on this computer—your notes, reminders, media controls, and
    shortcuts—already works on its own and stays saved right here on your machine.
  </p>
</div>
