# Raster image to line conversion for Living Picture

> **Filed 2026-12-04.** This report comes from a research workflow: seven
> search sweeps (103 candidates in 13 families), a deep read of each family,
> a Fable fact-check of every family, a completeness critic, gap-filling
> research on four more topics, and a synthesis. It was written before one
> decision was settled. Where it says the sketcher belongs in a TypeScript
> Web Worker (§4.1, §6), the plan now puts it in the Rust engine compiled to
> WebAssembly, still in a Web Worker. The reason is one implementation for
> the browser and the Pi, not speed; §6's measurements (WASM 1.1–1.35×
> faster than JavaScript for this loop) stay valid. See
> [`PLAN.md`](../../PLAN.md) §3.

Research report, 4 December 2026, for the project owner and the engineer who will build the photo pipeline.

Labels used throughout:
- **measured**: benchmark runs made during this research (Node 24 on an Apple M4 Pro, on sample or synthetic images) that an independent check reproduced to within about 10%;
- **simulated**: card-author runs that were not independently reproduced;
- **estimate**: arithmetic or extrapolation.

All phone and Raspberry Pi timings are estimates. Bracketed numbers point to the references in section 9.

## Summary

- **Stoli's look has a known source.** His photo drawings come from Scott Cooper's open-source Drawbot_image_to_gcode_v2, which he has customised. He says so himself [7]. "Raster image to line conversion algorithm" is only his caption wording [2]. I am confident the strokes come from that code's greedy darkest-line loop; his exact settings are unknown.
- **Our budget gives a lighter version of it.** His plots hold up to about 1.1-1.26 km of 0.45 mm line on a sheet roughly a metre tall [2][4][5]. At A3 with a 0.3 mm fineliner, the same coverage needs about 410 m, which is 2.3 h at 50 mm/s. A 15-120 m budget therefore produces an airier drawing. The fineliner ink cap also limits the darkest tone to a mid-grey.
- **Build the clean-room sketcher first.** A budget-calibrated greedy darkest-line sketcher in a TypeScript Web Worker takes well under a second per drawing on a Mac. Then, in order: a viewing-distance score with structure steering for the same loop, nested hatching, tone-spaced streamlines, and impressionist dashes.
- **The Pi only plays the result.** All conversion runs in the browser; the Pi receives finished polylines. The plan serves the app from the Pi over plain http, so WebGPU, SharedArrayBuffer and service workers are unavailable. That affects the ML helpers, not the core algorithm.
- **Reimplement, don't port.** Both reference code bases are GPL-3.0. Writing the code from the behaviour described here keeps the project's licence choice open.

---

## 1. The target style

### What the drawings show

Both example photos [13][14] show the same features:
- thousands of short straight pen strokes;
- dense, multi-directional, overlapping darks, close to solid black;
- a parallel "/" hatch in the mid-tones at roughly 60-70° from horizontal (judged by eye from phone photos taken at an angle);
- angular zigzags and long, thin, nearly straight lines in the light areas;
- strokes that partly follow structure, such as the horizontal wrinkles on the elephant's trunk;
- bare paper as background, with strokes overshooting the silhouette by a few millimetres.

Stoli says that "anything gray and wrinkly comes out really well" [3].

### What produced them

From the forum thread [1]:
- **Post 1:** both raster pieces are captioned "a raster image to line conversion algorithm". They used two pens (Pigma Micron and Uni-ball Power Tank) and took 14 h and 12 h. His tablet software is custom and will not be released [2].
- **Post 188:** "I use some open-source Java software … Drawbot_image_to_gcode_v2". DrawingBotV3 "is based on the code that I use". He customises the Java. The algorithm "loves texture and contrast" and struggles with very dark, very light, washed-out or grainy photos, and some photos need about 30 minutes of retouching first [7].
- **Post 211:** after buying DrawingBotV3 he still gets better results from "the original open source code" for "Sketch Lines and Sketch Squares" [12]. Colour Match disappointed him [11].
- **Equipment:** he draws at 1500 mm/min (25 mm/s) [4] and mostly uses a Micron 05 (0.45 mm) [5].

How Cooper's `PFM_original` works [16]:
1. Start in the darkest 10×10-pixel area.
2. From the current point, cast `tests` rays (13 for development, 720 "for final"), all of one fixed length.
3. Move to the point where the running mean brightness along a ray is lowest.
4. Lighten every pixel under the stroke by 50 of 255 levels.
5. After 500 steps (no brightness test), lift the pen and start the next squiggle.
6. Stop when the image's mean brightness exceeds 250.

The working image has one pixel per pen width (0.65 mm). With `randomSeed(3)`, a fresh start always gets a ray length of 30 px, about 19.5 mm. This is derived from Java's seeded generator, not stated in the code.

How each visual feature follows from the code:
- **The "/" hatch.** After 190 squiggles the ray fan changes. Instead of a full circle, the rays alternate forward and back within 6.5-7° of a start angle drawn from [−72°, −52°]. Strokes therefore lie 45.5-72° from horizontal, which is "/" on a y-down canvas and matches both photos.
- **Chaotic darks.** The first 189 squiggles use the full circle and start in the darkest areas. A black pixel needs about five passes before it counts as done.
- **Wrinkle following.** A ray lying along a dark crease has the darkest running mean, so it wins.
- **Zigzags and long lines in the lights.** Squiggles always run 500 steps, so walkers keep going after the darks are exhausted. 7-11% of the line lands over pixels brighter than 200/255, against 1-2% for DrawingBotV3, whose squiggles end on a brightness test (measured). In the slant phase the walker can only go forward or back, and the path behind it is already lightened. It therefore forms near-straight chains up to 80-120 mm long, kinked by up to about 10° at each joint because the start angle is redrawn every step. The code lifts the pen between squiggles [19], so these lines are drawn strokes, not pen-down travel.
- **Faded edges.** Two border images (b1, b11) push the margins of the image towards white before drawing starts [18].
- **Two pens.** Lines are split by generation order: the earliest, darkest lines go to pen 0 [20].

### What the code does not explain

- **Settings.** He customises the code and has posted no settings; I searched the whole thread.
- **Run length.** 12-14 h at 25 mm/s is at most 1.1-1.26 km of line, while the default stop rule on the default canvas gives about 3 km (estimate). So he stops early or has changed settings.
- **A plot with 27,962 pen lifts [6].** That does not fit 500-step squiggles, which would give roughly 500-700 lifts. It is not known which picture this was.
- **Alternative source of the long lines.** They could also come from pen-down links between squiggles, which DrawingBotV3 offers as "Should Lift Pen" = off [21]. The within-squiggle explanation needs no code change, so I prefer it, but there is no evidence either way.
- **Squares.** Some pieces may use Sketch Squares (`PFM_squares`) [17].

### Confidence, and a cheap test

| Question | Confidence |
|---|---|
| Code base is Cooper's Drawbot_image_to_gcode_v2 | High (about 95%); he names it |
| Strokes come from the `PFM_original` loop with near-default angle window and phase switch | Medium-high (about 70%) |
| His exact settings | Low |

To test it: once the sketcher in 4.1 exists, run it in "Cooper mode" (13 tests, 30 px rays at pen-width pixels, a 0.2 erase per pass, 500-step squiggles, the switch at 190 squiggles, the −72..−52° window) on an elephant photo. Compare the stroke-angle histogram, the share of line over light pixels and the chain lengths with the photos. This takes about a day.

### The literal keyword

Searching the phrase itself returns raster-to-vector tools: thinning, centreline tracing, ArcGIS "Raster to Polyline", Potrace. They threshold the image first and discard tone, so they are not what Stoli used (see 2.10).

### Scale

A comparable DrawingBotV3 Sketch Lines piece by another builder used about 1,500 ft (457 m) of 0.5 mm line on 21×17 in, taking 8-10 h [8]. That is about 250 m per A3 area. At equal nominal coverage, A3 with a 0.3 mm pen needs about 410 m. The 15-120 m budget is 4-29% of that density.

