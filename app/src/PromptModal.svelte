<script lang="ts">
  import { tick } from "svelte";
  import type { PromptRequest } from "./logic";

  let {
    request,
    onchoose,
  }: {
    request: PromptRequest | null;
    onchoose: (value: string | null) => void;
  } = $props();

  let dialog = $state<HTMLDivElement | undefined>();
  let previousFocus: HTMLElement | null = null;

  function focusableButtons(): HTMLButtonElement[] {
    if (!dialog) {
      return [];
    }
    return Array.from(dialog.querySelectorAll<HTMLButtonElement>("button:not([disabled])"));
  }

  function focusInitial(): void {
    const buttons = focusableButtons();
    const primaryValue = request?.options.find((option) => option.primary)?.value ?? null;
    const key = primaryValue ?? "cancel";
    const primary = buttons.find((button) => (button.dataset.promptOption ?? "cancel") === key);
    (primary ?? buttons[0] ?? dialog)?.focus();
  }

  $effect(() => {
    if (request) {
      previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      void tick().then(() => {
        if (request) {
          focusInitial();
        }
      });
    } else if (previousFocus) {
      const target = previousFocus;
      previousFocus = null;
      target.focus();
    }
  });

  function handleKeydown(event: KeyboardEvent): void {
    if (!request) {
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      onchoose(null);
      return;
    }
    if (event.key !== "Tab") {
      return;
    }
    const buttons = focusableButtons();
    if (buttons.length === 0) {
      event.preventDefault();
      dialog?.focus();
      return;
    }
    const first = buttons[0];
    const last = buttons[buttons.length - 1];
    const active = document.activeElement;
    const inside = dialog?.contains(active) ?? false;
    if (event.shiftKey) {
      if (!inside || active === first) {
        event.preventDefault();
        last.focus();
      }
    } else if (!inside || active === last) {
      event.preventDefault();
      first.focus();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if request}
  <div class="prompt-backdrop" role="presentation">
    <div class="prompt-dialog" bind:this={dialog} tabindex="-1" role="dialog" aria-modal="true" aria-labelledby="prompt-title" data-testid="prompt">
      <h2 id="prompt-title">{request.title}</h2>
      <p class="prompt-message">{request.message}</p>
      {#if request.details && request.details.length > 0}
        <ul class="prompt-details">
          {#each request.details as detail, index (`${detail}-${index}`)}
            <li>{detail}</li>
          {/each}
        </ul>
      {/if}
      <div class="prompt-actions">
        {#each request.options as option (option.value ?? "cancel")}
          <button
            type="button"
            class="btn"
            class:primary={option.primary}
            class:danger={option.danger}
            data-prompt-option={option.value ?? "cancel"}
            onclick={() => onchoose(option.value)}
          >
            {option.label}
          </button>
        {/each}
      </div>
    </div>
  </div>
{/if}
