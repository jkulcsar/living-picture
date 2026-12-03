# Importing CAD files: research

*Research pass of 2026-12-03, made for the requirement "it is important to
support CAD-like files, for example DXF, STL or even DWG". Library facts were
checked on each project's repository, npm, crates.io or PyPI on that date.
Timings were measured on the development Mac (M4 Pro) unless marked as
estimates. A fact-check of the decision-critical claims follows at the
end.*

## Recommendations

- **DXF: support it, in the browser.** Build on `dxf`'s *parser* (MIT),
  not its `toPolylines()`: block layers, colours, base points and curve
  flattening need our own code (see the fact-check). Add text, hatches,
  dimensions and units ourselves. ezdxf is the reference for correct
  output.
- **DWG: don't embed it yet.** You convert each file once on the Mac with
  ODA File Converter. If DWG inside the app becomes essential, try acadrust
  (MPL-2.0, builds to WASM) before LibreDWG (GPL-3).
- **STL: support it, as a "3D to drawing" mode.** Start with hidden-line
  silhouettes and creases from a chosen view, plus contour slices;
  shaded hatching later. OBJ and 3MF then cost almost nothing, because
  three.js has loaders for them. STEP and IGES only if you use parametric
  CAD.
- **HP-GL and G-code: yes**, with small parsers of our own. **PDF and AI:
  yes**, through pdf.js loaded only when needed. **EPS:** convert it outside
  the app.
- **The Pi gets the same as for SVG:** ordered polylines in mm, already
  fitted to A3, each with a pen number. It runs no format code at all.

## Libraries

