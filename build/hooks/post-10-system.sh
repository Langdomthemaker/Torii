#!/bin/bash
# Runs in the chroot AFTER the overlay is copied: identity, locale, services, theming.
set -euo pipefail
. /tmp/distro.conf

# --- locale / time / hostname ---
sed -i "s/^# *${LOCALE_DEFAULT} /${LOCALE_DEFAULT} /" /etc/locale.gen
locale-gen
echo "LANG=${LOCALE_DEFAULT}" > /etc/default/locale
ln -sf "/usr/share/zoneinfo/${TIMEZONE_DEFAULT}" /etc/localtime
echo "${TIMEZONE_DEFAULT}" > /etc/timezone
echo "${HOSTNAME_DEFAULT}" > /etc/hostname
printf '127.0.0.1\tlocalhost\n127.0.1.1\t%s\n::1\t\tlocalhost ip6-localhost ip6-loopback\n' \
  "${HOSTNAME_DEFAULT}" > /etc/hosts

# --- dpkg vendor: Torii, derived from Debian (file comes from the overlay) ---
ln -sf torii /etc/dpkg/origins/default

# --- groups: Debian's gamemode package doesn't create one; Calamares adds every user to it ---
getent group gamemode >/dev/null || groupadd -r gamemode

# --- services ---
for u in NetworkManager bluetooth power-profiles-daemon ufw fstrim.timer unattended-upgrades; do
  systemctl enable "$u" 2>/dev/null || echo "  [warn] could not enable $u"
done
# firewall: deny incoming by default (Debian's ufw default), turned on at boot
sed -i 's/^ENABLED=.*/ENABLED=yes/' /etc/ufw/ufw.conf 2>/dev/null || true

# --- Flathub for Storii: repo file (with its signing key) ships in the overlay, so no download here.
# Its 100+ MB catalog is fetched on the user's machine (Storii does it on first launch), not baked in.
flatpak remote-add --if-not-exists flathub /usr/share/torii/flathub.flatpakrepo

# --- icons: make LOGO=torii in os-release resolve everywhere ---
B=/usr/share/torii/branding
for s in 16 24 32 48 64 128 256 512; do
  install -D -m644 "$B/icons/torii-$s.png" "/usr/share/icons/hicolor/${s}x${s}/apps/torii.png"
done
install -D -m644 "$B/logo.svg" /usr/share/icons/hicolor/scalable/apps/torii.svg
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -qtf /usr/share/icons/hicolor || true
# Torii defaults (90_torii.gschema.override); libglib ships the compiler for its own dpkg trigger
/usr/lib/x86_64-linux-gnu/glib-2.0/glib-compile-schemas /usr/share/glib-2.0/schemas


# --- live session: tty1 logs the live user in by itself, /etc/profile.d/torii-session.sh starts Hyprland.
# No login manager anywhere. Same file torii-autologin writes, so the installer simply replaces it
# (with the one-time Torii Setup account). The user doesn't exist yet: live-config makes it at boot.
mkdir -p /etc/systemd/system/getty@tty1.service.d
printf '[Service]\nExecStart=\nExecStart=-/sbin/agetty -o "-p -f -- \\\\u" --noclear --noissue --skip-login --nonewline --autologin %s %%I $TERM\n' "$LIVE_USER" \
  > /etc/systemd/system/getty@tty1.service.d/torii-autologin.conf
install -d /etc/skel && touch /etc/skel/.hushlogin   # no "last login" text before the desktop

# --- Calamares installer branding ---
CB=/etc/calamares/branding/torii
if [ -d "$CB" ]; then
  cp "$B/icons/torii-256.png" "$CB/logo.png"
  cp "$B/icons/torii-256.png" "$CB/welcome.png"
fi
if [ -f /etc/calamares/settings.conf ]; then
  sed -i 's/^branding:.*/branding: torii/' /etc/calamares/settings.conf
fi
# the menu entry comes from calamares-settings-debian as "Install Debian"
sed -i 's/^Name=Install Debian/Name=Install Torii/; s/^Comment=.*/Comment=Put Torii on this computer/; s|^Exec=.*|Exec=torii-install|' \
  /usr/share/applications/calamares-install-debian.desktop 2>/dev/null || true

# --- shell extras (Termii greeting, friendly typo handler) for every interactive bash ---
grep -q torii/bashrc.sh /etc/bash.bashrc || \
  echo '[ -r /usr/share/torii/bashrc.sh ] && . /usr/share/torii/bashrc.sh' >> /etc/bash.bashrc

# --- snappier boot: don't wait for the network before showing the desktop ---
systemctl mask NetworkManager-wait-online.service 2>/dev/null || true
systemctl enable earlyoom 2>/dev/null || echo "  [warn] could not enable earlyoom"

# --- no surprise background work (a disk/CPU spike mid-game) ---
systemctl mask man-db.timer 2>/dev/null || true        # man index is rebuilt on install anyway
systemctl disable e2scrub_all.timer 2>/dev/null || true  # only for LVM, which Torii doesn't use

