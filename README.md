# <img src="assets/glyphbend.svg" width="48" height="48" align="absmiddle" alt=""> GlyphBend

**An offline type editor for Windows.** Start with an open font, adjust its proportions, edit individual outlines, compare styles, and export a font you can use outside the editor.

![GlyphBend editor](docs/editor.png)

## Try it

Download the Windows x64 ZIP from [Releases](https://github.com/vsvnakers/GlyphBend/releases), extract it, and double-click **GlyphBend.exe**. You can also [build from source](#build). By default, the editor uses a dedicated Edge or Chrome app window. The Rust process listens on a random loopback port and exits after several minutes without a client. Font processing stays on the machine.

1. Drag [InkMotion.gbend](examples/InkMotion.gbend) into the editor for a Chinese display face. Try [Editorial.gbend](examples/Editorial.gbend) for a variable serif or [MonoGrid.gbend](examples/MonoGrid.gbend) for code.
2. Type into the field below the canvas. Drag a slider or enter a number. Double-click a parameter row to reset it. Press **C** to compare, **G** for guides, and **Ctrl+0** to fit.
3. Double-click a glyph card to edit its outline. Turn corner rounding off before moving points. Use the mouse wheel to zoom and drag the canvas to pan.
4. Save a project with **Ctrl+S**. Projects refer to source fingerprints and do not contain font binaries. Keep original files available. Reopen with **Ctrl+O**.
5. Check the generated TTF at several sizes and use **Ctrl+E** to export under a new name. Files go to the app browser's download location.

### New in v0.1.2

- Select a reference from the local results, then use the matching command in the blend panel. Compare the current design, proposed geometry and reference at the same scale. The reported change measures geometric error over the sampled glyphs. Inspect fine details before applying. Undo restores the previous parameters.
- Use the star beside the font library to group and tag favorites. Use the canvas warning button to highlight possible issues. Proof the generated TTF at several sizes or in web, poster, phone and code layouts.
- Save a checkpoint in Recent Projects. A new save also archives the previous recent snapshot when it changes. The local timeline retains 24 snapshots in total. Recovering one opens an unsaved copy.
- Local search reuses a disk index of installed font features, including sampled characters. Clear it from settings. Original font binaries stay outside the index.
- The optional Windows host uses WinForms and WebView2. Enable it in settings or start with `--native`. It requires the WebView2 runtime and the x64 loader plus managed Core and WinForms controls under `%ProgramFiles%\GlyphBend\WebView2` or the supported Office Power Query installation. The app falls back to a separate browser window if the host fails to initialize. Building the host requires the .NET Framework x64 compiler. No Microsoft controls are redistributed.

- Press **Ctrl+Shift+O** to recover drafts and open recent projects. The app keeps drafts, up to ten recent project snapshots and preferences under %LOCALAPPDATA%\GlyphBend. These include sample text and font identifiers. Remove private records from the list when finished.
- Saving a project opens a file picker where supported. If the app requests a download instead, verify the file before confirming. Keep the source and any reference font available for recovery.
- Drop two to four fonts together to compare them, or press **Ctrl+Shift+C**. Change shortcuts and the interface theme in settings.
- Before export, review the current text for missing glyphs, overlapping bounds and possible outline issues. This check samples curves and may miss defects. Recheck the exported font in your target application.

## Capabilities and boundaries

| Area | Current implementation |
| --- | --- |
| Input | TTF, OTF, TTC face selection, WOFF and optional WOFF2. Existing variation axes can be instantiated. |
| Editing | Width, height, slant, tracking, geometric weight, contrast, rounding, center and flare adjustments. Per-script transforms, glyph overrides, quadratic points, handles and manual kerning pairs. |
| Reference | Search included and installed fonts by shared glyph features. Fit proportions, or interpolate compatible outlines at your own discretion. Review each result before use. |
| Output | Static TTF, CFF OTF, WOFF, optional WOFF2, a new single-axis variable TTF, a Light/Regular/Bold family with shared typographic naming and separate weight files, SVG outlines, presets and projects. |
| Assistance | Local keyword rules and image density estimates. No generative model or cloud service is included. |

GlyphBend targets **horizontal display type**. Static family export uses the source weight axis at 300, 400 and 700 if it covers that span. Other sources use geometric weight changes. Preview and export support common horizontal kerning from PairPos formats 1 and 2 (first glyph XAdvance with optional variation deltas). Manual pair values override those adjustments. Script-specific positioning, mark filtering, contextual positioning and variation of kerning along the newly generated width axis are outside this subset.

The writer preserves glyph order and the character map, expands components, reconstructs horizontal metrics and drops hint programs, original variation data, advanced layout and vertical tables. Cubic outlines go through a quadratic approximation. The editor's outline view does not perform complex shaping. Color fonts and bitmap-only designs have limited or no support. Check language coverage, collisions, licensing, naming and application compatibility before distribution.

The [nine bundled font families](samples/README.md) include their upstream OFL notices. Installed or imported fonts retain their own licensing conditions. Access to a local font does not establish permission to modify or redistribute it.

## Build

Use a current Rust toolchain for Windows x64 with MSVC and a Windows SDK. The tested toolchain was Rust 1.96.0. Edge or Chrome renders the interface.

```powershell
cargo build --release --locked
.\target\release\GlyphBend.exe
```

The core formats are native. WOFF2 additionally uses Python 3, FontTools and Brotli. The bridge also recognizes the Brotli libraries in a standard Git for Windows installation. Use a Python environment available to the application. To include FontTools in a local build, run the following before compiling.

```powershell
python -m pip install fonttools==4.62.1 brotli
python tools/build_bridge.py
cargo build --release --locked
```

## Command line

```powershell
$gb = ".\target\release\GlyphBend.exe"
& $gb inspect samples/zcoolkuaile/sample.ttf
& $gb preview samples/zcoolkuaile/sample.ttf examples/InkMotion.gbend "字塑"
& $gb export samples/zcoolkuaile/sample.ttf examples/InkMotion.gbend InkMotion.ttf
& $gb --serve
```

For a blended project, append the reference file after the output path. Choose a new target with a .ttf, .vf.ttf, .otf, .woff or .woff2 extension. Existing files are never overwritten by the CLI. In PowerShell, pipe console output to `Out-Host` if the GUI executable returns control before printing. The `--serve` mode prints a local URL without opening a window.

## Verification

```powershell
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
cargo test --release --locked
python tests/roundtrip.py
python tests/quality.py
python tests/workflow.py
python tests/latency.py
node tests/ui.mjs
```

The format suite requires FontTools and the WOFF2 bridge. The UI test uses Node 24 and an isolated headless Edge process. Set `GB_CHROME` to override the browser executable.

Development takes place on `dev`. Commits are written in English. See the [Chinese development notes](docs/implementation.zh-CN.md) and [roadmap](https://github.com/vsvnakers/GlyphBend/blob/dev/docs/development-plan.zh-CN.md) for measurements and remaining work.
