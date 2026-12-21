# Kanivet Workspace preview

This experimental client includes icons, adapted interface elements and an adapted build of the Go services from Kanivet OSS 91f55ce. The SVG paths are extracted by parity/icons.mjs. See LICENSE-Kanivet and LICENSE-Radix. Terminal emulation uses vt100 and vte. See LICENSE-vt100 and LICENSE-vte-MIT.

Rune and rune-kit-core come from anomalyco/rune at 295c17c77be13f6477935de0b390af7b1debc760 (MIT). See LICENSE-Rune.
https://github.com/anomalyco/rune/tree/295c17c77be13f6477935de0b390af7b1debc760

Radix UI icons come from @radix-ui/react-icons 1.3.2 (MIT) via the pinned Kanivet frontend. See LICENSE-Radix.
Terminal rendering uses vt100 0.16.2 (MIT) and vte 0.15.0 (MIT or Apache-2.0).

Kanivet
Copyright (c) 2026 Kanivet contributors
https://github.com/kanivet-ai/kanivet-oss

Original project code is offered under Apache-2.0 and original documentation
prose under CC-BY-4.0, as described in LICENSING.md.
Third-party material retains its own licenses and notices. This file is not an
exhaustive inventory of third-party components.

frontend/public/herdrPrograms.json is the unmodified program catalog from
herdrdev/herdr-app (11ca88ff7f968cf7bb6503b9707893ebb7b53bef), Apache-2.0.
https://github.com/herdrdev/herdr-app/blob/11ca88ff7f968cf7bb6503b9707893ebb7b53bef/defaults/programs.json
Kanivet Desktop includes Herdr Core 0.1.23 (Apache-2.0) from
https://releases.herdr.dev/core/0.1.23/manifest.json. Its license and
third-party notices accompany the executable in resources/herdr-core.
The Codex and Claude Code icons in
frontend/src/components/spaces are from defaults/icons in this revision.
See LICENSES/LICENSE-LobeHub.txt (MIT). Marks belong to their owners.

frontend/src/components/spaces/SymbolsNerdFont-Regular.ttf is the unmodified
Symbols Nerd Font from the same Herdr revision (assets/fonts). Copyright
(c) 2014 Ryan L McIntyre. See LICENSES/SymbolsNerdFont.txt for the MIT license.

The JetBrains Mono variable fonts in frontend/src/components/spaces are
from the same Herdr revision, under the SIL Open Font License 1.1
(LICENSES/OFL-JetBrainsMono.txt). Terminal icon sizing is adapted from
src/terminal.rs and the dark palette from defaults/themes/atom-one-dark.json
in that revision of herdrdev/herdr-app (Apache-2.0).

frontend/src/components/spaces/atom-one-dark.json is the unmodified
defaults/themes/atom-one-dark.json from the same Herdr App revision.
done.pcm and request.pcm are conversions of assets/sounds/done.mp3 and
assets/sounds/request.mp3 from that revision to interleaved stereo S16LE
at 48000 and 44100 Hz respectively (Apache-2.0).

YAML diagnostics use yaml-rust2 0.13.2 (MIT) with arraydeque, hashlink, foldhash and hashbrown. See LICENSE-YAML for the dependency notices.
