#!/usr/bin/env bash
# Copyright 2026 opendal-contrib authors
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

image="treeverse/lakefs:1.89.1"
container="opendal-lakefs-test-$$-${RANDOM}"
port="$(python3 - <<'PY'
import socket

sock = socket.socket()
sock.bind(("127.0.0.1", 0))
print(sock.getsockname()[1])
sock.close()
PY
)"
state_dir="$(mktemp -d)"
log="${state_dir}/lakefs.log"

cleanup() {
    docker rm -f "${container}" >/dev/null 2>&1 || true
    rm -rf "${state_dir}"
}
trap cleanup EXIT

docker run -d --rm --name "${container}" --network host \
    -e LAKEFS_LISTEN_ADDRESS="127.0.0.1:${port}" \
    -e LAKEFS_STATS_ENABLED=false \
    -e LAKEFS_SECURITY_CHECK_LATEST_VERSION=false \
    -e LAKEFS_EMAIL_SUBSCRIPTION_ENABLED=false \
    "${image}" run --quickstart >/dev/null

healthy=false
for _ in $(seq 1 60); do
    if curl -fsS --max-time 2 "http://127.0.0.1:${port}/_health" >/dev/null 2>&1; then
        healthy=true
        break
    fi
    if ! docker inspect "${container}" >/dev/null 2>&1; then
        echo "lakeFS container exited before becoming healthy" >&2
        docker logs "${container}" >&2 || true
        exit 1
    fi
    sleep 1
done
if [ "${healthy}" != true ]; then
    echo "lakeFS did not become healthy on 127.0.0.1:${port}" >&2
    docker logs "${container}" >&2 || true
    exit 1
fi

docker logs "${container}" >"${log}" 2>&1
access_key="$(sed -n 's/^.*Access Key ID *: *//p' "${log}" | head -n 1 | tr -d '\r')"
secret_key="$(sed -n 's/^.*Secret Access Key *: *//p' "${log}" | head -n 1 | tr -d '\r')"
if [ -z "${access_key}" ] || [ -z "${secret_key}" ]; then
    echo "failed to read quickstart credentials from lakeFS startup output" >&2
    exit 1
fi

export OPENDAL_LAKEFS_ENDPOINT="http://127.0.0.1:${port}"
export OPENDAL_LAKEFS_USERNAME="${access_key}"
export OPENDAL_LAKEFS_PASSWORD="${secret_key}"
cargo test --test lakefs -- --ignored