---

## 2. A taxonomy of raster-to-line approaches

**2.1 Greedy darkest-line sketch.** Repeatedly pick a start in the darkest remaining area, walk short straight segments towards the darkest running-mean line, and lighten a working copy under each segment. This is Cooper's `PFM_original` and `PFM_squares` [15][16][17], and DrawingBotV3's free Sketch Lines and Sketch Squares [21][23][24]. DrawingBotV3 adds:
- incremental tile caches;
- squiggles that end on a brightness test;
- a tone-dependent erase (amount 50-125, width set by a tone curve);
- a line-density stop.

Its style sliders and curve variants are Premium and closed [22]. Measured at A3 with 0.3 mm pixels: Cooper's defaults draw 1.25-1.45 km (7-8 h) and DrawingBotV3's defaults about 440-490 m. Cutting either at a budget leaves 93-100% of the line in the darks.

**2.2 Darkest-chord and string-art selection.** Score long chords against a residual image, draw the best one, subtract it, repeat. Examples:
- PINTR: random global endpoints, a BSD-3 TypeScript core [25];
- G'MIC linify: full-length lines through the darkest pixel [28];
- Makelangelo's Wander and RandomLines [29];
- string-art solvers: Birsak's binary least squares [26], Demoussel's random pools [27], strandify [30].

Birsak's "range problem" matters here: opaque lines scored at line-width resolution can only make pixels fully black or white, so the error must be scored on blurred or coarse cells. Chords run 75-310 mm, so a budget allows only 50-1,400 of them. This family is useful for ideas (squared-error scoring, local candidate radius) and as a sparse layer of crossing lines.

**2.3 Residual-driven tone strokes.** Salisbury et al. 1997 place each stroke at the maximum of a normalised "importance" image. The importance is the fraction of target darkness not yet drawn. Each stroke subtracts a blurred footprint whose width follows tone (2h/t, clamped to 1-10 mm), so all areas approach their tone at the same rate, and a run stopped early is simply lighter [32]. Earlier relatives are prioritized stroke textures and the per-stroke tone test [33][34]. Length can be predicted from the target to within about ±30% across implementations; a simulated adaptation drew 11-79 m in under 1 s.

**2.4 Perceptual scoring.** Direct binary search (DBS) minimises the squared error after a contrast-sensitivity (CSF) filter. Its trick is a precomputed autocorrelation table plus one maintained cross-correlation map, which makes each trial change O(1) [84][85]. Structure-aware halftoning adds an SSIM term [86], and contrast-weighted SSIM removes the holes that plain SSIM leaves in flat areas [87]. Nehring-Wirxel, Lim & Kobbelt grow one greedy path, either C1 Béziers or chords between nails, scored by a FLIP-based CSF and CIELab error [31][88]. Their figures show dense chaotic darks and long crossing curves, but the method re-filters the whole image for every candidate, about 1 GPU-hour per colour.

**2.5 Structure-following strokes.** Build a direction field and lay short strokes along it:
- Kang's edge tangent flow (ETF) [40];
- the cheaper smoothed structure tensor, which Kyprianidis measured as more accurate than ETF and which also gives an anisotropy value [41];
- Tong et al. (AAAI 2021, CC0 code): one hatch patch per grey level and per 18° direction bin [42][43];
- Tschumperlé's tensor-directed strokes, shipped in G'MIC as `sketchbw` [44].

Taken literally these draw 250 m to kilometres, so they need darkness-weighted seeding and a budget. Their best use is as a direction field for 2.1.

**2.6 Flow-field streamlines and eikonal contours.** Lines that never cross, with tone set by spacing:
- Jobard-Lefer evenly spaced streamlines with a tone-mapped separation, measured at about 40-100 m in 0.07-0.35 s [46][47];
- vpype-flow-imager's recipe of noise, curl and dark-curling fields [48];
- Turk & Banks energy optimisation [49];
- barrier-aware hatching shapes [52];
- Pnueli & Bruckstein's eikonal "gridless halftoning": fast marching, then equal-height contours, measured at 200-500 polylines for 40-100 m [50];
- Ostromoukhov's patch-based facial engraving [51].

The look is engraving, not charcoal.

**2.7 Tone-layer hatching.** Threshold a blurred image into nested tone zones; each darker zone adds a set of lines, either at a new angle or interleaved at half the pitch. Examples:
- linedraw (Canny contours plus a 64-cell hatch grid, 23-29 m) [37];
- hatched (nested pitch interleaving, 38-87 m) [38];
- BrachioGraph's per-pixel scans [39].

Tonal art maps with nested strokes and per-texel thresholds [35][36] remove the banding. Cheap and predictable, but engraved in look.

**2.8 Painterly and impressionist placement.** Short oriented strokes:
- along a gradient-normal field: Haeberli, and Litwinowicz, whose strokes are clipped at edges [53];
- multi-scale and placed at the largest error, Hertzmann [54];
- at density-sampled anchors along an ETF, Im2Oil [55];
- by random hill-climbing, primitive [56].

Durand splits where strokes go from how much tone they carry [57]. Wong draws charcoal portraits from zigzag shading, hair flow and sketchy edges [58]. Paul the robot uses Gabor lines plus feedback-driven scribble shading [59] and is the closest published robot precedent for the charcoal look. All of these need a tone gate to work with one pen; the gated length is about 125 m × ρ_max × mean darkness on A3.

**2.9 Single-line modulation.** Weighted-Voronoi or LBG stipples joined by a TSP tour [60][61][62]. Length is predictable as L ≈ 1.03·√(N·A_eff) (measured): 5k cities give 23 m, 20k give 45 m, and the tour takes under 15 ms. Related: Chiu's circular scribbles (one looping line, 25-41 m simulated) [63], Li & Mould's dendrite outlines [64], and brightness-modulated squiggle rows and spirals [65][66][67]. These look orderly; a lightly optimised tour through sparse stipples does resemble Stoli's zigzag lights.

**2.10 Literal raster-to-vector.** Thinning plus line following, Sparse Pixel Vectorization [68], GIS raster-to-polyline, Potrace [71], VTracer [72], contour following. All binarise first. The only useful piece for this project is an optional accent layer of contours: XDoG or FDoG edges [69][40], then Zhang-Suen thinning and skeleton tracing [70], which gives 3-9 m in 100-450 strokes at A3 (simulated). Marching-squares isolines (d3-contour) give a separate "topographic" style at about 1-4 m per level [73].

**2.11 Neural painters and sketch models.** Paint Transformer, Learning to Paint and Stylized Neural Painting place wide, variable-width brush strokes composited by occlusion, so tone comes from colour, not line density [74][75][76]. CLIPasso, SwiftSketch and Virtual Sketching produce 16-100 contour curves with no shading [77][78]. SLDgen makes minimalist one-line drawings on a 24 GB GPU [79]. Liu et al. (CVPR 2026) contribute one usable idea: seed strokes at residual peaks and climb the residual [80]. None of them produces the target look within a phone's budget.

**2.12 ML guidance and subject matting.** These maps steer 2.1 rather than drawing anything:
- line maps: Informative Drawings (the ported weights are the anime style) [81], TEED (58k parameters) [82];
- depth: Depth Anything V2 Small [83];
- subject mattes: click-to-mask SlimSAM or EdgeTAM [93][95], automatic BiRefNet [96].

In order of benefit: a subject mask, then a line map added to the darkness score, then a depth-derived direction field. The last has no published evidence behind it.

---

## 3. Comparison table

Fit scores run 1-5. Compute is for 1700×1200 px at A3. Line lengths and times are at A3 with a 0.3 mm pen, timed at the plan's 50 mm/s.

