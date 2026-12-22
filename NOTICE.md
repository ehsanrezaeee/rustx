# RustX attribution and redistribution

Copyright (c) 2026 ehsanrezaeee. Original RustX code is distributed under the [MIT license](LICENSE). Layout, text, scene, GPU and platform scaffolding continue the RustUI Step 2 project. Third-party components retain their own copyrights and licenses.

Embedded [DejaVu Sans](crates/rustx-engine/assets/FONT-LICENSE.txt) and [Noto Emoji](crates/rustx-engine/assets/NOTO-EMOJI-LICENSE.txt) have separate notices. Before redistributing Insurance Atlas, establish the provenance and redistribution terms of its Vazirmatn font and Iran path data and include the required notices.

## GPUI intake

RustX plans to use [GPUI by Zed Industries](https://github.com/zed-industries/gpui). No GPUI source or binaries are included at this stage. The [Apache-2.0 text](LICENSES/Apache-2.0.txt) is a reference for the planned integration. The original RustX license remains MIT.

The standalone repository's [license file](https://github.com/zed-industries/gpui/blob/main/LICENSE-APACHE) identifies “Copyright 2022 - 2025 Zed Industries, Inc.” Verify this against the exact revision selected for import. Check each crate, source file, shader, patch, font, example asset and transitive dependency for other terms. The [Zed editor repository](https://github.com/zed-industries/zed) contains separately licensed work. Do not infer permission to copy editor code, logos or artwork from GPUI's license.

1. Prefer pinned dependencies. Record the full commit, upstream URL, package versions, features, license expressions, applicable copyright and NOTICE files, affected targets and destination paths here when introducing GPUI. Repeat on upgrades.
2. For copied or adapted code, keep upstream headers and applicable notices. Identify files by upstream path and revision. Add a prominent change notice to each modified file stating that RustX changed it, with the date and summary. Keep Apache-covered portions identifiable. Review the affected package's SPDX expression and license files before publishing. A dependency alone does not require changing the entire workspace license.
3. Review [Apache-2.0 sections 3–6](https://www.apache.org/licenses/LICENSE-2.0) for patent terms, redistribution, contributions and trademarks. Use upstream names for attribution without suggesting endorsement. Resolve unclear provenance, conflicting terms or patent questions with qualified counsel before distributing the affected material.

## Distribution checks

- Inventory the locked dependencies and enabled features for each deliverable, including Git and vendored dependencies. Run `npm run audit:dependencies` for the main workspace and inspect unresolved entries. Review any separate adapter workspace as well. Check upstream repository roots for license and NOTICE files omitted from individual crate archives.
- Include the MIT notice for RustX and the complete Apache-2.0 license with each distribution containing GPUI. Preserve relevant upstream attribution notices in a readable form when an upstream NOTICE exists. Keep applicable copyright, patent, trademark and attribution notices in distributed derivative source. Include separate asset and dependency terms.
- Inspect the actual source archive, CLI SDK, generated project's vendor tree, native package and served Wasm bundle. Test access to the notices in each artifact, including offline copies. A repository link alone does not deliver the license text.
- Check `crates/rustx-cli/build.rs`, `scripts/prepare-cli.mjs` and the scaffolding, web and native packaging paths under `crates/rustx-cli/src/tooling` when enabling GPUI. Add artifact tests before release. The current packaging flows predate GPUI and have not been verified for it.
