<script lang="ts">
  import { Handle, Position, type NodeProps } from '@xyflow/svelte';
  import { Cpu, Database, Lock, Play, Shield, Terminal, Workflow } from 'lucide-svelte';
  import type { WorkflowNodeData } from '../../types/orchestra';
  import {
    defaultPortsForNodeType,
    type NodeExecStatus,
    type WorkflowPort
  } from '../../utils/workflow';

  let { data, selected }: NodeProps = $props();
  const nodeData = $derived(data as unknown as WorkflowNodeData);

  const fallbackPorts = $derived(defaultPortsForNodeType(nodeData.nodeType));
  const inputPort = $derived(
    nodeData.inputPort !== undefined
      ? (nodeData.inputPort as WorkflowPort | null)
      : fallbackPorts.inputPort
  );
  const outputPort = $derived(
    nodeData.outputPort !== undefined
      ? (nodeData.outputPort as WorkflowPort | null)
      : fallbackPorts.outputPort
  );
  const execState = $derived(
    (typeof nodeData.execState === 'string'
      ? nodeData.execState
      : nodeData.status) as NodeExecStatus
  );
  const requiresApproval = $derived(Boolean(nodeData.requiresApproval));

  const accentColor = $derived(
    nodeData.category === 'trigger'
      ? '#34d399'
      : nodeData.category === 'logic'
        ? '#a78bfa'
        : nodeData.category === 'security'
          ? '#fbbf24'
          : nodeData.category === 'intelligence'
            ? '#60a5fa'
            : nodeData.category === 'memory'
              ? '#f472b6'
              : '#94a3b8'
  );

  const statusColor = $derived(
    execState === 'completed'
      ? 'var(--success)'
      : execState === 'failed'
        ? 'var(--error)'
        : execState === 'running' || execState === 'waiting_for_approval'
          ? 'var(--warning)'
          : execState === 'queued'
            ? '#60a5fa'
            : execState === 'cancelled'
              ? '#f87171'
              : 'var(--text-muted)'
  );

  function portBadgeColor(port: WorkflowPort): string {
    switch (port) {
      case 'trigger':
        return '#34d399';
      case 'text':
        return '#60a5fa';
      case 'number':
        return '#f472b6';
      case 'bool':
        return '#fbbf24';
      case 'json':
        return '#a78bfa';
      default:
        return '#94a3b8';
    }
  }
</script>

<div
  class="w-[244px] rounded-xl bg-[var(--surface)] border transition-colors shadow-sm overflow-hidden {selected
    ? 'border-[var(--accent)] ring-2 ring-[var(--accent)]/35'
    : 'border-[var(--border)]'} {execState === 'skipped' || nodeData.enabled === false ? 'opacity-65' : ''}"
>
  <div class="h-1.5 w-full" style="background: {accentColor};"></div>
  <div class="px-3.5 py-2.5 space-y-1.5">
    <div class="flex items-center justify-between gap-2">
      <div class="flex items-center gap-2 min-w-0">
        {#if nodeData.category === 'trigger'}
          <Play class="w-4 h-4 shrink-0" style="color: {accentColor};" />
        {:else if nodeData.category === 'security'}
          <Shield class="w-4 h-4 shrink-0" style="color: {accentColor};" />
        {:else if nodeData.category === 'intelligence'}
          <Cpu class="w-4 h-4 shrink-0" style="color: {accentColor};" />
        {:else if nodeData.category === 'memory'}
          <Database class="w-4 h-4 shrink-0" style="color: {accentColor};" />
        {:else if nodeData.category === 'output'}
          <Terminal class="w-4 h-4 shrink-0" style="color: {accentColor};" />
        {:else}
          <Workflow class="w-4 h-4 shrink-0" style="color: {accentColor};" />
        {/if}
        <span class="text-[13px] font-semibold text-[var(--text)] truncate">{nodeData.label}</span>
      </div>
      <div class="flex items-center gap-1.5 shrink-0">
        {#if requiresApproval}
          <span title="Requires explicit approval" class="text-[var(--warning)]">
            <Lock class="w-3 h-3" />
          </span>
        {/if}
        <span
          class="w-2.5 h-2.5 rounded-full shrink-0"
          style="background: {statusColor};"
          title={execState}
        ></span>
      </div>
    </div>

    <div class="flex items-center justify-between gap-1.5 text-[10.5px] mono">
      <div class="flex items-center gap-1 min-w-0">
        {#if inputPort}
          <span
            class="px-1.5 py-0.5 rounded bg-[var(--bg)] border border-[var(--border)]"
            style="color: {portBadgeColor(inputPort)};"
            title="Input port type"
          >
            in:{inputPort}
          </span>
        {/if}
        {#if outputPort}
          <span
            class="px-1.5 py-0.5 rounded bg-[var(--bg)] border border-[var(--border)]"
            style="color: {portBadgeColor(outputPort)};"
            title="Output port type"
          >
            out:{outputPort}
          </span>
        {/if}
      </div>
      <span
        class="px-1.5 py-0.5 rounded bg-[var(--elevated)] text-[10px]"
        style="color: {statusColor};"
        data-testid="node-state-{execState}"
      >
        {execState}
      </span>
    </div>

    <div class="mono text-[11px] text-[var(--text-muted)] truncate">{nodeData.description}</div>

    {#if nodeData.outputPreview}
      <div class="mono text-[11px] px-2 py-1 rounded bg-[var(--code-bg)] border border-[var(--border)] text-[var(--success)] truncate">
        {nodeData.outputPreview}
      </div>
    {/if}
    {#if typeof nodeData.errorText === 'string' && nodeData.errorText}
      <div class="mono text-[10.5px] px-2 py-1 rounded bg-[var(--code-bg)] border border-[var(--error)]/40 text-[var(--error)] truncate">
        {nodeData.errorText}
      </div>
    {/if}
  </div>

  {#if inputPort !== null}
    <Handle
      type="target"
      position={Position.Left}
      class="!w-3 !h-3 !bg-[var(--accent)] !border-2 !border-[var(--surface)]"
    />
  {/if}
  {#if outputPort !== null}
    <Handle
      type="source"
      position={Position.Right}
      class="!w-3 !h-3 !bg-[var(--accent)] !border-2 !border-[var(--surface)]"
    />
  {/if}
</div>