| Approach | Look on paper | Charcoal | Impress. | Portrait | Compute (phone JS/WASM; Pi 1) | Typical length and time | Best open implementation (licence) | Effort |
|---|---|---|---|---|---|---|---|---|
| Greedy darkest-line sketch, budgeted (2.1) | Short straight strokes, chaotic darks, slant hatch, sparse zigzags | 5 (4 in budget) | 3 | 4 | 0.06-0.13 s per 120 m with 13 rays (measured, M4); phone 0.1-0.5 s (est.); Pi 1 ≥21 min via Java (est.) | Defaults 1.25-1.45 km (7-8 h); budgeted 15-120 m (5-40 min) | Cooper, DrawingBotV3 free: GPL-3.0, so reimplement | 1-2 d core; 3-5 d budget version |
| Sketch Squares probe | Woven cross-hatch that slowly rotates across the image | 3 | 3 | 2 | About half of the above | Same as above | GPL-3.0 | 1 h on top |
| Viewing-distance (CSF) scored strokes (2.4, 4.2) | As above, but strokes stop at tone edges; less overdraw | 5 (expected) | 3 | 4 | 1.5-8 s phone (est.); VMV 2023 as published: about 1 GPU-hour | Set by a price per mm or the budget | None (synthesis); FLIP BSD-3 for CSF constants | 3-5 d |
| Darkest chords / string art (2.2) | Long crossing chords, star-bursts, greyed highlights | 2-3 | 2-3 | 3-4 | Budget runs under 0.5 s; 10k lines 3-7 s (est.) | PINTR default 130-180 m; budget = 170-1,400 lines | PINTR BSD-3; strandify MIT | Hours-2 d |
| Importance-driven tone strokes (2.3) | Even, form-following strokes; clean lights | 4 | 3 | 4 | 0.05-0.9 s on M4 (simulated); 1-5 s phone (est.) | Predicted from tone (±30%); 11-79 m in tests | Paper only | 2-4 d |
| Structure-following strokes (2.5) | Hatch patches following form; contour bundles | 3-4 | 3-4 | 3-4 | Tensor 0.15-0.5 s; Tong 1-3 s (est.) | Tong literal 250-390 m; budgeted 30-90 m | Tong CC0; SSARCandy MIT | 2-4 d |
| Edge contour layer (2.10) | Clean outlines, no tone | 2 | 1-2 | 4-5 | XDoG 90-240 ms on M4 (measured) | 3-9 m (XDoG), 6-20 m (FDoG est.) | skeleton-tracing MIT | 1-2 d |
| Tone-spaced streamlines (2.6) | Non-crossing flowing lines; engraving or fingerprint | 1-2 | 3-4 | 3-4 | 0.07-0.35 s on M4 (measured); phone ≤1.5 s (est.) | L ≈ ∫1/spacing; 40-100 m; 1,000-4,000 lifts | anvaka/streamlines MIT | 1-2 d |
| Eikonal contours (2.6) | Concentric ripples or topographic bands | 1 | 2 | 3 | About 0.3 s on M4 (measured) | 40-100 m in 200-500 polylines | None needed (about 250 lines) | 1-2 d |
| Tone-layer hatching (2.7) | Engraved parallel or cross-hatch; bands unless fine-step | 1-3 | 1-2 | 2-4 | Tens of ms | linedraw 23-29 m; hatched 38-87 m; fine-step about 80 m | linedraw, hatched, BrachioGraph: MIT | 0.5-3 d |
| Facial engraving (2.6) | Copper-plate portrait | 1 | 1 | 5 | Trivial | Depends on spacing | Paper only | 3-5 d manual |
| Painterly short strokes with tone gate (2.8) | Dashes along isophotes; impressionist | 3 | 4-5 | 3-4 | 0.3-3 s phone (est.) | 125 m × ρ_max × mean darkness; ungated 0.2-2 km | Im2Oil CC0 (its voronoi.py is BSD); primitive MIT | 1-5 d |
| Stipple + TSP tour (2.9) | One maze-like line, tidy cells | 1-3 | 2-3 | 3 | Lloyd 2-3.6 s on M4 (measured); tour under 15 ms | 5k cities 23 m; 20k 45 m | plotterfun MIT | 1-2 d |
| Circular scribble (2.9) | One ballpoint-like looping line | 2 | 3 | 4 | 5-20 s phone (est.) | 25-41 m (simulated) | Paper; DrawingBotV3 Premium only | 1-2 wk (1-2 d simplified) |
| Squiggle rows / spiral (2.9) | Modulated waves, record grooves | 1 | 1-2 | 3 | Milliseconds | 35-114 m; spiral defaults about 194 m | SquiggleDraw Unlicense; plotterfun MIT | 0.5 d |
| Neural painters and sketch models (2.11) | Brush blobs, or 16-100 contour curves | 1-2 | 3-4 | 1-3 | Tens of seconds to hours; GPU | Painters: hundreds of m of brush; sketches 1-10 m | Paint Transformer Apache; Learning to Paint MIT; CLIPasso NC | Weeks (retraining) |
| ML guidance maps (2.12) | No lines; steers the sketcher | n/a | n/a | n/a | SlimSAM encoder about 3 s on single-thread WASM (est.) | n/a | SlimSAM, EdgeTAM Apache; BiRefNet MIT | 0.5-2 d each |

---

## 4. Recommended algorithms, in order

### 4.1 Budget-calibrated greedy darkest-line sketch (build first)

**Why first.** It is the confirmed generator of the target look. It is cheap: a 120 m run costs under 0.2 s in V8 (measured). It runs anytime and darkest first, so it degrades gracefully when cut short. Every later idea (perceptual score, structure steering, colour, guidance maps) plugs into the same loop.

The specification below is written in terms of "need", meaning target coverage not yet drawn. That avoids Cooper's mean-brightness rule, which is fooled by large white areas.

**Why Cooper's defaults cannot be used as they are.** They rely on overdraw: about five passes per black pixel. Under the fineliner ink cap (45 mm of line per 5 mm square, i.e. 1.8 mm/mm²) a 0.3 mm pen covers at most 54% of the paper with parallel lines, or 42% with random overlap [120]. So the target must be mapped into what the cap allows, and erasing must follow the coverage a stroke really adds.

