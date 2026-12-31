<script lang="ts">
  interface Props {
    size?: number;
  }

  let { size = 24 }: Props = $props();
</script>

<svg
  xmlns="http://www.w3.org/2000/svg"
  viewBox="0 0 512 512"
  width={size}
  height={size}
  aria-hidden="true"
  class="vesper-logo"
>
  <rect width="512" height="512" rx="112" fill="#140f18" />
  <rect x="24" y="24" width="464" height="464" rx="92" fill="none" stroke="#4a3d52" stroke-width="14" />
  <path d="M132 146 L256 382 L380 146 L326 146 L256 286 L186 146 Z" fill="#c9a25a" />
  <circle cx="256" cy="146" r="22" fill="#efe6d6" />
</svg>

<style>
  .vesper-logo {
    display: inline-block;
    flex-shrink: 0;
    border-radius: 6px;
  }
</style>
