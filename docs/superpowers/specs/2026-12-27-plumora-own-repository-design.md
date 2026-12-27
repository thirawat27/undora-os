# Plumora in a repository of its own (0.2)

Date: 2026-12-27. State: the owner has chosen way A on 2026-12-27, and steps 1 and 2 are done. The repository is
there with a page of pictures. Its code, which is steps 3 to 5, has not moved yet.

## What it is for

Plumora, the desktop, can be changed, tested and released without building the whole system, and somebody who uses it on a
plain Debian finds one project for it. For people who have Undora already nothing changes: the packages `undora` and
`undora-desktop`, the commands and the address of the `apt` repository stay.

## How it was before step 1

| | Fact |
|---|---|
| Desktop | `crates/undora-desktop`, `crates/undora-words`, `image/labwc`, and the files of the package `undora-desktop` (32 lines in `image/package/contents`; 39 belong to `undora`) |
| The `undora` command | One program of 12,000 lines in the package `undora-desktop`. It holds the tools of the desktop and everything of the system |
| Calls | The desktop starts about 25 different `undora …` commands. Some are its own tools (`picture`, `record`, `color`, `draw`, `copy-text`, `fix-typing`, `language`, `input`, `sound`), others belong to the system (`doctor`, `security`, `people`, `try`, `ai`, `as-admin …`) |
| Who is there | `/usr/share/undora/system` tells the desktop that the whole system is there |

So the repository cannot be cut along folders: the cut goes through the command `undora`.

## Ways to cut the command

| | Way | Good | Bad |
|---|---|---|---|
| **A** | `undora` stays in the package of the desktop and keeps its own tools. What it does not know, it hands to `/usr/libexec/undora-system` of the package `undora` | No file moves between packages, so an update cannot break on it. Every command stays as it is | Two programs instead of one, about 2 MB more |
| B | `undora` goes to the package `undora`; the tools become commands of `undora-desktop` | Clean names | A file changes its package, for which `dpkg` needs `Breaks` and `Replaces` against a protected package. `undora picture` ends on a plain Debian |
| C | Everything stays in one program, which both repositories build from a shared crate | Little work at first | Every change of a tool needs both repositories, which is what the split should end |

**Chosen by the owner on 2026-12-27: A.** Measured on that day for x86-64: one program of 3.3 MB became two of 1.5 MB and
3.1 MB.

## Steps

Each one is a commit of its own that passes all checks, so that it can be stopped after any of them.

1. **Done. Cut the command here first**, in way A, as two crates: `undora` with the tools, and `undora-system`. What both
   need (`run`, `dialog`) becomes a small crate, `undora-shared`. The helps of both are shown together: for now it is one
   text in that crate, so that not a letter of it changes. With two repositories each side needs its own part.
2. **Done. Write the contract down** in [docs/plumora.md](../../plumora.md): which commands of the system the desktop calls,
   what they answer, and what it does without them. `tools/check-desktop-package.sh` calls the command without
   `undora-system`; that is the plain Debian of today.
3. **Make the new repository** out of a copy of this one with the history of the parts that move (`git filter-repo` on a
   copy; the history here is not rewritten). It gets its own CI: lints, tests, the package, and an installation on a
   plain Debian.
4. **The image takes Plumora as a package** with a fixed version and its SHA-256 in `image/plumora`, as it does with the
   sources of labwc. All 23 checks stay here. For work on both, a local package can be given instead.
5. **Remove the moved parts here.** The `apt` repository on GitHub Pages stays here and also offers the packages of Plumora.

## Versions

Plumora counts its own versions, beginning with 0.2.0. Its package may ask for `undora (>= …)` only as `Breaks` against
older ones, never as `Depends`: it has to work without the system.

## Way back

- Steps 1 and 2 are good in themselves, also if the repositories stay together.
- Until step 5 everything is still here. After it, one `git revert` brings the parts back, and `image/plumora` goes away.
- For installed computers a higher version undoes a bad one, as always.

## What the owner decides

1. ~~Way A, B or C.~~ A, on 2026-12-27.
2. ~~The name of the repository.~~ [`thirawat27/plumora`](https://github.com/thirawat27/plumora), public, with the same license, on
   2026-12-27. It has a page with pictures so far; the code comes with step 3.
