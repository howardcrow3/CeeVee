# CeeVee on the Mac App Store

Status: first pass (2027-01-01). Reading of the ask: the **Mac** App Store (CeeVee is a Mac and Windows app). Nothing here changes the Developer ID / Paddle build, which stays the main way to get CeeVee.

## What the App Store forces

| Area | Today | In the App Store build |
|---|---|---|
| Sandbox | none | App Sandbox is required. `src-tauri/entitlements.mas.plist` grants network client and server (bridge and MCP listen on 127.0.0.1) and user-selected files. |
| Payment | Paddle, $19.99 after a 14-day trial, license key | Apple rule 3.1.1: unlocking features must use In-App Purchase. Needs a StoreKit purchase (non-consumable) and a free trial handled in-app. **Needs Howard's decision**, see below. |
| Updates | Tauri updater, dl.turtlebox.studio | Not allowed. The App Store updates the app. Build uses `tauri.mas.conf.json` and must not start the updater (code work below). |
| Browser automation | Launches the person's Chrome with a debugging port (chrome.rs, also runs `kill`) | A sandboxed app cannot start Chrome as a controllable child. Use the browser extension path only (bridge on localhost). The built-in chromiumoxide driver is off in this build. |
| Launch at login | tauri-plugin-autostart (LaunchAgent) | Use the login-item API (SMAppService) or drop the option. |
| Shared model folder | `~/Library/Application Support/studio.turtlebox` shared by all Turtlebox apps | The sandbox cannot read another folder. Use an App Group container (`group.X68DUV4W5M.studio.turtlebox`), which only works between our own App Store apps. Models download once per store app, not shared with the Developer ID builds. |
| Data dir | `~/Library/Application Support/studio.turtlebox.ceevee` | Moves into the sandbox container. Existing users are not migrated (export/import is the bridge). |
| Gmail / Google | OAuth loopback | Loopback works with network.server. Google verification state is unchanged. |
| Local AI | llama.cpp, models downloaded on first run | Fine: models are data, not code. Describe the download in review notes. |
| Review | n/a | Needs a privacy policy URL, App Privacy answers (email access, job data stays local), screenshots, review notes with a demo license, and age rating. Job-board automation must follow each site's terms; Indeed and LinkedIn are mail and extension only, which helps. |

## Decision (Howard, 2027-01-01): option 1, In-App Purchase

How the App Store copy is paid for. Options were:

1. **In-App Purchase, $19.99 one-time after a trial** (recommended). Apple takes 15% under the Small Business Program (30% otherwise). Trial is in-app (14 days from first launch, enforced locally). Paddle license keys are not accepted in this build.
2. **Free app that only works with a Paddle key.** Apple rejects this under 3.1.1 unless it is a "reader"-style app, so not recommended.
3. **Price the store app at $19.99 paid up front.** Simplest code, but no trial.

## iPhone and iPad companions (Howard, 2027-01-01: Mac first, consider these as companions)

CeeVee's data and local AI live on the Mac, so the phone and tablet apps are **companions**, not standalone copies. They would show the pipeline (jobs, applications, interviews), alerts, and approvals from the Mac's approvals queue, and let the person capture a job by share sheet.

- Sync is the open problem. Options: (a) CloudKit private database, end to end within the person's Apple ID, no server of ours (recommended); (b) a relay on highturtle, which breaks "your data stays on your computer"; (c) the Mac's local MCP/bridge over the home network, which only works at home.
- Shipping as one universal purchase (same App Store record, one IAP) keeps $19.99 once for Mac, iPhone and iPad.
- Tauri 2 can target iOS, but the core (llama.cpp, Chrome, SQLite with 37 tables) is not meant to run on a phone. A small native SwiftUI companion reading a CloudKit mirror is simpler and lighter.
- Earlier decision "no mobile companion until after launch" (2026-11-25) is superseded by Howard's note; the build order is still Mac first, companions after the Mac app passes review.

## Accounts and setup (Howard)

- Team X68DUV4W5M already exists. Add an **App Store Connect** record for bundle id `studio.turtlebox.ceevee` (the same id as the direct build; the data container differs).
- Register the App Group `group.X68DUV4W5M.studio.turtlebox` and turn it on for the app id, before making the provisioning profile.
- Certificates: the Apple Distribution and Mac Installer Distribution certificates and the App Store Connect API key are team-level, so the ones made for Backer are reused. Only the provisioning profile is new (for `studio.turtlebox.ceevee`, with the App Group and In-App Purchase on the App ID).
- GitHub secrets in this repo, named as in Backer: `MAS_APP_CERT_P12`, `MAS_INSTALLER_CERT_P12`, `MAS_CERT_PASSWORD`, `MAS_PROVISIONING_PROFILE` (base64 of the .provisionprofile), `ASC_KEY_ID`, `ASC_ISSUER_ID`, `ASC_KEY_P8` (base64).
- Upload: Actions, **Mac App Store (TestFlight)**, Run workflow (`.github/workflows/mas-testflight.yml`). It checks the profile is for this app and has the App Group, builds, signs, makes the package, validates it with `altool` and uploads. Like Backer's job, it has not run yet: expect small fixes on the first try.

## Build recipe (what the workflow does)

```
pnpm tauri build --bundles app --target aarch64-apple-darwin \
  --config src-tauri/tauri.mas.conf.json -- --features mas,llama
# the app and team identifiers from the profile are added to a copy of src-tauri/entitlements.mas.plist first
codesign --deep --force --timestamp --entitlements <that copy> \
  --sign "3rd Party Mac Developer Application: ..." CeeVee.app
productbuild --component CeeVee.app /Applications --sign "3rd Party Mac Developer Installer: ..." CeeVee.pkg
xcrun altool --upload-app -f CeeVee.pkg -t macos --apiKey ... --apiIssuer ...
```

`llama` is the local AI engine, as in the release build. Without it the app builds but has no local AI.

### Trying the sandbox without Apple certificates

- No provisioning profile yet: add a second `--config` file holding `{"bundle":{"macOS":{"files":{"embedded.provisionprofile":null}}}}`.
- macOS will not start an ad-hoc signed app that has `com.apple.application-identifier` or `com.apple.developer.team-identifier`. Sign with a copy of `entitlements.plist` without those two.
- Give the copy another bundle id before signing (`CFBundleIdentifier` in its Info.plist), so it does not take the container the store app will use.
- macOS refuses the App Group to an ad-hoc signed app, so models go to the fallback folder. The group needs the real certificate and profile to test.

## Code work, in order (each a small PR, with help articles, MCP coverage and UI tests per CLAUDE.md)

1. `mas` Cargo feature in `apps/desktop/src-tauri`: no updater start, no autostart LaunchAgent, no Paddle "Buy" link, no built-in Chrome launch, no `kill`. CI job builds it on macOS and fails if the updater endpoint string is present.
2. Done: data and model paths come from one function, `paths::folder` in `apps/desktop/src-tauri/src/paths.rs`. Data is in the sandbox container. Models are in the App Group, or in CeeVee's own container when macOS refuses the group; they move to the group once it works.
3. Purchase: StoreKit 2 non-consumable product `studio.turtlebox.ceevee.full`, restore purchases button, local 14-day trial, license screen wording for the store build (`ceevee-license`).
4. Setup wizard and Settings copy for the store build (no "Run setup again" for the Chrome driver; extension install path stays).
5. Test in the sandbox on a real Mac (TestFlight), then submit.

## Not done in this pass

The App Group folder is untested: it needs the real certificate and profile. An ad-hoc signed build starts in the sandbox and keeps its data there (2027-01-01, macOS 27.2).
