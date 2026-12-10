<script lang="ts">
  import { Mail, Trash2, Search, Filter, Globe, Clock, CheckSquare, Square, X } from 'lucide-svelte';
  import { api, formatYearOrDate } from '../lib/api';
  import type { DomainSummary, EmailSummary, VaultItem } from '../lib/types';
  import ConfirmDialog from './ConfirmDialog.svelte';

  interface Props {
    permanentDelete: boolean;
    onMutated: () => void;
    onNotify: (msg: string) => void;
  }

  let { permanentDelete, onMutated, onNotify }: Props = $props();

  let emails = $state<EmailSummary[]>([]);
  let emailDomains = $state<DomainSummary[]>([]);
  let facetsLoading = $state(true);

  // Filter inputs
  let emailFilter = $state('');
  let emailDomainFilter = $state('');
  let siteDomainFilter = $state('');
  let keywordFilter = $state('');
  let olderThanYears = $state<number>(0);
  let noUrlOnly = $state(false);

  // Preview state
  let matches = $state<VaultItem[]>([]);
  let selectedIds = $state<Set<string>>(new Set());
  let searching = $state(false);
  let deleting = $state(false);
  let confirmOpen = $state(false);

  const hasAnyFilter = $derived(
    Boolean(
      emailFilter.trim() ||
        emailDomainFilter.trim() ||
        siteDomainFilter.trim() ||
        keywordFilter.trim() ||
        olderThanYears > 0 ||
        noUrlOnly
    )
  );

  async function loadFacets() {
    facetsLoading = true;
    try {
      const res = await api.getBulkFacets();
      emails = res.emails;
      emailDomains = res.emailDomains;
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Failed to load email breakdown');
    } finally {
      facetsLoading = false;
    }
  }

  async function runPreview() {
    if (!hasAnyFilter) {
      matches = [];
      selectedIds = new Set();
      return;
    }
    searching = true;
    try {
      const res = await api.previewBulk({
        email: emailFilter.trim() || undefined,
        emailDomain: emailDomainFilter.trim() || undefined,
        siteDomain: siteDomainFilter.trim() || undefined,
        keyword: keywordFilter.trim() || undefined,
        olderThanYears: olderThanYears > 0 ? olderThanYears : undefined,
        noUrl: noUrlOnly || undefined,
      });
      matches = res.items;
      selectedIds = new Set(res.items.map((i) => i.id));
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Preview failed');
    } finally {
      searching = false;
    }
  }

  $effect(() => {
    loadFacets();
  });

  let filterTimer: ReturnType<typeof setTimeout> | undefined;
  function schedulePreview() {
    clearTimeout(filterTimer);
    filterTimer = setTimeout(runPreview, 180);
  }

  function pickEmail(addr: string) {
    emailFilter = addr;
    emailDomainFilter = '';
    siteDomainFilter = '';
    keywordFilter = '';
    olderThanYears = 0;
    noUrlOnly = false;
    runPreview();
  }

  function pickEmailDomain(dom: string) {
    emailFilter = '';
    emailDomainFilter = dom;
    siteDomainFilter = '';
    keywordFilter = '';
    olderThanYears = 0;
    noUrlOnly = false;
    runPreview();
  }

  function clearFilters() {
    emailFilter = '';
    emailDomainFilter = '';
    siteDomainFilter = '';
    keywordFilter = '';
    olderThanYears = 0;
    noUrlOnly = false;
    matches = [];
    selectedIds = new Set();
  }

  function toggleItem(id: string) {
    const next = new Set(selectedIds);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selectedIds = next;
  }

  function toggleAll() {
    if (selectedIds.size === matches.length) {
      selectedIds = new Set();
    } else {
      selectedIds = new Set(matches.map((m) => m.id));
    }
  }

  async function executeBulkSweep() {
    confirmOpen = false;
    const ids = Array.from(selectedIds);
    if (ids.length === 0) return;
    deleting = true;
    try {
      const reasonParts = [];
      if (emailFilter.trim()) reasonParts.push(`email: ${emailFilter.trim()}`);
      if (emailDomainFilter.trim()) reasonParts.push(`@${emailDomainFilter.trim()}`);
      if (siteDomainFilter.trim()) reasonParts.push(`site: ${siteDomainFilter.trim()}`);
      if (keywordFilter.trim()) reasonParts.push(`"${keywordFilter.trim()}"`);
      if (olderThanYears > 0) reasonParts.push(`>${olderThanYears}y old`);
      const reason = `Bulk sweep (${reasonParts.join(', ') || 'custom filter'})`;

      const res = await api.bulkDelete(ids, reason);
      onNotify(
        res.permanent
          ? `Permanently deleted ${res.deletedCount} accounts`
          : `Moved ${res.deletedCount} accounts to Trash`
      );
      await Promise.all([loadFacets(), runPreview()]);
      onMutated();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Bulk delete failed');
    } finally {
      deleting = false;
    }
  }
</script>

