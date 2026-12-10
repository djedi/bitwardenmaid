<script lang="ts">
  import { Layers, Copy, Mail, History, Settings, RefreshCw, X } from 'lucide-svelte';
  import { api } from './lib/api';
  import type { ActiveTab, StatusResponse } from './lib/types';
  import ConnectView from './components/ConnectView.svelte';
  import TriageView from './components/TriageView.svelte';
  import DuplicatesView from './components/DuplicatesView.svelte';
  import BulkCleanerView from './components/BulkCleanerView.svelte';
  import HistoryView from './components/HistoryView.svelte';
  import SettingsDialog from './components/SettingsDialog.svelte';

  let status = $state<StatusResponse | null>(null);
  let initialLoading = $state(true);
  let activeTab = $state<ActiveTab>('triage');
  let settingsOpen = $state(false);
  let syncing = $state(false);

  // Accessible status banner / toast region
  let toastMessage = $state<string | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  function notify(msg: string) {
    toastMessage = msg;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toastMessage = null;
    }, 3600);
  }

  async function refreshStatus() {
    try {
      status = await api.getStatus();
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Unable to reach Bitwarden Maid backend');
    } finally {
      initialLoading = false;
    }
  }

  $effect(() => {
    refreshStatus();
  });

  async function handleSync() {
    syncing = true;
    try {
      const res = await api.sync();
      await refreshStatus();
      notify(`Vault synced (${res.itemCount} items)`);
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Sync failed');
    } finally {
      syncing = false;
    }
  }

  async function handleTogglePermanent(val: boolean) {
    try {
      await api.updateSettings(val);
      await refreshStatus();
      notify(val ? 'Permanent delete enabled' : 'Safe Trash mode enabled');
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Failed to update setting');
    }
  }

  async function handleDisconnect() {
    settingsOpen = false;
    await api.disconnect();
    activeTab = 'triage';
    await refreshStatus();
    notify('Vault locked and disconnected');
  }

  async function handleResetSkipped() {
    settingsOpen = false;
    await api.resetTriage('skipped');
    await refreshStatus();
    activeTab = 'triage';
    notify('Skipped items returned to your queue');
  }
</script>