```text
// Units: mm unless noted. Grid pixels are g × g mm. y axis points down.
INPUT   T[x]  target coverage 0..Tmax, from §5 (subject matte already applied)
        Lb    line budget in mm (15 000 … 120 000)

PARAMETERS (defaults)
  g = 0.3            working pixel (coarse "Stoli-like" preset: 1.5)
  wPen = 0.3         pen width
  cellCap = 45       mm of line per 5 mm cell (fineliner; ballpoint from the stack test)
  nRound = 16        rays in the all-round phase
  nSlant = 6         rays in the slant phase: 3 forward, 3 back
  axis = -62°        slant axis ('/'), redrawn ±10° each step
  fan = 7°           spread of the slant rays
  Lmin, Lmax = 2, 12 ray length, drawn per step (Cooper ≈ 19.5)
  nMin = 3           minimum samples in a chosen prefix
  fRound = 0.25      share of the budget drawn in the all-round phase
  sqMin, sqMax = 25, 500   segments per squiggle
  dev = 0.25         end a squiggle when the chosen mean need < need0 - dev*Tmax
  wander = 0         0: squiggles end in light areas; 1: Cooper-like fixed squiggles
  gMin, gMax = 1, 3  erase gain: 1 = tone-faithful, >1 = sparser (dark start -> gMin)
  rMin, rMax = 0.15, 1.0   erase footprint radius (dark start -> rMin)
  tone = 1           cubic tone curve for gain and radius
  hiCut = 0.04       target coverage below which a pixel is a highlight
  linkMax = 0        > 0 allows pen-down links (Stoli look: 20-40 mm)
  linkNeed = 0.15    minimum mean need (as a fraction of Tmax) along a link
  stopNeed = 0.02    stop when no tile mean exceeds this (fraction of Tmax)
  maxFails = 1000
  k = 1              global erase strength, set by calibrate()
  seed

PREPARE
  Tmax = 1 - exp(-wPen*cellCap/25)     // 0.42 for a 0.3 mm fineliner; refit from scans
  need = T                              // T already mapped into [0, Tmax]
  HM = dilate(T < hiCut*Tmax, 0.6 mm)   // highlights: rays stop here
  tiles = 10×10-pixel sums of need, updated incrementally, plus a max-heap
  ink[c] = 0 for every 5 mm cell c; drawn = 0; prevEnd = none; fails = 0

LOOP
while drawn < Lb and fails < maxFails:
  t = tile with the largest mean need
  if mean(t) < stopNeed*Tmax: break
  p = pixel of t with the largest need
  link(prevEnd, p)                                   // see LINK
  phase = (drawn < fRound*Lb) ? ROUND : SLANT
  need0 = need[p]; s = 0
  loop:
    best = none
    for each ray r in rays(p, phase):                // samples every g from p
      for n = 1, 2, … along r:
        stop if: outside sheet, pixel in HM, or cell(sample) has ink >= cellCap
        m = mean(need over samples 0..n)             // running mean
        if n >= nMin and (best = none or m > best.m): best = (r, n, m)
    if best = none: break
    if s >= sqMin and best.m < need0 - dev*Tmax and rand() >= wander: break
    seg = p -> end(best)
    erase(seg); drawn += |seg|; s += 1; p = end(seg)
    if s >= sqMax: break
  if s = 0: need[p] = 0; fails += 1 else fails = 0
  prevEnd = p

rays(p, ROUND): a0 = rand(0, 360); L = rand(Lmin, Lmax)
                angles a0 + i*360/nRound, i = 0..nRound-1
rays(p, SLANT): a0 = axis + rand(-10, 10); L = rand(Lmin, Lmax)
                for i = 0..2: angles a0 + (i-1)*fan/2 and a0 + 180 + (i-1)*fan/2

erase(seg):
  x = 1 - T[start(seg)]/Tmax;  y = tone*x^3 + (1-tone)*x   // 0 in darks, 1 in lights
  gain = k*(gMin + y*(gMax - gMin));  r = rMin + y*(rMax - rMin)
  for each pixel q within r of seg:
     need[q] = max(0, need[q] - gain*cov_r(q))
     // cov_r: the stroke's coverage of q, spread over radius r,
     // so that its integral across the stroke equals wPen
  update tile sums; add the segment's length to ink[c] of every cell it crosses

link(q, p):   // q = end of the previous squiggle, p = next start
  d = |p - q|
  if q = none: pen up
  elif d <= 0.6: join pen-down
  elif linkMax > 0 and d <= linkMax and meanNeed(q -> p) >= linkNeed*Tmax
       and the segment q -> p crosses no HM pixel and no capped cell:
       draw it pen-down; erase(q -> p); drawn += d
  else: pen up

calibrate(Lb):   // makes the run finish (need exhausted) near Lb
  repeat up to 6 times:
     run the loop at quarter resolution (grid 4g), same seed, cap 3*Lb, no budget stop
     L = drawn;  if |L - Lb| < 0.1*Lb: stop
     update k by bisection: L too long -> raise k; too short -> lower k
  then one full-resolution run with that k and a hard stop at Lb

POST  drop segments under 0.2 mm; keep each squiggle as one polyline;
      convert px to mm; record pen, phase and generation index
```

**Ink cap.** The cap is enforced in three places:
1. The tone curve maps photo black to Tmax, so a well-tuned run rarely touches the cap.
2. Rays stop at full cells, which acts as a safety net.
3. Links count against the cap like any other stroke.

The composer's own ink limiter [120] then sees almost nothing to break.

**Line budget.** Only `calibrate` brings the slant phase and the light areas inside the budget. A hard stop on an uncalibrated run draws only the darks: cutting Cooper's output at 15, 40 or 120 m keeps 93-100% of the line in dark areas, and his all-round phase alone needs 125-175 m (measured). With calibration, `fRound` ties the phase switch to the budget instead of to a squiggle count.

Two simulated budget fits at A3:
- grid g = 1.5 mm with a full erase: 98-113 m, with the 99th-percentile cell at 31-39 mm, under the cap (independently reproduced);
- fine grid with a wide erase, in the style of DrawingBotV3's Tone 100: about 47 m (not independently reproduced).

**Long crossing lines.** Three settings produce them:
- the slant phase with a longer `Lmax` gives near-straight chains of 80-120 mm, as in Cooper;
- `wander` of 0.3-1 lets squiggles walk on through light areas, giving zigzags;
- `linkMax` of 20-40 mm gives tone-gated pen-down links.

For portraits, avoid them across faces: set `wander = 0`, `linkMax = 0`, keep the highlight mask, and optionally add a no-link mask over the eyes and mouth from face landmarks [99].

**Defaults for Cooper mode (the test in §1).** `g = 0.65`, `nRound = 13`, `Lmin = Lmax = 30 px`, a constant gain of 0.2 with a 1 px radius, `wander = 1`, `sqMin = sqMax = 500`, phase switch after 190 squiggles.

### 4.2 Viewing-distance score and structure steering for the same loop

Replace "mean need along the ray" with the exact change in blurred error, using the DBS identity applied to a stroke [84][85]. Keep `C = A ∗ (R − T)`, where A is the autocorrelation of a Gaussian visual filter of width σ and R is the canvas reflectance. A candidate stroke that changes the canvas by δ_k at its pixels then scores:

```text
score = -( 2·Σ δ_k·C(p_k) + mean(δ)²·S(θ, n) ) - λ·length
```

- `S(θ, n)` is a precomputed self-overlap table indexed by angle and length.
- λ is a price per millimetre of line.
- After accepting a stroke, splat its δ into C over a radius of 3σ√2.

With σ → 0 this reduces exactly to 4.1. With σ > 0 it gains three things: neighbouring strokes share credit, overdraw at viewing distance is penalised, and the run stops on its own when no stroke has a positive score.

**Choosing σ.** σ is the viewing-distance setting. Published CSF models differ about fivefold in width at the same distance: FLIP's achromatic Gaussian is 0.0154°, i.e. 0.27 mm at 1 m, while Gaussian fits to Näsänen's model give 0.62-0.75 mm at 1 m [88][89]. Pick σ from a printed ramp viewed at the frame's real distance. Use a low-pass Gaussian; a band-pass difference-of-Gaussians ignores mean tone.

**Structure steering.**
- Add the structure-tensor angle θ and θ+180° to the ray set.
- Weight rays by anisotropy × cos²(angle difference), so strokes follow wrinkles and hair in mid-tones while darks stay chaotic [41].
- Optionally add a contrast-weighted SSIM gradient as a second map [87].

**Cost.** About 1 G operations for 120 m (estimate), i.e. 1.5-8 s on a phone. Effort 3-5 days, plus 2-3 days for the structure terms.

**Why second.** It is an A/B switch on proven code, and it directly addresses the portrait failures of plain greedy: strokes that overshoot into white, and repeated overdraw on pupils.

### 4.3 Fine-step nested hatching with per-line thresholds

Build K = 8-16 hatch sub-layers, each adding Dmax/K of line density. Give every line a low-discrepancy threshold, and draw it only where the target exceeds that threshold, plus a little smooth noise so line ends are ragged rather than aligned. Choose angles from a schedule (one angle with interleaved offsets, or 45/135/0/90 for cross-hatching). Bisect a global gain to hit the budget exactly. Plot in priority order, so a run stopped early is uniformly lighter [35][36][38].

Simulated on a 297 mm square: K = 8 gives 80.7 m in 2,652 strokes. Computing it takes tens of milliseconds. Effort is 2-3 days, with no licence issue.

**Why.** It is a predictable quick mode, gives a pencil or engraving alternative, and can serve as a controlled light-tone layer under greedy darks for faces.

### 4.4 Tone-spaced streamlines, with eikonal contours as an option

Use Jobard-Lefer placement: spacing = clamp(k·w/D, s_min, s_max), with s_min ≥ 0.56 mm to respect the ink cap. Integrate along the structure-tensor field from 4.2, or along smooth noise. Seed from finished lines, with a coarse-to-fine grid as fallback [46][47].

