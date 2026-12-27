<script lang="ts">
  import FieldControl from "./FieldControl.svelte";
  import { settingHelp, settingLabel } from "./labels";
  import {
    displayValue,
    draftFromSetting,
    isDestructive,
    listEntries,
    parseDraft,
    requiresConfirmation,
    settingHasValueEditor,
    settingIsSettable,
    sleepSummary,
    warningSummary,
    type ConfirmRequest,
    type DraftValue,
    type Gate,
  } from "./logic";
  import type { Setting } from "./types";

  let {
    path,
    setting,
    value,
    pendingValue,
    unread = false,
    gate,
    busy = false,
    onApply,
    confirm,
  }: {
    path: string;
    setting: Setting;
    value: unknown;
    pendingValue?: unknown;
    unread?: boolean;
    gate: Gate;
    busy?: boolean;
    onApply: (path: string, value: unknown) => Promise<boolean>;
    confirm: (request: ConfirmRequest) => Promise<boolean>;
  } = $props();

  let draft = $state<DraftValue>(draftFromSetting(setting, value));
  let dirty = $state(false);
  let localError = $state<string | null>(null);
  let submitting = $state(false);

  $effect(() => {
    if (!dirty && !submitting) {
      draft = draftFromSetting(setting, value);
    }
  });

  const title = $derived(settingLabel(path, setting.label));
  const help = $derived(settingHelp(path));
  const editable = $derived(settingHasValueEditor(setting) && settingIsSettable(setting));
  const clearable = $derived(setting.writable_null === true);
  const warnings = $derived(warningSummary(setting.warning));
  const entries = $derived(setting.type === "list" && Array.isArray(value) ? listEntries(setting, value, path) : []);
  const display = $derived(displayValue(setting, value, path));
  const pendingDisplay = $derived(pendingValue === undefined ? null : displayValue(setting, pendingValue, path));
  const tags = $derived.by(() => {
    const result: string[] = [setting.type];
    const sleep = sleepSummary(setting.asleep);
    if (sleep) {
      result.push(sleep);
    }
    if (setting.readback === false) {
      result.push("No readback");
    }
    if (setting.live) {
      result.push("Live topic");
    }
    if (setting.settle_ms !== undefined) {
      result.push(`Settles in ${setting.settle_ms} ms`);
    }
    if (setting.optional) {
      result.push("Optional");
    }
    return result;
  });

  function change(next: DraftValue): void {
    draft = next;
    dirty = true;
    localError = null;
  }

  function reset(): void {
    draft = draftFromSetting(setting, value);
    dirty = false;
    localError = null;
  }

  async function confirmWrite(confirmLabel: string): Promise<boolean> {
    if (!requiresConfirmation(setting.warning)) {
      return true;
    }
    const details = [...warnings];
    if (setting.warning?.includes("restart")) {
      details.push("The camera restarts and its USB device disappears briefly.");
    }
    return confirm({
      title,
      message: `This change affects the camera: ${warnings.join("; ")}.`,
      details,
      confirmLabel: isDestructive(setting.warning) ? "Apply and erase data" : confirmLabel,
      danger: isDestructive(setting.warning),
    });
  }

  async function applyDraft(): Promise<void> {
    localError = null;
    const parsed = parseDraft(setting, draft, false);
    if (!parsed.ok) {
      localError = parsed.error;
      return;
    }
    if (!(await confirmWrite("Apply and restart"))) {
      return;
    }
    submitting = true;
    try {
      const succeeded = await onApply(path, parsed.value);
      if (succeeded) {
        dirty = false;
        localError = null;
        draft = draftFromSetting(setting, parsed.value);
      }
    } finally {
      submitting = false;
    }
  }

  async function clearValue(): Promise<void> {
    localError = null;
    if (!(await confirmWrite("Clear and restart"))) {
      return;
    }
    submitting = true;
    try {
      const succeeded = await onApply(path, null);
      if (succeeded) {
        dirty = false;
        localError = null;
        draft = draftFromSetting(setting, null);
      }
    } finally {
      submitting = false;
    }
  }
</script>

<div class="setting-row" class:blocked={!gate.allowed} class:dirty data-setting={path}>
  <div class="setting-head">
    <div class="setting-identity">
      <div class="setting-title">{title}</div>
      <code class="setting-path">{path}</code>
      {#if help}
        <p class="setting-help">{help}</p>
      {/if}
    </div>
    <div class="setting-state">
      {#if setting.type === "list"}
        {#if entries.length === 0}
          <span class="value-display muted">none</span>
        {:else}
          <div class="list-values">
            {#each entries as entry, index (index)}
              <div class="list-entry">
                <span class="list-title">{entry.title}</span>
                {#if entry.detail}
                  <span class="list-detail">{entry.detail}</span>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      {:else}
        <span class="value-display" class:unread={value === undefined} data-value={path}>{display}</span>
      {/if}
      {#if pendingDisplay}
        <span class="pending-value">Pending: {pendingDisplay}</span>
      {/if}
      {#if unread}
        <span class="tag unread-tag">Unread</span>
      {/if}
      <div class="tags">
        {#each tags as tag, index (`${tag}-${index}`)}
          <span class="tag">{tag}</span>
        {/each}
        {#each warnings as warning, index (`${warning}-${index}`)}
          <span class="tag warn-tag">{warning}</span>
        {/each}
      </div>
    </div>
  </div>

  <div class="setting-editor">
    {#if editable}
      <div class="editor-row">
        <FieldControl setting={setting} value={draft} path={path} disabled={!gate.allowed || busy || submitting} onchange={change} />
        <button
          type="button"
          class="btn primary"
          data-apply={path}
          disabled={!gate.allowed || busy || submitting || !dirty}
          onclick={applyDraft}
        >
          {submitting ? "Applying…" : "Apply"}
        </button>
        {#if clearable}
          <button
            type="button"
            class="btn ghost"
            data-clear={path}
            disabled={!gate.allowed || busy || submitting || value === null || value === undefined}
            onclick={clearValue}
          >
            Clear (null)
          </button>
        {/if}
        {#if dirty}
          <button type="button" class="btn ghost" onclick={reset} disabled={submitting}>Reset</button>
        {/if}
      </div>
    {:else if clearable}
      <button
        type="button"
        class="btn ghost"
        data-clear={path}
        disabled={!gate.allowed || busy || submitting || value === null || value === undefined}
        onclick={clearValue}
      >
        Clear (null)
      </button>
      <span class="readonly-note">Read-only value, can only be cleared</span>
    {:else}
      <span class="readonly-note">Read-only in the model</span>
    {/if}

    {#if localError}
      <p class="field-error" role="alert">{localError}</p>
    {/if}
    {#if !gate.allowed}
      <p class="gate-reason">{gate.reason ?? "Unavailable"}</p>
    {/if}
    {#if gate.requires.length > 0}
      <div class="requires-row">
        <span class="requires-label">Requires</span>
        {#each gate.requires as requirement, index (`${requirement}-${index}`)}
          <code class="requires-chip">{requirement}</code>
        {/each}
      </div>
    {/if}
  </div>
</div>
