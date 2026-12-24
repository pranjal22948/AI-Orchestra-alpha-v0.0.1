<script lang="ts">
  import { Handle, Position } from '@xyflow/svelte';
  import {
    Bot,
    Database,
    FileOutput,
    GitBranch,
    Play,
    ShieldCheck,
    Wrench
  } from 'lucide-svelte';
  import type { WorkflowNodeData } from '../../types/orchestra';

  let { data, selected = false }: { data: WorkflowNodeData; selected?: boolean } = $props();

  const iconMap = {
    trigger: Play,
    intelligence: Bot,
    logic: GitBranch,
    memory: Database,
    security: ShieldCheck,
    tool: Wrench,
    output: FileOutput
  } as const;

  const Icon = $derived(iconMap[data.category] ?? GitBranch);
  const statusColor = $derived(
    data.status === 'completed'
      ? 'var(--success)'
      : data.status === 'failed'
        ? 'var(--error)'
        : data.status === 'running'
          ? 'var(--warning)'
          : 'var(--text-muted)'
  );
</script>

<div
  class="w-[216px] rounded-xl border bg-[var(--elevated)] px-3 py-2.5 shadow-sm transition-colors"
  style="border-color: {selected ? 'var(--accent)' : data.status === 'completed' ? 'var(--success)' : 'var(--border)'};"
>
  {#if data.category !== 'trigger'}
    <Handle type="target" position={Position.Left} />
  {/if}

  <div class="flex items-center justify-between gap-2 mb-1">
    <div class="flex items-center gap-2 min-w-0">
      <div
        class="w-6 h-6 rounded-md flex items-center justify-center shrink-0 bg-[var(--accent-soft)] text-[var(--accent)]"
      >
        <Icon class="w-3.5 h-3.5" />
      </div>
      <span class="text-[13px] font-medium text-[var(--text)] truncate">
        {data.label}
      </span>
    </div>
    <span class="w-2 h-2 rounded-full shrink-0" style="background: {statusColor};"></span>
  </div>

  <div class="text-[11px] text-[var(--text-muted)] mono truncate">{data.description}</div>

  {#if data.outputPreview}
    <div class="mt-2 px-2 py-1 rounded bg-[var(--code-bg)] border border-[var(--border)] mono text-[10.5px] text-[var(--success)] truncate">
      {data.outputPreview}
      {#if data.elapsedUs !== undefined}
        <span class="text-[var(--text-muted)]"> · {data.elapsedUs}µs</span>
      {/if}
    </div>
  {/if}

  {#if data.category !== 'output'}
    <Handle type="source" position={Position.Right} />
  {/if}
</div>
