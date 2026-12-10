<script lang="ts">
  import { Trash2, ShieldCheck, CheckCircle2, Sparkles, Folder, Calendar } from 'lucide-svelte';
  import { api, formatYearOrDate } from '../lib/api';
  import type { DuplicateGroup } from '../lib/types';
  import ConfirmDialog from './ConfirmDialog.svelte';

  interface Props {
    permanentDelete: boolean;
    onMutated: () => void;
    onNotify: (msg: string) => void;
  }

  let { permanentDelete, onMutated, onNotify }: Props = $props();

  let groups = $state<DuplicateGroup[]>([]);
  let loading = $state(true);
  let deleting = $state(false);
  // Map of group.key -> chosen keeper item.id
  let keeperByGroup = $state<Record<string, string>>({});

  let confirmOpen = $state(false);
  let confirmTitle = $state('');
  let confirmMessage = $state('');
  let pendingIds = $state<string[]>([]);
  let pendingReason = $state('Duplicate cleanup');

  const allRedundantIds = $derived.by(() => {
    const ids: string[] = [];
    for (const g of groups) {
      const keepId = keeperByGroup[g.key] ?? g.recommendedKeepId;
      for (const item of g.items) {
        if (item.id !== keepId) {
          ids.push(item.id);
        }
      }
    }
    return ids;
  });

  async function loadDuplicates() {
    loading = true;
    try {
      const res = await api.getDuplicates();
      groups = res.groups;
      const nextKeepers: Record<string, string> = {};
      for (const g of res.groups) {
        nextKeepers[g.key] = g.recommendedKeepId;
      }
      keeperByGroup = nextKeepers;
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Failed to scan duplicates');
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    loadDuplicates();
  });

  function requestCleanAll() {
    const ids = allRedundantIds;
    if (ids.length === 0) return;
    pendingIds = ids;
    pendingReason = 'Mass duplicate cleanup';
    confirmTitle = `Sweep ${ids.length} duplicate ${ids.length === 1 ? 'login' : 'logins'}?`;
    confirmMessage = permanentDelete
      ? `This will PERMANENTLY delete ${ids.length} redundant duplicate items across ${groups.length} groups while keeping your selected best copy in each group.`
      : `This will move ${ids.length} redundant duplicate items across ${groups.length} groups to your Bitwarden Trash, keeping your selected best copy in each group.`;
    confirmOpen = true;
  }

  function requestCleanGroup(group: DuplicateGroup) {
    const keepId = keeperByGroup[group.key] ?? group.recommendedKeepId;
    const ids = group.items.filter((i) => i.id !== keepId).map((i) => i.id);
    if (ids.length === 0) return;
    pendingIds = ids;
    pendingReason = `Duplicate cleanup (${group.label})`;
    confirmTitle = `Clean ${ids.length} duplicate${ids.length === 1 ? '' : 's'} of ${group.label}?`;
    confirmMessage = permanentDelete
      ? `Permanently delete ${ids.length} duplicate ${ids.length === 1 ? 'copy' : 'copies'} of ${group.label}? Your chosen keeper will stay untouched.`
      : `Move ${ids.length} duplicate ${ids.length === 1 ? 'copy' : 'copies'} of ${group.label} to Trash? Your chosen keeper will stay untouched.`;
    confirmOpen = true;
  }

  async function executeBulkDelete() {
    confirmOpen = false;
    if (pendingIds.length === 0) return;
    deleting = true;
    try {
      const res = await api.bulkDelete(pendingIds, pendingReason);
      onNotify(
        res.permanent
          ? `Permanently deleted ${res.deletedCount} duplicates`
          : `Moved ${res.deletedCount} duplicates to Trash`
      );
      await loadDuplicates();
      onMutated();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Duplicate sweep failed');
    } finally {
      deleting = false;
      pendingIds = [];
    }
  }
</script>

