<script lang="ts">
  import { KeyRound, Lock, Server, ShieldCheck, Sparkles, AlertCircle, Eye, EyeOff } from 'lucide-svelte';
  import { api } from '../lib/api';

  interface Props {
    bwCliAvailable: boolean;
    onConnected: () => void;
  }

  let { bwCliAvailable, onConnected }: Props = $props();

  let serverUrl = $state('https://vault.bitwarden.com');
  let authMethod = $state<'password' | 'apikey'>('password');
  let email = $state('');
  let masterPassword = $state('');
  let clientId = $state('');
  let clientSecret = $state('');
  let show2fa = $state(false);
  let twoFactorMethod = $state('0');
  let twoFactorCode = $state('');
  let showPassword = $state(false);

  let loading = $state(false);
  let demoLoading = $state(false);
  let error = $state<string | null>(null);

  async function handleConnect(e: SubmitEvent) {
    e.preventDefault();
    error = null;
    loading = true;
    try {
      await api.connectVault({
        serverUrl: serverUrl.trim(),
        authMethod,
        email: email.trim() || undefined,
        masterPassword,
        clientId: authMethod === 'apikey' ? clientId.trim() : undefined,
        clientSecret: authMethod === 'apikey' ? clientSecret.trim() : undefined,
        twoFactorMethod: show2fa && twoFactorCode.trim() ? twoFactorMethod : undefined,
        twoFactorCode: show2fa && twoFactorCode.trim() ? twoFactorCode.trim() : undefined,
      });
      masterPassword = '';
      clientSecret = '';
      onConnected();
    } catch (err) {
      error = err instanceof Error ? err.message : 'Failed to connect to vault';
    } finally {
      loading = false;
    }
  }

  async function handleDemo() {
    error = null;
    demoLoading = true;
    try {
      await api.connectDemo();
      onConnected();
    } catch (err) {
      error = err instanceof Error ? err.message : 'Failed to start demo vault';
    } finally {
      demoLoading = false;
    }
  }
</script>

