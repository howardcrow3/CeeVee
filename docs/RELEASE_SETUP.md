# Release setup: GitHub environments and secrets

Click-by-click steps for the one-time setup of the release pipeline (`.github/workflows/release.yml`). Do the Apple part now. The Azure part waits for your Trusted Signing account. Nothing here goes in the repo: secrets live only in GitHub.

## 1. Create the environments

GitHub repo -> Settings -> Environments -> New environment. Create three:

| Environment | Holds | Protection |
|---|---|---|
| `release-build` | Signing secrets (build jobs) | Deployment branches and tags: only `main` and tags `v*` |
| `release-beta` | Beta publish, AWS role | None |
| `release` | Stable publish, AWS role | Required reviewers: add yourself. Tick "Prevent self-review" off (you are the only reviewer) |

## 2. Apple secrets (add to `release-build`)

Settings -> Environments -> `release-build` -> Add environment secret. Add each of these:

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | Your "Developer ID Application" certificate exported from Keychain Access as a .p12 file, then base64-encoded. On a Mac: `base64 -i cert.p12 \| pbcopy`, then paste |
| `APPLE_CERTIFICATE_PASSWORD` | The password you set when exporting the .p12 |
| `APPLE_ID` | The Apple ID email of your developer account (same one Backer uses) |
| `APPLE_PASSWORD` | An app-specific password for that Apple ID, made at appleid.apple.com -> Sign-In and Security -> App-Specific Passwords (same one Backer uses). Not your normal Apple ID password |
| `APPLE_TEAM_ID` | Your 10-character team ID, `X68DUV4W5M` |

This is the same scheme Backer uses, so you can reuse Backer's values for all five Apple secrets. No signing-identity secret is needed: the build finds the identity in the imported certificate. Because the `.p12` may only hold an older certificate for the same key, the public Developer ID certificate is kept in the repo at `.github/signing/developer-id.cer` and imported with it.

The certificate must be a Developer ID Application certificate (for apps outside the App Store). Notarization uses the Apple ID, app-specific password and team ID.

## 3. Updater signing key (add to `release-build`)

`TAURI_SIGNING_PRIVATE_KEY`: the full contents of the private key that pairs with `backer-updater.key.pub`. `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: its password (if it has one). The release build passes them to Tauri, which signs the update files with them; the build fails if the key is set but no signatures come out.

## 4. Azure Trusted Signing (when your account is approved)

Secrets in `release-build`: `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_CLIENT_SECRET` (an app registration with the role "Trusted Signing Certificate Profile Signer" on your certificate profile).
Variables (Environments -> Variables, not secrets): `AZURE_SIGNING_ENDPOINT` (for example `https://eus.codesigning.azure.net`), `AZURE_SIGNING_ACCOUNT`, `AZURE_SIGNING_PROFILE`.
Until `AZURE_CLIENT_ID` is set, the build warns and produces an unsigned Windows installer.

## 5. AWS (later, with the download site)

Variables in `release-beta` and `release`: `AWS_ROLE_ARN`, `AWS_REGION`, `DOWNLOAD_BUCKET`. Until `AWS_ROLE_ARN` is set, files are only attached to a draft GitHub Release.

## 6. Check it

Run the Release workflow on a test tag (for example `v0.0.1-beta.1`) and read the first lines of each build job: they print "Windows signing: on" and "macOS signing: on" when the secrets are found.

## 7. Google sign-in (email tracking)

CeeVee can read recruiter replies in Gmail after a Google sign-in. It asks only for `gmail.readonly` (plus `openid`, `email`, `profile`). Without this setup the "Sign in with Google" button is hidden and people connect any mailbox with an app password instead.

1. Go to console.cloud.google.com, create a project (for example "CeeVee"), and enable the **Gmail API**.
2. **OAuth consent screen** (Google Auth Platform): user type **External**, app name CeeVee, support email, your privacy policy URL, authorized domain `turtlebox.studio`. Add the scopes `openid`, `email`, `profile` and `https://www.googleapis.com/auth/gmail.readonly`.
3. While the app is in **Testing**, add up to 100 **test users** (their Gmail addresses). Only they can sign in. Refresh tokens for Testing apps expire after 7 days, so testers will have to sign in again weekly until the app is verified.
4. **Credentials** -> Create credentials -> OAuth client ID -> **Desktop app**. Copy the client ID and client secret (for installed apps the secret is not confidential).
5. In GitHub, `release-build` environment, add secrets `CEEVEE_GOOGLE_CLIENT_ID` and `CEEVEE_GOOGLE_CLIENT_SECRET`. The release workflow passes them to the build; the build log shows "Google sign-in: on" when both are set. For local testing, export the same two variables before `cargo run`.
6. **Before public release:** click Publish app on the consent screen and submit it for verification. Because Gmail read access is a restricted scope, Google also requires a security assessment (CASA) by an approved assessor each year. Expect weeks to months and a fee. Prepare: a public privacy policy that says what CeeVee reads and that it stays on the computer, a short demo video of the sign-in and of what the app does with mail, and a written justification for `gmail.readonly` ("read replies from employers to update job application status").

## Usage statistics

Anonymous usage statistics need no setup. Release builds send one summary a day to the High Turtle usage service (`https://feedback.turtlebox.studio/v1/usage`, crate `ceevee-analytics`), after the person accepts the terms at first run. There are no keys or secrets. Development builds count but never send. The old GA4 secret `CEEVEE_GA4_API_SECRET` is no longer used and can be deleted from the `release-build` environment.

## Send feedback

The Send feedback form needs no key or secret in the build: each install signs its own requests (see [FEEDBACK_API.md](FEEDBACK_API.md)). The old `FEEDBACK_KEY` repository secret is no longer used and can be deleted once the feedback service accepts install signatures.

## Chrome Web Store

After a stable release, `.github/workflows/extension-store.yml` uploads the browser extension and submits it for Google's review. It does nothing when the extension has not changed since the version in the store. It replaces an older version still in review. After Google rejects a version it stops until someone runs it by hand with "after rejection" ticked. The app release stands whether or not this part works. Listing text and pictures are still pasted into the dashboard by hand (`extension/store/LISTING.md`).

One-time setup, by the owner:

1. Open https://shell.cloud.google.com and run `bash <(curl -fsSL https://raw.githubusercontent.com/howardcrow3/CeeVee/main/scripts/setup-webstore-access.sh)`. It makes a Google Cloud project of its own with one robot account, and prints two lines. There is no key to store: Google trusts this repository's workflow runs on `main` and on version tags.
2. In the [developer dashboard](https://chrome.google.com/webstore/devconsole), under Account, add the robot account's email. Google allows one per publisher. The publisher ID is under Publisher, Settings.
3. Put the two lines and the publisher ID in `extension/store/publish.json`. None of them is secret.
4. Actions, Chrome Web Store, Run workflow with `check` on `main`. It prints what the store has and changes nothing.

Between app releases, run it by hand with `submit` and a fourth version number, such as `0.2.22.1`.
