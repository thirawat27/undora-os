# An experiment: a compositor on Smithay

A small Wayland compositor in Rust on [Smithay](https://github.com/Smithay/smithay) 0.7.1. It opens a window in another
session and shows one program in it, which gets the keyboard and the pointer. The session ends with that program.

It is **not a part of Undora OS**, which uses labwc. This folder is a workspace of its own, so no build, image or package of
Undora contains it. Why it exists, what it has cost and what comes next is in
[the design of the next Plumora](../../docs/superpowers/specs/2026-12-27-plumora-next-design.md).

## Run it

On Debian 13, in a session with Wayland or X11, with Rust 1.92 or newer, `gcc`, `libxkbcommon-dev` and the libraries it opens while it runs
(`libegl1`, `libgles2`, `libwayland-client0`, `libwayland-egl1`):

```sh
cargo run --release -- foot
```

Every window is as large as the screen, and the last one is on top. Closing the outer window ends everything.

## Check it

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                                          # a program talks to the compositor, without a screen
sh tests/nested.sh target/release/undora-compositor # needs labwc, foot, wtype, wlrctl and grim
```

The last one starts a labwc without a screen, the experiment in it, and a terminal in that. The terminal becomes red, green
after a key and blue after a click, and the check reads these colors from pictures of the outer screen.

## What it cannot do

- Programs that draw with OpenGL or Vulkan get no memory of the graphics card, so they have to draw without it.
- Windows cannot be moved or made smaller, and nothing draws a title bar for a program that has none.
- A menu does not close with a click beside it.
- No scaling, no touch, no X11 programs, no clipboard for programs without the focus, no bar.
- The keyboard always has the American layout, unless `XKB_DEFAULT_LAYOUT` says something else.

## License

GPL-3.0-only, as all of Undora OS. The answers to the protocols, the way of the input and the drawing follow the example
`smallvil` of Smithay 0.7.1, which has the MIT license: see [LICENSE-smithay](LICENSE-smithay).
