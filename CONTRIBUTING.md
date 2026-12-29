# Changing Smooth-U-Evo

Start with [docs/DESIGN.md](docs/DESIGN.md); it is short and says which rules must hold.
Questions about the code are welcome in `#development` on [Discord](https://discord.gg/ypYdthMUR6); bugs and changes belong here on GitHub.

## Building

[Rust](https://rustup.rs) 1.90 or newer with the `x86_64-pc-windows-msvc` toolchain and the Visual Studio C++ build tools are required on Windows 11 x64.

```powershell
cargo build -p smooth-shell --profile fast
target\fast\smooth.exe --version
```

Use the latest `main` as the base for contributions. To restore the taskbar after an unexpected exit, run `smooth.exe --restore`.

Build and package a release from PowerShell 7:

```powershell
cargo build --release --locked -p smooth-shell
target\release\smooth.exe --version
./scripts/package.ps1
```

The package command creates `out/Smooth-U-Evo.exe` and `out/Smooth-U-Evo-x64.zip`. The ZIP contains only
`Smooth-U-Evo/Smooth-U-Evo.exe`; its executable must match the standalone file.

## Before you send a change

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --keep-going
cargo test --workspace --locked
```

CI treats warnings as errors. Run `cargo fmt --all` to apply formatting before checking again.

- Logic belongs in `core`, with a test. A bug that can be tested gets a test that failed before the fix.
- A change to a view comes with a picture: `smooth --render home out.png`, dark and light, and once with `de` or `ru`, whose texts are
  longer. It also says which texts did not fit.
- Nothing may run while nothing happens. After a change to timers or animations, look at the processor time of an idle copy.
- Anything near the taskbar must survive `taskkill /F` at any moment.
- `unsafe` stays in `platform`, `compose` and the few window files of `shell`, close to the call that needs it.
- Texts of the interface go through `tr("…")`. English is the key; the other languages are files in `crates/core/src/lang/`, one line each.
  A sentence with a value in it is one text with `{}`, never pieces put together, because the order of words differs.
- New dependencies need a reason. There are few on purpose.

## Languages

A better translation is a change to one line in one file, and very welcome. Another language is a copy of `lang/pl.txt` and its name in
`languages!` in `i18n.rs`; the list in the settings, the detection of the language of Windows and `--render` pick it up, and a test checks that the file has
everything the others have. At the top of a file:

- `@tags`: what Windows calls the language, such as `zh-TW|zh-HK`. Only needed when it is not the name of the file.
- `@plural`: how many forms a number has: `one`, `one-other`, `french`, `czech`, `polish` or `east-slavic`. The texts with `one|many` as the key need as many forms.
  The number goes in front, or where a form has `{}`.
- `@long_date`, `@month_year`, `@months` (as in a date), `@months_nominative` (on their own), `@days`, `@days_short`, `@units`.
- `@add_…`: words that are understood when somebody adds an appointment or starts a timer, with commas between them. `@add_short` are those names of days
  that are also ordinary words, `@add_joiners` the words in front of a day or a time ("on", "at"), `@add_at` those of them that only stand before a time.

Look at the result with `smooth --render settings-general out.png de`, and at narrow places such as `quick`, `home`, `settings-bar` and `settings-ai`.
The command names the texts that were cut.

## Making a release

1. Choose a version higher than every published release and write a section `## x.y.z` at the top of [CHANGELOG.md](CHANGELOG.md). It is the text of the release and what people read before they update.
   Use headings, lists and plain sentences; the program shows nothing else.
2. Set the same version in `Cargo.toml`, and run `cargo check` so that `Cargo.lock` follows. Update the README and the relevant user and design guides; keep detailed release notes in the changelog.
3. Run the checks above, build and package locally, then check the executable's version and the ZIP contents.
4. Commit on `main`, create an annotated tag with `git tag -a vx.y.z -m "Smooth-U-Evo x.y.z"`, then run `git push --atomic origin main vx.y.z`.

[The workflow](.github/workflows/release.yml) compares the tag, package version and changelog, tests the workspace, builds Smooth-U-Evo, and publishes the executable, ZIP, `LICENSE` and `SHA256SUMS.txt` with build attestations. Wait for both CI and the release workflow to succeed, then verify the published assets, checksums and latest-release status. To take a release back, delete it on GitHub and publish a higher number: nobody goes back to a lower one.

## Reporting a problem

Say which build of Windows you have (`winver`), how many screens and at what scaling. If Smooth-U-Evo ended by itself,
review `%LOCALAPPDATA%\Smooth-U-Evo\crash.txt` and share only the relevant lines with personal information removed.

## Licence

Contributions to `motion`, `shapes` and `compose` are under MIT or Apache-2.0, at the choice of whoever uses them; everything else is under GPL-3.0.
