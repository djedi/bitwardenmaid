<div align="center">

<img src="frontend/public/images/maid-hero.jpg" alt="Bitwarden Maid Mascot" width="210" style="border-radius: 20px;" />

# Bitwarden Maid

**Sweep away 20 years of forgotten logins, LastPass duplicates, and retired work emails — one satisfying card at a time.**

[![Docker Image](https://github.com/djedi/bitwardenmaid/actions/workflows/docker.yml/badge.svg)](https://github.com/djedi/bitwardenmaid/actions/workflows/docker.yml)
[![GHCR](https://img.shields.io/badge/ghcr.io-djedi%2Fbitwardenmaid-175DDC?logo=docker&logoColor=white)](https://github.com/djedi/bitwardenmaid/pkgs/container/bitwardenmaid)
[![Built with Rust & Svelte](https://img.shields.io/badge/stack-Rust%20%2B%20Svelte%205-059669)](https://github.com/djedi/bitwardenmaid)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A self-hosted web app for **Bitwarden** and **Vaultwarden** designed for both your **phone** and **desktop browser**.

[Read the full story and walkthrough on dustindavis.me →](https://dustindavis.me/blog/bitwarden-maid-cleaning-up-20-years-of-passwords/)

</div>

---

## One-Command Quick Start (Docker)

Spin up Bitwarden Maid on your machine or homelab server with a single command:

```bash
docker run -d \
  --name bitwardenmaid \
  -p 3030:3030 \
  -v bitwardenmaid_data:/data \
  --restart unless-stopped \
  ghcr.io/djedi/bitwardenmaid:latest
```

Then open **[http://localhost:3030](http://localhost:3030)** (or `http://<your-server-ip>:3030` from your phone).

> **Want to test it first without touching your real vault?** Click **Try Demo Vault** on the login screen to explore 40 realistic 20-year LastPass-import sample logins (dead 2000s sites, old work emails, and duplicate copies).

### Docker Compose

```yaml
services:
  bitwardenmaid:
    image: ghcr.io/djedi/bitwardenmaid:latest
    container_name: bitwardenmaid
    restart: unless-stopped
    ports:
      - "3030:3030"
    volumes:
      - ./data:/data
```

```bash
docker compose up -d
```

---

## Why Bitwarden Maid?

If you migrated to Bitwarden or Vaultwarden from LastPass (or another password manager you've used for 10–20 years), your vault is probably packed with:
- Accounts for websites that shut down in 2012
- 2–3 duplicate copies of Amazon, PayPal, or Netflix left behind by imports
- Dozens of logins tied to old job emails or retired Yahoo/Hotmail addresses

Bitwarden Maid turns that overwhelming 2,000-item backlog into a fast, fun, resumable cleanup session you can chip away at on the couch from your phone or at your desk.

---

## Features

<table>
  <tr>
    <td width="33%" align="center">
      <img src="frontend/public/images/maid-hero.jpg" alt="One-by-one Triage" width="140" />
      <br />
      <strong>One-by-One Card Triage</strong>
      <p align="left">Swipe left to <strong>Sweep</strong>, right to <strong>Keep</strong>, or up to <strong>Skip</strong> — or use keyboard shortcuts (<code>←</code>, <code>→</code>, <code>↓</code>, <code>Z</code> to Undo). Your progress is saved in SQLite so you pick up right where you left off across devices.</p>
    </td>
    <td width="33%" align="center">
      <img src="frontend/public/images/duplicate-sweep.jpg" alt="Duplicate Cleaner" width="140" />
      <br />
      <strong>Smart Duplicate Cleaner</strong>
      <p align="left">Automatically detects exact duplicates and same-account copies (normalizing <code>www.</code>, <code>accounts.</code>, <code>smile.</code> while keeping distinct subdomains separate), picks the richest keeper (2FA, notes, favorites, newest edit), and sweeps the rest in one click.</p>
    </td>
    <td width="33%" align="center">
      <img src="frontend/public/images/vault-sparkling.jpg" alt="Sparkling Clean Vault" width="140" />
      <br />
      <strong>Old Email & Bulk Sweep</strong>
      <p align="left">Auto-discovers every email address and email domain in your vault as clickable chips. Tap an old work email, preview every matching account, uncheck any exceptions, and sweep the rest at once.</p>
    </td>
  </tr>
</table>

### Highlights
- **Safe by Default**: Deleted logins are moved to your Bitwarden/Vaultwarden **Trash** (recoverable for 30 days or directly from the **History** tab). Permanent delete is strictly opt-in via Settings.
- **2FA-Aware**: Highlights accounts that have TOTP/2FA configured so you don't accidentally sweep something important.
- **Mobile-First + Desktop Shortcuts**: Touch-swipe cards with a bottom tab bar on mobile, and instant keyboard navigation (`←` Sweep, `→` Keep, `↓` Skip, `Z` Undo) on desktop.
- **Light & Dark Mode**: Follows your system theme by default with a System / Light / Dark switcher in Settings.
- **Multi-Arch Docker Images**: Published automatically to GHCR for both `linux/amd64` and `linux/arm64` (Apple Silicon, Raspberry Pi, ARM servers).

---

## Connecting to Vaultwarden or Bitwarden

1. Enter your server URL:
   - **Self-hosted Vaultwarden**: `https://vault.yourdomain.com`
   - **Bitwarden US**: `https://vault.bitwarden.com`
   - **Bitwarden EU**: `https://vault.bitwarden.eu`
2. Sign in using either:
   - **Personal API Key** *(recommended if you use 2FA)*: In Vaultwarden/Bitwarden, go to **Account Settings → Security → Keys → View API Key**, paste your `client_id` and `client_secret`, and enter your Master Password to unlock.
   - **Email & Master Password**: Works with optional Authenticator (TOTP), Email, or YubiKey 2FA codes.

---

## Security & Privacy

- **100% Self-Hosted**: Bitwarden Maid runs entirely on your own machine or LAN server and talks directly to your Vaultwarden/Bitwarden server using the official Bitwarden CLI (`bw` + local `127.0.0.1` `bw serve`).
- **No Password Storage**: Your master password is only passed via environment variable to unlock the in-memory `bw` session and is never written to disk or logs.
- **Isolated Appdata**: Uses its own `BITWARDENCLI_APPDATA_DIR` inside `/data` so it never touches any other Bitwarden CLI session on your host.
- **Lock Anytime**: Click **Settings → Lock & Disconnect Vault** to immediately kill the session and log out `bw`.
- **Network Recommendation**: Treat Bitwarden Maid like an admin tool — run it on localhost, your private LAN, or behind Tailscale / a reverse proxy with authentication rather than exposing it openly to the public internet.

---

## Configuration

| Environment Variable | Default | Description |
| --- | --- | --- |
| `MAID_BIND` | `0.0.0.0:3030` | Host and port the Rust server listens on |
| `MAID_DATA_DIR` | `./data` (`/data` in Docker) | Directory for `maid.db` (SQLite triage state) and isolated `bw` appdata |
| `MAID_STATIC_DIR` | `../frontend/dist` (`/app/static` in Docker) | Path to built Svelte static assets |
| `RUST_LOG` | `bitwardenmaid=info` | Log verbosity filter |

---

## Local Development

Requires **Rust**, **Node.js**, and the official **Bitwarden CLI** (`brew install bitwarden-cli` or `npm i -g @bitwarden/cli`).

```bash
git clone https://github.com/djedi/bitwardenmaid.git
cd bitwardenmaid

# Build and launch in Docker + open browser
make up

# Or run locally without Docker (builds Svelte frontend + runs Rust release binary)
make dev
```

### Architecture
- **Backend (`/backend`)**: Rust (`axum`, `tokio`, `rusqlite`, `reqwest`) serving both `/api/*` and the compiled SPA, managing the local `bw serve` process and SQLite triage database.
- **Frontend (`/frontend`)**: Svelte 5 + Vite + TypeScript with zero-framework-bloat CSS tokens (`light-dark()`) and native `<dialog>` modals.

---

## License

[MIT](LICENSE)
