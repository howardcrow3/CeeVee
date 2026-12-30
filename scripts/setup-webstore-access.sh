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

PROJECT="${1:-$(gcloud projects list --filter='labels.purpose=ceevee-store' --format='value(projectId)' --limit=1)}"
if [ -z "$PROJECT" ]; then
  PROJECT="ceevee-store-$(date +%s)"
  echo "Making the Google Cloud project $PROJECT"
  gcloud projects create "$PROJECT" --name="CeeVee store upload" --labels=purpose=ceevee-store
fi
EMAIL="$ACCOUNT@$PROJECT.iam.gserviceaccount.com"

echo "Turning on the services it needs (about a minute)"
gcloud services enable chromewebstore.googleapis.com iam.googleapis.com iamcredentials.googleapis.com sts.googleapis.com --project="$PROJECT"

gcloud iam service-accounts describe "$EMAIL" --project="$PROJECT" >/dev/null 2>&1 ||
  gcloud iam service-accounts create "$ACCOUNT" --project="$PROJECT" --display-name="CeeVee store upload"

gcloud iam workload-identity-pools describe "$POOL" --project="$PROJECT" --location=global >/dev/null 2>&1 ||
  gcloud iam workload-identity-pools create "$POOL" --project="$PROJECT" --location=global --display-name="GitHub Actions"

gcloud iam workload-identity-pools providers describe "$PROVIDER" --project="$PROJECT" --location=global --workload-identity-pool="$POOL" >/dev/null 2>&1 ||
  gcloud iam workload-identity-pools providers create-oidc "$PROVIDER" --project="$PROJECT" --location=global \
    --workload-identity-pool="$POOL" --issuer-uri="https://token.actions.githubusercontent.com" \
    --attribute-mapping="google.subject=assertion.sub,attribute.repository_id=assertion.repository_id" \
    --attribute-condition="assertion.repository_id == '$REPO_ID' && (assertion.ref == 'refs/heads/main' || assertion.ref.startsWith('refs/tags/v'))"

POOL_NAME="$(gcloud iam workload-identity-pools describe "$POOL" --project="$PROJECT" --location=global --format='value(name)')"

# A new robot account can take a few seconds to be found.
for try in 1 2 3 4 5 6; do
  gcloud iam service-accounts add-iam-policy-binding "$EMAIL" --project="$PROJECT" --role=roles/iam.workloadIdentityUser \
    --member="principalSet://iam.googleapis.com/$POOL_NAME/attribute.repository_id/$REPO_ID" >/dev/null && break
  [ "$try" = 6 ] && { echo "Could not link GitHub to the robot account. Run this again in a minute."; exit 1; }
  sleep 10
done

cat <<DONE

Done. None of this is secret. Copy these two lines to Claude:

serviceAccount: $EMAIL
workloadIdentityProvider: $POOL_NAME/providers/$PROVIDER

Next, add the serviceAccount email in the Chrome Web Store dashboard, under Account.
DONE
