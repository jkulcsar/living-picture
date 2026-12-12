# The plotter's mechanics — parts and where to buy them

*Moved here from [retraject](https://github.com/jkulcsar/retraject) on
2026-12-12, where it was `MECHANICS.md`. Its history until then is there,
up to commit `915508a` (last changed in `f913907`, 2026-12-03).*

*Researched 2026-11-14 for Phase 2 of [`LIVING_PICTURE.md`](../../LIVING_PICTURE.md):
the CoreXY mechanics after [PlotteRXY](https://github.com/jamescarruthers/PlotteRXY).
Nothing here is ordered yet. Prices and stock were read from the shops'
pages that day and will move; anything that could not be seen on a live
page is marked "not verified".*

> **The fallback since 2026-11-23.** The plotter's mechanics are now
> bought: an LY Drawbot CoreXY A3L kit (`LIVING_PICTURE.md` Phase 2).
> This research stays for the case that the kit fails the Phase 2 gate
> or is outgrown, and PlotteRXY is built after all. §1 sizes the frame
> for the IKEA BESTÅ box, which is no longer the plan; its formulas hold
> for any other size.

## 1. Size first

The rails are cut to length, so the size has to be settled before
anything is ordered.

PlotteRXY's rule (its `Hardware/readme.md`): for a drawing area of
W × L, the X rails are W + 260 mm, the Y rails L + 200 mm, and the gantry
beam is the Y rail minus 13 mm. The beam runs parallel to the Y rails and
travels along the X rails.

The rule does not give the outside size of the whole mechanism. From the
project's frame diagram and part models:

- The X rails (20×40, 20 mm in the drawing plane, 40 mm deep) run the
  full length, with a 5.6 mm end cap on each end.
- The Y rails sit between the X rails.
- The Y-axis carriages straddle the X rails. The carriage model
  (`YAxisCarriage_2.3mf`) is 67 mm across the rail, with its two wheel
  axles 40 mm apart and centred, so it sticks out 23.5 mm beyond each X
  rail's outer edge.

So the mechanism needs, at zero clearance:

- along the X rails: X + 11 mm;
- across them: Y + 87 mm (Y, plus 2 × 20 mm of rail, plus 2 × 23.5 mm of
  carriage).

In the BESTÅ box, taking the plan's estimate of the inside (about
560 mm wide and 600 mm high; measure the real box first):

| | Beam vertical: X rails top and bottom | Beam horizontal: X rails left and right |
|---|---|---|
| X rails, 2 × 20×40 | 549 mm | 589 mm |
| Y rails, 2 × 20×40 | 513 mm | 473 mm |
| Gantry beam, 1 × 20×20 | 500 mm | 460 mm |
| Picture, width × height | about 29 × 31 cm | about 27 × 33 cm |
| The beam's weight rests on | the bottom rail's wheels | the belts and motors |

What follows from it:

- **Turning the plotter does not gain area.** Both layouts come to about
  9 dm². The decision in `LIVING_PICTURE.md` §2, beam vertical with its
  weight on the wheels, costs nothing in picture size, so whether the
  motors could carry the beam does not need an answer.
- For the record, rough estimates and not measured: the moving beam with
  its carriages and the pen weighs about 0.5 kg, or 5 N. A 17HS4401 at
  1.0–1.2 A holds roughly 0.3 Nm, which on a 20-tooth pulley (6.4 mm
  radius) is about 45 N per motor. Powered, the motors would hold the
  beam with a wide margin. Unpowered, it would slide down, so it could
  not park with the drivers off (the Phase 3 gate).
- **The plan's 35 × 33 cm is not reachable in either layout** once the
  carriages' overhang is counted. Phase 2's wording "with the X axis
  vertical, so the gantry beam hangs vertical" also mixes the two
  layouts: in PlotteRXY's naming, vertical X rails mean a horizontal
  beam.

Before the rails are cut:

1. Measure the box's inside: width, height, and the depth behind the
   door.
2. Print one Y-axis carriage with the next batch and check the 23.5 mm
   overhang on a short piece of rail.
3. Allow a few millimetres of clearance on each side and recompute the
   five lengths with the formulas above.

## 2. What to buy

From PlotteRXY's parts list, a public Google Sheet linked from its
README, reduced to what this build needs. Its controller board, solenoid
pen lift, limit switches, 24 V supply, connectors and motors drop out:
we have the Pi, the CNC shield and the 17HS4401s, and use a servo pen
lift and hall sensors.

| Part | What it does | The list says | Buy |
|---|---|---|---|
| V-slot 20×40, cut, both ends tapped M5 | The frame: two X rails, two Y rails. The tapped ends hold the end caps, which are structural | 4 pieces | 4 |
| V-slot 20×20, cut, both ends tapped M5 | The gantry beam | 1 piece | 1 |
| V-wheel, 24 mm, with bearings | Rolls in the rail's V-groove | 10 | 12 |
| Eccentric spacer, 6 mm, 8 mm across flats | An off-centre bushing: turning it presses a wheel against the rail | 4 | 6 |
| GT2 belt, 9 mm wide | Two loops, together 4 × X + 4 × Y: 4.3 m for the beam-vertical sizes | about 6 m for an A2 machine | 5 m |
| GT2 pulley, 20 teeth, for 9 mm belt, 5 mm bore | On the two motor shafts | 2 | 2 |
| F605ZZ flanged bearing, 5 × 14 × 5 mm | Used in pairs as the idler rollers the belts turn around | 28 | 30 |
| Shim, 10 × 5 × 1 mm | Sets the heights of wheels and bearings | 64 | 70 |
| Spacer, 6 mm, for M5 | Sets wheel heights | 15 | 15 |
| Shoulder bolt, 5 mm shoulder, M4 thread | Wheel axles; the list's author found plain bolts not straight enough | no number given | about 10–12, one per wheel (my estimate); lengths from the models |
| M5 T-nut, flat slide-in type, not drop-in | Fixes the printed parts to the rails. The parts sit in the V-groove, so drop-in nuts don't fit | no number given | count from the models; they slide in from the rail ends before assembly |
| M5 screws, M5 lock nuts, M3 × 8 for the motors | | M3: 8; the rest not given | count from the models |
| PETG filament | About 350 g and 13 h of printing, over two plates | | 1 spool |

The printed parts come from the project's `Hardware` folder; the number
at the end of a file name is how many to print. Use the 20×20 Y-axis
folder. For the motor and pulley mounts the author recommends the V2
layout for new builds but marks it untested; V1 is the tested one.

## 3. Where to buy (checked 2026-11-14)

No single shop has everything. The practical split is Dold for what
needs machining or is special, and 3dware.ch for the rest.

### 3dware.ch

Dürnten ZH; an OpenBuilds dealer with a walk-in shop. Free Priority
shipping from CHF 99.

| Part | Product | CHF | Stock shown |
|---|---|---|---|
| V-wheel | [Kunststoffrad POM V-Typ mit Lager](https://www.3dware.ch/de/zubehor/mechanik-zubehor/3dware-ch-handelsware-fur-openbuilds-kunststoffrad-pom-v-typ-mit-lager-01900963-3), sold for OpenBuilds; diameter not stated, check it is the 24 mm size | 1.70 | 198 |
| Belt | [GT2 Riemen 9mm breit](https://www.3dware.ch/de/zubehor/riemen/3dware-ch-handelsware-01900906-9-gt2-riemen-9mm-breit), priced per metre, delivered in one piece | 4.20 / m | 69 |
| Pulley | [GT2 9mm Riemenscheibe 20 Zähne 5mm Bohrung](https://www.3dware.ch/de/zubehor/riemen/3dware-ch-handelsware-01900947-20-gt2-9mm-riemenscheibe-20-zahne-5mm-bohrung) | 3.50 | 6 |
| 6 mm spacer | [OpenBuilds Aluminium Abstandshalter 6mm](https://www.3dware.ch/de/zubehor/profile-und-zubehor/openbuilds-01901014-6-openbuilds-aluminium-abstandshalter-6mm) | 0.50 | 382 |
| Shim 10 × 5 × 1 | [OpenBuilds Präzisions-Unterlegscheibe 10x5x1mm](https://www.3dware.ch/de/zubehor/schrauben-verbindungstechnik/openbuilds-01901029-10-openbuilds-prazisions-unterlegscheibe-10x5x1mm) | 0.50 | 193 |
| T-nut | [T-Nut einfädelbar für OpenBuilds](https://www.3dware.ch/de/zubehor/profile-und-zubehor/3dware-ch-handelsware-01901056-2-t-nut-einfadelbar-fur-openbuilds), M5, slide-in | 0.40 | 266 |
| M5 screws | [OpenBuilds Schraube mit niedrigem Kopf M5](https://www.3dware.ch/de/zubehor/schrauben-verbindungstechnik/openbuilds-01901020-20-openbuilds-schraube-mit-niedrigem-kopf-m5-20mm), 6 to 65 mm | 0.20–0.40 | all lengths in stock |
| M5 lock nut | [OpenBuilds Sechskant Kontermutter M5](https://www.3dware.ch/de/zubehor/schrauben-verbindungstechnik/openbuilds-01901015-6-openbuilds-sechskant-kontermutter-m5-silber) | 0.20 | 940 |
| Eccentric spacer | [OpenBuilds Exzentrischer Abstandshalter 6mm](https://www.3dware.ch/de/zubehor/profile-und-zubehor/openbuilds-01901018-3-openbuilds-exzentrischer-abstandshalter-6mm) | 2.80 | **0, cannot be ordered** |
| V-slot, fixed lengths only | [20×40 × 1000 mm silver](https://www.3dware.ch/de/zubehor/profile-und-zubehor/openbuilds-01901041-1000-openbuilds-v-slot-profil-20mm-x-40mm-x-1000mm-silber) / [black](https://www.3dware.ch/de/zubehor/profile-und-zubehor/openbuilds-01901024-1000-openbuilds-v-slot-profil-20mm-x-40mm-x-1000mm-schwarz); [20×20 × 1000 mm silver](https://www.3dware.ch/de/zubehor/profile-und-zubehor/openbuilds-01901042-1000-openbuilds-v-slot-profil-20mm-x-20mm-x-1000mm-silber) | 21.95 / 23.45; 15.95 | 15 / 41; 73 |

3dware has no cutting or tapping service (its service page lists CAD
work, training, a print service and printer maintenance) and no F605ZZ:
it has 605ZZ without a flange, F625ZZ and F695ZZ. Its shims cost seven
times Dold's.

### Dold Mechatronik (Germany)

- **V-slot cut to the millimetre**, 50 to 6000 mm, with M5 end tapping as
  an option: [20×40](https://www.dold-mechatronik.de/Aluminum-Profile-20x40-V-Slot-Type-Groove-6-062kg-m-Customized-Cutting-50-to-6000mm)
  EUR 14 per metre, [20×20](https://www.dold-mechatronik.de/Aluminum-Profile-20x20-V-Slot-Type-Groove-6-044kg-m-Customized-Cutting-50-to-6000mm)
  EUR 8 per metre (black: 15 and 9), plus EUR 0.50 per cut, incl. German
  VAT. The tapping surcharge, and a minimum machining charge that may
  apply, only show in the basket: about EUR 55–75 for the five pieces,
  incl. German VAT (not verified in a basket).
- **[F605ZZ](https://www.dold-mechatronik.de/Miniature-Flanschkugellager-F-605-ZZ-5x14x5-mm)**,
  EUR 2.65 each from 10 pieces.
- **[Shoulder bolts](https://www.dold-mechatronik.de/FITTING-SCREW-WITH-SHOULDER_1)**
  (Ganter, 5-M4, lengths 5 to 40 mm), EUR 2.89–3.69.
- **DIN 988 shims** 5 × 10 × 1 mm, from EUR 0.07.
- All "incl. 19% VAT", shown as "Sofort verfügbar".
- **Shipping to Switzerland:** DHL, EUR 19.90 (up to 1 m long and 10 kg).
  Dold's FAQ says a Swiss delivery and billing address is invoiced
  without German VAT. Swiss import VAT (8.1%) and the carrier's clearance
  fee come on top; Dold does not state them.
- Missing here: eccentric spacers, and GT2 belt and pulleys in 9 mm.

### Others

- **[123kugellager.ch](https://www.123kugellager.ch/kugellager-gehauselager/rillenkugellager/einreihig/f605-zz)**:
  F605-ZZ (brand GEN) CHF 1.79 each for 25–49 pieces, incl. VAT, "50+
  stücke auf Lager". Cheaper than Dold if the bearings are ordered on
  their own. Shipping cost and the flange size of this make not verified.
- **[Ooznest](https://ooznest.co.uk/product/6mm-wheel-eccentric-spacer-nut/)**
  (UK): the only stock of the eccentric spacers that could be verified,
  £2.20 incl. UK VAT, "10000+ in Stock". It also cuts and taps V-slot;
  those prices and the shipping to Switzerland show only in the basket.
  A UK parcel for six spacers is hardly worth it: ask 3dware about a
  restock first.
- **Mädler** (Swiss): 5-M4 shoulder bolts, CHF 4–5 each excl. VAT, with a
  CHF 15 fee on orders under CHF 100.
- **Not suitable:** Motedis (no V-slot), RatRig (no longer cuts to
  length), bastelgarage.ch and 3djake.ch (no F605ZZ).

### Rough cost

Not yet totalled in a basket:

- 3dware, small parts and PETG: about CHF 110–125;
- Dold, rails, bearings, shoulder bolts, shims and shipping, with Swiss
  import VAT: about CHF 175–190, plus DHL's clearance fee;
- eccentric spacers: about CHF 17.

About CHF 300–330 in all. `LIVING_PICTURE.md` §7 had £100–125, which
was based on the parts list's AliExpress prices.

## 4. Order of work

1. Buy the BESTÅ box and measure its inside.
2. Print one Y-axis carriage and check the overhang.
3. Claude reads the fastener counts and lengths from the part models and
   recomputes the five rail lengths from the measurements.
4. Order from Dold (rails cut and tapped, bearings, shoulder bolts,
   shims) and 3dware (everything else). Eccentric spacers from a 3dware
   restock, or Ooznest.

Sources: PlotteRXY's README, `Hardware/readme.md`,
`Hardware/DriveAndPulley_Options/readme.md` and part models (3MF), and
its parts list (Google Sheet); the shops' product, shipping and FAQ
pages named above, read on 2026-11-14.
