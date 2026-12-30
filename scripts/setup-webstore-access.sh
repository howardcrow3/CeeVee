#!/usr/bin/env bash
# One-time setup, run by the owner in Google Cloud Shell (https://shell.cloud.google.com):
# lets this repository's release workflow upload the browser extension to the Chrome Web Store.
# It makes a Google Cloud project with one robot account that has no access to anything until its email is added in the
# Chrome Web Store dashboard. There is no key or password: Google trusts GitHub's sign-in for this repository only,
# and only for runs on main or a version tag. Safe to run again.
set -euo pipefail

REPO_ID=1453295305 # howardcrow3/CeeVee; an ID, so a repository that later takes the name gets nothing
ACCOUNT=ceevee-store-upload
POOL=github
PROVIDER=ceevee

# Google can take minutes to apply who may do what in a new project, and says "permission denied" until then.
patiently() {
  local err tries=30
  until err="$(CLOUDSDK_CORE_DISABLE_PROMPTS=1 "$@" 2>&1 >/dev/null)"; do
    tries=$((tries - 1))
    if [ "$tries" = 0 ]; then
      printf '\n%s\n\nGoogle still refuses this step. Send the lines above to Claude.\n' "$err"
      exit 1
    fi
    [ "$tries" = 29 ] && echo "  Waiting for Google to finish setting up the project (up to 10 minutes, leave this open)"
    sleep "${WAIT:-20}"
  done
}

PROJECT="${1:-$(gcloud projects list --filter='labels.purpose=ceevee-store' --format='value(projectId)' --limit=1)}"
if [ -z "$PROJECT" ]; then
  PROJECT="ceevee-store-$(date +%s)"
  echo "Making the Google Cloud project $PROJECT"
  gcloud projects create "$PROJECT" --name="CeeVee store upload" --labels=purpose=ceevee-store
fi
EMAIL="$ACCOUNT@$PROJECT.iam.gserviceaccount.com"

echo "Turning on the services it needs (about a minute)"
gcloud services enable cloudresourcemanager.googleapis.com chromewebstore.googleapis.com iam.googleapis.com iamcredentials.googleapis.com sts.googleapis.com --project="$PROJECT"

gcloud iam service-accounts describe "$EMAIL" --project="$PROJECT" >/dev/null 2>&1 ||
  gcloud iam service-accounts create "$ACCOUNT" --project="$PROJECT" --display-name="CeeVee store upload"

# The project's owner already has this right on paper; granting it by name makes sure.
echo "Linking GitHub to the robot account"
patiently gcloud projects add-iam-policy-binding "$PROJECT" --member="user:$(gcloud config get-value account 2>/dev/null)" \
  --role=roles/iam.workloadIdentityPoolAdmin --condition=None

gcloud iam workload-identity-pools describe "$POOL" --project="$PROJECT" --location=global >/dev/null 2>&1 ||
  patiently gcloud iam workload-identity-pools create "$POOL" --project="$PROJECT" --location=global --display-name="GitHub Actions"

gcloud iam workload-identity-pools providers describe "$PROVIDER" --project="$PROJECT" --location=global --workload-identity-pool="$POOL" >/dev/null 2>&1 ||
  patiently gcloud iam workload-identity-pools providers create-oidc "$PROVIDER" --project="$PROJECT" --location=global \
    --workload-identity-pool="$POOL" --issuer-uri="https://token.actions.githubusercontent.com" \
    --attribute-mapping="google.subject=assertion.sub,attribute.repository_id=assertion.repository_id" \
    --attribute-condition="assertion.repository_id == '$REPO_ID' && (assertion.ref == 'refs/heads/main' || assertion.ref.startsWith('refs/tags/v'))"

POOL_NAME="$(gcloud iam workload-identity-pools describe "$POOL" --project="$PROJECT" --location=global --format='value(name)')"

patiently gcloud iam service-accounts add-iam-policy-binding "$EMAIL" --project="$PROJECT" --role=roles/iam.workloadIdentityUser \
  --member="principalSet://iam.googleapis.com/$POOL_NAME/attribute.repository_id/$REPO_ID"

cat <<DONE

Done. None of this is secret. Copy these two lines to Claude:

serviceAccount: $EMAIL
workloadIdentityProvider: $POOL_NAME/providers/$PROVIDER

Next, add the serviceAccount email in the Chrome Web Store dashboard, under Account.
DONE
