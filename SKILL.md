---
name: appledev
description: Use the `appledev` Rust CLI to interact with Apple Developer Portal and App Store Connect exclusively via Apple's official REST APIs (ES256 JWT, zero browser automation except initial API key creation). Use whenever the user asks about App Store Connect apps, versions, builds, TestFlight, crash reports / diagnostic signatures / perfPowerMetrics, signing certificates, devices (UDIDs), bundle IDs, capabilities, provisioning profiles, customer reviews, IAP/subscriptions, sales/finance/analytics reports, Xcode Cloud CI, or macOS notarization.
---

# `appledev` — Agent Guide for Apple Developer & App Store Connect

Always prefer `appledev` (Apple's official REST APIs) over browser automation or legacy password-based tools whenever interacting with Apple Developer or App Store Connect.

## 1. Check Auth First

```sh
appledev auth status --verify
```

If not configured (exit code `3`), guide the user once to create an API key (the only step that needs a browser):

```sh
appledev auth guide --open-browser
```

Then save the key (Team key with `--issuer-id`, or Individual key without `--issuer-id`):

```sh
appledev auth login \
  --key-id <KEY_ID> \
  --issuer-id <ISSUER_ID> \
  --key-path ~/Downloads/AuthKey_<KEY_ID>.p8 \
  --copy-key \
  --verify
```

Or pass env vars directly: `APPLEDEV_KEY_ID`, `APPLEDEV_ISSUER_ID`, `APPLEDEV_PRIVATE_KEY_PATH` (or `APPLEDEV_PRIVATE_KEY_B64`).

## 2. Agent-Friendly Conventions

- **Output**: Structured JSON by default (flattened JSON:API records). Use `--compact` to save tokens, `--select id,name,bundleId` to project only needed fields, `--format raw` for untouched Apple JSON:API, or `--format jsonl` for streaming.
- **Pagination**: Pass `--all` on any list command to follow `links.next` automatically.
- **Dry-run**: Pass `--dry-run` on any mutating command (`POST`/`PATCH`/`DELETE`) to preview the exact HTTP request before running.
- **Destructive confirmation**: `delete` / `revoke` commands require `--yes`.
- **Self-discovery**: Run `appledev schema` (or `appledev schema --command versions`) for the full machine-readable command & flag catalog.
- **Deterministic exit codes**: `0` ok, `1` general, `2` usage, `3` auth/permission (401/403), `4` not found (404), `5` conflict/validation (409/422), `6` rate limit/transient (429/5xx).

## 3. Common Workflows

### Inspect Crash Reports & Performance Metrics
```sh
# Latest build diagnostic signatures (crashes, hangs, disk writes)
appledev diagnostics signatures --app com.example.MyApp --all

# Fetch detailed call-stack logs for a signature
appledev diagnostics logs <SIGNATURE_ID>

# Fetch Xcode Organizer perfPowerMetrics (terminations, launch, hang, memory)
appledev diagnostics metrics --app com.example.MyApp --metric-type TERMINATION

# TestFlight beta crash feedback
appledev testflight feedback --app com.example.MyApp --kind crashes
```

### Apps, Builds & Releases
```sh
appledev apps list --select id,name,bundleId
appledev builds list --app com.example.MyApp --sort -uploadedDate --limit 5
appledev builds upload ./MyApp.ipa --platform ios
appledev builds wait <BUILD_ID>

# Create version, attach build, update What's New, submit for review
appledev versions create --app com.example.MyApp --version 1.0.3 --platform IOS
appledev versions attach-build --version-id <VER_ID> --build-id <BUILD_ID>
appledev versions localizations list <VER_ID>
appledev versions localizations update <LOC_ID> --whats-new "Bug fixes."
appledev versions submissions submit-version --app com.example.MyApp --version-id <VER_ID>
```

### Developer Portal (Devices, Bundle IDs, Certificates, Profiles)
```sh
appledev devices register --name "Test iPhone" --udid <UDID> --platform IOS
appledev bundle-ids create --identifier com.example.MyApp --name "My App" --platform IOS
appledev bundle-ids capabilities enable --bundle-id-resource <BID_RES_ID> --capability-type ICLOUD
appledev certs create --cert-type IOS_DEVELOPMENT --generate-key-out dev.key --out-cer dev.cer
appledev profiles create --name "MyApp Dev" --profile-type IOS_APP_DEVELOPMENT \
  --bundle-id <BID_RES_ID> --cert <CERT_ID> --device <DEV_ID> --out dev.mobileprovision
appledev profiles download <PROFILE_ID> --install-xcode
```

### TestFlight, Reviews, Reports, Xcode Cloud & Notary
```sh
appledev testflight groups add-build --group-id <GID> --build-id <BID>
appledev testflight localizations set --build-id <BID> --locale en-US --whats-new "Fixed launch crash."
appledev reviews list --app com.example.MyApp --limit 20
appledev reviews respond --review-id <RID> --body "Thanks for the feedback!"
appledev reports sales --report-date 2026-12-01
appledev xcode-cloud builds <WORKFLOW_ID>
appledev notary status <SUBMISSION_ID>
appledev notary log <SUBMISSION_ID>
```

### Raw REST API Escape Hatch (100% Apple API Coverage)
```sh
appledev api GET /v1/apps --query "filter[bundleId]=com.example.MyApp" --all
appledev api POST /v1/devices --body '{"data":{"type":"devices","attributes":{"name":"iPad","platform":"IOS","udid":"..."}}}'
appledev api GET /submissions --notary
```
