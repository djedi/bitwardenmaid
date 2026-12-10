<script lang="ts">
  import { Monitor, Moon, Sun, RefreshCw, LogOut, Trash2, ShieldAlert, X, RotateCcw } from 'lucide-svelte';
  import type { StatusResponse } from '../lib/types';

  interface Props {
    open: boolean;
    status: StatusResponse | null;
    syncing: boolean;
    onClose: () => void;
    onTogglePermanent: (val: boolean) => void;
    onSync: () => void;
    onDisconnect: () => void;
    onResetSkipped: () => void;
  }

  let {
    open,
    status,
    syncing,
    onClose,
    onTogglePermanent,
    onSync,
    onDisconnect,
    onResetSkipped,
  }: Props = $props();

  let dialogEl: HTMLDialogElement | undefined = $state();
  let theme = $state<'system' | 'light' | 'dark'>('system');

  $effect(() => {
    try {
      const saved = localStorage.getItem('color-scheme');
      if (saved === 'light' || saved === 'dark') {
        theme = saved;
      } else {
        theme = 'system';
      }
    } catch {
      theme = 'system';
    }
  });

  $effect(() => {
    if (!dialogEl) return;
    if (open && !dialogEl.open) {
      dialogEl.showModal();
    } else if (!open && dialogEl.open) {
      dialogEl.close();
    }
  });

  function setTheme(next: 'system' | 'light' | 'dark') {
    theme = next;
    const meta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
    if (next === 'system') {
      try {
        localStorage.removeItem('color-scheme');
      } catch {}
      if (meta) meta.content = 'light dark';
    } else {
      try {
        localStorage.setItem('color-scheme', next);
      } catch {}
      if (meta) meta.content = next;
    }
  }

  function handleClose() {
    if (dialogEl) dialogEl.returnValue = '';
    onClose();
  }
</script>

<dialog
  bind:this={dialogEl}
  aria-labelledby="settings-title"
  onclose={handleClose}
>
  <div class="settings-panel">
    <div class="settings-header">
      <h1 id="settings-title">Settings</h1>
      <form method="dialog">
        <button type="submit" class="icon-btn" aria-label="Close settings">
          <X size={20} />
        </button>
      </form>
    </div>

    <div class="section">
      <h2>Appearance</h2>
      <div class="segmented" role="group" aria-label="Color theme">
        <button
          type="button"
          class:active={theme === 'system'}
          onclick={() => setTheme('system')}
        >
          <Monitor size={16} />
          System
        </button>
        <button
          type="button"
          class:active={theme === 'light'}
          onclick={() => setTheme('light')}
        >
          <Sun size={16} />
          Light
        </button>
        <button
          type="button"
          class:active={theme === 'dark'}
          onclick={() => setTheme('dark')}
        >
          <Moon size={16} />
          Dark
        </button>
      </div>
    </div>

    {#if status?.connected}
      <div class="section">
        <h2>Delete Behavior</h2>
        <label class="toggle-row">
          <div class="toggle-copy">
            <span class="toggle-title">
              {#if status.permanentDelete}
                <ShieldAlert size={16} class="danger-icon" />
                Permanent Delete (Immediate)
              {:else}
                <Trash2 size={16} />
                Move to Vaultwarden Trash (Safe)
              {/if}
            </span>
            <span class="toggle-sub">
              {#if status.permanentDelete}
                Deleted passwords are permanently erased and cannot be restored.
              {:else}
                Deleted passwords go to your Bitwarden Trash for 30 days and can be restored anytime.
              {/if}
            </span>
          </div>
          <input
            type="checkbox"
            checked={status.permanentDelete}
            onchange={(e) => onTogglePermanent(e.currentTarget.checked)}
          />
        </label>
      </div>

      <div class="section">
        <h2>Vault Connection</h2>
        <div class="vault-meta">
          <div>
            <span class="meta-label">Mode</span>
            <span class="pill {status.mode === 'demo' ? 'pill-warn' : 'pill-keep'}">
              {status.mode === 'demo' ? 'Demo Vault' : 'Live Vault'}
            </span>
          </div>
          {#if status.serverUrl}
            <div>
              <span class="meta-label">Server</span>
              <span class="mono meta-val">{status.serverUrl}</span>
            </div>
          {/if}
          {#if status.userEmail}
            <div>
              <span class="meta-label">Account</span>
              <span class="mono meta-val">{status.userEmail}</span>
            </div>
          {/if}
        </div>

        <div class="action-stack">
          <button type="button" class="btn btn-secondary" disabled={syncing} onclick={onSync}>
            <RefreshCw size={16} class={syncing ? 'spin' : ''} />
            {syncing ? 'Syncing Vault...' : 'Sync Vault Now'}
          </button>

          {#if status.skippedCount > 0}
            <button type="button" class="btn btn-secondary" onclick={onResetSkipped}>
              <RotateCcw size={16} />
              Re-queue {status.skippedCount} Skipped Items
            </button>
          {/if}

          <button type="button" class="btn btn-danger" onclick={onDisconnect}>
            <LogOut size={16} />
            Lock & Disconnect Vault
          </button>
        </div>
      </div>
    {/if}
  </div>
</dialog>

<style>
  .settings-panel {
    padding: 1.5rem;
    display: flex;
    flex-direction: column;
    gap: 1.35rem;
  }

  .settings-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .settings-header h1 {
    font-size: 1.25rem;
    font-weight: 800;
  }

  .icon-btn {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: transparent;
    color: var(--ink-muted);
    display: grid;
    place-items: center;
  }
  .icon-btn:hover {
    background: var(--bg-subtle);
    color: var(--ink);
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }

  .section h2 {
    font-size: 0.85rem;
    font-weight: 700;
    color: var(--ink-muted);
  }

  .segmented {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.35rem;
    padding: 0.3rem;
    border-radius: 12px;
    background: var(--bg-subtle);
    border: 1px solid var(--border);
  }

  .segmented button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    padding: 0.5rem 0.6rem;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: var(--ink-muted);
    font-size: 0.85rem;
    font-weight: 600;
  }

  .segmented button.active {
    background: var(--surface);
    color: var(--ink);
    box-shadow: var(--shadow-sm);
  }

  .toggle-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.9rem;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-subtle);
    cursor: pointer;
  }

  .toggle-copy {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  .toggle-title {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    font-weight: 700;
    font-size: 0.92rem;
  }

  .toggle-sub {
    font-size: 0.82rem;
    color: var(--ink-muted);
    line-height: 1.4;
  }

  .toggle-row input[type='checkbox'] {
    width: 20px;
    height: 20px;
    margin-top: 2px;
    flex-shrink: 0;
  }

  .vault-meta {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    padding: 0.85rem;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    font-size: 0.84rem;
  }

  .vault-meta > div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .meta-label {
    color: var(--ink-muted);
    font-weight: 600;
  }

  .meta-val {
    font-size: 0.8rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .action-stack {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  :global(.spin) {
    animation: spin 0.9s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
</style>