<main class="connect-page">
  <div class="connect-grid">
    <section class="hero-col">
      <div class="art-frame hero-art">
        <img
          src="/images/maid-hero.jpg"
          alt="Bitwarden Maid mascot holding a feather duster and sweeping dusty old padlocks"
        />
      </div>
      <div class="hero-copy">
        <h1>Bitwarden Maid</h1>
        <p class="lead">
          Sweep away 20 years of forgotten logins, LastPass duplicates, and retired work emails — one satisfying card at a time.
        </p>
        <ul class="feature-list">
          <li>
            <ShieldCheck size={18} />
            <span>Self-hosted & local — talks directly to your Vaultwarden or Bitwarden server.</span>
          </li>
          <li>
            <Sparkles size={18} />
            <span>Safe by default — moves deleted logins to Trash so you can always Undo.</span>
          </li>
          <li>
            <Lock size={18} />
            <span>Remembers your progress across phone and desktop visits.</span>
          </li>
        </ul>

        <div class="demo-callout">
          <div class="demo-text">
            <strong>Want to take it for a spin first?</strong>
            <span>Explore a realistic 20-year LastPass import with duplicates, old work emails, and dead 2000s sites.</span>
          </div>
          <button
            type="button"
            class="btn btn-secondary"
            disabled={demoLoading || loading}
            onclick={handleDemo}
          >
            <Sparkles size={16} />
            {demoLoading ? 'Loading Demo...' : 'Try Demo Vault'}
          </button>
        </div>
      </div>
    </section>

    <section class="form-col">
      <form class="connect-card" onsubmit={handleConnect}>
        <div class="card-head">
          <h2>Connect Your Vault</h2>
          <p>Point Bitwarden Maid at your Vaultwarden instance or Bitwarden cloud.</p>
        </div>

        {#if !bwCliAvailable}
          <div class="alert warn">
            <AlertCircle size={18} />
            <div>
              <strong>Bitwarden CLI (`bw`) not detected on server.</strong>
              <span>Install <code>bw</code> on the host or use the Docker image, or try Demo Vault on the left.</span>
            </div>
          </div>
        {/if}

        {#if error}
          <div class="alert danger" role="alert">
            <AlertCircle size={18} />
            <span>{error}</span>
          </div>
        {/if}

        <div class="field">
          <label for="server-url">Vaultwarden / Bitwarden Server URL</label>
          <div class="input-icon">
            <Server size={16} />
            <input
              id="server-url"
              type="url"
              class="input"
              bind:value={serverUrl}
              placeholder="https://vault.yourdomain.com"
              required
            />
          </div>
          <div class="preset-row">
            <button type="button" class="preset-chip" onclick={() => (serverUrl = 'https://vault.bitwarden.com')}>
              Bitwarden US
            </button>
            <button type="button" class="preset-chip" onclick={() => (serverUrl = 'https://vault.bitwarden.eu')}>
              Bitwarden EU
            </button>
            <button type="button" class="preset-chip" onclick={() => (serverUrl = 'https://vault.')}>
              Self-hosted Vaultwarden
            </button>
          </div>
        </div>

        <div class="auth-tabs" role="tablist" aria-label="Authentication method">
          <button
            type="button"
            role="tab"
            aria-selected={authMethod === 'password'}
            class:active={authMethod === 'password'}
            onclick={() => (authMethod = 'password')}
          >
            Email & Password
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={authMethod === 'apikey'}
            class:active={authMethod === 'apikey'}
            onclick={() => (authMethod = 'apikey')}
          >
            API Key (Recommended for 2FA)
          </button>
        </div>

        {#if authMethod === 'password'}
          <div class="field">
            <label for="bw-email">Email Address</label>
            <input
              id="bw-email"
              type="email"
              class="input"
              bind:value={email}
              placeholder="you@example.com"
              autocomplete="username"
              required
            />
          </div>
        {:else}
          <div class="field">
            <label for="bw-client-id">Personal API Client ID</label>
            <input
              id="bw-client-id"
              type="text"
              class="input mono"
              bind:value={clientId}
              placeholder="user.xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
              required
            />
          </div>
          <div class="field">
            <label for="bw-client-secret">Personal API Client Secret</label>
            <input
              id="bw-client-secret"
              type="password"
              class="input mono"
              bind:value={clientSecret}
              placeholder="••••••••••••••••••••••••"
              required
            />
          </div>
        {/if}

        <div class="field">
          <label for="bw-master">Master Password</label>
          <div class="password-wrap">
            <input
              id="bw-master"
              type={showPassword ? 'text' : 'password'}
              class="input"
              bind:value={masterPassword}
              placeholder="Your Bitwarden master password"
              autocomplete="current-password"
              required
            />
            <button
              type="button"
              class="pw-toggle"
              aria-label={showPassword ? 'Hide master password' : 'Show master password'}
              onclick={() => (showPassword = !showPassword)}
            >
              {#if showPassword}
                <EyeOff size={18} />
              {:else}
                <Eye size={18} />
              {/if}
            </button>
          </div>
        </div>

        {#if authMethod === 'password'}
          <div class="twofa-box">
            <button
              type="button"
              class="twofa-toggle"
              onclick={() => (show2fa = !show2fa)}
            >
              <KeyRound size={15} />
              {show2fa ? 'Hide 2FA Code' : 'Have 2FA enabled? Add 2FA code'}
            </button>

            {#if show2fa}
              <div class="twofa-fields">
                <div class="field">
                  <label for="bw-2fa-method">2FA Method</label>
                  <select id="bw-2fa-method" class="select" bind:value={twoFactorMethod}>
                    <option value="0">Authenticator App (TOTP)</option>
                    <option value="1">Email</option>
                    <option value="3">YubiKey OTP</option>
                  </select>
                </div>
                <div class="field">
                  <label for="bw-2fa-code">6-Digit Code</label>
                  <input
                    id="bw-2fa-code"
                    type="text"
                    class="input mono"
                    inputmode="numeric"
                    bind:value={twoFactorCode}
                    placeholder="123456"
                  />
                </div>
              </div>
            {/if}
          </div>
        {/if}

        <button
          type="submit"
          class="btn btn-primary submit-btn"
          disabled={loading || demoLoading || !bwCliAvailable}
        >
          <Lock size={17} />
          {loading ? 'Unlocking & Syncing Vault...' : 'Unlock & Start Cleaning'}
        </button>

        <p class="privacy-note">
          Your master password is only used locally to unlock the official Bitwarden CLI session on this server and is never stored on disk.
        </p>
      </form>
    </section>
  </div>
</main>

<style>
  .connect-page {
    min-height: 100dvh;
    display: grid;
    place-items: center;
    padding: clamp(1.25rem, 4vw, 3rem) 1.25rem;
  }

  .connect-grid {
    width: 100%;
    max-width: 1040px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.05fr);
    gap: clamp(1.75rem, 4vw, 3.5rem);
    align-items: center;
  }

  .hero-col {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
  }

  .hero-art {
    width: min(290px, 72vw);
    aspect-ratio: 1 / 1;
  }

  .hero-copy {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .hero-copy h1 {
    font-size: clamp(2rem, 4.2vw, 2.9rem);
    font-weight: 800;
    letter-spacing: -0.035em;
  }

  .lead {
    font-size: 1.05rem;
    color: var(--ink-muted);
    max-width: 44ch;
    line-height: 1.6;
  }

  .feature-list {
    list-style: none;
    padding: 0;
    margin: 0.25rem 0 0;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }

  .feature-list li {
    display: flex;
    align-items: flex-start;
    gap: 0.65rem;
    color: var(--ink-muted);
    font-size: 0.92rem;
  }

  .feature-list li :global(svg) {
    color: var(--brand);
    flex-shrink: 0;
    margin-top: 2px;
  }

  .demo-callout {
    margin-top: 0.5rem;
    padding: 1rem 1.15rem;
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .demo-text {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    flex: 1;
    min-width: 190px;
  }

  .demo-text strong {
    font-size: 0.92rem;
  }

  .demo-text span {
    font-size: 0.83rem;
    color: var(--ink-muted);
  }

  .connect-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: clamp(1.35rem, 3vw, 2rem);
    box-shadow: var(--shadow-md);
    display: flex;
    flex-direction: column;
    gap: 1.1rem;
  }

  .card-head h2 {
    font-size: 1.35rem;
    font-weight: 800;
  }

  .card-head p {
    margin-top: 0.3rem;
    color: var(--ink-muted);
    font-size: 0.9rem;
  }

  .alert {
    display: flex;
    align-items: flex-start;
    gap: 0.65rem;
    padding: 0.8rem 0.95rem;
    border-radius: var(--radius-sm);
    font-size: 0.86rem;
    line-height: 1.45;
  }

  .alert :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
  }

  .alert.danger {
    background: var(--danger-soft);
    color: var(--danger-ink);
  }

  .alert.warn {
    background: var(--warn-soft);
    color: var(--warn-ink);
  }

  .alert div {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }

  .input-icon {
    position: relative;
    display: flex;
    align-items: center;
  }

  .input-icon :global(svg) {
    position: absolute;
    left: 0.85rem;
    color: var(--ink-faint);
    pointer-events: none;
  }

  .input-icon .input {
    padding-left: 2.4rem;
  }

  .preset-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-top: 0.25rem;
  }

  .preset-chip {
    padding: 0.24rem 0.6rem;
    font-size: 0.76rem;
    font-weight: 600;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    background: var(--bg-subtle);
    color: var(--ink-muted);
  }
  .preset-chip:hover {
    border-color: var(--brand);
    color: var(--brand);
  }

  .auth-tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.3rem;
    padding: 0.28rem;
    border-radius: 12px;
    background: var(--bg-subtle);
    border: 1px solid var(--border);
  }

  .auth-tabs button {
    border: none;
    border-radius: 9px;
    padding: 0.5rem 0.6rem;
    background: transparent;
    color: var(--ink-muted);
    font-size: 0.83rem;
    font-weight: 600;
  }

  .auth-tabs button.active {
    background: var(--surface);
    color: var(--ink);
    box-shadow: var(--shadow-sm);
  }

  .password-wrap {
    position: relative;
    display: flex;
    align-items: center;
  }

  .password-wrap .input {
    padding-right: 2.8rem;
  }

  .pw-toggle {
    position: absolute;
    right: 0.4rem;
    width: 36px;
    height: 36px;
    border-radius: 8px;
    border: none;
    background: transparent;
    color: var(--ink-muted);
    display: grid;
    place-items: center;
  }
  .pw-toggle:hover {
    color: var(--ink);
  }

  .twofa-box {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .twofa-toggle {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    border: none;
    background: transparent;
    color: var(--brand);
    font-size: 0.84rem;
    font-weight: 600;
    padding: 0.15rem 0;
  }

  .twofa-fields {
    display: grid;
    grid-template-columns: 1.2fr 1fr;
    gap: 0.75rem;
  }

  .submit-btn {
    width: 100%;
    min-height: 48px;
    font-size: 0.96rem;
  }

  .privacy-note {
    font-size: 0.78rem;
    color: var(--ink-faint);
    text-align: center;
    line-height: 1.45;
  }

  @media (max-width: 860px) {
    .connect-grid {
      grid-template-columns: 1fr;
    }

    .hero-col {
      align-items: center;
      text-align: center;
    }

    .hero-art {
      width: 180px;
    }

    .lead {
      margin-inline: auto;
    }

    .feature-list {
      text-align: left;
    }

    .demo-callout {
      text-align: left;
      width: 100%;
    }
  }
</style>
