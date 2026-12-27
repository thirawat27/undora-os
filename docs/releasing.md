# Updates and releases

Installed systems get two kinds of updates through `apt` and the app store, in one step:

- everything from Debian, as before
- two packages from our own `apt` repository on GitHub Pages, each with versions of its own:
  - `undora-desktop`: [Plumora](https://github.com/thirawat27/plumora), the desktop, the `undora` command with its tools, the look, and the settings of our session. It must
    not change anything for other desktops, because any Debian 13 can have it.
  - `undora`: the rest, which makes the computer Undora OS: restore points, the start, the login screen, the console, the
    firewall. `apt` does not remove it by accident.

A plain Debian learns of the repository from a third, small package, `undora-archive-keyring`: the key and the source.
*Publish updates* makes it with `tools/make-setup-package.sh`, offers it as `undora-setup.deb`, and puts it into the
repository. When the key or the address changes, raise the version in that script.

The build fails if a file is in both packages. When a file moves from one package to the other after a release, the package that gets it needs
`Replaces: <the other> (<< <this version>)` and the same as `Breaks`. `undora` is protected, and `dpkg` may refuse to
deconfigure it for a `Breaks`: try such an update with the packages of the last release first.

`undora-desktop` already has `Breaks: undora (<< 0.2.0~)`, so that the command never hands over to a program that
is not there yet: see [What Plumora asks of the system](https://github.com/thirawat27/plumora/blob/main/docs/plumora.md). `apt` puts the two in the right order by itself. Only
who updates with `dpkg --install` has to name the file of `undora` first.

Every update makes a restore point first. If the system then does not reach the desktop, it goes back by itself.

## Once: the signing key and GitHub Pages

Only the owner of the repository can do this, and it has to be done before the first tag. Until then the release stops at
its first step, and an image has no source for updates of Undora.

`apt` accepts an update only if it was signed with this key. Whoever has the secret part can change every installed
Undora, and without it nobody can update them any more.

1. **Make the key** on your own computer, in the folder of the project, in Debian (on Windows: in WSL). It gets a folder of
   its own, and no passphrase, because on GitHub nobody is there to type one:

   ```sh
   export GNUPGHOME=~/undora-key
   mkdir -m 700 "$GNUPGHOME"
   gpg --batch --passphrase '' --quick-generate-key "Undora OS archive" ed25519 sign never
   gpg --armor --export "Undora OS archive" > image/package/undora-archive-keyring.asc
   (umask 077 && gpg --armor --export-secret-keys "Undora OS archive" > "$GNUPGHOME/undora-secret-key.asc")
   ```

2. **Compare them.** Both commands must show the same fingerprint, and the first one `pub`, not `sec`:

   ```sh
   gpg --show-keys image/package/undora-archive-keyring.asc
   gpg --show-keys ~/undora-key/undora-secret-key.asc
   ```

3. **Commit the public part**, `image/package/undora-archive-keyring.asc`, and nothing else of this. It goes into the
   package `undora`, and a release is only published if it was signed with it.
4. **Turn on Pages:** on GitHub, *Settings → Pages → Build and deployment → Source: GitHub Actions*. The address has to stay
   `https://thirawat27.github.io/undora-os`, which `image/package/undora.sources` names.
5. **Say who may publish:** *Settings → Environments → github-pages* (make it with *New environment* if it is not there). Under
   *Deployment branches and tags* choose *Selected branches and tags*, and allow the branch `main` and the tags `v*`. Without the
   tags, GitHub refuses to publish a release.
6. **Store the secret** in the same place, under *Environment secrets → Add environment secret*: the name is
   `UNDORA_SIGNING_KEY`, the value is everything in `undora-secret-key.asc`. There, only what may publish can read it. With
   `gh` it is:

   ```sh
   gh secret set UNDORA_SIGNING_KEY --env github-pages < ~/undora-key/undora-secret-key.asc
   ```

7. **Make the empty repository:** push the public part, then start "Publish updates" under *Actions* with *Run workflow*. From
   now on every new image asks this address for updates, and `apt update` fails in it, also in the checks, until something
   is there.
8. **Put the secret part away:** copy `undora-secret-key.asc` to a place that is offline, for example a USB stick in a
   drawer, and look at the copy once. Then delete the folder with `rm -r ~/undora-key`. Never commit it.

## Each release

1. Release Plumora first, if the desktop has changed. Then write the commit of that release into both lines of `Cargo.toml`
   that name Plumora, and run `cargo update -p undora-shared -p undora-words`. The release takes the desktop from there.
   A desktop that is not released yet has a version such as `0.2.0-dev`; do not publish it.
2. Set `version` in `Cargo.toml`, and describe the version in `CHANGELOG.md` under the same number.
   Write the newest 6.12 of `trixie-security` into `image/package/spare-kernel`, as `apt-cache policy` shows it in the name
   of `linux-image-6.12…`: installed systems get their spare kernel through this.
3. Run all checks on your own computer, and push. If you could not run them there, wait until CI is green: a tag whose
   checks fail makes no draft, but it has to be taken back.
4. Push a tag: `git tag v0.1.0`, then `git push origin v0.1.0`.
5. GitHub runs all checks again and builds the images for amd64 and arm64 beside them. If both succeed, it leaves a **draft** with the images, the
   ISO for amd64, the packages and `SHA256SUMS`. Only the image for amd64 was started and checked there; try the other one on a computer with
   ARM64, or at least run `cargo undora test system arm64`, which emulates one.
6. Try the ISO and the image. Then publish the draft. Only now do installed systems get the update.
7. Wait for "Publish updates" under *Actions*. It puts both packages of the last three releases, for both architectures, into
   the repository, signs it, and then asks `apt` on both architectures for the new version. If it fails, repair the cause and
   start it again with *Run workflow*.

"Publish updates" then also makes the [image for containers](installing.md#in-a-container), `ghcr.io/thirawat27/undora-os`, for both
architectures and checks what anybody can download. To give it the updates that Debian has made since, start "Container" by hand.

To rehearse a release, start "Release" under *Actions* with *Run workflow*. It checks and builds everything, and makes no draft.

A pre-release can be downloaded, but it does not go into the `apt` repository.

## An ISO

`tools/make-iso.sh` makes an ISO out of the image of `cargo undora release`, for USB sticks and virtual machines. It has
only been tested in virtual machines. The release on GitHub has the one for amd64. To make one yourself: it runs in Debian (on Windows: in WSL), in the folder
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

## The web page

`https://thirawat27.github.io/undora-os/` is the folder `web/`, in English, with a button for Thai. `tools/make-site.sh` adds the logo, the
icons and the pictures of `docs/screenshots` that it names, and *Publish updates* puts it beside the `apt` repository. After a
change in `web/`, start that workflow by hand. The page offers a download only when there is a release. To look at it first:

```sh
sh tools/make-site.sh /tmp/site
python3 -m http.server --directory /tmp/site
```

## Limits

- GitHub Pages: 1 GB in total and about 100 GB of downloads a month. The repository keeps the packages of the last three
  releases, for both architectures.
- GitHub Releases: less than 2 GB for each file, which is why the image is compressed. The ISO is packed
  inside, and a ZIP around it would save only about 2 %.
