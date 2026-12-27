<script lang="ts">
  import type { PromptRequest } from "./logic";

  let {
    request,
    onchoose,
  }: {
    request: PromptRequest | null;
    onchoose: (value: string | null) => void;
  } = $props();
</script>

{#if request}
  <div class="prompt-backdrop" role="presentation">
    <div class="prompt-dialog" role="dialog" aria-modal="true" aria-labelledby="prompt-title" data-testid="prompt">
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