<div class="dupes-wrap">
  <header class="banner">
    <div class="banner-copy">
      <h1>Duplicate Cleaner</h1>
      <p>
        Imports from LastPass love leaving behind 2 or 3 copies of the same site. We automatically pick the richest copy to keep (2FA, notes, newest update) so you can sweep the rest in one click.
      </p>
      {#if !loading && groups.length > 0}
        <div class="banner-actions">
          <button
            type="button"
            class="btn btn-danger"
            disabled={deleting || allRedundantIds.length === 0}
            onclick={requestCleanAll}
          >
            <Trash2 size={17} />
            {deleting
              ? 'Sweeping Duplicates...'
              : `Sweep All ${allRedundantIds.length} Redundant Copies`}
          </button>
          <span class="pill pill-neutral tabular">
            {groups.length} duplicate {groups.length === 1 ? 'group' : 'groups'}
          </span>
        </div>
      {/if}
    </div>
    <div class="art-frame banner-art">
      <img
        src="/images/duplicate-sweep.jpg"
        alt="Broom sweeping duplicate keycards into a dustpan while one shiny key stands"
      />
    </div>
  </header>

  {#if loading}
    <div class="state-box">
      <p>Scanning your vault for duplicate logins...</p>
    </div>
  {:else if groups.length === 0}
    <div class="state-box clean">
      <Sparkles size={28} />
      <h2>Zero Duplicates Found</h2>
      <p>No duplicate domain + username pairs remain in your vault.</p>
    </div>
  {:else}
    <div class="group-list">
      {#each groups as group (group.key)}
        {@const keepId = keeperByGroup[group.key] ?? group.recommendedKeepId}
        <section class="group-card">
          <div class="group-head">
            <div class="group-title">
              <h2>{group.label}</h2>
              <span class="mono group-user">{group.username || '(no username)'}</span>
            </div>
            <div class="group-meta">
              <span class="pill {group.matchType === 'exact' ? 'pill-danger' : 'pill-warn'}">
                {group.matchType === 'exact' ? 'Exact Duplicate' : 'Same Account · Diff Password'}
              </span>
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                disabled={deleting}
                onclick={() => requestCleanGroup(group)}
              >
                <Trash2 size={14} />
                Clean {group.items.length - 1}
              </button>
            </div>
          </div>

          <div class="item-rows">
            {#each group.items as item (item.id)}
              {@const isKeeper = item.id === keepId}
              <label class="item-row" class:keeper={isKeeper}>
                <input
                  type="radio"
                  name="keep-{group.key}"
                  value={item.id}
                  checked={isKeeper}
                  onchange={() => (keeperByGroup[group.key] = item.id)}
                />
                <div class="row-main">
                  <div class="row-top">
                    <strong>{item.name}</strong>
                    {#if isKeeper}
                      <span class="pill pill-keep">
                        <CheckCircle2 size={12} />
                        Keep
                      </span>
                    {:else}
                      <span class="pill pill-danger">Will Sweep</span>
                    {/if}
                    {#if item.totp}
                      <span class="pill pill-keep">
                        <ShieldCheck size={12} />
                        2FA
                      </span>
                    {/if}
                  </div>
                  <div class="row-sub tabular">
                    {#if item.folderName}
                      <span><Folder size={12} /> {item.folderName}</span>
                    {/if}
                    <span><Calendar size={12} /> Updated {formatYearOrDate(item.revisionDate)}</span>
                    {#if item.notes}
                      <span class="note-preview">Note: {item.notes}</span>
                    {/if}
                  </div>
                </div>
              </label>
            {/each}
          </div>
        </section>
      {/each}
    </div>
  {/if}
</div>

<ConfirmDialog
  open={confirmOpen}
  title={confirmTitle}
  message={confirmMessage}
  confirmLabel={permanentDelete ? 'Permanently Delete' : 'Move to Trash'}
  onConfirm={executeBulkDelete}
  onCancel={() => (confirmOpen = false)}
/>

<style>
  .dupes-wrap {
    max-width: 880px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
  }

  .banner {
    display: grid;
    grid-template-columns: 1fr 168px;
    gap: 1.5rem;
    align-items: center;
    padding: 1.5rem;
    border-radius: var(--radius-lg);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
  }

  .banner-copy {
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
  }

  .banner-copy h1 {
    font-size: 1.65rem;
    font-weight: 800;
  }

  .banner-copy p {
    color: var(--ink-muted);
    font-size: 0.94rem;
    max-width: 58ch;
  }

  .banner-actions {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-top: 0.35rem;
  }

  .banner-art {
    width: 168px;
    aspect-ratio: 1 / 1;
  }

  .state-box {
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

  .state-box.clean {
    color: var(--keep);
  }

  .state-box.clean h2 {
    color: var(--ink);
  }

  .state-box.clean p {
    color: var(--ink-muted);
  }

  .group-list {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .group-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 1.15rem;
    box-shadow: var(--shadow-sm);
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }

  .group-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
  }

  .group-title {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }

  .group-title h2 {
    font-size: 1.08rem;
    font-weight: 800;
  }

  .group-user {
    font-size: 0.82rem;
    color: var(--ink-muted);
  }

  .group-meta {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .item-rows {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  .item-row {
    display: flex;
    align-items: flex-start;
    gap: 0.75rem;
    padding: 0.75rem 0.9rem;
    border-radius: var(--radius-sm);
    border: 1.5px solid var(--border);
    background: var(--bg-subtle);
    cursor: pointer;
    transition: border-color 0.15s ease, background-color 0.15s ease;
  }

  .item-row.keeper {
    border-color: var(--keep);
    background: var(--keep-soft);
  }

  .item-row input[type='radio'] {
    margin-top: 4px;
    width: 17px;
    height: 17px;
    flex-shrink: 0;
  }

  .row-main {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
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
    gap: 0.85rem;
    flex-wrap: wrap;
    font-size: 0.8rem;
    color: var(--ink-muted);
  }

  .row-sub span {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }

  .note-preview {
    max-width: 34ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (max-width: 680px) {
    .banner {
      grid-template-columns: 1fr;
    }

    .banner-art {
      width: 130px;
      order: -1;
    }
  }
</style>