{#if initialLoading}
  <div class="boot-screen">
    <p>Waking up Bitwarden Maid...</p>
  </div>
{:else if !status?.connected}
  <ConnectView
    bwCliAvailable={status?.bwCliAvailable ?? true}
    onConnected={() => {
      activeTab = 'triage';
      refreshStatus();
      notify('Vault unlocked! Ready to sweep.');
    }}
  />
{:else}
  <div class="app-shell">
    <!-- Top Header -->
    <header class="topbar">
      <div class="topbar-inner">
        <button type="button" class="brand" onclick={() => (activeTab = 'triage')}>
          <img src="/images/maid-hero.jpg" alt="" class="brand-avatar" />
          <div class="brand-text">
            <span class="brand-name">Bitwarden Maid</span>
            {#if status.mode === 'demo'}
              <span class="pill pill-warn demo-pill">Demo</span>
            {/if}
          </div>
        </button>

        <!-- Desktop Navigation -->
        <nav class="desktop-nav" aria-label="Primary">
          <button
            type="button"
            class:active={activeTab === 'triage'}
            onclick={() => (activeTab = 'triage')}
          >
            <Layers size={16} />
            <span>Triage</span>
            {#if status.remainingCount > 0}
              <span class="nav-badge tabular">{status.remainingCount}</span>
            {/if}
          </button>

          <button
            type="button"
            class:active={activeTab === 'duplicates'}
            onclick={() => (activeTab = 'duplicates')}
          >
            <Copy size={16} />
            <span>Duplicates</span>
            {#if status.duplicateExtraCount > 0}
              <span class="nav-badge warn tabular">{status.duplicateExtraCount}</span>
            {/if}
          </button>

          <button
            type="button"
            class:active={activeTab === 'bulk'}
            onclick={() => (activeTab = 'bulk')}
          >
            <Mail size={16} />
            <span>Bulk Sweep</span>
          </button>

          <button
            type="button"
            class:active={activeTab === 'history'}
            onclick={() => (activeTab = 'history')}
          >
            <History size={16} />
            <span>History</span>
          </button>
        </nav>

        <div class="topbar-actions">
          <button
            type="button"
            class="icon-action"
            disabled={syncing}
            onclick={handleSync}
            title="Sync Vault"
            aria-label="Sync Vault"
          >
            <RefreshCw size={18} class={syncing ? 'spin' : ''} />
          </button>
          <button
            type="button"
            class="icon-action"
            onclick={() => (settingsOpen = true)}
            title="Settings"
            aria-label="Open settings"
          >
            <Settings size={18} />
          </button>
        </div>
      </div>
    </header>

    <!-- Main Workspace -->
    <main class="main-content">
      {#if activeTab === 'triage'}
        <TriageView
          permanentDelete={status.permanentDelete}
          onMutated={refreshStatus}
          onNotify={notify}
        />
      {:else if activeTab === 'duplicates'}
        <DuplicatesView
          permanentDelete={status.permanentDelete}
          onMutated={refreshStatus}
          onNotify={notify}
        />
      {:else if activeTab === 'bulk'}
        <BulkCleanerView
          permanentDelete={status.permanentDelete}
          onMutated={refreshStatus}
          onNotify={notify}
        />
      {:else}
        <HistoryView onMutated={refreshStatus} onNotify={notify} />
      {/if}
    </main>

    <!-- Mobile Bottom Tab Bar -->
    <nav class="mobile-nav" aria-label="Mobile navigation">
      <button
        type="button"
        class:active={activeTab === 'triage'}
        onclick={() => (activeTab = 'triage')}
      >
        <Layers size={20} />
        <span>Triage</span>
      </button>

      <button
        type="button"
        class:active={activeTab === 'duplicates'}
        onclick={() => (activeTab = 'duplicates')}
      >
        <div class="mob-icon-wrap">
          <Copy size={20} />
          {#if status.duplicateExtraCount > 0}
            <span class="mob-dot tabular">{status.duplicateExtraCount}</span>
          {/if}
        </div>
        <span>Dupes</span>
      </button>

      <button
        type="button"
        class:active={activeTab === 'bulk'}
        onclick={() => (activeTab = 'bulk')}
      >
        <Mail size={20} />
        <span>Bulk</span>
      </button>

      <button
        type="button"
        class:active={activeTab === 'history'}
        onclick={() => (activeTab = 'history')}
      >
        <History size={20} />
        <span>History</span>
      </button>
    </nav>
  </div>
{/if}

<SettingsDialog
  open={settingsOpen}
  {status}
  {syncing}
  onClose={() => (settingsOpen = false)}
  onTogglePermanent={handleTogglePermanent}
  onSync={handleSync}
  onDisconnect={handleDisconnect}
  onResetSkipped={handleResetSkipped}
/>

<!-- Accessible Notifications Region -->
<div class="toast-region" role="region" aria-label="Notifications" aria-live="polite">
  {#if toastMessage}
    <div class="toast">
      <span>{toastMessage}</span>
      <button
        type="button"
        class="toast-close"
        aria-label="Dismiss notification"
        onclick={() => (toastMessage = null)}
      >
        <X size={15} />
      </button>
    </div>
  {/if}
</div>

<style>
  .boot-screen {
    min-height: 100dvh;
    display: grid;
    place-items: center;
    color: var(--ink-muted);
    font-weight: 600;
  }

  .app-shell {
    min-height: 100dvh;
    display: flex;
    flex-direction: column;
  }

  .topbar {
    position: sticky;
    top: 0;
    z-index: 30;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }

  .topbar-inner {
    max-width: 1080px;
    margin: 0 auto;
    padding: 0.7rem 1.25rem;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }

  .brand {
    display: inline-flex;
    align-items: center;
    gap: 0.65rem;
    border: none;
    background: transparent;
    padding: 0;
    text-align: left;
  }

  .brand-avatar {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    object-fit: cover;
    border: 1px solid var(--border);
    background: #faf8f5;
  }

  .brand-text {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
  }

  .brand-name {
    font-size: 1.05rem;
    font-weight: 800;
    letter-spacing: -0.025em;
  }

  .demo-pill {
    font-size: 0.7rem;
    padding: 0.14rem 0.45rem;
  }

  .desktop-nav {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }

  .desktop-nav button {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.5rem 0.85rem;
    border-radius: var(--radius-sm);
    border: none;
    background: transparent;
    color: var(--ink-muted);
    font-size: 0.9rem;
    font-weight: 600;
    transition: background-color 0.15s ease, color 0.15s ease;
  }

  .desktop-nav button:hover {
    background: var(--bg-subtle);
    color: var(--ink);
  }

  .desktop-nav button.active {
    background: var(--brand-soft);
    color: var(--brand-ink);
  }

  .nav-badge {
    padding: 0.08rem 0.45rem;
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--ink-muted);
    font-size: 0.74rem;
    font-weight: 700;
  }

  .nav-badge.warn {
    background: var(--warn-soft);
    color: var(--warn-ink);
  }

  .topbar-actions {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }

  .icon-action {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--ink-muted);
    display: grid;
    place-items: center;
  }

  .icon-action:hover:not(:disabled) {
    background: var(--bg-subtle);
    color: var(--ink);
  }

  .main-content {
    flex: 1;
    width: 100%;
    padding: clamp(1.1rem, 3vw, 2rem) 1.15rem 2.5rem;
  }

  /* Mobile Bottom Navigation */
  .mobile-nav {
    display: none;
  }

  @media (max-width: 760px) {
    .desktop-nav {
      display: none;
    }

    .main-content {
      padding-bottom: calc(5.2rem + env(safe-area-inset-bottom, 0px));
    }

    .mobile-nav {
      position: fixed;
      inset: auto 0 0 0;
      z-index: 40;
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      background: var(--surface);
      border-top: 1px solid var(--border);
      padding: 0.45rem 0.35rem calc(0.45rem + env(safe-area-inset-bottom, 0px));
      box-shadow: 0 -6px 20px rgba(0, 0, 0, 0.06);
    }

    .mobile-nav button {
      border: none;
      background: transparent;
      color: var(--ink-muted);
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 0.2rem;
      padding: 0.35rem 0.2rem;
      font-size: 0.72rem;
      font-weight: 700;
      border-radius: 10px;
    }

    .mobile-nav button.active {
      color: var(--brand);
    }

    .mob-icon-wrap {
      position: relative;
      display: inline-flex;
    }

    .mob-dot {
      position: absolute;
      top: -6px;
      right: -12px;
      min-width: 17px;
      height: 17px;
      padding: 0 4px;
      border-radius: 999px;
      background: var(--danger);
      color: #fff;
      font-size: 0.65rem;
      display: grid;
      place-items: center;
    }
  }

  /* Toast */
  .toast-region {
    position: fixed;
    right: 1.25rem;
    bottom: 1.25rem;
    z-index: 60;
    pointer-events: none;
  }

  .toast {
    pointer-events: auto;
    display: inline-flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0.72rem 0.95rem;
    border-radius: 12px;
    background: var(--ink);
    color: var(--bg);
    font-size: 0.88rem;
    font-weight: 600;
    box-shadow: var(--shadow-lg);
    max-width: min(360px, calc(100vw - 2rem));
  }

  .toast-close {
    border: none;
    background: transparent;
    color: inherit;
    opacity: 0.75;
    display: grid;
    place-items: center;
    padding: 2px;
  }
  .toast-close:hover {
    opacity: 1;
  }

  @media (max-width: 760px) {
    .toast-region {
      left: 1rem;
      right: 1rem;
      bottom: calc(4.8rem + env(safe-area-inset-bottom, 0px));
      display: flex;
      justify-content: center;
    }
  }
</style>