<div class="bulk-wrap">
  <header class="bulk-head">
    <h1>Old Email & Bulk Cleaner</h1>
    <p>
      Tap any retired email address or old work domain below — or type your own filter — to preview and sweep every matching login at once.
    </p>
  </header>

  <!-- Auto-discovered Email Chips -->
  <section class="panel">
    <div class="panel-title">
      <Mail size={17} />
      <h2>Emails Found in Your Vault</h2>
    </div>

    {#if facetsLoading}
      <p class="muted">Analyzing usernames...</p>
    {:else if emails.length === 0}
      <p class="muted">No email-formatted usernames found in your vault.</p>
    {:else}
      <div class="chip-grid">
        {#each emails.slice(0, 18) as em (em.email)}
          <button
            type="button"
            class="email-chip"
            class:active={emailFilter.toLowerCase() === em.email}
            onclick={() => pickEmail(em.email)}
          >
            <span class="mono chip-addr">{em.email}</span>
            <span class="chip-count tabular">{em.count}</span>
          </button>
        {/each}
      </div>

      {#if emailDomains.length > 0}
        <div class="domain-row">
          <span class="domain-label">By email domain:</span>
          {#each emailDomains.slice(0, 10) as dom (dom.domain)}
            <button
              type="button"
              class="domain-chip"
              class:active={emailDomainFilter.toLowerCase() === dom.domain}
              onclick={() => pickEmailDomain(dom.domain)}
            >
              @{dom.domain} <span class="tabular">({dom.count})</span>
            </button>
          {/each}
        </div>
      {/if}
    {/if}
  </section>

  <!-- Custom Filter Form -->
  <section class="panel">
    <div class="panel-header-row">
      <div class="panel-title">
        <Filter size={17} />
        <h2>Custom Filter</h2>
      </div>
      {#if hasAnyFilter}
        <button type="button" class="btn btn-ghost btn-sm" onclick={clearFilters}>
          <X size={14} />
          Clear Filters
        </button>
      {/if}
    </div>

    <div class="filter-grid">
      <div class="field">
        <label for="f-email">Email / Username Contains</label>
        <input
          id="f-email"
          type="text"
          class="input mono"
          bind:value={emailFilter}
          oninput={schedulePreview}
          placeholder="oldjob@company.com"
        />
      </div>

      <div class="field">
        <label for="f-edomain">Email Domain</label>
        <input
          id="f-edomain"
          type="text"
          class="input mono"
          bind:value={emailDomainFilter}
          oninput={schedulePreview}
          placeholder="oldcompany.com"
        />
      </div>

      <div class="field">
        <label for="f-sdomain">Website Domain</label>
        <input
          id="f-sdomain"
          type="text"
          class="input mono"
          bind:value={siteDomainFilter}
          oninput={schedulePreview}
          placeholder="myspace.com"
        />
      </div>

      <div class="field">
        <label for="f-keyword">Keyword (Name, Folder, Notes)</label>
        <input
          id="f-keyword"
          type="text"
          class="input"
          bind:value={keywordFilter}
          oninput={schedulePreview}
          placeholder="Work (Old), staging, vpn..."
        />
      </div>

      <div class="field">
        <label for="f-age">Untouched Older Than</label>
        <select
          id="f-age"
          class="select"
          bind:value={olderThanYears}
          onchange={runPreview}
        >
          <option value={0}>Any age</option>
          <option value={3}>3+ years old</option>
          <option value={5}>5+ years old</option>
          <option value={8}>8+ years old</option>
          <option value={10}>10+ years old</option>
          <option value={15}>15+ years old</option>
        </select>
      </div>

      <div class="field checkbox-field">
        <label class="inline-check">
          <input
            type="checkbox"
            bind:checked={noUrlOnly}
            onchange={runPreview}
          />
          <span>Only items missing a website URL</span>
        </label>
      </div>
    </div>
  </section>

  <!-- Matching Preview Results -->
  {#if hasAnyFilter}
    <section class="panel preview-panel">
      <div class="preview-bar">
        <div class="preview-left">
          <button type="button" class="btn btn-ghost btn-sm" onclick={toggleAll}>
            {#if selectedIds.size === matches.length && matches.length > 0}
              <CheckSquare size={16} />
              Deselect All
            {:else}
              <Square size={16} />
              Select All
            {/if}
          </button>
          <span class="tabular muted">
            <strong>{selectedIds.size}</strong> of {matches.length} matched selected
          </span>
        </div>

        <button
          type="button"
          class="btn btn-danger"
          disabled={deleting || selectedIds.size === 0}
          onclick={() => (confirmOpen = true)}
        >
          <Trash2 size={16} />
          {deleting
            ? 'Sweeping...'
            : `Sweep ${selectedIds.size} Selected`}
        </button>
      </div>

      {#if searching}
        <p class="muted pad">Searching matching accounts...</p>
      {:else if matches.length === 0}
        <div class="empty-preview">
          <Search size={22} />
          <p>No vault items match your current filter.</p>
        </div>
      {:else}
        <ul class="match-list">
          {#each matches as item (item.id)}
            {@const checked = selectedIds.has(item.id)}
            <li>
              <label class="match-row" class:checked>
                <input
                  type="checkbox"
                  checked={checked}
                  onchange={() => toggleItem(item.id)}
                />
                <div class="match-info">
                  <div class="match-top">
                    <strong>{item.name}</strong>
                    {#if item.folderName}
                      <span class="pill pill-neutral">{item.folderName}</span>
                    {/if}
                    {#if item.totp}
                      <span class="pill pill-keep">2FA</span>
                    {/if}
                  </div>
                  <div class="match-sub">
                    <span class="mono">{item.username || '(no username)'}</span>
                    {#if item.primaryDomain}
                      <span class="mono"><Globe size={12} /> {item.primaryDomain}</span>
                    {/if}
                    <span class="tabular"><Clock size={12} /> {formatYearOrDate(item.revisionDate)}</span>
                  </div>
                </div>
              </label>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
</div>

<ConfirmDialog
  open={confirmOpen}
  title={`Sweep ${selectedIds.size} matching ${selectedIds.size === 1 ? 'account' : 'accounts'}?`}
  message={permanentDelete
    ? `This will PERMANENTLY erase ${selectedIds.size} selected logins from your vault. This cannot be undone.`
    : `This will move ${selectedIds.size} selected logins to your Bitwarden Trash. You can restore any of them from the History tab or Bitwarden Trash.`}
  confirmLabel={permanentDelete ? 'Permanently Delete All' : 'Move All to Trash'}
  onConfirm={executeBulkSweep}
  onCancel={() => (confirmOpen = false)}
/>

<style>
  .bulk-wrap {
    max-width: 920px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 1.25rem;
  }

  .bulk-head {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .bulk-head h1 {
    font-size: 1.65rem;
    font-weight: 800;
  }

  .bulk-head p {
    color: var(--ink-muted);
    max-width: 62ch;
  }

  .panel {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 1.25rem;
    box-shadow: var(--shadow-sm);
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .panel-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .panel-title {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    color: var(--brand);
  }

  .panel-title h2 {
    font-size: 1rem;
    font-weight: 700;
    color: var(--ink);
  }

  .muted {
    color: var(--ink-muted);
    font-size: 0.9rem;
  }

  .chip-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .email-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.48rem 0.78rem;
    border-radius: var(--radius-pill);
    border: 1.5px solid var(--border);
    background: var(--bg-subtle);
    color: var(--ink);
    font-size: 0.82rem;
    transition: border-color 0.14s ease, background-color 0.14s ease;
  }

  .email-chip:hover {
    border-color: var(--brand);
  }

  .email-chip.active {
    border-color: var(--brand);
    background: var(--brand-soft);
    color: var(--brand-ink);
  }

  .chip-count {
    padding: 0.08rem 0.45rem;
    border-radius: var(--radius-pill);
    background: var(--surface);
    font-size: 0.75rem;
    font-weight: 700;
    color: var(--ink-muted);
  }

  .domain-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.45rem;
    padding-top: 0.5rem;
    border-top: 1px solid var(--border);
  }

  .domain-label {
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--ink-muted);
    margin-right: 0.2rem;
  }

  .domain-chip {
    padding: 0.28rem 0.65rem;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    background: transparent;
    color: var(--ink-muted);
    font-size: 0.78rem;
    font-weight: 600;
  }

  .domain-chip:hover,
  .domain-chip.active {
    border-color: var(--brand);
    background: var(--brand-soft);
    color: var(--brand-ink);
  }

  .filter-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 0.85rem;
  }

  .checkbox-field {
    justify-content: flex-end;
    padding-bottom: 0.45rem;
  }

  .inline-check {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.88rem;
    color: var(--ink);
    cursor: pointer;
  }

  .inline-check input {
    width: 18px;
    height: 18px;
  }

  .preview-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    padding-bottom: 0.75rem;
    border-bottom: 1px solid var(--border);
  }

  .preview-left {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex-wrap: wrap;
  }

  .empty-preview {
    padding: 2rem;
    text-align: center;
    color: var(--ink-muted);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.5rem;
  }

  .pad {
    padding: 1rem 0;
  }

  .match-list {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    max-height: 460px;
    overflow-y: auto;
  }

  .match-row {
    display: flex;
    align-items: flex-start;
    gap: 0.75rem;
    padding: 0.72rem 0.85rem;
    border-radius: var(--radius-sm);
    border: 1.5px solid var(--border);
    background: var(--bg-subtle);
    cursor: pointer;
  }

  .match-row.checked {
    border-color: var(--danger);
    background: var(--danger-soft);
  }

  .match-row input[type='checkbox'] {
    width: 18px;
    height: 18px;
    margin-top: 2px;
    flex-shrink: 0;
  }

  .match-info {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  .match-top {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }

  .match-sub {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    flex-wrap: wrap;
    font-size: 0.8rem;
    color: var(--ink-muted);
  }

  .match-sub span {
    display: inline-flex;
    align-items: center;
    gap: 0.28rem;
  }
</style>
