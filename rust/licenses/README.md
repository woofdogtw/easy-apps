# The open source licenses

About shows the licenses of what the programs are built from: the crates and the Lucide icons.
Many of those licenses ask for their text and the copyright to be shown with the program.

- `licenses.json`: the list, written by `tools/licenses.py`. Each crate has its licenses, the
  programs and systems that have it (`easyvocabook/linux`, `easyvocabook/windows`, ...), and the
  link to its source. `build.rs` of each program packs it in, and the program shows only its own.
- `about.toml`: the settings of [cargo-about](https://github.com/EmbarkStudios/cargo-about), which
  reads the license files of the crates. `accepted` lists the licenses that may be shown.

## After the dependencies change

The tests fail when `Cargo.lock` has other crates than the list (`is_up_to_date`). Then, in the
`rust` folder:

```sh
cargo install cargo-about --locked   # once; or cargo binstall cargo-about
python3 tools/licenses.py
```

It takes some minutes. To try changes to the tool without waiting each time, add
`--about /tmp/about.json`: what cargo-about finds is kept there and read the next time. If it stops
because of a license that is not in `accepted`, check what that license asks for before adding it.

## What the tool adds and leaves out

- The crates that are only used to build or test the programs are not listed, and neither are the
  crates of this workspace.
- cargo-about also takes licenses from the comments at the top of source files. When a crate has
  license files, the comments of its Rust files are left out, because they repeat its license;
  those of other files, such as the C files that some crates build, are kept without the code.
- The icons are listed as Lucide, with `LICENSE-LUCIDE` of `gpui-kit-assets`, because that crate is
  under Apache-2.0 while the icons are under ISC and MIT.
- `freetype-sys` gets the FreeType License (`freetype2/docs/FTL.TXT`) as well: on Linux it builds
  FreeType into the program when the system has none from 2.12.1 on, as on the Debian 11 of the
  releases, and FreeType asks for credit then.
