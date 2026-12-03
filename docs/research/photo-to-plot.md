# Photo to plot: research

*Research pass of 2026-12-03, made for the requirement to turn photos (a
portrait, an animal) into plotter-friendly, charcoal-style drawings like
those of Stoli's wall plotter. The deeper sweep across all raster-to-line
algorithms, with fact-checks, is in
[`raster-to-line.md`](raster-to-line.md).*

## 1. The inspiration: Stoli's wall plotter

Source: the [V1 Engineering forum thread](https://forum.v1e.com/t/wall-mounted-pen-plotter/47355),
all 216 posts (January to November 2025), read through the forum's JSON
API. Post numbers in brackets.

- **Stoli is not in Norway.**
  - He visited Grieg's house in Bergen "30+ years ago" (#76), works in
    inches, and lives "out in the woods" (#144). His country is not
    stated.
  - The Norwegian in the thread is another member, turbinbjorn, from Tromsø
    (#55), and the video's soundtrack is Grieg (#71).
- **The machine:** a wood-framed wall plotter on 36″ roll paper, an 865 ×
  920 mm print area, with a pen changer, running FluidNC. It has hung in a
  coffee shop since March 2025, with about 1,200 h of motion (#212). Plot
  history: [RevelSketch](https://revelsketch.rvlstk.us/revelsketch/plotHistory.jsp).
- **The software:**
  - "For the photo conversions … [Drawbot_image_to_gcode_v2](https://github.com/Scott-Cooper/Drawbot_image_to_gcode_v2)".
    He customises it, and says DrawingBotV3 is "based on the code that I
    use" (#188).
  - He bought DrawingBotV3 Premium in August 2025 but still prefers v2 for
    "Sketch Lines and Sketch Squares" (#211).
  - The two reference photos are in post #1 (January 2025). Their caption
    says only "raster image to line conversion algorithm", with 2 pens
    (Pigma Micron, Uni-ball Power Tank) and 12–14 h of drawing.
  - So they were almost certainly made with v2 (an inference). The module
    and its settings are not stated.
- **The workflow:**
  - photo or AI-generated image → Photoshop (up to 30 min) → v2 → SVG →
    G-code → FluidNC;
  - drawn at 25 mm/s;
  - the algorithm "loves texture and contrast … struggles with very dark or
    very light … washed out and grainy photos" (#188);
  - grey pens beat faking grey with a ballpoint (#203).
- **The scale:** one plot had 27,962 pen lifts (#144). The plot history
  lists 6,000–12,300 pen-down runs and 1.2–1.75 km of travel per sketch.
- **The words:** "charcoal" and "impressionist" never appear in the thread.

## 2. The target style: the greedy darkest-line sketch

How it works, read from v2's `PFM_original.pde` and from DrawingBotV3's open
Free modules (`AbstractSketchPFM`, `PFMSketchLinesBasic`,
`LuminanceTestLine`, `PFMRenderPipe`, and the defaults in `Register.java`):

0. **Prepare.** Greyscale at 1 px ≈ the pen width (v2: 0.65 mm). Unsharp
   mask twice (v2: radius 4, then 3). Work in luminance 0–255.
1. **Start** at the darkest pixel of the darkest 10 × 10 px block (v2: a
   random pixel in that block).
2. **Choose the next segment.**
   - Draw a start angle θ₀ from [−72°, −52°] (both tools' default).
   - Draw a maximum length from [2, 40] px (v2 fixes it once per run, at
     3–40 px).
   - Cast N rays at θ₀ + k·360°/N (DrawingBotV3: 20; v2: 13, or 720 for
     the final output).
   - Walk each ray with Bresenham, keeping the running mean luminance.
   - The segment's end is the prefix, across all rays, with the lowest
     mean. A strict `<` means the first ray wins ties.
   - **Hatch phase:** v2 after 190 squiggles, and DrawingBotV3's "Shading"
     option (off by default), test only θ₀ and θ₀ + 180° (±7°).
   - **Sketch Squares** varies θ₀ with the position, through a sin/cos
     field.
3. **Erase.** Add *e* to every pixel on the segment, clamped at 255.
   - v2: *e* = 50.
   - DrawingBotV3: from 50 on dark pixels to 125 on light ones, set from
     the start pixel's luminance through a "tone" curve.
4. **End the squiggle.**
   - v2: after 500 steps, then lift the pen.
   - DrawingBotV3 (25–500 steps): end early when a segment's mean exceeds
     the start luminance + 63, or the image mean.
   - DrawingBotV3 with "Should Lift Pen" off: go on until nothing nearby is
     below 253.5, then **draw a straight link** to the next darkest block.
5. **Stop** at the first of:
   - the image mean has risen `density` (default 75 %) of the way to 253.5
     (v2: mean > 250);
   - a line limit;
   - 1,000 failed starts in a row.
6. **Pens (v2):** assigned by segment order, darkest pen first.

**Why the photos look the way they do:**
- **Darks:** many short rays converge on the darkest pixels.
- **Wrinkles:** the darkest ray lies along each crease.
- **Mid-tones:** the hatch phase gives a constant diagonal.
- **Long straight lines across light areas:** there every ray is nearly
  equally white, so the first ray (near θ₀) keeps winning and the walker
  marches straight on. v2 never refuses a step; DrawingBotV3 without pen
  lifts draws explicit links.
- **The zigzag mesh in light skin:** the walker hops between faint specks.

**Compute** (estimates, not measured):
- An A3 picture at 0.4 mm/px is about 0.8 MP and needs 10k–50k segments.
- **DrawingBotV3's defaults** (20 rays × at most 40 px): 8–40 M samples,
  about 0.1–0.5 s on a Mac in JavaScript with typed arrays, and under 2 s
  on a phone.
- **v2 with 720 rays:** 0.3–1.4 G samples, 1–5 s on a Mac, 3–20 s on a
  phone.
- **The darkest-block search must be cached**, as DrawingBotV3 does;
  rescanning the image for every squiggle adds 0.2–2 G reads.
- **On the Pi 1:** 15 s to tens of minutes, assuming it is 30–60× slower
  (an unverified guess). [Depictor](https://github.com/Iqwertz/Depictor)'s
  README quotes "15+ min" for its v2-based conversion on a Pi Zero, which
  has the same core at a faster clock.

**Line length:**
- **Uncapped:** L ≈ (1.0–1.5) × area ÷ pixel size. On A3 at 0.4 mm that is
  310–470 m, or 1.7–2.6 h at 50 mm/s, well over the 15–120 m budget.
  Cross-check: Stoli's 0.8 m² at v2's 0.65 mm predicts 1.2–1.8 km, and he
  reports 1.2–1.75 km.
- **With the ink cap:**
  - 45 mm per 5 mm square is 1.8 mm of line per mm², which means lines at
    least 0.56 mm apart on average, so even one pass per pen-width pixel
    breaks it.
  - Build the cap into the erase step: tally the ink in each 5 mm cell and
    turn a cell white once it holds 45 mm.
  - Then L ≈ 1.8 × area × mean darkness: 45–90 m (15–30 min) for a
    portrait. That fits the budget, but the darks come out mid-grey rather
    than Stoli's black.
- **Pen lifts:** several hundred per A3 picture; the no-lift link option
  cuts them.

**License:**
- DrawingBotV3 is GPL-3.0 (Java). Its 3 Free modules are open source; its
  47 Premium modules are closed (US$79,
  [product page](https://drawingbotv3.com/product/drawingbotv3/)). v2 is
  GPL-3.0 too.
- Copyright covers code, not algorithms: a fresh TypeScript implementation
  written from the description above is clean (not legal advice).
- Don't translate the files line by line unless the project adopts GPL-3.0.

## 3. Other tools (GitHub API, 2026-12-03)

| Tool | Styles | License · platform | Status | Export |
|---|---|---|---|---|
| [DrawingBotV3](https://github.com/SonarSonic/DrawingBotV3) | Free: Sketch Lines, Squares, Spiral. Premium: curves, Sobel, flow field, stippling, TSP, mosaics, CMYK | GPL-3.0 / closed · Java desktop | v1.6.25, 2025-10 | SVG, PDF, G-code; HPGL (Premium) |
| [StippleGen](https://github.com/evil-mad/stipplegen) | Voronoi stipples, TSP | LGPL-2.1 · Processing | dormant (2015) | SVG |
| [vpype](https://github.com/abey79/vpype) | a pipeline with plug-ins | MIT · Python | 1.15.0, 2025-08 | SVG, HPGL, G-code (plug-in) |
| [vpype-flow-imager](https://github.com/serycjon/vpype-flow-imager) | flow lines, density by tone | GPL-3.0 · Python | dormant (2022) | via vpype |
| [hatched](https://github.com/abey79/hatched) | 4-zone hatching | MIT · Python | low activity (2022) | via vpype |
| [linedraw](https://github.com/LingDong-/linedraw) | contours + hatching | MIT · Python | dormant (2023) | SVG |
| [SquiggleDraw](https://github.com/gwygonik/SquiggleDraw) | modulated sine rows | Unlicense · Processing | dormant | SVG |
| [Spiral Betty](https://spiralbetty.com/) | a modulated spiral | web app, no source found; free for non-commercial use | live | SVG, PNG |
| [Plotterfun](https://github.com/mitxela/plotterfun) | about 20 algorithms in Web Workers | MIT · browser | 2025-08 | SVG |
| [Makelangelo](https://github.com/MarginallyClever/Makelangelo-software) | 24 converters | GPL-2.0 · Java | 7.78.6, 2026-05 | G-code, SVG, DXF |
| AxiDraw Hatch Fill | hatches vector shapes, not tones | GPL · Inkscape | 2023 | SVG |

## 4. Other styles (A3, estimates)

| Style | Algorithm | Compute | Typical length |
|---|---|---|---|
| Hatching + contours | thresholds, [XDoG](https://doi.org/10.1016/j.cag.2012.03.004) | < 1 s | 30–100 m |
| Strokes along the edge tangent flow | [Kang 2007](https://doi.org/10.1145/1274871.1274878) + Jobard–Lefer | 1–3 s | 30–100 m |
| Painterly strokes | [Hertzmann 1998](https://mrl.cs.nyu.edu/publications/painterly98/hertzmann-siggraph98.pdf) | 0.5–5 s | 30–100 m |
| Stippling | [Secord 2002](https://www.cs.ubc.ca/labs/imager/tr/2002/secord2002b/secord.2002b.pdf) | 5–60 s | little ink, one pen lift per dot |
| TSP line | [Kaplan & Bosch 2005](https://cs.uwaterloo.ca/~csk/publications/Papers/kaplan_bosch_2005.pdf) | 5–30 s | 20k points ≤ 35 m |
| ML contours | [Informative Drawings](https://carolineec.github.io/informative_drawings/): code MIT, [ONNX model](https://huggingface.co/rocca/informative-drawings-line-art-onnx) 17.2 MB, the weights' license unstated | 0.5–10 s | 5–30 m |

All of these run in a browser Web Worker.

## 5. Recommendation

- **Where:** in the browser studio, in a Web Worker, with a live preview.
  Not on the Pi, and no separate Mac tool is needed.
- **What the Pi receives:** a paths-only picture, like an SVG upload:
  - pen layers of polylines in mm, stored as integer deltas of 0.01 mm;
  - the recipe (style, parameters, seed, photo hash), a thumbnail and the
    budget;
  - not the photo.

  The Pi re-runs only clipping, the ink cap, path order and motion
  planning.
- **Build first:**
  1. Sketch Lines, with the ink cap in the erase step, a hatch phase and
     optional links;
  2. Sketch Squares;
  3. hatching with XDoG contours;
  4. strokes along the edge tangent flow;
  5. a spiral or TSP line.
- **Import:**
  - **SVG first:** apply transforms and units, flatten curves at 0.1 mm,
    map layers to pens, fit to 420 × 297, then the normal composer.
  - **G-code second:** G0–G3, G20/21 and G90/91, with a pen-up/down rule per
    source.
  - **Over the cap:** warn or thin. A DrawingBotV3 export will be several
    times over.
- **Pitfalls:**
  - **Contrast:** CLAHE and an unsharp mask, and lighten the background.
  - **Faces:** [MediaPipe Face Landmarker](https://ai.google.dev/edge/mediapipe/solutions/vision/face_landmarker/web_js)
    (Apache-2.0) can find the eyes, so the erase can be lowered there to
    keep them sharp.
  - **Time:** show the line length, pen lifts and minutes before queuing.
  - **Ink cap:** the darkest tone is about 50 % with a 0.3 mm pen.

## Questions for you

1. Accept mid-grey darks under the ink cap, or relax the cap for this
   style?
2. Capped drawings of 15–30 min, or Stoli's density at 1.5–2.5 h?
3. Will the frame hang landscape or portrait?
4. Lift the pen between squiggles, or draw links?
5. Must everything work from the phone, or is the Mac allowed?
6. Keep photos on the Pi?
7. What license will the project use?
8. What is the measured pen-lift time?