Length follows the integral of 1/spacing:
- within about 5% at d_test/d_sep = 0.5 and long lines;
- 0.85-0.97 of it for other settings (measured), so calibrate once per setting.

Fast-marching contours are the variant with fewest pen lifts: 2-8 times fewer than streamlines for the same ink [50]. Effort 1-2 days; anvaka/streamlines (MIT) is good for a prototype.

**Why.** It is a clearly different, form-following "engraving" style that reuses the 4.2 field and keeps pen lifts low.

### 4.5 Impressionist dashes

Place Litwinowicz-style short strokes [53]:
- seeds on blue noise, or Hertzmann-style at the cell with the largest darkness deficit [54];
- orientation = structure-tensor angle ± 15° jitter;
- each stroke clipped where edge strength starts to fall;
- the number of copies per seed set by local darkness × ρ_max (the tone gate);
- dashes chained with tone-gated pen-down links.

Later, give each colour pen its own hatch angle. The length rule is about 124.7 m × ρ_max × mean darkness; for example ρ_max = 1.0 at a mean darkness of 0.3 gives 37 m.

Pen lifts dominate: 7,400 unchained 5 mm dashes cost about 30 min at 0.24 s per lift, so chaining is essential. Effort 1-2 days. Circular scribbles [63] are a later ballpoint and impressionist option at 1-2 weeks.

---

## 5. The pipeline around them

### 5.1 Photo preparation

All steps run in a Web Worker, on the phone or Mac.

1. **Decode and crop.** Apply EXIF rotation, cap the long side at 2048 px, and crop to the A3 aspect before anything else. Matting models see a fixed input size, so cropping gives the subject more of the model's pixels.
2. **Subject matte.**
   - Best first build: tap-to-mask with SlimSAM-77 (Apache-2.0, about 14-21 MB, 23 GMAC encoder, about 50 ms per tap) [93][94], or EdgeTAM [95]. For portraits, place the first tap automatically from MediaPipe face landmarks [99].
   - Free alternative: accept iPhone "lift subject" PNGs directly as the matte [100].
   - BiRefNet_lite (MIT) is the licence-clean automatic option, but only where WebGPU works [96].
   - RMBG is non-commercial [97]; imgly is AGPL [98].
3. **Refine the matte.** Guided-filter upsampling against the photo [103], then grow 0-5 mm and feather 1-4 mm.
4. **Tone.**
   - Convert to linear luminance.
   - Set levels: a white point so light greys cost nothing, and gamma.
   - Apply CLAHE with histograms weighted by the matte and a low clip (2-3), after denoising.
   - Optionally add Cooper's large-radius local contrast: about 5-6.5 mm radius, not the 8-13 mm stated in one card [16].
   - Fade the background: D·(1 − fade·(1 − matte)). This reproduces Cooper's and DrawingBotV3's inverted-mask ADD lift, which leaves bare paper but lets strokes overshoot the edge [18].
5. **Optional abstraction.** Anisotropic Kuwahara, radius 4-6 px [91][101]. Bilateral smoothing [102] pulled stroke directions towards random in one test, while Kuwahara kept them. Export the structure tensor (angle and anisotropy) for 4.2-4.5.
6. **Highlight mask** and a face-feature importance map.

The measured cost of grey, blur, unsharp, Sobel, CLAHE and levels together is 0.2-0.25 s at 1700×1200 on the M4.

### 5.2 Generation

Run one of 4.1-4.5 with the same seed in the same worker. Send a preview every ~50 ms as transferred Float32 batches.

### 5.3 Ink density and budget

- **Coverage model.** For randomly placed strokes, coverage c = 1 − exp(−ρ·w), where ρ is line density in mm/mm².
- **Length prediction.** L ≈ (A/w)·Σ −ln(1 − c). It agreed within 5-10% on one prototype but differed by ±30% across implementations, so finish with one quarter-resolution trial run.
- **Cap ledger.** Keep one ledger of ink per 5 mm cell across all layers and pens, including links.
- **Budget display.** Show metres, minutes from the real motion planner, pen lifts and a cap heat-map while sliders move.

### 5.4 Path order and joining

1. Merge strokes whose ends touch, within 0.05 mm.
2. Drop dots shorter than 0.5 mm in light areas (each costs a full pen lift).
3. Sort greedily by nearest endpoint with direction reversal, using a uniform grid. This takes milliseconds for 5k-50k strokes and cuts pen-up travel by 94-99.5% (measured).
4. Optionally run a neighbour-list 2-opt with don't-look bits: about 13-52 ms at 5k strokes for a further 17-23% (measured) [107]. vpype's O(n²) 2-opt needs about 4 s for the same gain [104].
5. Add tone-gated pen-down joins for gaps up to 1-5 mm. On 3,000 strokes this took a time model from 42 to 33 min (with assumed lift and travel figures) [108].
6. Douglas-Peucker simplification at 0.05-0.1 mm, last [106].

Never split a squiggle. To keep a darks-first reveal and let ink dry, sort within 5-10 tonal chunks instead of globally. On 3,000 strokes this cost about 5 min (measured in the time model).

### 5.5 A preview that predicts the paper

The existing `ink.js` [120] computes paper × exp(−absorb·density) on gamma-encoded values with hand-tuned constants. Extend it:
- per pen and per RGB channel;
- in linear light;
- with constants fitted from a scanned test sheet.

The test sheet holds tone ramps at 0.05-1.6 nominal coverage (hatched and random strokes), a 1-6 pass stacking series, a pen-down dot grid, and a speed series for the ballpoint. It is about 11 m of line and 4 minutes of plotting. Scan it at 300-600 dpi with a grey step wedge on the glass [110].

Random stroke overlap justifies the multiplicative model (Demichel independence) [109]. Use Kubelka-Munk only if a pen visibly scatters when drawn over black [112]. Show the preview blurred at the chosen viewing distance. e-David's experience is that real strokes come out darker and wider than simulated [92], which is why the constants should come from scans.

### 5.6 Colour pens (later)

Recommendation: a black-led sketch over sparse colour layers.
1. Unmix the photo into per-pen targets in optical-density space, preferring black for neutral darks, under the shared cap [111].
2. Plot light pens first and black last, re-unmixing the remaining error between layers.
3. Choose the 4-6 pens from scanned swatches.

Two reasons:
- DrawingBotV3's CMYK and Colour Match are closed Premium features, and both Stoli and another builder were unhappy with Colour Match [11][10][114][115].
- Mixbox models opaque paint mixing, not translucent ink, and is licensed non-commercial only [113].

Misregistration under about 0.3-0.5 mm between colour layers should be invisible at 0.5-1 m, derived from the limit of colour acuity [117].

### 5.7 What the Pi receives

Through `POST /api/pictures` (recipe plus paths) [120], the Pi receives:
- polylines in mm, grouped by pen and listed in plot order;
- the estimated time and line length.

Per 100 m (measured): 26-40k points, which is 0.39-0.59 MB as JSON, 0.21-0.31 MB as Float32, or 0.09-0.13 MB as delta-varint at 0.01 mm. On the B+'s wired LAN (about 3.4 MB/s) that uploads in under 0.2 s [130]; the WiFi dongle is unmeasured. The Pi re-checks the budget and the cap and plans motion; it never converts images.

---

## 6. Where it runs and how fast

**TypeScript in one Web Worker is enough.** The greedy loop is sequential, since each step depends on the previous erase, so use one worker. Measured on the M4 Pro at 1700×1200:
- 120 m with 13 rays: 0.06-0.13 s;
- 120 m with 720 rays: 1.9-4.3 s;
- a full Cooper default run: about 1.0-1.3 s.

Phones are probably 1-4 times slower (estimate; an A18 Pro core scores 0.85-0.99 of an M4-class core in reported Geekbench results [133]).

