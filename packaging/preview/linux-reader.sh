#!/usr/bin/env bash
# Stage verified inputs only on the disposable build runner. A source build
# without the SDK still supports Tesseract and never tries to fetch a model.
set -euo pipefail
[[ ${LAB_RUNNER:-} == github-hosted && ${RUNNER_OS:-} == Linux ]]
sdk="$RUNNER_TEMP/reader"
mkdir -p "$sdk"
archive=onnxruntime-linux-x64-1.32.0.tgz
curl -fsSL --proto '=https' --proto-redir '=https' --max-time 180 --retry 3 \
    "https://github.com/microsoft/onnxruntime/releases/download/v1.32.0/$archive" -o "$sdk/$archive"
(cd "$sdk" && echo "bb169b7e374731730d2ae406fb39de7be4b315f413a9132efe896261c31bb503  $archive" | sha256sum -c -)
tar -xzf "$sdk/$archive" -C "$sdk" --strip-components=1
test -s "$sdk/include/onnxruntime_c_api.h"
test -s "$sdk/ThirdPartyNotices.txt"
pwsh -NoProfile -File scripts/Get-OcrModel.ps1 -Output "$sdk/model"
echo "OXPIN_ORT_INCLUDE=$sdk/include" >> "$GITHUB_ENV"
