# Torii roadmap

## Open decisions
- **Package cleanup pass.** Go through config/packages/*.list line by line and cut.
- Third-party kernel (XanMod / Liquorix) for lower latency: more speed, but a third-party apt repo to maintain.

## Next up
- Secure-Boot-capable live ISO (shim + signed GRUB on the media)
- Real `.deb` packages (`torii-base`, `torii-gaming`, `torii-branding`) and our own apt repo, replacing the overlay copy
- `noatime` on installed filesystems via a Calamares `mount.conf` override
- Opt-in `torii-boost` toggle (e.g. `mitigations=off`) with a clear security warning, off by default
- Final AI-generated Torii logo (branding/LOGO-PROMPT.md)
- Light SDDM login theme to match
- Measure idle RAM / boot time vs Windows, put the numbers in the README
- CI: build the ISO on every change, run a QEMU boot smoke test

## Known risks in v0.1
- ISO build is untested (could fail on a package name or a hook)
- Calamares branding / slideshow are untested against the exact trixie Calamares version
- Hyprland config syntax checked against no specific version; must be tested on the backports Hyprland
- SDDM autologin into Hyprland for the live user is unverified, and so is its removal on the installed system
