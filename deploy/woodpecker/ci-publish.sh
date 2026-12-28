#!/usr/bin/env bash
# Build the Moltis gateway image on the CI MicroVM and push to GHCR.
set -euo pipefail

IMAGE_REPO="${IMAGE_REPO:-ghcr.io/sp-937-215/moltis}"
COMMIT_SHA="${CI_COMMIT_SHA:-${CI_COMMIT:-${WOODPECKER_COMMIT_SHA:-${WOODPECKER_COMMIT:-}}}}"
BRANCH_RAW="${CI_COMMIT_BRANCH:-${WOODPECKER_BRANCH:-${CI_COMMIT_REF:-}}}"
BRANCH_SAFE="$(echo "${BRANCH_RAW}" | tr '/:' '--' | tr -c 'A-Za-z0-9._-' '-' | sed 's/--*/-/g; s/^-//; s/-$//')"
SHA12="$(echo "${COMMIT_SHA}" | cut -c1-12)"

if [[ -z "${SHA12}" ]]; then
  echo "ERROR: empty commit SHA (CI_COMMIT_SHA / WOODPECKER_COMMIT not set)"
  env | grep -E 'CI_|WOODPECKER_' | sort || true
  exit 1
fi

TAG_SHA="${SHA12}"
TAG_BRANCH="${BRANCH_SAFE:-branch}"
TAG_FORK="fork"

echo "Building ${IMAGE_REPO} from commit ${SHA12} (branch=${BRANCH_RAW:-unknown})"
echo "Docker:"
docker version

# Prefer linux/amd64. The NAS is NixOS on x86_64. Override with PLATFORM=.
PLATFORM="${PLATFORM:-linux/amd64}"

# Bake the upstream date version so the in-app update banner (releases.json
# YYYYMMDD.NN compare) stays quiet. A `fork-<sha>` string is always treated
# as older than any stable release. Override with MOLTIS_VERSION=.
MOLTIS_VERSION="${MOLTIS_VERSION:-20260913.02}"

echo "Running fork tests (Dockerfile target: test)..."
docker build --platform "${PLATFORM}" -f Dockerfile --target test .

# The guest's default Buildx builder is the docker-container driver: Podman has
# no classic builder, so `docker build -t` only names the image inside BuildKit.
# --load imports those tags into the engine. Without it, `docker push` fails
# with "image not known" even though the build succeeded.
TAGS=("${IMAGE_REPO}:${TAG_SHA}" "${IMAGE_REPO}:${TAG_BRANCH}")
if [[ "${BRANCH_RAW}" == "main" ]]; then
  TAGS+=("${IMAGE_REPO}:${TAG_FORK}")
else
  echo "Non-main branch (${BRANCH_RAW:-unknown}): not tagging ${IMAGE_REPO}:${TAG_FORK}"
fi
TAG_ARGS=()
for tag in "${TAGS[@]}"; do
  TAG_ARGS+=(-t "$tag")
done

docker build \
  --load \
  --platform "${PLATFORM}" \
  -f Dockerfile \
  --build-arg "MOLTIS_VERSION=${MOLTIS_VERSION}" \
  --label "org.opencontainers.image.revision=${COMMIT_SHA}" \
  --label "org.opencontainers.image.version=${MOLTIS_VERSION}" \
  "${TAG_ARGS[@]}" \
  .

if [[ -n "${GHCR_TOKEN:-}" && -n "${GHCR_USERNAME:-}" ]]; then
  echo "${GHCR_TOKEN}" | docker login ghcr.io -u "${GHCR_USERNAME}" --password-stdin
elif [[ -f /root/.docker/config.json ]] || [[ -f "${HOME}/.docker/config.json" ]]; then
  echo "Using existing Docker registry credentials"
else
  echo "ERROR: no GHCR credentials."
  echo "The CI guest has no docker CLI. Recreate /root/.docker/config.json from the docker:27-cli image."
  echo "Do not use podman login; it writes a different file."
  echo "Or set Woodpecker secrets GHCR_USERNAME + GHCR_TOKEN (write:packages)."
  exit 1
fi

echo "Pushing to GHCR..."
for tag in "${TAGS[@]}"; do
  docker push "$tag"
done

echo "Published:"
for tag in "${TAGS[@]}"; do
  echo "  ${tag}"
done
echo "NAS pulls ${IMAGE_REPO}:${TAG_FORK} (pull_policy=never; restart podman-moltis after pull)"
