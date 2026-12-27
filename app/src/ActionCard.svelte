<script lang="ts">
  import FieldControl from "./FieldControl.svelte";
  import { actionHelp, actionLabel, settingLabel } from "./labels";
  import {
    buildActionParams,
    boundFor,
    displayValue,
    initialParamDrafts,
    isDestructive,
    needsTrackingStep,
    requiresConfirmation,
    sleepSummary,
    unitFor,
    valueAt,
    warningSummary,
    type ConfirmRequest,
    type DraftValue,
    type Gate,
  } from "./logic";
  import type { Action, State } from "./types";

  let {
    name,
    action,
    cameraState,
    gate,
    busy = false,
    onAct,
    confirm,
    onTrackingStep,
  }: {
    name: string;
    action: Action;
    cameraState: State | null;
    gate: Gate;
    busy?: boolean;
    onAct: (name: string, params: Record<string, unknown>) => Promise<{ ok: boolean; result?: Record<string, unknown> | null }>;
    confirm: (request: ConfirmRequest) => Promise<boolean>;
    onTrackingStep: (actionName: string, mode: string) => Promise<boolean>;
  } = $props();

  let drafts = $state<Record<string, DraftValue>>(initialParamDrafts(action, cameraState));
  let edited = $state(false);
  let submitting = $state(false);
  let localError = $state<string | null>(null);
  let result = $state<Record<string, unknown> | null>(null);

  $effect(() => {
    if (!edited && !submitting) {
      drafts = initialParamDrafts(action, cameraState);
    }
  });

  const title = $derived(actionLabel(name, action.label));
  const help = $derived(actionHelp(name));
  const warnings = $derived(warningSummary(action.warning));
  const visibleParams = $derived(
    Object.entries(action.params).filter(([paramName]) => !(paramName === "confirm" && isDestructive(action.warning))),
  );
  const resultRows = $derived.by(() => {
    if (!result) {
      return [];
    }
    const schema = action.result ?? {};
    return Object.entries(result).map(([field, raw]) => {
      const definition = schema[field];
      return {
        field,
        label: definition ? settingLabel(field, definition.label) : field,
        text: definition ? displayValue(definition, raw) : JSON.stringify(raw),
      };
    });
  });
  const actionTags = $derived.by(() => {
    const tags: string[] = [];
    const sleep = sleepSummary(action.asleep);
    if (sleep) {
      tags.push(sleep);
    }
    if (warnings.length > 0) {
      tags.push(...warnings);
    }
    return tags;
  });

  function updateParam(paramName: string, next: DraftValue): void {
    drafts = { ...drafts, [paramName]: next };
    edited = true;
    localError = null;
  }

  function paramBounds(param: Action["params"][string]): string {
    const minimum = boundFor(param, "min");
    const maximum = boundFor(param, "max");
    const step = boundFor(param, "step");
    const unit = unitFor(param);
    const parts: string[] = [];
    if (minimum !== undefined || maximum !== undefined) {
      parts.push(`${minimum ?? "−∞"} .. ${maximum ?? "+∞"}`);
    }
    if (step !== undefined) {
      parts.push(`step ${step}`);
    }
    if (unit) {
      parts.push(unit);
    }
    return parts.join(" · ");
  }

  async function submit(): Promise<void> {
    localError = null;
    if (!gate.allowed || busy || submitting) {
      return;
    }
    if (needsTrackingStep(name, cameraState)) {
      const mode = String(valueAt(cameraState, "tracking.mode") ?? "unknown");
      if (!(await onTrackingStep(name, mode))) {
        return;
      }
    }
    let confirmed = false;
    if (requiresConfirmation(action.warning)) {
      const details = [...warnings];
      if (action.warning?.includes("restart")) {
        details.push("The camera restarts and its USB device disappears briefly.");
      }
      confirmed = await confirm({
        title,
        message: `This action affects the camera: ${warnings.join("; ")}.`,
        details,
        confirmLabel: isDestructive(action.warning) ? title : "Run action and restart",
        danger: isDestructive(action.warning),
      });
      if (!confirmed) {
        return;
      }
    }
    const built = buildActionParams(name, action, drafts, confirmed);
    if (!built.ok) {
      localError = built.error;
      return;
    }
    submitting = true;
    try {
      const reply = await onAct(name, built.params);
      if (reply.ok) {
        result = reply.result ?? null;
        edited = false;
        localError = null;
        drafts = initialParamDrafts(action, cameraState);
      }
    } finally {
      submitting = false;
    }
  }
</script>

<div class="action-card" class:danger-action={isDestructive(action.warning)} data-action={name}>
  <div class="action-head">
    <div>
      <div class="action-title">{title}</div>
      <code class="action-path">{name}</code>
      {#if help}
        <p class="action-help">{help}</p>
      {/if}
    </div>
    <div class="tags">
      {#each actionTags as tag, index (`${tag}-${index}`)}
        <span class="tag" class:warn-tag={actionTags.includes(tag) && warnings.includes(tag)}>{tag}</span>
      {/each}
    </div>
  </div>

  {#if visibleParams.length > 0}
    <div class="action-params">
      {#each visibleParams as [paramName, param] (paramName)}
        <div class="param-row" data-param={paramName}>
          <div class="param-label-row">
            <label class="param-label" for={`action-${name}-${paramName}`}>{param.label}</label>
            <code class="param-path">{paramName}</code>
            {#if param.optional}
              <span class="tag">Optional</span>
            {/if}
            {#if paramBounds(param)}
              <span class="input-hint param-hint">{paramBounds(param)}</span>
            {/if}
          </div>
          <FieldControl
            setting={param}
            value={drafts[paramName]}
            path={`${name}.${paramName}`}
            disabled={!gate.allowed || busy || submitting || param.readonly}
            onchange={(next) => updateParam(paramName, next)}
          />
        </div>
      {/each}
    </div>
  {/if}

  <div class="action-footer">
    <button
      type="button"
      class="btn"
      class:primary={!isDestructive(action.warning)}
      class:danger={isDestructive(action.warning)}
      data-act={name}
      disabled={!gate.allowed || busy || submitting}
      onclick={submit}
    >
      {submitting ? "Running…" : title}
    </button>
    {#if edited && visibleParams.length > 0}
      <button
        type="button"
        class="btn ghost"
        onclick={() => {
          drafts = initialParamDrafts(action, cameraState);
          edited = false;
          localError = null;
        }}
        disabled={submitting}
      >
        Reset
      </button>
    {/if}
    {#if !gate.allowed}
      <span class="gate-reason">{gate.reason ?? "Unavailable"}</span>
    {/if}
  </div>

  {#if action.result && resultRows.length > 0}
    <div class="action-result" data-result={name}>
      {#each resultRows as row (row.field)}
        <div class="result-row">
          <span class="result-label">{row.label}</span>
          <code>{row.text}</code>
        </div>
      {/each}
    </div>
  {/if}
  {#if localError}
    <p class="field-error" role="alert">{localError}</p>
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