Worker mechanics:
- transfer ArrayBuffers both ways;
- tag every job with an id;
- cancel by terminating the worker, or by yielding through a MessageChannel (`setTimeout(0)` is clamped to 4 ms after five nested calls [125]);
- OffscreenCanvas 2D needs Safari 16.4 or later [126].

Kurvengefahr and Spiralist use the same pattern [136][137].

**Rust compiled to WebAssembly is not worth it yet.** Measured gains were 1.2-1.35× in JavaScriptCore and 1.08-1.30× in a warmed V8; a cold first call in V8 was slower than JavaScript. Keep a plain JavaScript path regardless: Lockdown Mode disables the JIT (the measured slowdown with JIT off was 15.6×, still usable for 13 rays) [128], and has been reported to block WebAssembly [129].

**WebGPU does not help the core.** It would help ML models and large filters such as Kuwahara at full resolution. But WebGPU, SharedArrayBuffer (and so WASM threads) and service workers all require a secure context, and plain http from a `.local` name or a LAN address is not one [122][123][124]. The plan deliberately serves the app over http so the page can open `ws://` sockets to the Pi [120]. In practice:
- the ML helpers run on single-threaded WASM: SlimSAM's encoder in about 3 s on a phone (estimate from a Pixel 8 Pro benchmark at 7.4 GMAC/s [134]);
- automatic matting models take 15-25 s on one thread [135];
- Informative Drawings at 864×608 takes about 23 s.

Serving over HTTPS would need certificate handling on iOS and `wss://` to the Pi; this is an open question.

**The Raspberry Pi 1 cannot do the conversion.** Depictor runs Cooper's converter on a Pi and notes that on a Pi Zero "the image conversion will take 15+ min" [121]. The Pi 1 B+ has the same core at 700 MHz instead of 1 GHz [131], so at least about 21 minutes (clock-scaled estimate). The same work takes 0.40 s in JavaScript on the M4 (measured). The settings behind Depictor's figure are not stated, so the ratio is only "about three orders of magnitude". Native-C estimates for the Pi 1 (about 1-2 s per 120 m at 13 rays) are lower bounds. The Pi should only plan motion and play.

---

## 7. Licences and clean-room notes

**Can be reused as code** (keep the notices):

| Licence | Projects |
|---|---|
| MIT | anvaka/streamlines [47]; linedraw, hatched, BrachioGraph [37][38][39]; plotterfun [65]; skeleton-tracing [70]; VTracer [72]; SSARCandy ETF/FDoG [45]; strandify [30]; primitive [56]; vpype [104]; BiRefNet [96]; Spiralist [137] |
| BSD | PINTR (BSD-3) [25][141]; FLIP (BSD-3) [88]; simplify-js (BSD-2) [106]; libdither DBS (BSD-2-style) [145]; Rougier's Voronoi stippler inside Im2Oil (BSD; keep its notice) [146] |
| ISC | flatbush [105]; d3-contour [73]; d3-delaunay |
| Apache-2.0 | SlimSAM, EdgeTAM, MediaPipe [94][95][99]; Paint Transformer, Virtual Sketching [74][78]; Depth Anything V2 Small [83] |
| CC0 / Unlicense | Tong et al., Im2Oil (CC0) [43][55]; SquiggleDraw (Unlicense) [66] |

Note that vpype's squiggles filter depends on pnoise, which is LGPL-2.1.

**Copyleft: reimplement unless the app itself is GPL.**
- GPL-3.0: Cooper's code [139], DrawingBotV3 free edition [140], Depictor [121], vpype-flow-imager [48].
- Potrace: GPL-2.0-or-later [71]. Makelangelo: GPL-2.0 [29].
- Kurvengefahr: GPL-2.0-only, which cannot be combined with GPL-3.0 code [136][138].
- AGPL: raster2svg, optimize-paths, imgly [142][143][98].
- StippleGen: LGPL-2.1 [144]. G'MIC: CeCILL [28].

**No licence or proprietary (ideas only):** kaspar98 string art, Reid's string, lineDrawer, SwiftSketch, APDrawingGAN2/UPDG, and the madegooddesigns tool (its code is readable in the page source but all rights reserved) [147]. Turk & Banks' 1996 code allows use but forbids selling it [49].

**Non-commercial:** Mixbox [113], RMBG-1.4/2.0 [97], CLIPasso [77], Stylized Neural Painting (its README says NC; its LICENSE file says CC0, so treat it as NC) [76], and the contour-style Informative Drawings weights, which were trained on NC-SA data and have no port. The commonly ported Informative Drawings weights are the anime style [81].

**Why GPL matters here.** Browser JavaScript is delivered to every client, so GPL code in the web app means offering its source under the GPL. For a private frame on a home LAN that costs little; publishing the app or selling frames would trigger it. This is a reading of the licences, not legal advice.

**Clean-room procedure.**
1. The research cards behind this report read the GPL sources line by line, so their pseudocode is not clean-room.
2. Section 4.1 is a re-formulation in residual ("need") terms, built on DrawingBotV3's public five-step description [21] and on measured behaviour.
3. The engineer should implement from 4.1 and the DrawingBotV3 documentation, should not open Cooper's `.pde` or DrawingBotV3's `.java` files while coding, should write tests from behaviour (lengths, angle statistics, ink per cell), and should record this provenance in the repository.
4. If the project will be GPL-3.0 anyway, porting directly is simpler and legal. Decide the licence before writing the code.

---

## 8. Risks and open questions for the owner

