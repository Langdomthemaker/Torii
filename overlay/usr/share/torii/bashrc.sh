# Torii shell extras. Sourced from /etc/bash.bashrc (interactive shells only).
[ -n "${PS1:-}" ] || return 0

alias ez='termii'
alias ll='ls -lah --color=auto'
alias update='sudo apt update && sudo apt upgrade'

# Friendly (not scary) typo handler: points you at Termii instead of a wall of text.
command_not_found_handle() {
  printf '\033[1;33m"%s" isn'"'"'t a command I know.\033[0m Typo? Hit Tab to autocomplete, or run \033[1;34mtermii\033[0m and find the right one.\n' "$1" >&2
  return 127
}

# Occasional one-line hype when a terminal opens (about 1 in 3 times).
if [ -z "${TORII_GREETED:-}" ] && command -v termii >/dev/null; then
  export TORII_GREETED=1
  if [ $((RANDOM % 3)) -eq 0 ]; then
    printf '\033[1;32mGenius online.\033[0m Blank on a command? Type \033[1;34mtermii\033[0m.\n'
  fi
fi
