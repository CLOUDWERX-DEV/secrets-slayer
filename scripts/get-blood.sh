#!/bin/sh
# Installs the Blood version this was made with, and a clang that's new enough for it. For GitHub's machines.
set -eu
version=0.0.24
if [ "$(uname)" = Linux ]; then
  curl -fsSL --retry 6 --retry-all-errors https://apt.llvm.org/llvm.sh -o /tmp/llvm.sh
  sudo bash /tmp/llvm.sh 18
  sudo ln -sf /usr/bin/clang-18 /usr/local/bin/clang
  sudo ln -sf /usr/bin/ld.lld-18 /usr/local/bin/ld.lld
fi
curl -fsSL --retry 6 --retry-all-errors "https://github.com/anomalyco/blood/raw/v$version/tools/install/install.sh" -o /tmp/blood.sh
sh /tmp/blood.sh --version "$version"
echo "$HOME/.blood/bin" >> "$GITHUB_PATH"
