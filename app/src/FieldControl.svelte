<script lang="ts">
  import { unitLabel, valueLabel } from "./labels";
  import {
    boundFor,
    componentLabel,
    componentsOf,
    isComposite,
    unitFor,
    writableValues,
    type DraftValue,
  } from "./logic";
  import type { Setting } from "./types";

  let {
    setting,
    value,
    disabled = false,
    path = "",
    onchange,
  }: {
    setting: Setting;
    value: DraftValue | undefined;
    disabled?: boolean;
    path?: string;
    onchange: (next: DraftValue) => void;
  } = $props();

  const compositeComponents = $derived(componentsOf(setting));
  const composite = $derived(isComposite(setting));
  const options = $derived(writableValues(setting));

  function compositeText(component: string): string {
    if (value && typeof value === "object") {
      const raw = (value as Record<string, string>)[component];
      return typeof raw === "string" ? raw : "";
    }
    return "";
  }

  function setComposite(component: string, next: string): void {
    const base: Record<string, string> =
      value && typeof value === "object" ? { ...(value as Record<string, string>) } : {};
    onchange({ ...base, [component]: next });
  }

  function boundsText(component?: string): string {
    const minimum = boundFor(setting, "min", component);
    const maximum = boundFor(setting, "max", component);
    const step = boundFor(setting, "step", component);
    const unit = unitFor(setting, component);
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

</script>

{#if composite}
  <div class="composite-inputs" data-control="composite" data-path={path}>
    {#each compositeComponents as component (component)}
      <label class="component-field">
        <span class="component-label">{componentLabel(component)}</span>
        <span class="input-with-unit">
          <input
            data-component={component}
            data-path={path}
            type="number"
            step="any"
            value={compositeText(component)}
            {disabled}
            oninput={(event) => setComposite(component, event.currentTarget.value)}
          />
          {#if unitFor(setting, component)}
            <span class="unit">{unitFor(setting, component)}</span>
          {/if}
        </span>
        {#if boundsText(component)}
          <span class="input-hint">{boundsText(component)}</span>
        {/if}
      </label>
    {/each}
  </div>
{:else if setting.type === "bool"}
  <label class="switch-input">
    <input
      data-path={path}
      type="checkbox"
      checked={value === true}
      {disabled}
      onchange={(event) => onchange(event.currentTarget.checked)}
    />
    <span class="switch-track" aria-hidden="true"></span>
    <span class="switch-text">{value === true ? "On" : "Off"}</span>
  </label>
{:else if setting.type === "enum"}
  <select
    class="field-select"
    data-path={path}
    disabled={disabled || options.length === 0}
    value={typeof value === "string" ? value : ""}
    onchange={(event) => onchange(event.currentTarget.value)}
  >
    {#if setting.optional}
      <option value="">Not set (omit)</option>
    {/if}
    {#if typeof value === "string" && value !== "" && !options.includes(value)}
      <option value={value} disabled>{valueLabel(value)} (current, read-only)</option>
    {/if}
    {#if !setting.optional && (typeof value !== "string" || value === "")}
      <option value="" disabled>Select a value…</option>
    {/if}
    {#each options as option (option)}
      <option value={option}>{valueLabel(option)}</option>
    {/each}
  </select>
{:else if setting.type === "number"}
  <span class="input-with-unit">
    <input
      data-path={path}
      type="number"
      step="any"
      value={typeof value === "string" ? value : ""}
      placeholder={setting.optional ? "Optional" : ""}
      {disabled}
      oninput={(event) => onchange(event.currentTarget.value)}
    />
    {#if unitFor(setting)}
      <span class="unit">{unitFor(setting)}</span>
    {/if}
  </span>
{:else if setting.type === "string"}
  <input
    data-path={path}
    type="text"
    value={typeof value === "string" ? value : ""}
    maxlength={setting.max_len}
    placeholder={setting.optional ? "Optional" : setting.default ? String(setting.default) : ""}
    {disabled}
    oninput={(event) => onchange(event.currentTarget.value)}
  />
{:else}
  <input data-path={path} type="text" value="" {disabled} oninput={(event) => onchange(event.currentTarget.value)} />
{/if}
