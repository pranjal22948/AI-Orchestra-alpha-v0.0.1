<script lang="ts">
  import { Handle, Position, type NodeProps } from '@xyflow/svelte';
  import { Cpu, Database, Play, Shield, Terminal, Workflow } from 'lucide-svelte';
  import type { WorkflowNodeData } from '../../types/orchestra';

  let { data, selected }: NodeProps = $props();
  const nodeData = $derived(data as unknown as WorkflowNodeData);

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
    nodeData.status === 'completed'
      ? 'var(--success)'
      : nodeData.status === 'failed'
        ? 'var(--error)'
        : nodeData.status === 'running'
          ? 'var(--warning)'
          : 'var(--text-muted)'
  );
</script>

<div
  class="w-[228px] rounded-xl bg-[var(--surface)] border transition-colors shadow-sm overflow-hidden {selected
    ? 'border-[var(--accent)] ring-2 ring-[var(--accent)]/35'
    : 'border-[var(--border)]'}"
>
  <div class="h-1.5 w-full" style="background: {accentColor};"></div>
  <div class="px-3.5 py-3 space-y-1.5">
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
        <span class="text-[13.5px] font-semibold text-[var(--text)] truncate">{nodeData.label}</span>
      </div>
      <span
        class="w-2.5 h-2.5 rounded-full shrink-0"
        style="background: {statusColor};"
        title={nodeData.status}
      ></span>
    </div>
    <div class="mono text-[11.5px] text-[var(--text-muted)] truncate">{nodeData.description}</div>
    {#if nodeData.outputPreview}
      <div class="mono text-[11.5px] px-2 py-1 rounded bg-[var(--code-bg)] border border-[var(--border)] text-[var(--success)] truncate">
        {nodeData.outputPreview}
      </div>
    {/if}
  </div>

  {#if nodeData.category !== 'trigger'}
    <Handle type="target" position={Position.Left} class="!w-3 !h-3 !bg-[var(--accent)] !border-2 !border-[var(--surface)]" />
  {/if}
  {#if nodeData.category !== 'output'}
    <Handle type="source" position={Position.Right} class="!w-3 !h-3 !bg-[var(--accent)] !border-2 !border-[var(--surface)]" />
  {/if}
</div>
