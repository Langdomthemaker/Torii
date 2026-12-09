# Torii: logging in on tty1 (auto-login, see torii-autologin) starts the desktop right away.
# Other ttys (Ctrl+Alt+F2...) stay plain text consoles for repairs.
if [ "$(tty)" = /dev/tty1 ] && [ -z "$WAYLAND_DISPLAY" ] && [ -z "$DISPLAY" ] && command -v start-hyprland >/dev/null; then
  trap exit INT QUIT TSTP   # Ctrl+C during auto-login logs out (a handler, not ignore: that would carry into the desktop)
  export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=Hyprland XDG_SESSION_DESKTOP=Hyprland
  exec start-hyprland >/dev/null 2>&1
fi
