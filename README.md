# appledev

**Agent-first Rust CLI for Apple Developer Portal & App Store Connect official REST APIs** — zero browser automation (only initial API key creation uses the browser), pure-Rust ES256 JWT signing, structured JSON by default, deterministic exit codes, automatic pagination/retries, dry-run previews, and self-describing schema introspection.

## Why `appledev`?

- **Official Apple REST APIs only**: Talks directly to `api.appstoreconnect.apple.com` (`/v1`, `/v2`) and `appstoreconnect.apple.com/notary/v2` using pure-Rust `p256` ES256 JWTs (supports both **Team** and **Individual** `.p8` API keys).
- **Zero browser, zero 2FA scraping**: Once you download an `AuthKey_<KEY_ID>.p8` from App Store Connect, every single operation runs headlessly from the terminal or CI.
- **Built for AI Agents**:
  - Clean flattened JSON output by default (plus `--format raw`, `--format jsonl`, `--format table`, `--compact`, and `--select id,name,bundleId` to save tokens).
  - Structured JSON errors on `stderr` with deterministic exit codes (`0` ok, `2` usage, `3` auth/401/403, `4` 404, `5` 409/422, `6` 429/5xx).
  - `--dry-run` on all mutating verbs (`POST`/`PATCH`/`DELETE`) and `--yes` guard on destructive operations.
  - `appledev schema` outputs a complete machine-readable JSON catalog of every command and flag.
  - `appledev skill` outputs a ready-to-install `SKILL.md` for Claude Code, Antigravity, or Codex agents.
  - `appledev api <METHOD> <PATH>` raw escape hatch covers 100% of current and future Apple REST API endpoints.

## Installation

```sh
cargo install --git https://github.com/ObjectiveCharm/appledev
```

Or build from source:

```sh
git clone https://github.com/ObjectiveCharm/appledev
cd appledev
cargo install --path .
```

## Quick Start

1. Create an App Store Connect API Key (only step that uses a browser):
   ```sh
   appledev auth guide --open-browser
   ```
2. Register the key with `appledev`:
   ```sh
   appledev auth login \
     --key-id ABC1234567 \
     --issuer-id 00000000-0000-0000-0000-000000000000 \
     --key-path ~/Downloads/AuthKey_ABC1234567.p8 \
     --copy-key \
     --verify
   ```
   *(For Individual API Keys, omit `--issuer-id`.)*

3. Or configure via environment variables (great for CI & ephemeral agent sandboxes):
   - `APPLEDEV_KEY_ID`
   - `APPLEDEV_ISSUER_ID` (optional for Individual keys)
   - `APPLEDEV_PRIVATE_KEY_PATH` (or `APPLEDEV_PRIVATE_KEY_B64` / `APPLEDEV_PRIVATE_KEY`)
   - `APPLEDEV_VENDOR_NUMBER` (optional, for Sales/Finance reports)

## Command Domains

| Domain | Highlights |
| --- | --- |
| `auth` | `login`, `status --verify`, `token`, `profiles`, `use`, `remove`, `guide` |
| `apps` | `list`, `get` (by ID or Bundle ID!), `versions`, `builds`, `availability`, `infos` |
| `versions` | `list`, `get`, `create`, `update`, `delete`, `attach-build`, `release`, `localizations`, `review-detail`, `submissions submit-version` |
| `builds` | `list`, `get`, `update`, `wait` (polls until `VALID`/`FAILED`), `upload` (`xcrun altool` with API key), `beta-detail`, `pre-release-versions` |
| `testflight` (`tf`) | `groups`, `testers`, `submit-beta-review`, `beta-review-status`, `localizations set` (idempotent upsert), `feedback` (crashes & screenshots) |
| `diagnostics` (`crashes`) | `signatures` (auto-resolves latest build by `--app`), `logs` (crash/hang call stacks), `metrics` (`perfPowerMetrics`) |
| `certs` | `list`, `get`, `create` (from `--csr` or auto-generate RSA-2048 key + CSR), `download` (DER/PEM), `revoke` |
| `devices` | `list`, `get`, `register`, `update` |
| `bundle-ids` | `list`, `get`, `create`, `update`, `delete`, `capabilities list/enable/disable` |
| `profiles` | `list`, `get`, `create`, `download --install-xcode`, `delete` |
| `users` | `list`, `get`, `update`, `delete`, `invitations` |
| `reviews` | `list`, `get`, `respond`, `delete-response` |
| `iap` | In-App Purchases v2 + `subscription-groups`, `subscriptions` |
| `reports` | `sales` & `finance` (auto-gunzip + TSV→JSON!), `analytics` |
| `xcode-cloud` (`ci`) | `products`, `workflows`, `builds`, `get-build`, `start-build`, `issues`, `artifacts` |
| `notary` | Apple Notary API v2: `list`, `status`, `log` (auto-fetches signed S3 JSON log), `wait`, `submit` |
| `api` | Raw REST client (`GET`/`POST`/`PATCH`/`DELETE`) with auth, pagination (`--all`), retries, `--notary` |
| `schema` / `skill` | Agent introspection JSON schema & embedded `SKILL.md` |

## License

MIT
