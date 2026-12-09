#!/usr/bin/env bash
# Ship a Torii update: build torii-desktop, sign the repo with the Torii key, upload it to GitHub Pages.
# Every installed Torii then gets it with torii-update, or overnight on its own (unattended-upgrades).
#   tools/publish-repo.sh             build + sign + upload
#   tools/publish-repo.sh --no-build  sign + upload what's already in out/repo
# The private key lives in ~/.local/share/torii-repo, never in git. BACK IT UP: without it, installed PCs
# can't check (so won't take) new updates until each one gets a new key by hand.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export GNUPGHOME="${TORII_REPO_GNUPG:-$HOME/.local/share/torii-repo/gnupg}"
KEY=7765AE65CB8DDA87388F8FFADDF29D68D4B3A716
KEYRING="$ROOT/overlay/usr/share/keyrings/torii-archive-keyring.gpg"
SLUG=Langdomthemaker/Torii
die() { printf '\033[1;31mERROR: %s\033[0m\n' "$*" >&2; exit 1; }

[ "${1:-}" = --no-build ] || "$ROOT/build/podman-build.sh" repo
R="$ROOT/out/repo"
[ -f "$R/Release" ] && ls "$R"/torii-desktop_*.deb >/dev/null 2>&1 || die "no repo in $R (build it first)"
# installs trust only the key shipped in torii-desktop: signing with any other key would strand them
cmp -s <(gpg --export "$KEY") "$KEYRING" || die "the signing key doesn't match $KEYRING"

gpg --batch --yes --local-user "$KEY" --clearsign -o "$R/InRelease" "$R/Release"
gpg --batch --yes --local-user "$KEY" --armor --detach-sign -o "$R/Release.gpg" "$R/Release"
gpgv --keyring "$KEYRING" "$R/InRelease" 2>/dev/null || die "the signature doesn't verify"
cp "$KEYRING" "$R/torii-archive-keyring.gpg"
DEB="$(basename "$(ls "$R"/torii-desktop_*.deb)")"
# the front page: Torii's site (download + gallery) from tools/site; the repo files sit next to it, unlinked
cp -a "$ROOT/tools/site/." "$R/"
# made before this source existed? the one manual step, kept on its own page
cat > "$R/updates.html" <<HTML
<!DOCTYPE html><meta charset="utf-8"><title>Torii updates</title>
<p>Torii PCs read this update source on their own; there's nothing to do here.</p>
<p>Installed Torii before updates existed? Download <a href="$DEB">$DEB</a>, run
<code>sudo apt install ./$DEB</code> once, and updates come by themselves after that.</p>
HTML
touch "$R/.nojekyll"

# upload: one fresh commit on gh-pages, force-pushed, so old packages aren't kept and the repo never grows
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
cp -a "$R/." "$T/"
git -C "$T" init -q -b gh-pages
git -C "$T" add -A
git -C "$T" -c user.name=Langdomthemaker -c user.email=Langdomthemaker@users.noreply.github.com \
  commit -qm "Torii repo: ${DEB%.deb}" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
git -C "$T" push -qf "https://github.com/$SLUG.git" gh-pages
# GitHub Pages: usually switches itself on for a new gh-pages branch; if not, turn it on (once)
gh api "repos/$SLUG/pages" >/dev/null 2>&1 ||
  gh api -X POST "repos/$SLUG/pages" -f "source[branch]=gh-pages" -f "source[path]=/" >/dev/null 2>&1 || true
gh api "repos/$SLUG/pages" >/dev/null 2>&1 || die "GitHub Pages isn't on for $SLUG (Settings > Pages > gh-pages)"
echo "Published ${DEB%.deb}: https://langdomthemaker.github.io/Torii/ (GitHub takes a minute or two to serve it)"
