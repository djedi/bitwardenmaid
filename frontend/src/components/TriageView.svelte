<script lang="ts">
  import {
    Trash2,
    Check,
    SkipForward,
    Undo2,
    Eye,
    EyeOff,
    Copy,
    ExternalLink,
    ShieldCheck,
    Folder,
    Calendar,
    Star,
    Search,
    Sparkles,
    RotateCcw,
  } from 'lucide-svelte';
  import { api, ageYears, formatYearOrDate } from '../lib/api';
  import type { VaultItem } from '../lib/types';

  interface Props {
    permanentDelete: boolean;
    onMutated: () => void;
    onNotify: (msg: string) => void;
  }

  let { permanentDelete, onMutated, onNotify }: Props = $props();

  let items = $state<VaultItem[]>([]);
  let totalRemaining = $state(0);
  let totalVault = $state(0);
  let keptCount = $state(0);
  let deletedCount = $state(0);
  let skippedCount = $state(0);

  let sort = $state('oldest');
  let search = $state('');
  let loading = $state(true);
  let acting = $state(false);
  let showPassword = $state(false);
  let copiedField = $state<string | null>(null);

  // Undo stack (for current session)
  let lastAction = $state<{ item: VaultItem; decision: 'keep' | 'delete' | 'skip'; permanent: boolean } | null>(null);

  // Swipe / drag physics
  let dragX = $state(0);
  let dragY = $state(0);
  let isDragging = $state(false);
  let startX = 0;
  let startY = 0;
  let exitDirection = $state<'left' | 'right' | 'up' | null>(null);

  const currentItem = $derived(items[0] ?? null);
  const nextItem = $derived(items[1] ?? null);
  const currentAgeYears = $derived(
    currentItem ? ageYears(currentItem.revisionDate || currentItem.creationDate) : null
  );

  const progressPct = $derived.by(() => {
    const total = totalVault + deletedCount;
    if (total === 0) return 100;
    return Math.min(100, Math.round(((keptCount + deletedCount) / total) * 100));
  });

  const dragIntent = $derived.by((): 'delete' | 'keep' | 'skip' | null => {
    if (exitDirection === 'left' || dragX < -65) return 'delete';
    if (exitDirection === 'right' || dragX > 65) return 'keep';
    if (exitDirection === 'up' || dragY < -75) return 'skip';
    return null;
  });

  async function loadQueue() {
    loading = true;
    try {
      const res = await api.getTriageQueue({
        sort,
        search: search.trim() || undefined,
        limit: 40,
      });
      items = res.items;
      totalRemaining = res.totalRemaining;
      totalVault = res.totalVault;
      keptCount = res.keptCount;
      deletedCount = res.deletedCount;
      skippedCount = res.skippedCount;
      showPassword = false;
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Failed to load queue');
    } finally {
      loading = false;
    }
  }

  let faviconLoaded = $state(false);
  let faviconFailed = $state(false);

  $effect(() => {
    // Reset favicon state whenever the active card changes
    currentItem?.id;
    faviconLoaded = false;
    faviconFailed = false;
  });

  // Preload favicons for the next few cards so they appear instantly on swipe
  const preloadedDomains = new Set<string>();
  $effect(() => {
    for (const item of items.slice(1, 5)) {
      const dom = item.primaryDomain;
      if (dom && !preloadedDomains.has(dom)) {
        preloadedDomains.add(dom);
        const img = new Image();
        img.src = `https://icons.duckduckgo.com/ip3/${dom}.ico`;
      }
    }
  });

  $effect(() => {
    // Re-fetch when sort changes
    sort;
    loadQueue();
  });

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function onSearchInput() {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      loadQueue();
    }, 240);
  }

  async function decide(decision: 'keep' | 'skip' | 'delete') {
    if (!currentItem || acting) return;
    const item = currentItem;
    acting = true;
    exitDirection = decision === 'delete' ? 'left' : decision === 'keep' ? 'right' : 'up';

    // Wait briefly for the card exit animation
    await new Promise((r) => setTimeout(r, 190));

    try {
      const res = await api.triageAction(item.id, decision);
      items = items.slice(1);
      totalRemaining = Math.max(0, totalRemaining - 1);
      if (decision === 'keep') keptCount += 1;
      if (decision === 'delete') deletedCount += 1;
      if (decision === 'skip') skippedCount += 1;
      lastAction = { item, decision, permanent: res.permanent };
      showPassword = false;
      onMutated();

      if (items.length < 5 && totalRemaining > items.length) {
        loadQueue();
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Action failed');
    } finally {
      exitDirection = null;
      dragX = 0;
      dragY = 0;
      acting = false;
    }
  }

  async function handleUndo() {
    if (!lastAction || acting) return;
    const prev = lastAction;
    acting = true;
    try {
      if (prev.decision === 'delete') {
        if (prev.permanent) {
          onNotify('Cannot undo a permanent delete.');
          return;
        }
        await api.restoreItem(prev.item.id);
        deletedCount = Math.max(0, deletedCount - 1);
      } else {
        await api.unkeepItem(prev.item.id);
        if (prev.decision === 'keep') keptCount = Math.max(0, keptCount - 1);
        if (prev.decision === 'skip') skippedCount = Math.max(0, skippedCount - 1);
      }
      items = [prev.item, ...items];
      totalRemaining += 1;
      lastAction = null;
      onNotify(`Undid ${prev.decision} for ${prev.item.name}`);
      onMutated();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Undo failed');
    } finally {
      acting = false;
    }
  }

  async function handleRequeueSkipped() {
    try {
      await api.resetTriage('skipped');
      onNotify('Skipped items returned to your queue');
      await loadQueue();
      onMutated();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Failed to reset skipped items');
    }
  }

  function handlePointerDown(e: PointerEvent) {
    if (acting) return;
    const target = e.target as HTMLElement;
    if (target.closest('button, a, input')) return;
    isDragging = true;
    startX = e.clientX;
    startY = e.clientY;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function handlePointerMove(e: PointerEvent) {
    if (!isDragging) return;
    dragX = e.clientX - startX;
    dragY = Math.min(20, e.clientY - startY);
  }

  function handlePointerUp() {
    if (!isDragging) return;
    isDragging = false;
    if (dragX < -95) {
      decide('delete');
    } else if (dragX > 95) {
      decide('keep');
    } else if (dragY < -95) {
      decide('skip');
    } else {
      dragX = 0;
      dragY = 0;
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    const tag = (e.target as HTMLElement)?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
    if (document.querySelector('dialog[open]')) return;

    if (e.key === 'ArrowLeft' || e.key.toLowerCase() === 'd') {
      e.preventDefault();
      decide('delete');
    } else if (e.key === 'ArrowRight' || e.key.toLowerCase() === 'k') {
      e.preventDefault();
      decide('keep');
    } else if (e.key === 'ArrowDown' || e.key.toLowerCase() === 's') {
      e.preventDefault();
      decide('skip');
    } else if (e.key.toLowerCase() === 'z' && lastAction) {
      e.preventDefault();
      handleUndo();
    }
  }

  async function copyText(label: string, text: string | null) {
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      copiedField = label;
      setTimeout(() => {
        if (copiedField === label) copiedField = null;
      }, 1500);
    } catch {
      onNotify('Clipboard access blocked by browser');
    }
  }

  function openableUrl(uri: string): string {
    return uri.includes('://') ? uri : `https://${uri}`;
  }

  function initials(name: string): string {
    return (name || '?').trim().slice(0, 2).toUpperCase();
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="triage-wrap">
  <!-- Progress & Controls Strip -->
  <div class="top-strip">
    <div class="progress-block">
      <div class="progress-labels">
        <span class="tabular"><strong>{totalRemaining}</strong> left to review</span>
        <span class="muted tabular">
          {keptCount} kept · {deletedCount} swept · {progressPct}% done
        </span>
      </div>
      <div class="progress-track" aria-hidden="true">
        <div class="progress-fill" style="width: {progressPct}%"></div>
      </div>
    </div>

    <div class="filter-controls">
      <div class="search-box">
        <Search size={15} />
        <input
          type="search"
          class="input search-input"
          bind:value={search}
          oninput={onSearchInput}
          placeholder="Filter site or email..."
          aria-label="Filter triage queue"
        />
      </div>
      <select class="select sort-select" bind:value={sort} aria-label="Sort queue">
        <option value="oldest">Oldest first</option>
        <option value="newest">Newest first</option>
        <option value="name">Name A–Z</option>
        <option value="domain">Domain A–Z</option>
      </select>
    </div>
  </div>

  <!-- Card Deck Area -->
  <div class="deck-stage">
    {#if loading && !currentItem}
      <div class="empty-card">
        <p class="muted">Dusting off your vault...</p>
      </div>
    {:else if !currentItem}
      <div class="empty-card victory">
        <div class="art-frame victory-art">
          <img
            src="/images/vault-sparkling.jpg"
            alt="Bitwarden Maid mascot celebrating beside a sparkling clean vault"
          />
        </div>
        <h2>{search ? 'No matches in queue' : 'Your Vault is Sparkling Clean!'}</h2>
        <p class="muted">
          {#if search}
            Try clearing your filter to see the rest of your remaining logins.
          {:else if skippedCount > 0}
            You've reviewed everything in this pass! You still have {skippedCount} skipped {skippedCount === 1 ? 'item' : 'items'} waiting for a second look.
          {:else}
            Every login in your queue has been sorted. Enjoy that crisp, decluttered vault!
          {/if}
        </p>
        <div class="victory-actions">
          {#if search}
            <button type="button" class="btn btn-secondary" onclick={() => { search = ''; loadQueue(); }}>
              Clear Filter
            </button>
          {/if}
          {#if skippedCount > 0}
            <button type="button" class="btn btn-primary" onclick={handleRequeueSkipped}>
              <RotateCcw size={16} />
              Review {skippedCount} Skipped
            </button>
          {/if}
        </div>
      </div>
    {:else}
      <div class="card-stack">
        <!-- Next card peeking underneath -->
        {#if nextItem}
          <div class="vault-card peek-card" aria-hidden="true">
            <div class="card-top">
              <div class="site-avatar">{initials(nextItem.name)}</div>
              <div class="site-meta">
                <h3>{nextItem.name}</h3>
                <span class="mono muted">{nextItem.primaryDomain || 'No website URL'}</span>
              </div>
            </div>
          </div>
        {/if}

        <!-- Active interactive card -->
        <article
          class="vault-card active-card"
          class:dragging={isDragging}
          class:exit-left={exitDirection === 'left'}
          class:exit-right={exitDirection === 'right'}
          class:exit-up={exitDirection === 'up'}
          style="transform: translate3d({dragX}px, {dragY}px, 0) rotate({dragX * 0.04}deg);"
          onpointerdown={handlePointerDown}
          onpointermove={handlePointerMove}
          onpointerup={handlePointerUp}
          onpointercancel={handlePointerUp}
        >
          <!-- Swipe Stamp Overlay -->
          {#if dragIntent === 'delete'}
            <div class="stamp stamp-delete">SWEEP</div>
          {:else if dragIntent === 'keep'}
            <div class="stamp stamp-keep">KEEP</div>
          {:else if dragIntent === 'skip'}
            <div class="stamp stamp-skip">LATER</div>
          {/if}

          <div class="card-top">
            <div class="site-avatar">
              <span>{initials(currentItem.name)}</span>
              {#key currentItem.id}
                {#if currentItem.primaryDomain && !faviconFailed}
                  <img
                    src="https://icons.duckduckgo.com/ip3/{currentItem.primaryDomain}.ico"
                    alt=""
                    class:loaded={faviconLoaded}
                    onload={() => (faviconLoaded = true)}
                    onerror={() => (faviconFailed = true)}
                  />
                {/if}
              {/key}
            </div>
            <div class="site-meta">
              <div class="title-row">
                <h2>{currentItem.name}</h2>
                {#if currentItem.favorite}
                  <Star size={16} class="star-icon" />
                {/if}
              </div>
              {#if currentItem.uris.length > 0}
                <a
                  href={openableUrl(currentItem.uris[0])}
                  target="_blank"
                  rel="noopener noreferrer"
                  class="site-link mono"
                >
                  <span>{currentItem.primaryDomain || currentItem.uris[0]}</span>
                  <ExternalLink size={13} />
                </a>
              {:else}
                <span class="no-url">No website URL saved</span>
              {/if}
            </div>
          </div>

          <!-- Context Badges -->
          <div class="badge-row">
            {#if currentAgeYears !== null && currentAgeYears >= 5}
              <span class="pill pill-warn tabular">
                <Calendar size={13} />
                {currentAgeYears} yrs untouched
              </span>
            {:else if currentItem.revisionDate}
              <span class="pill pill-neutral tabular">
                <Calendar size={13} />
                Updated {formatYearOrDate(currentItem.revisionDate)}
              </span>
            {/if}

            {#if currentItem.totp}
              <span class="pill pill-keep">
                <ShieldCheck size={13} />
                Has 2FA / TOTP
              </span>
            {/if}

            {#if currentItem.folderName}
              <span class="pill pill-brand">
                <Folder size={13} />
                {currentItem.folderName}
              </span>
            {/if}
          </div>

          <!-- Credentials Block -->
          <div class="cred-list">
            <div class="cred-row">
              <div class="cred-info">
                <span class="cred-label">Username / Email</span>
                <span class="cred-value mono">
                  {currentItem.username || '—'}
                </span>
              </div>
              {#if currentItem.username}
                <button
                  type="button"
                  class="mini-btn"
                  onclick={() => copyText('user', currentItem.username)}
                  aria-label="Copy username"
                >
                  {#if copiedField === 'user'}
                    <Check size={15} />
                  {:else}
                    <Copy size={15} />
                  {/if}
                </button>
              {/if}
            </div>

            <div class="cred-row">
              <div class="cred-info">
                <span class="cred-label">Password</span>
                <span class="cred-value mono">
                  {#if !currentItem.password}
                    —
                  {:else if showPassword}
                    {currentItem.password}
                  {:else}
                    {'•'.repeat(Math.min(18, Math.max(8, currentItem.password.length)))}
                  {/if}
                </span>
              </div>
              {#if currentItem.password}
                <div class="cred-actions">
                  <button
                    type="button"
                    class="mini-btn"
                    onclick={() => (showPassword = !showPassword)}
                    aria-label={showPassword ? 'Hide password' : 'Reveal password'}
                  >
                    {#if showPassword}
                      <EyeOff size={15} />
                    {:else}
                      <Eye size={15} />
                    {/if}
                  </button>
                  <button
                    type="button"
                    class="mini-btn"
                    onclick={() => copyText('pass', currentItem.password)}
                    aria-label="Copy password"
                  >
                    {#if copiedField === 'pass'}
                      <Check size={15} />
                    {:else}
                      <Copy size={15} />
                    {/if}
                  </button>
                </div>
              {/if}
            </div>

            {#if currentItem.notes}
              <div class="notes-box">
                <span class="cred-label">Notes</span>
                <p>{currentItem.notes}</p>
              </div>
            {/if}
          </div>

          <div class="card-foot tabular">
            <span>Created {formatYearOrDate(currentItem.creationDate)}</span>
            <span>Revised {formatYearOrDate(currentItem.revisionDate)}</span>
          </div>
        </article>
      </div>

      <!-- Tactile Action Bar -->
      <div class="action-bar">
        <button
          type="button"
          class="action-circle undo-btn"
          disabled={!lastAction || acting}
          onclick={handleUndo}
          title="Undo last action (Z)"
          aria-label="Undo last action"
        >
          <Undo2 size={20} />
        </button>

        <button
          type="button"
          class="action-pill delete-btn"
          disabled={acting}
          onclick={() => decide('delete')}
          title={permanentDelete ? 'Permanently delete (D or Left Arrow)' : 'Move to Trash (D or Left Arrow)'}
        >
          <Trash2 size={21} />
          <span>{permanentDelete ? 'Delete' : 'Sweep'}</span>
        </button>

        <button
          type="button"
          class="action-circle skip-btn"
          disabled={acting}
          onclick={() => decide('skip')}
          title="Skip for later (S or Down Arrow)"
          aria-label="Skip for later"
        >
          <SkipForward size={20} />
        </button>

        <button
          type="button"
          class="action-pill keep-btn"
          disabled={acting}
          onclick={() => decide('keep')}
          title="Keep this login (K or Right Arrow)"
        >
          <Check size={22} />
          <span>Keep</span>
        </button>
      </div>

      <p class="hint-line">
        <Sparkles size={13} />
        Swipe card left to sweep, right to keep — or use keys <kbd>←</kbd> <kbd>→</kbd> <kbd>↓</kbd> <kbd>Z</kbd>
      </p>
    {/if}
  </div>
</div>

<style>
  .triage-wrap {
    max-width: 640px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 1.25rem;
  }

  .top-strip {
    display: flex;
    flex-direction: column;
    gap: 0.85rem;
  }

  .progress-block {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }

  .progress-labels {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 0.5rem;
    font-size: 0.86rem;
    flex-wrap: wrap;
  }

  .muted {
    color: var(--ink-muted);
  }

  .progress-track {
    height: 8px;
    border-radius: 999px;
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    border-radius: 999px;
    background: var(--brand);
    transition: width 0.35s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .filter-controls {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.6rem;
  }

  .search-box {
    position: relative;
    display: flex;
    align-items: center;
  }

  .search-box :global(svg) {
    position: absolute;
    left: 0.8rem;
    color: var(--ink-faint);
    pointer-events: none;
  }

  .search-input {
    padding-left: 2.25rem;
    min-height: 40px;
  }

  .sort-select {
    min-height: 40px;
    width: auto;
    padding-right: 1.8rem;
  }

  .deck-stage {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1.2rem;
  }

  .card-stack {
    position: relative;
    width: 100%;
    min-height: 390px;
  }

  .vault-card {
    width: 100%;
    background: var(--surface);
    border: 1.5px solid var(--border);
    border-radius: var(--radius-lg);
    padding: clamp(1.2rem, 3.5vw, 1.65rem);
    box-shadow: var(--shadow-md);
    display: flex;
    flex-direction: column;
    gap: 1.1rem;
  }

  .peek-card {
    position: absolute;
    inset: 0;
    transform: translateY(12px) scale(0.96);
    opacity: 0.55;
    pointer-events: none;
    z-index: 1;
  }

  .active-card {
    position: relative;
    z-index: 2;
    touch-action: pan-y;
    user-select: none;
    cursor: grab;
    transition: transform 0.24s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.22s ease;
  }

  .active-card.dragging {
    transition: none;
    cursor: grabbing;
  }

  .active-card.exit-left {
    transform: translate3d(-120%, 24px, 0) rotate(-14deg) !important;
    opacity: 0;
  }

  .active-card.exit-right {
    transform: translate3d(120%, 24px, 0) rotate(14deg) !important;
    opacity: 0;
  }

  .active-card.exit-up {
    transform: translate3d(0, -110%, 0) scale(0.92) !important;
    opacity: 0;
  }

  .stamp {
    position: absolute;
    top: 1.15rem;
    right: 1.15rem;
    padding: 0.3rem 0.75rem;
    border-radius: 8px;
    font-size: 0.85rem;
    font-weight: 800;
    letter-spacing: 0.08em;
    border: 2.5px solid currentColor;
    transform: rotate(8deg);
    pointer-events: none;
    z-index: 5;
  }

  .stamp-delete {
    color: var(--danger);
    background: var(--danger-soft);
  }

  .stamp-keep {
    color: var(--keep);
    background: var(--keep-soft);
    transform: rotate(-8deg);
  }

  .stamp-skip {
    color: var(--warn);
    background: var(--warn-soft);
    transform: rotate(0deg);
  }

  .card-top {
    display: flex;
    align-items: center;
    gap: 0.9rem;
  }

  .site-avatar {
    position: relative;
    width: 52px;
    height: 52px;
    border-radius: 15px;
    background: var(--brand-soft);
    color: var(--brand-ink);
    font-weight: 800;
    font-size: 1.05rem;
    display: grid;
    place-items: center;
    flex-shrink: 0;
    overflow: hidden;
    border: 1px solid var(--border);
  }

  .site-avatar img {
    position: absolute;
    inset: 8px;
    width: calc(100% - 16px);
    height: calc(100% - 16px);
    object-fit: contain;
    background: var(--surface);
    border-radius: 8px;
    opacity: 0;
    transition: opacity 0.14s ease;
  }

  .site-avatar img.loaded {
    opacity: 1;
  }

  .site-meta {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .title-row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }

  .title-row h2 {
    font-size: 1.25rem;
    font-weight: 800;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .title-row :global(.star-icon) {
    color: var(--warn);
    fill: var(--warn);
    flex-shrink: 0;
  }

  .site-link {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.83rem;
    max-width: 100%;
    overflow: hidden;
  }

  .site-link span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .no-url {
    font-size: 0.83rem;
    color: var(--ink-faint);
    font-style: italic;
  }

  .badge-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
  }

  .cred-list {
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }

  .cred-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.72rem 0.9rem;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
  }

  .cred-info {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 0.12rem;
  }

  .cred-label {
    font-size: 0.74rem;
    font-weight: 700;
    color: var(--ink-faint);
  }

  .cred-value {
    font-size: 0.92rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: text;
  }

  .cred-actions {
    display: flex;
    gap: 0.25rem;
    flex-shrink: 0;
  }

  .mini-btn {
    width: 34px;
    height: 34px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--ink-muted);
    display: grid;
    place-items: center;
  }
  .mini-btn:hover {
    color: var(--ink);
    border-color: var(--border-strong);
  }

  .notes-box {
    padding: 0.72rem 0.9rem;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .notes-box p {
    font-size: 0.88rem;
    color: var(--ink-muted);
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 84px;
    overflow-y: auto;
  }

  .card-foot {
    display: flex;
    justify-content: space-between;
    gap: 0.75rem;
    font-size: 0.78rem;
    color: var(--ink-faint);
    padding-top: 0.25rem;
    border-top: 1px solid var(--border);
  }

  /* Action Bar */
  .action-bar {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.8rem;
    width: 100%;
    padding-top: 0.35rem;
  }

  .action-circle {
    width: 50px;
    height: 50px;
    border-radius: 999px;
    border: 1.5px solid var(--border-strong);
    background: var(--surface);
    color: var(--ink-muted);
    display: grid;
    place-items: center;
    box-shadow: var(--shadow-sm);
    transition: transform 0.14s ease, border-color 0.15s ease, color 0.15s ease;
  }

  .action-circle:hover:not(:disabled) {
    transform: translateY(-2px);
    color: var(--ink);
    border-color: var(--brand);
  }

  .action-circle:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .action-pill {
    flex: 1;
    max-width: 175px;
    min-height: 56px;
    border-radius: 999px;
    border: none;
    font-size: 1rem;
    font-weight: 800;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.5rem;
    box-shadow: var(--shadow-md);
    transition: transform 0.14s cubic-bezier(0.22, 1, 0.36, 1), background-color 0.15s ease;
  }

  .action-pill:active:not(:disabled) {
    transform: scale(0.96);
  }

  .delete-btn {
    background: var(--danger);
    color: #ffffff;
  }
  .delete-btn:hover:not(:disabled) {
    background: var(--danger-hover);
  }

  .keep-btn {
    background: var(--keep);
    color: #ffffff;
  }
  .keep-btn:hover:not(:disabled) {
    background: var(--keep-hover);
  }

  .hint-line {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.8rem;
    color: var(--ink-faint);
    text-align: center;
  }

  kbd {
    display: inline-block;
    padding: 0.08rem 0.35rem;
    font-family: var(--font-mono);
    font-size: 0.74rem;
    border-radius: 5px;
    border: 1px solid var(--border-strong);
    background: var(--surface);
    color: var(--ink-muted);
  }

  .empty-card {
    width: 100%;
    padding: 2.5rem 1.5rem;
    border-radius: var(--radius-lg);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1rem;
  }

  .victory-art {
    width: 210px;
    aspect-ratio: 1 / 1;
  }

  .victory-actions {
    display: flex;
    gap: 0.6rem;
    flex-wrap: wrap;
    justify-content: center;
  }

  @media (max-width: 560px) {
    .filter-controls {
      grid-template-columns: 1fr;
    }

    .hint-line {
      display: none;
    }
  }
</style>
