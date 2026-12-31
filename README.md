# GlyphBend

GlyphBend (字塑) is a planned offline font editor for fine-tuning existing typefaces. The goal is to let you adjust a design, compare it with the original in real text, and export an installable font.

**Status** — Planning. This repository contains project documentation only. There is no runnable build yet.

## First milestone

The first prototype will focus on one complete editing workflow.

1. Open a local TrueType font and inspect its glyphs and metrics.
2. Adjust width and slant while comparing the original and edited text side by side.
3. Save the settings in a `.gbend` project and reopen it to reproduce the preview.
4. Export a new TTF file, reopen it, and compare its outlines and spacing with the preview. Keep the source font untouched.

Use a font whose license permits the intended edits and distribution.

## Design direction

A reusable Rust core will handle font data and geometry. The desktop editor will provide interactive controls and GPU-accelerated previews. The core editing workflow should work offline without AI services.

Longer-term goals include variable font controls, script-specific adjustments, and style blending for compatible glyphs. Format and script support will be documented as each workflow is tested.

## Development

`main` holds stable snapshots. Work in progress lives on `dev`. The [development guide](AGENTS.md) is written in Chinese.
