# Publishing `airlock-bin` to the AUR

Done by hand after each release, because the package needs the release's checksums
(REL-INST-013). Needs an AUR account with your SSH public key.

1. Copy `PKGBUILD` into a clone of the AUR repo (first time:
   `git clone ssh://aur@aur.archlinux.org/airlock-bin.git`).
2. Set `pkgver` to the release (no `v`), `pkgrel=1`, and replace `@SHA_LINUX_X86_64@` and
   `@SHA_LINUX_AARCH64@` with the SHA-256 of `airlock-x86_64-unknown-linux-musl.tar.gz` and
   `airlock-aarch64-unknown-linux-musl.tar.gz` from the release's `SHA256SUMS`. Verify
   `SHA256SUMS` with minisign first.
3. On an Arch machine or container: `makepkg -si` to check it installs and `airlock version` runs,
   then `makepkg --printsrcinfo > .SRCINFO`.
4. `git add PKGBUILD .SRCINFO && git commit -m "airlock <version>" && git push`.

Users then install with `yay -S airlock-bin` or `paru -S airlock-bin`.
