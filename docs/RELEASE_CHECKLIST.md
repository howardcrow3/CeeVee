# First customer release: checklist

What the code does is in `.github/workflows/release.yml`; the one-time account setup is in `docs/RELEASE_SETUP.md`. This page is the order to do things in.

## Needs Howard (accounts and content)

- [ ] Environments and secrets from `RELEASE_SETUP.md` (Apple, updater key, later Azure). Until Azure is set up the Windows installer is unsigned and SmartScreen will warn.
- [ ] AWS: `AWS_ROLE_ARN`, `AWS_REGION`, `DOWNLOAD_BUCKET` variables, and `dl.turtlebox.studio` pointing at the bucket (CloudFront). Without them a release is only files on GitHub and installed apps cannot update.
- [ ] Model files hosted on `dl.turtlebox.studio` (Q10) and `crates/ceevee-ai/catalog.json` updated with those URLs and hashes. Until then the app downloads from Hugging Face.
- [ ] Website pages: `turtlebox.studio/ceevee`, `/buy`, `/license`, `/privacy`, `/terms`, `/help` (text in `docs/customer/`). Terms need legal review.
- [ ] License backend live in highturtle (`docs/LICENSE_API.md`) and FastSpring connected.
- [ ] Windows and Mac test machines for the pass below.

## Cut the release (small and often)

We release in small steps, often, so what we ship is tested on real machines. Installed apps read `updates/v1/stable.json` and offer anything newer.

1. `node scripts/prepare-release.mjs patch` (or `minor`, or an explicit `X.Y.Z`). It sets the version everywhere and moves the `## Unreleased` notes in `CHANGELOG.md` under the new version.
2. Commit, open a PR "Release X.Y.Z", merge it once checks pass.
3. Actions, Release, Run workflow on `main`, version `X.Y.Z`. The run makes the tag itself, builds and signs Windows and macOS, checks the signatures, attaches everything to a GitHub release, uploads the files and update manifest when AWS is set up, and publishes the release as its last step. Use `X.Y.Z-beta.1` first when a change is risky: Beta needs no approval and does not reach installed apps.
4. A stable run waits for approval in the `release` environment. Approve it; the run then publishes the GitHub release itself.
5. On a test machine, open the previous version and check that "Check for updates" finds and installs the new one.
6. In highturtle, run `python3 ceeveejobs/sync_help.py ../CeeVee vX.Y.Z` and merge the result, so ceevee.jobs/help shows the articles for this version.
7. If the browser extension changed, the run's last job sends it to the Chrome Web Store for review. Check that job passed. If it warns that `extension/store/LISTING.md` changed, paste the new text into the developer dashboard.

Pushing a `vX.Y.Z` tag by hand still works the same way.

## Test pass on a clean machine (Windows 11 and Apple silicon Mac)

- [ ] Install from the downloaded file. No security warning on a signed build.
- [ ] First start: trial begins, the model downloads and the Settings test question is answered.
- [ ] Paste a resume on the Welcome page; profile is saved.
- [ ] Run a search with a few companies; jobs appear.
- [ ] Buy with a FastSpring test order; click the emailed `ceevee://activate` link; the license shows as active. Remove from this computer frees the seat.
- [ ] Close the window: CeeVee stays in the tray or menu bar. Quit from there.
- [ ] Install an older beta, publish a newer one, and check that "Check for updates" finds and installs it.
- [ ] Uninstall removes the app; the data folder stays unless deleted.
