#!/usr/bin/env bash
# The Torii apt repo's files, minus the signature: builds torii-desktop, then indexes it in out/repo.
# Runs in the build container (`build/podman-build.sh repo`); tools/publish-repo.sh signs + uploads it.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
. "$ROOT/config/distro.conf"
OUT="${OUT:-$ROOT/out}"
bash "$ROOT/build/build-deb.sh"
REPO="$OUT/repo"; rm -rf "$REPO"; mkdir -p "$REPO"
cp "$(ls -t "$OUT"/debs/torii-desktop_*.deb | head -1)" "$REPO/"   # only the newest: installs jump straight to it
cd "$REPO"
apt-ftparchive packages . > Packages
gzip -9kn Packages
apt-ftparchive -o APT::FTPArchive::Release::Origin=Torii -o APT::FTPArchive::Release::Label=Torii \
  -o APT::FTPArchive::Release::Suite=stable -o APT::FTPArchive::Release::Codename=torii \
  -o APT::FTPArchive::Release::Architectures="$ARCH" \
  -o APT::FTPArchive::Release::Description="Torii's own apps and tools" release . > ../Release.tmp
mv ../Release.tmp Release
echo "repo ready (unsigned): $REPO"
