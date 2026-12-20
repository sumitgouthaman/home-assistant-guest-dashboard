#!/usr/bin/env bash
# Smoke-test a built HA Guest Dashboards container image in Mock Mode.
#
# Usage: container-smoke-test.sh <image-ref> <expected-version>
#   <image-ref>         Local tag or registry reference (e.g. ghcr.io/owner/image@sha256:...)
#   <expected-version>  Version from guest_dashboards/config.yaml (e.g. 0.2.1)
#
# Used by CI both for PR validation (locally built amd64 image) and to verify
# the pushed multi-arch image natively on amd64 and arm64 before it is tagged
# with the release version.
set -euo pipefail

IMAGE="${1:?usage: $0 <image-ref> <expected-version>}"
VERSION="${2:?usage: $0 <image-ref> <expected-version>}"

echo "Smoke testing ${IMAGE} on $(uname -m), expecting version ${VERSION}"

VER_OUT=$(docker run --rm "$IMAGE" /usr/local/bin/ha-guest-dashboards --version)
echo "Container binary version: ${VER_OUT}"
test "$VER_OUT" = "ha-guest-dashboards ${VERSION}"

CID=$(docker run -d \
  -e MOCK_MODE=true \
  -p 18099:8099 \
  -p 18124:8124 \
  "$IMAGE")
trap 'docker logs "$CID" || true; docker rm -f "$CID" >/dev/null 2>&1 || true' EXIT

for i in $(seq 1 30); do
  if curl -fsS http://127.0.0.1:18099/api/admin/status >/dev/null 2>&1; then
    break
  fi
  if [ "$(docker inspect -f '{{.State.Running}}' "$CID")" != "true" ]; then
    echo "Container exited unexpectedly!"
    exit 1
  fi
  sleep 0.5
done

curl -fsS http://127.0.0.1:18099/api/admin/status | jq -e --arg v "$VERSION" '.mode == "mock" and .ha_connected == true and .version == $v'
curl -fsS http://127.0.0.1:18099/ | grep 'admin' >/dev/null
curl -fsS -H "Host: guest.home.sumitgt.com" http://127.0.0.1:18124/api/guest/dashboard | jq -e '.sections | length > 0'
docker logs "$CID" 2>&1 | grep "HA Guest Dashboards server started" >/dev/null
echo "Container smoke test passed!"
