# Third-party notices

Triceratops itself is MIT licensed (`LICENSE`). It includes, links to or is built with the
following software; the licence texts are in the `licenses/` folder, which is copied into the
AppImage (`usr/share/licenses/triceratops/`) and the Windows zip (`licenses\`).

| Component | Used for | Licence | Files |
|-----------|----------|---------|-------|
| openNURBS 8 (Robert McNeel & Associates), vendored in `third_party/opennurbs` | reading and writing `.3dm` files | the openNURBS licence (not MIT): free to use and redistribute with its copyright notice and disclaimer | `licenses/opennurbs-LICENSE` |
| zlib, bundled with openNURBS in `third_party/opennurbs/zlib` | compression inside openNURBS | zlib licence (the notice is in each source file) | |
| solidcore (`solidcore-ops`, `-record`, `-step`, `-tess`), a Rust port of parts of NVIDIA's USD BRep | exact solids and Booleans (`crates/kernel`) | Apache-2.0, with a NOTICE and an ATTRIBUTION file | `licenses/solidcore-*` |
| cadcraft (`cadcraft-io`, `-doc`, `-geom`, `-color`, `-constraints`, `-fonts`) | file formats, constraints, fonts | MIT or Apache-2.0 | `licenses/cadcraft-*` |
| Rust crates (egui, wgpu, glam, serde, flate2, image, ...) | the application | MIT and/or Apache-2.0 and other permissive licences, per crate | `cargo tree` and each crate's repository |

`docs/RELEASING.md` lists checking this file when a dependency is added.
