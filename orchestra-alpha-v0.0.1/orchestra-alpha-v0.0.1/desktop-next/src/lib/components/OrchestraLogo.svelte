<script lang="ts">
  interface Props {
    size?: number;
    variant?: 'iridescent' | 'silver' | 'white' | 'black';
    animated?: boolean;
    class?: string;
  }

  let { size = 28, variant = 'iridescent', animated = false, class: cls = '' }: Props = $props();
  const uid = `ol-${Math.random().toString(36).slice(2, 7)}`;
</script>

<svg
  xmlns="http://www.w3.org/2000/svg"
  viewBox="0 0 128 128"
  width={size}
  height={size}
  fill="none"
  class="shrink-0 {cls}"
  aria-hidden="true"
  data-testid="orchestra-official-logo"
>
  {#if variant === 'iridescent'}
    <defs>
      <linearGradient id={`${uid}-a`} x1="0%" y1="0%" x2="100%" y2="100%">
        <stop offset="0%" stop-color="#38bdf8" />
        <stop offset="50%" stop-color="#818cf8" />
        <stop offset="100%" stop-color="#c084fc" />
      </linearGradient>
      <linearGradient id={`${uid}-b`} x1="100%" y1="0%" x2="0%" y2="100%">
        <stop offset="0%" stop-color="#22d3ee" />
        <stop offset="55%" stop-color="#a78bfa" />
        <stop offset="100%" stop-color="#f472b6" />
      </linearGradient>
      <radialGradient id={`${uid}-c`} cx="42%" cy="38%" r="55%">
        <stop offset="0%" stop-color="#ffffff" />
        <stop offset="48%" stop-color="#38bdf8" />
        <stop offset="100%" stop-color="#4f46e5" stop-opacity="0.35" />
      </radialGradient>
    </defs>
  {:else if variant === 'silver'}
    <defs>
      <linearGradient id={`${uid}-a`} x1="0%" y1="0%" x2="100%" y2="100%">
        <stop offset="0%" stop-color="#f8fafc" />
        <stop offset="50%" stop-color="#94a3b8" />
        <stop offset="100%" stop-color="#e2e8f0" />
      </linearGradient>
      <radialGradient id={`${uid}-c`} cx="40%" cy="35%" r="55%">
        <stop offset="0%" stop-color="#ffffff" />
        <stop offset="60%" stop-color="#cbd5e1" />
        <stop offset="100%" stop-color="#475569" stop-opacity="0.4" />
      </radialGradient>
    </defs>
  {/if}

  <g class={animated ? 'origin-center animate-[spin_18s_linear_infinite]' : ''}>
    <ellipse
      cx="64"
      cy="64"
      rx="50"
      ry="22"
      transform="rotate(-28 64 64)"
      stroke={variant === 'white' ? '#ffffff' : variant === 'black' ? '#0f172a' : `url(#${uid}-a)`}
      stroke-width="5.5"
      stroke-linecap="round"
    />
    <ellipse
      cx="64"
      cy="64"
      rx="50"
      ry="22"
      transform="rotate(32 64 64)"
      stroke={variant === 'white'
        ? '#ffffff'
        : variant === 'black'
          ? '#0f172a'
          : variant === 'iridescent'
            ? `url(#${uid}-b)`
            : `url(#${uid}-a)`}
      stroke-width="5.5"
      stroke-linecap="round"
    />
    <ellipse
      cx="64"
      cy="64"
      rx="46"
      ry="19"
      transform="rotate(90 64 64)"
      stroke={variant === 'white' ? '#ffffff' : variant === 'black' ? '#0f172a' : `url(#${uid}-a)`}
      stroke-width="4.2"
      stroke-opacity="0.86"
    />
  </g>
  <circle
    cx="64"
    cy="64"
    r="14"
    fill={variant === 'white' ? '#ffffff' : variant === 'black' ? '#0f172a' : `url(#${uid}-c)`}
  />
</svg>