| Library | Language | License | Latest | Coverage | Size |
|---|---|---|---|---|---|
| [dxf](https://github.com/skymakerolof/dxf) (formerly bjnortier) | JS | MIT | 5.3.1, 2025-09 | `toPolylines()` covers lines, bulged polylines, arcs, circles, ellipses, splines and nested INSERT. It draws no text, hatches or dimensions | 250 KB |
| [dxf-parser](https://github.com/gdsestimating/dxf-parser) / three-dxf | JS | MIT | 1.1.2 / 1.3.1, both 2021 | most 2D entities, TEXT, blocks; no HATCH; unmaintained | 190 KB |
| [dxf-json](https://github.com/dotoritos-kim/dxf-json) | TS | GPL-3.0 | 0.18.0, 2026-11 | parses the most entity types; pre-1.0; produces no geometry | 100 KB |
| [dxf-viewer](https://github.com/vagran/dxf-viewer) | JS | MPL-2.0 | 1.0.51, 2026-11 | WebGL viewer; filled TrueType text, hatches; no paper space | 0.9 MB |
| [dxf crate](https://github.com/ixmilia/dxf-rs) | Rust | MIT | 0.6.2, 2026-10 | ASCII and binary DXF; doesn't flatten curves | – |
| [acadrust](https://github.com/hakanaktt/acadrust) | Rust → WASM | MPL-2.0 | 0.6.9, 2026-12 | DXF and DWG R12–2018, SHX fonts, a built-in stroke font; the repository started in 2026-01 | not measured |
| [ezdxf](https://github.com/mozman/ezdxf) | Python | MIT | 1.4.5, 2026-10 | everything, including binary DXF, hatch and text rendering, and an HP-GL/2 reader | 1.3 MB |
| [LibreDWG](https://github.com/LibreDWG/libredwg) | C | GPL-3.0+ | 0.15, 2026-11-28 (labelled beta) | all DWG versions, according to its README | – |
| [libredwg-web](https://github.com/mlightcad/libredwg-web) | WASM | GPL-3.0 | 0.9.8, 2026-12 | LibreDWG's output as JSON | 7.9 MB |
| [three.js](https://github.com/mrdoob/three.js) | JS | MIT | r187, 2026-10 | STL, OBJ and 3MF loaders; `EdgesGeometry` finds crease edges but removes no hidden lines | – |
| [three-mesh-bvh](https://github.com/gkjohnson/three-mesh-bvh) | JS | MIT | 0.10.0, 2026-11 | fast ray casts against a mesh | – |
| [three-edge-projection](https://github.com/gkjohnson/three-edge-projection) | JS | MIT | v0.0.11, 2026-10; GitHub only (its npm copy was unpublished) | visible projected edges and silhouettes | – |
| [ln](https://github.com/fogleman/ln) | Go | MIT | no releases; last push 2019 | hidden lines found by ray sampling; on a mesh it draws every triangle edge. JS ports: @lnjs/core (2020, ISC); aweary/ln.js has no license, so it can't be used | – |
| [replicad](https://github.com/sgenoud/replicad) + its OpenCascade build | JS + WASM | MIT + LGPL-2.1 | 1.2.1, 2026-11 | reads STEP and STL; `drawProjection` returns visible and hidden edges | 23 MB |
| [occt-import-js](https://github.com/kovacsv/occt-import-js) | WASM | LGPL-2.1 | 0.0.23, 2024-12 | turns STEP and IGES into meshes | 7.6 MB |
| [pdfjs-dist](https://github.com/mozilla/pdf.js) | JS | Apache-2.0 | 6.5.438, 2026-11 | the operator list exposes path operators; there is no path-export API | large |

Not recommended:
- **@dxfom/dxf:** GPL-3, version 0.2.0 from 2023, and it exposes only raw
  group codes.
- **opencascade.js:** LGPL. Its last stable release, 1.1.1, is from 2020,
  the repository was last updated in 2023, and the WASM file is 50 MB.

## DXF

- **Entities to handle:** LINE, LWPOLYLINE with bulges, 2D and 3D POLYLINE
  (drop Z), ARC, CIRCLE, ELLIPSE, SPLINE and nested INSERT.
  - SPLINE is NURBS with weights; flatten it to 0.1 mm.
  - INSERT can have non-uniform or negative scale, can repeat as an array
    (MINSERT), and can be mirrored.
- **Next:**
  - TEXT and MTEXT.
  - DIMENSION: draw its pre-rendered anonymous `*D` block.
  - HATCH: its pattern lines are stored in the entity, so they only need
    clipping to the boundary.
  - SOLID: draw its outline.
- **Skip:** POINT, 3DFACE, 3DSOLID (its ACIS data can't be read here) and
  IMAGE.
- **Pens:** by layer or by ACI colour number. Colour 256 means "use the
  layer's colour" and 0 means "use the block's colour".
- **Linetypes:** dashes optional, because every dash costs a pen lift.
- **Units:** `$INSUNITS` is often 0 or missing, so ask.
- **Model and paper space:** model space only, to start.
- **Binary DXF:** none of the JS parsers reads it; ezdxf, the dxf crate and
  acadrust do. It is rare, so reject it with a clear message.

**Tested.** An R2018 DXF generated with ezdxf, parsed by both JS
libraries:
- `dxf` placed a rotated, scaled block nested inside another block
  correctly.
- It drew nothing for TEXT, HATCH, DIMENSION, SOLID or POINT.
- dxf-parser dropped the HATCH.

**ezdxf in the browser via Pyodide works** (Pyodide 314.0.8 with ezdxf
1.4.5, run under Node on the Mac):
- It also needs numpy, fonttools and Pillow, about 20 MB of download.
- Once those are cached it starts in about 2 s.
- It rendered splines, blocks and hatches to paths; text came out empty
  until a font file was supplied.

That makes it a realistic fallback to load only when needed. Not tried in
a real browser or on a phone.

**Pitfalls:**
- SHX fonts belong to Autodesk, and TrueType text plots as double outlines.
  Substitute a single-stroke font such as Hershey (the `hersheytext`
  package, MIT, 2.0.0 from 2020).
- Hatches can explode into tens of thousands of strokes.
- Fit to A3 from the geometry itself, not from the file's stored extents
  (`$EXTMIN`).
- Files older than 2007 use code pages rather than UTF-8.

## DWG

- **LibreDWG:** the [0.15 NEWS](https://github.com/LibreDWG/libredwg/blob/0.15/NEWS)
  calls the release "beta" and lists many memory-safety fixes. How well it
  copes with real files is unverified.
- **ODA File Converter:** a [free download](https://www.opendesign.com/guestfiles/oda_file_converter)
  for macOS 13+ (Apple silicon and Intel), Windows and Linux, with a GUI and
  a command line.
  - The [ODA FAQ](https://www.opendesign.com/node/3218) says non-members may
    use it "for non-commercial applications only", and that ODA doesn't
    distribute it.
  - The [Community User Agreement](https://www.opendesign.com/files/2025-09/ODA%20Community%20User%20Agreement%2009-2025.pdf)
    (Sept 2025) allows "converting supported file formats". It forbids
    distributing it inside a commercial application and using it to run
    conversions for others.
  - So converting your own files is fine. Bundling it with the app or
    running it as a service is not.
- **ODA SDK** ([pricing](https://www.opendesign.com/pricing.md)): the
  Non-Commercial membership is $375, then $150 a year, for in-house use
  only. Commercial is $3,000, then $2,250. It ships as closed binaries, so
  it can't go in a public repository. Ruled out.
- **DWG TrueView:** Windows only. Whether it can export DXF is unverified;
  Autodesk's own pages contradict each other.
- **Online converters:** fine for a one-off conversion you choose to make.
  They upload the drawing to a third party.

**What embedding GPL-3 WASM in the app would mean:**
- **Private use** carries no obligations.
- **Serving counts as distributing.** Serving the JS and WASM to anyone
  else's browser, or publishing a build, counts as conveying the software.
- **One program.** The [GPL FAQ](https://www.gnu.org/licenses/gpl-faq.html#MereAggregation)
  says modules "linked together in a shared address space" almost surely
  form one program.
- **The shipped app** would then be under GPL-3 as a whole, with its source
  available. Our own files can still carry MIT, which is compatible.
- **The Web Worker workaround is untested.** mlightcad runs LibreDWG in a
  separate Web Worker "for license isolation". No court has tested that this
  keeps the rest of the app outside the GPL.
- **No LICENSE file yet.** The repository is all-rights-reserved until a
  license is chosen. The options:
  - GPL-3 for everything;
  - an MIT core with DWG as a separately distributed GPL plug-in;
  - no DWG inside the app.
- **LGPL OpenCascade builds** are fine, as long as the `.wasm` stays a
  separate file that users can replace.

## STL and 3D

Measured under Node 24 on the Mac, with a 100k-triangle binary STL (5 MB):

| Step | Time |
|---|---|
| Parse | 2 ms |
| Crease edges at 30° (`EdgesGeometry`) | 132 ms, and **no crease edges at all**: smooth meshes have none, so silhouettes make the drawing |
| Build the ray-cast index | 21 ms |
| Ray casts | 444,000 per second |
| 100 contour planes | 16 ms |

A phone is estimated at 3–10× slower (not measured).

The ways to make a drawing from a mesh:
- **Hidden-line silhouettes and creases:** sample the candidate edges every
  0.2 mm and test each sample's visibility with a ray, as ln does. That is
  about 100k rays, under 1 s on the Mac. three-edge-projection does this,
  but was not benchmarked: npm refuses its git dependency, so it would have
  to be copied in.
- **Contours:** almost free.
- **Hatching shaded against a light:** about 250k rays at A3, roughly 0.6 s
  on the Mac, or faster rendered on the GPU. The most code to write.
- **Technical views with dashed hidden lines:** OpenCascade's hidden-line
  removal through replicad suits STEP files. On a 100k-triangle STL every
  triangle becomes a face, likely very slow (not measured). For meshes,
  find hidden edges with the ray-cast index and dash them ourselves.

## Other formats

- **HP-GL and HP-GL/2:** 40 units per mm.
  - Commands: PU, PD, PA, PR, SP, plus PE (encoded polylines), BZ (Béziers)
    and CI/AA (arcs).
  - A parser is about 300 lines, with ezdxf's `hpgl2` add-on as the
    reference.
  - The `hpgl` npm package drives plotters; it doesn't parse files.
- **G-code from other plotter tools:** G0–G3, G20/G21 and G90/G91. The
  pen-down rule must be configurable, because tools signal it differently
  (Z height, M3/M5 or a servo command).
- **PDF and AI:** path operators through pdf.js. AI files work only if saved
  with PDF compatibility.

## Where each conversion runs

- **Browser, in a Web Worker:** all parsing, flattening, hidden-line work,
  fitting to A3 and pen mapping. WASM modules load only when a file needs
  them.
- **Mac:** only the one-off DWG → DXF conversion.
- **Pi:** receives polylines with pen numbers, nothing else.

## Risks

- Text may not look like the original.
- Hatches can explode into many strokes and hours of plotting: cap them
  and warn.
- Unitless files will scale wrongly.
- Several dependencies are young: acadrust, three-edge-projection and
  dxf-json.
- LibreDWG has a record of memory-safety bugs.
- Phones may struggle with 8–50 MB of WASM.
- Drawings that live only in paper space import empty.

## Questions for you

1. Which CAD programs produce your files? Can they export DXF, SVG or PDF
   directly?
2. How often do DWG files reach you? Is converting each one once on the Mac
   acceptable?
3. Will the repository be public, and under which license? Is DWG inside the
   app worth making it GPL-3?
4. Does text matter in your drawings? Is a substitute single-stroke font
   acceptable?
5. Should hatches be drawn, outlined only, or skipped?
6. Do you need dimensions and paper-space layouts?
7. Should pens follow layers or colours?
8. What should an STL drawing look like: silhouettes, technical views,
   contours or shading? Who picks the view?
9. Do you have STEP models?
10. Should drawings always be fitted to A3, or drawn at true scale when
    they fit?
11. Can you send 5–10 real files to test against?

**Unverified:** LibreDWG and acadrust on real files; all phone timings;
OpenCascade hidden-line removal on meshes; three-edge-projection's speed;
ezdxf in a real browser.

## Fact-check (Fable, 2026-12-03)

An independent check against primary sources. **Overall reliability:
high.** Every license, version and quotation matched its source; nothing
checked was wrong. The corrections and additions:

1. **`dxf`'s `toPolylines()` has defects**, found by running 5.3.1 on a
   hand-written file ([source](https://github.com/skymakerolof/dxf/blob/develop/src/entityToPolyline.js)):
   - entities inside a block take the INSERT's layer;
   - colour 256 ("by layer") becomes black;
   - a nested INSERT in a block with a non-zero base point lands offset by
     that base point (expected (100, 100), got (105, 105));
   - arcs are cut in fixed 5° steps, so a radius-2000 arc deviates by 1.9
     units.

   Use the parser and write the geometry ourselves, or pens by layer will
   be wrong inside blocks.
2. **three-edge-projection is probably installable**: npm 12 refuses git
   dependencies by default (`allow-git=none`), which is a setting.
   Benchmark it before writing our own hidden-line pass.
3. **DWG TrueView converts only between DWG versions** (R14–2018, per
   Autodesk's [2026 help](https://help.autodesk.com/cloudhelp/2026/ENU/DWGTrueView/files/GUID-02A76727-B2A9-4ADA-8866-3D8435985231.htm)).
   Drop it as a route to DXF.
4. **acadrust's DWG code is ported from ACadSharp (MIT)**, not from
   LibreDWG ([third-party notices](https://github.com/hakanaktt/acadrust/blob/main/THIRD_PARTY_NOTICES.md)).
5. **ODA terms, nuances:**
   - the agreement never names ODA File Converter;
   - "non-commercial" appears only in the FAQ and is undefined, so selling
     plots is a grey area;
   - ODA can end the agreement on 30 days' notice.

   Converting your own files remains permitted.
6. **The GPL FAQ's other half:** pipes and sockets normally mean separate
   programs, unless they exchange "complex internal data structures". A
   Worker returning drawing JSON sits in between, so "untested" is fair.
7. **STL timings reproduced:** parse 1–4 ms; `EdgesGeometry` 105–135 ms
   with no edges on a sphere or a torus knot, but 1,092 on a subdivided
   cube, so real parts will have creases; ray casts 394k–2.7M per second
   depending on the rays.