1. **Darkness ceiling.** Under the 45 mm cap, a 0.3 mm fineliner reaches about 42-54% coverage, roughly L* 72-82 depending on ink reflectance (estimate), against Stoli's near-solid black from about five overdrawn passes. Options:
   - a broader pen for the darks (0.8 mm at the cap reaches about 76% coverage);
   - the ballpoint, whose cap comes from the stack test (the plan's placeholder of 300 mm per cell would allow near-full coverage) [120];
   - accept softer charcoal greys.
2. **Drawing speed.** The plan's starting motion settings are 50 mm/s at 200 mm/s² [120]. A 5 mm stroke from stop to stop then averages about 16 mm/s, and a 10 mm stroke about 22 mm/s; reaching 50 mm/s takes 12.5 mm of acceleration and braking (derivation). Squiggle plots in the thread averaged 13-24 mm/s [2][8]. A 40-minute budget may therefore hold only about 35-60 m of chaotic sketch, not 120 m. Budget in minutes from the real planner, as the plan already intends.
3. **Pen lifts.** At the plan's 0.24 s per lift, 3,000-8,000 unchained strokes add 12-32 minutes. Chaining, links and longer squiggles are not optional.
4. **Stoli's settings are unknown**, and his scale is about 10 times our budget. The look will be sparser. Running the test in §1 is the cheapest way to check the hypothesis.
5. **Secure context.** Over plain http there is no WebGPU and no multithreaded WASM, so the ML helpers are slow on phones. Do you want HTTPS on the LAN? That would also need `wss://` to the Pi and certificate trust on iOS.
6. **The look is unverified on paper.** Everything above was judged on screen or by simulation. Plot ramps and two real pictures early, and refit the preview from scans.
7. **Portraits.** Darkest-first drawing piles strokes on pupils and glasses rims, links can slash across faces, and the algorithm struggles with washed-out or grainy photos [7]. Highlight masks, face-landmark exclusions and photo preparation are needed.
8. **Phone performance** is unmeasured; measure on your own phone before choosing ML models.
9. **Decisions needed from you:**
   - the viewing distance (sets σ in 4.2);
   - whether soft grey darks are acceptable with the fineliner;
   - per-picture budgets in minutes;
   - whether thin crossing lines are wanted on faces;
   - animals or portraits first;
   - whether the app will ever be shared or sold (decides GPL versus clean-room);
   - when colour pens matter.

---

## 9. References

### Section 1
1. V1E forum thread, "Wall-mounted pen plotter": https://forum.v1e.com/t/wall-mounted-pen-plotter/47355
2. Post 1: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/1
3. Post 7: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/7
4. Post 114: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/114
5. Post 131: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/131
6. Post 144: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/144
7. Post 188: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/188
8. Post 201: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/201
9. Post 203: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/203
10. Post 204: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/204
11. Post 209: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/209
12. Post 211: https://forum.v1e.com/t/wall-mounted-pen-plotter/47355/211
13. Elephant photo: https://us2.dh-cdn.net/uploads/db5587/original/3X/9/4/94a8d32ca27c40fe151c94565e90cd72b34dfc1d.jpeg
14. Portrait photo: https://us2.dh-cdn.net/uploads/db5587/original/3X/f/e/fe2c45ce73d7e5140542ff812e63ece6ffa9f29f.jpeg
15. Drawbot_image_to_gcode_v2: https://github.com/Scott-Cooper/Drawbot_image_to_gcode_v2
16. PFM_original.pde: https://github.com/Scott-Cooper/Drawbot_image_to_gcode_v2/blob/master/PFM_original.pde
17. PFM_squares.pde: https://github.com/Scott-Cooper/Drawbot_image_to_gcode_v2/blob/master/PFM_squares.pde
18. Image_Tools.pde: https://github.com/Scott-Cooper/Drawbot_image_to_gcode_v2/blob/master/Image_Tools.pde
19. Gcode.pde: https://github.com/Scott-Cooper/Drawbot_image_to_gcode_v2/blob/master/Gcode.pde
20. BotDrawing.pde: https://github.com/Scott-Cooper/Drawbot_image_to_gcode_v2/blob/master/BotDrawing.pde
21. DrawingBotV3 path-finding modules: https://docs.drawingbotv3.com/en/latest/pfms.html
22. DrawingBotV3 README: https://github.com/SonarSonic/DrawingBotV3/blob/master/README.md
23. AbstractSketchPFM.java: https://github.com/SonarSonic/DrawingBotV3/blob/master/src/main/java/drawingbot/pfm/AbstractSketchPFM.java
24. Register.java: https://github.com/SonarSonic/DrawingBotV3/blob/master/src/main/java/drawingbot/registry/Register.java

### Section 2
25. PINTR: https://github.com/javierbyte/pintr
26. Birsak et al. 2018: https://www.cg.tuwien.ac.at/research/publications/2018/Birsak2018-SA/Birsak2018-SA-preprint.pdf
27. Demoussel et al. 2022: https://archive.bridgesmathart.org/2022/bridges2022-63.pdf
28. G'MIC linify: https://gmic.eu/reference/linify.html
29. Makelangelo: https://github.com/MarginallyClever/Makelangelo-software
30. strandify: https://github.com/loiccoyle/strandify
31. Nehring-Wirxel, Lim & Kobbelt, VMV 2023: https://www.graphics.rwth-aachen.de/media/papers/351/paper_resampled_600.pdf
32. Salisbury et al. 1997: https://cs.brown.edu/people/jhughes/papers/Salisbury-OTF-1997/paper.pdf
33. Salisbury et al. 1994: https://web.cs.ucdavis.edu/~ma/SIGGRAPH02/course23/notes/papers/Salisbury94.pdf
34. Winkenbach & Salesin 1994: https://www.cin.ufpe.br/~sbm/p91-winkenbach.pdf
35. Praun et al., tonal art maps: https://gfx.cs.princeton.edu/proj/hatching/hatching.pdf
36. Webb et al., fine tone control: https://www.hhoppe.com/finetone.pdf
37. linedraw: https://github.com/LingDong-/linedraw
38. hatched: https://github.com/plottertools/hatched
39. BrachioGraph: https://github.com/evildmp/BrachioGraph
40. Kang et al. 2009 (ETF, FDoG): https://www.cs.princeton.edu/courses/archive/spr17/cos426/papers/Kang09.pdf
41. Kyprianidis thesis: https://publishup.uni-potsdam.de/files/6174/kyprianidis_diss.pdf
42. Tong et al. AAAI 2021: https://arxiv.org/abs/2012.09004
43. Tong et al. code: https://github.com/TZYSJTU/Sketch-Generation-with-Drawing-Process-Guided-by-Vector-Flow-and-Grayscale
44. Tschumperlé, GRETSI 2011: https://tschumperle.users.greyc.fr/publications/tschumperle_gretsi11.pdf
45. Coherent-Line-Drawing: https://github.com/SSARCandy/Coherent-Line-Drawing
46. Jobard & Lefer: https://www.cg.tuwien.ac.at/courses/Visualisierung1/2015W/exercises/Streamlines_Jobard&Lefer.pdf
47. anvaka/streamlines: https://github.com/anvaka/streamlines
48. vpype-flow-imager: https://github.com/serycjon/vpype-flow-imager
49. Turk & Banks: https://faculty.cc.gatech.edu/~turk/streamlines/streamlines.html
50. Pnueli & Bruckstein, Gridless Halftoning: https://freddy.cs.technion.ac.il/wp-content/uploads/2018/01/Gridless-Halftoning-A-Reincarnation-of-the-Old-Method.pdf
51. Ostromoukhov 1999: https://www.cs.princeton.edu/courses/archive/fall00/cs597b/papers/SIGGRAPH99_FacialEngraving_1200dpi.pdf
52. Philbrick & Kaplan: https://cs.uwaterloo.ca/~csk/publications/Papers/philbrick_kaplan_2022.pdf
53. Litwinowicz 1997: https://www.cs.princeton.edu/courses/archive/fall00/cs597b/papers/litwinowicz97.pdf
54. Hertzmann 1998: https://www.cs.princeton.edu/courses/archive/fall00/cs597b/papers/hertzmann98.pdf
55. Im2Oil: https://github.com/TZYSJTU/Im2Oil
56. primitive: https://github.com/fogleman/primitive
57. Durand et al. 2001: https://graphics.cs.yale.edu/sites/default/files/strokes.pdf
58. Wong 1999: https://web.archive.org/web/20250616064537/https://www.graphics.cornell.edu/pubs/1999/Won99.pdf
59. Tresset & Deussen, AISB50: https://www.doc.gold.ac.uk/aisb50/AISB50-S04/AISB50-S4-Tresset-paper.pdf
60. Secord 2002: https://www.cs.ubc.ca/labs/imager/tr/2002/secord2002b/secord.2002b.pdf
61. Kaplan & Bosch, TSP Art: https://cs.uwaterloo.ca/~csk/publications/Papers/kaplan_bosch_2005.pdf
62. Deussen et al., LBG stippling: http://graphics.uni-konstanz.de/publikationen/Deussen2017LindeBuzoGray/WeightedLindeBuzoGrayStippling_authorversion.pdf
63. Chiu et al. 2015: https://diglib.eg.org/handle/10.1111/cgf12761
64. Li & Mould 2012: https://gigl.scs.carleton.ca/papers/artect2012_cld_final.pdf
65. plotterfun: https://github.com/mitxela/plotterfun
66. SquiggleDraw: https://github.com/gwygonik/SquiggleDraw
67. DrawingBotV3 PFMSpiralBasic: https://github.com/SonarSonic/DrawingBotV3/blob/master/src/main/java/drawingbot/pfm/PFMSpiralBasic.java
68. Dori & Liu, Sparse Pixel Vectorization: https://doi.org/10.1109/34.754586
69. Winnemöller et al. 2012 (XDoG): https://www.cs.princeton.edu/courses/archive/spring15/cos426/papers/Winnemoeller12.pdf
70. skeleton-tracing: https://github.com/LingDong-/skeleton-tracing
71. Potrace: https://potrace.sourceforge.net/
72. VTracer: https://github.com/visioncortex/vtracer
73. d3-contour: https://github.com/d3/d3-contour
74. Paint Transformer: https://github.com/Huage001/PaintTransformer
75. Learning to Paint: https://github.com/hzwer/ICCV2019-LearningToPaint
76. Stylized Neural Painting: https://github.com/jiupinjia/stylized-neural-painting
77. CLIPasso: https://github.com/yael-vinker/CLIPasso
78. Virtual Sketching: https://github.com/MarkMoHR/virtual_sketching
79. SLDgen: https://github.com/tanguymagne/SLDgen
80. Liu et al., CVPR 2026: https://arxiv.org/abs/2604.02752
81. Informative Drawings: https://github.com/carolineec/informative-drawings
82. TEED: https://github.com/xavysp/TEED
83. Depth Anything V2: https://github.com/DepthAnything/Depth-Anything-V2
84. Baqai, Taylor & Allebach 1999 (DBS): https://www.imaging.org/common/uploaded%20files/pdfs/Papers/1999/RP-0-93/1782.pdf
85. Chizhov et al. 2022: https://arxiv.org/abs/2012.02344
86. Pang et al. 2008 (structure-aware halftoning): https://ttwong12.github.io/papers/structurehalftone/texhalftone.pdf
87. Jiang et al. 2023 (CSSIM): https://arxiv.org/abs/2304.12152
88. FLIP: https://github.com/NVlabs/flip
89. Kite, PhD thesis: https://users.ece.utexas.edu/~bevans/students/phd/tom_kite/phd.pdf

### Section 4
90. DrawingBotV3 PFMSketchLinesBasic.java: https://github.com/SonarSonic/DrawingBotV3/blob/master/src/main/java/drawingbot/pfm/PFMSketchLinesBasic.java
91. Kyprianidis et al. 2009, anisotropic Kuwahara: https://www.kyprianidis.com/p/pg2009/jkyprian-pg2009.pdf
92. Deussen et al. 2012, e-David: https://geometry.stanford.edu/lgl_2024/papers/dlpt-fgsppm-12/dlpt-fgsppm-12.pdf

### Section 5
93. SlimSAM-77 ONNX: https://huggingface.co/Xenova/slimsam-77-uniform
94. SlimSAM: https://github.com/czg1225/SlimSAM
95. EdgeTAM: https://github.com/facebookresearch/EdgeTAM
96. BiRefNet: https://github.com/ZhengPeng7/BiRefNet
97. RMBG-1.4: https://huggingface.co/briaai/RMBG-1.4
98. imgly background-removal: https://github.com/imgly/background-removal-js
99. MediaPipe Face Landmarker: https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker
100. Apple photo cutouts: https://support.apple.com/en-gb/HT213459
101. Kyprianidis et al. 2010, polynomial anisotropic Kuwahara: https://www.kyprianidis.com/p/tpcg2010/jkyprian-tpcg2010.pdf
102. Winnemöller et al. 2006: https://cs.colby.edu/courses/S16/cs365/papers/winnemoller-videoAbstraction-SIG06.pdf
103. Fast Guided Filter: https://arxiv.org/abs/1505.00996
104. vpype: https://github.com/abey79/vpype
105. flatbush: https://github.com/mourner/flatbush
106. simplify-js: https://github.com/mourner/simplify-js
107. Johnson & McGeoch 1997: https://www.cs.ubc.ca/~hutter/previous-earg/EmpAlgReadingGroup/TSP-JohMcg97.pdf
108. Butler, optimising plots: https://nb.paulbutler.org/optimizing-plots-with-tsp-solver/
109. Amidror & Hersch 2000: https://lspwww.epfl.ch/publications/colour/naddaiinsfcp_00.pdf
110. Hébert & Hersch 2015: https://lspwww.epfl.ch/publications/colour/bmfchr_15.pdf
111. Ruifrok & Johnston 2001: https://helios2.mi.parisdescartes.fr/~lomn/Cours/ACP/Complement/Ruifrok_Quantification_of_histochemical_staining2001.pdf
112. Curtis et al. 1997: https://grail.cs.washington.edu/projects/watercolor/paper_small.pdf
113. Mixbox: https://github.com/scrtwpns/mixbox
114. DrawingBotV3 CMYK: https://docs.drawingbotv3.com/en/latest/cmyk.html
115. DrawingBotV3 Colour Match: https://docs.drawingbotv3.com/en/latest/colourmatch.html
116. scruss CMYK plots: https://scruss.com/blog/2021/08/23/some-okay-cmyk-results-from-drawingbot-finally/
117. Mullen 1985: https://pmc.ncbi.nlm.nih.gov/articles/PMC1193381
118. NPRportrait 1.0: https://arxiv.org/abs/2009.00633v1
119. NPRgeneral benchmark: https://gigl.scs.carleton.ca/benchmark.html
120. Project files, as they were during the research, in retraject at commit `b1ed0bf`: retraject's [`LIVING_PICTURE.md`](https://github.com/jkulcsar/retraject/blob/b1ed0bf/LIVING_PICTURE.md) (the budget, 0.24 s per lift, the 45 mm and 300 mm caps), retraject's [`LIVING_PICTURE_SOFTWARE.md`](https://github.com/jkulcsar/retraject/blob/b1ed0bf/LIVING_PICTURE_SOFTWARE.md), the software plan's draft, now [`PLAN.md`](../../PLAN.md) (`POST /api/pictures`; the app served over plain http; 50 mm/s at 200 mm/s²), and retraject's [`prototypes/generators/ink.js`](https://github.com/jkulcsar/retraject/blob/b1ed0bf/prototypes/generators/ink.js), which has since moved to this repository's [`prototypes/generators/`](../../prototypes/generators/README.md) unchanged

### Section 6
121. Depictor: https://github.com/Iqwertz/Depictor
122. MDN, secure contexts: https://developer.mozilla.org/en-US/docs/Web/Security/Secure_Contexts
123. MDN, SharedArrayBuffer: https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/SharedArrayBuffer
124. MDN, WebGPU: https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API
125. HTML spec, timers: https://html.spec.whatwg.org/multipage/timers-and-user-prompts.html
126. WebKit, Safari 16.4: https://webkit.org/blog/13966/webkit-features-in-safari-16-4/
127. WebGPU in major browsers: https://web.dev/blog/webgpu-supported-major-browsers
128. Lockdown Mode disables the JIT: https://daringfireball.net/2024/06/apple_disables_webkits_jit_in_lockdown_mode
129. WebKit bug 273824: https://bugs.webkit.org/show_bug.cgi?id=273824
130. Pi B+ network benchmark: https://pidramble.com/node/24
131. Raspberry Pi processors: https://www.raspberrypi.com/documentation/computers/processors.html
132. Pi benchmarks: https://leoncode.pages.dev/articles/raspberry-pi-benchmarks
133. A18 Pro Geekbench: https://www.macrumors.com/2024/09/11/a18-pro-chip-geekbench-benchmark-result/
134. Pixel 8 Pro WASM/WebGPU benchmark: https://huggingface.co/spaces/Xenova/webgpu-embedding-benchmark/discussions/31
135. img.ly browser timings: https://img.ly/blog/browser-background-removal-using-onnx-runtime-webgpu/
136. Kurvengefahr: https://github.com/tibordp/kurvengefahr
137. Spiralist: https://github.com/winchxyz/spiralist

### Section 7
138. GNU licence compatibility list: https://www.gnu.org/licenses/license-list.html
139. Cooper LICENSE: https://github.com/Scott-Cooper/Drawbot_image_to_gcode_v2/blob/master/LICENSE
140. DrawingBotV3 LICENSE: https://github.com/SonarSonic/DrawingBotV3/blob/master/LICENSE
141. PINTR LICENSE: https://github.com/javierbyte/pintr/blob/HEAD/LICENSE
142. raster2svg: https://github.com/sameer/raster2svg
143. optimize-paths: https://www.npmjs.com/package/optimize-paths
144. StippleGen: https://github.com/evil-mad/stipplegen
145. libdither: https://github.com/robertkist/libdither
146. Rougier 2017 (Voronoi stippler): https://github.com/ReScience-Archives/Rougier-2017
147. madegooddesigns crosshatching tool: https://madegooddesigns.com/tools/crosshatching/
