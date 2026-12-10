<script lang="ts">
  import { RotateCcw, Trash2, Check, History as HistoryIcon } from 'lucide-svelte';
  import { api, formatYearOrDate } from '../lib/api';
  import type { HistoryEntry, VaultItem } from '../lib/types';

  interface Props {
    onMutated: () => void;
    onNotify: (msg: string) => void;
  }

  let { onMutated, onNotify }: Props = $props();

  let subTab = $state<'activity' | 'kept'>('activity');
  let entries = $state<HistoryEntry[]>([]);
  let keptItems = $state<VaultItem[]>([]);
  let loading = $state(true);
  let busyId = $state<string | null>(null);

  async function loadHistory() {
    loading = true;
    try {
      const res = await api.getHistory();
      entries = res.entries;
      keptItems = res.keptItems;
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Failed to load history');
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    loadHistory();
  });

  async function handleRestore(itemId: string, name: string) {
    busyId = itemId;
    try {
      await api.restoreItem(itemId);
      onNotify(`Restored ${name} from Trash`);
      await loadHistory();
      onMutated();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Restore failed');
    } finally {
      busyId = null;
    }
  }

  async function handleUnkeep(itemId: string, name: string) {
    busyId = itemId;
    try {
      await api.unkeepItem(itemId);
      onNotify(`Returned ${name} to triage queue`);
      await loadHistory();
      onMutated();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Failed to return item');
    } finally {
      busyId = null;
    }
  }
</script>

<div class="history-wrap">
  <header class="head-row">
    <div>
      <h1>Activity & Kept</h1>
      <p class="muted">Restore anything moved to Trash or revisit logins you chose to keep.</p>
    </div>

    <div class="subtabs" role="tablist">
      <button
        type="button"
        role="tab"
        aria-selected={subTab === 'activity'}
        class:active={subTab === 'activity'}
        onclick={() => (subTab = 'activity')}
      >
        Activity ({entries.length})
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={subTab === 'kept'}
        class:active={subTab === 'kept'}
        onclick={() => (subTab = 'kept')}
      >
        Kept ({keptItems.length})
      </button>
    </div>
  </header>

  {#if loading}
    <div class="empty">Loading history...</div>
  {:else if subTab === 'activity'}
    {#if entries.length === 0}
      <div class="empty">
        <HistoryIcon size={24} />
        <p>No actions recorded yet. Start sweeping in the Triage tab!</p>
      </div>
    {:else}
      <ul class="list">
        {#each entries as entry (entry.id)}
          <li class="row">
            <div class="row-icon {entry.action}">
              {#if entry.action === 'delete'}
                <Trash2 size={16} />
              {:else if entry.action === 'restore'}
                <RotateCcw size={16} />
              {:else}
                <Check size={16} />
              {/if}
            </div>
            <div class="row-copy">
              <div class="row-top">
                <strong>{entry.itemName}</strong>
                <span
                  class="pill {entry.action === 'delete'
                    ? 'pill-danger'
                    : entry.action === 'restore'
                      ? 'pill-brand'
                      : 'pill-keep'}"
                >
                  {entry.action === 'delete'
                    ? entry.permanent
                      ? 'Deleted Forever'
                      : 'Moved to Trash'
                    : entry.action === 'restore'
                      ? 'Restored'
                      : 'Kept'}
                </span>
              </div>
              <div class="row-sub">
                {#if entry.username}
                  <span class="mono">{entry.username}</span>
                {/if}
                {#if entry.reason}
                  <span>{entry.reason}</span>
                {/if}
                <span class="tabular">{formatYearOrDate(entry.createdAt)}</span>
              </div>
            </div>
            {#if entry.canRestore}
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                disabled={busyId === entry.itemId}
                onclick={() => handleRestore(entry.itemId, entry.itemName)}
              >
                <RotateCcw size={14} />
                Restore
              </button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {:else if keptItems.length === 0}
    <div class="empty">
      <p>No kept logins yet. Logins you swipe right on will appear here.</p>
    </div>
  {:else}
    <ul class="list">
      {#each keptItems as item (item.id)}
        <li class="row">
          <div class="row-icon keep">
            <Check size={16} />
          </div>
          <div class="row-copy">
            <div class="row-top">
              <strong>{item.name}</strong>
              {#if item.folderName}
                <span class="pill pill-neutral">{item.folderName}</span>
              {/if}
            </div>
            <div class="row-sub">
              <span class="mono">{item.username || '(no username)'}</span>
              {#if item.primaryDomain}
                <span class="mono">{item.primaryDomain}</span>
              {/if}
            </div>
          </div>
          <button
            type="button"
            class="btn btn-ghost btn-sm"
            disabled={busyId === item.id}
            onclick={() => handleUnkeep(item.id, item.name)}
          >
            <RotateCcw size={14} />
            Re-review
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .history-wrap {
    max-width: 820px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 1.25rem;
  }

  .head-row {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .head-row h1 {
    font-size: 1.65rem;
    font-weight: 800;
  }

  .muted {
    margin-top: 0.3rem;
    color: var(--ink-muted);
  }

  .subtabs {
    display: inline-flex;
    gap: 0.25rem;
    padding: 0.25rem;
    border-radius: 12px;
    background: var(--bg-subtle);
    border: 1px solid var(--border);
  }

  .subtabs button {
    border: none;
    border-radius: 9px;
    padding: 0.45rem 0.9rem;
    background: transparent;
    color: var(--ink-muted);
    font-size: 0.85rem;
    font-weight: 700;
  }

  .subtabs button.active {
    background: var(--surface);
    color: var(--ink);
    box-shadow: var(--shadow-sm);
  }

  .empty {
    padding: 3rem 1.5rem;
    text-align: center;
    border-radius: var(--radius-lg);
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--ink-muted);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.6rem;
  }

  .list {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    padding: 0.85rem 1rem;
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
  }

  .row-icon {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }

  .row-icon.delete {
    background: var(--danger-soft);
    color: var(--danger);
  }

  .row-icon.keep {
    background: var(--keep-soft);
    color: var(--keep);
  }

  .row-icon.restore {
    background: var(--brand-soft);
    color: var(--brand);
  }

  .row-copy {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .row-top {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }

  .row-sub {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
    font-size: 0.8rem;
    color: var(--ink-muted);
  }
</style>
