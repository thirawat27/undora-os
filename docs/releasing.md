# Updates and releases

Installed systems get two kinds of updates through `apt` and the app store, in one step:

- everything from Debian, as before
- two packages from our own `apt` repository on GitHub Pages, always with the same version:
  - `undora-desktop`: the desktop, the `undora` command, the look, and the settings of our session. It must not change
    anything for other desktops, because any Debian 13 can have it.
  - `undora`: the rest, which makes the computer Undora OS: restore points, the start, the login screen, the console, the
    firewall. `apt` does not remove it by accident.

The list `image/package/contents` says which file belongs to which package. The build fails if a file is in no line or in
two. When a file moves from one package to the other after a release, the package that gets it needs
`Replaces: <the other> (<< <this version>)` and the same as `Breaks`. `undora` is protected, and `dpkg` may refuse to
deconfigure it for a `Breaks`: try such an update with the packages of the last release first.

Every update makes a restore point first. If the system then does not reach the desktop, it goes back by itself.

## Once: the signing key

`apt` accepts an update only if it was signed with this key. Whoever has the secret part can change every installed
Undora, and without it nobody can update them any more. Make it yourself, on your own computer:

```sh
gpg --quick-generate-key "Undora OS archive" ed25519 sign never
gpg --armor --export "Undora OS archive" > image/package/undora-archive-keyring.asc
gpg --armor --export-secret-keys "Undora OS archive" > undora-secret-key.asc
gh secret set UNDORA_SIGNING_KEY < undora-secret-key.asc
```

`UNDORA_SIGNING_KEY` must be a key without a passphrase, because nobody is there to type one. Keep
`undora-secret-key.asc` offline, for example on a USB stick in a drawer, and delete it from the computer. Never commit
it. The file in `image/package` is the public part and belongs into the source code.

On GitHub, choose *Settings → Pages → Source: GitHub Actions*, and in *Settings → Environments → github-pages* allow
the tags `v*`.

## Each release

1. Set `version` in `Cargo.toml`, and describe the version in `CHANGELOG.md` under the same number.
2. Push, and wait until CI is green.
3. Push a tag: `git tag v0.1.0`, then `git push origin v0.1.0`.
4. GitHub runs all checks again, builds the images for amd64 and arm64 and leaves a **draft** with the images, the
   packages and `SHA256SUMS`. Only the image for amd64 was started and checked; try the other one on a computer with ARM64.
5. Try the image. Then publish the draft. Only now do installed systems get the update.

A pre-release can be downloaded, but it does not go into the `apt` repository.

## An ISO

`tools/make-iso.sh` makes an ISO out of the image of `cargo undora release`, for USB sticks and virtual machines. It has
only been tested in virtual machines, and the release on GitHub does not make one. It runs in Debian (on Windows: in WSL), in the folder
of the project, with the rights of root and with a connection to the internet:

```sh
sudo apt install --no-install-recommends squashfs-tools xorriso mtools dosfstools
sudo sh tools/make-iso.sh ~/.cache/undora/release/undora.raw ~/undora.iso
```

- It refuses the image of `cargo undora build`, in which anybody could log in as `root`.
- The ISO holds the system packed and read-only. `live-boot` of Debian starts it and keeps all changes in the memory. It
  is only in the ISO, not in the installed system.
- The start is that of the image: shim and systemd-boot, both signed, for UEFI only.
- The start menu has a second entry, "Undora OS without the desktop".
- `undora.iso.sha256` is written beside it.

The one for ARM64 is made in the same way out of `~/.cache/undora/arm64/release/undora.raw`, best on a computer with ARM64:
elsewhere it needs `qemu-user-binfmt`, because it installs `live-boot` into a copy of the system.

[Install Undora OS](installing.md) says how to use it.

## Going back

- On one computer: `undora restore-point list` and `undora restore-point restore <number>`.
- For everybody: publish a version with a higher number that undoes the change. `apt` never goes back to a lower one by
  itself.

## Limits

- GitHub Pages: 1 GB in total and about 100 GB of downloads a month. The repository keeps the packages of the last three
  releases, for both architectures.
- GitHub Releases: less than 2 GB for each file, which is why the image is compressed.
