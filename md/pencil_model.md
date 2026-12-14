# How a pencil line forms: the aspects, and the deposit model (Dec 5 2026)

The owner's idea: a pencil line is a weighted sum of what makes it. Each aspect is written down
here, then compared with what research says, then how OneCoat's **deposit model**
(`Look::physical`, `src/tooth.rs`, `Shade::deposit` in `src/pencil.rs`) does it.

## The owner's aspects

| # | Aspect (the owner's words) | What it means physically |
|---|---|---|
| 1 | The shape and bump map of the paper | Paper is a landscape of tiny mountains (the **tooth**) with **fibres** lying on it. It decides *where* graphite can land. |
| 2 | The colour of the pencil | The graphite's own grey, and how much light it lets through. Graphite also shines a little (**sheen**). |
| 3 | The pressure: only mountain tops, or the valleys too | The **load** sets how deep the lead reaches into the landscape. Light: only the peaks take graphite, so the line is grainy. Hard: the lead reaches the valleys too, so the line is darker *and* more even. |
| 5 | Little pressure gives a thinner line (the owner, Dec 5) | Lightly, only the tip of the lead touches. Pressing sinks it into the soft paper, so more of its cone touches and the line widens. |
| 4 | A stroke crossing itself, especially in a new direction, puts a lot of new graphite on the mountains | A lead wears graphite mostly onto the **faces** of the bumps that face its motion. A pass the same way meets faces already covered; a pass in a new direction meets bare faces, so it darkens more. |

## What research says

- **Paper as a height field, graphite on its peaks.** Costa Sousa & Buchanan (1999, 2000) model
  paper as a height field. Each pass of the lead leaves graphite depending on the pressure,
  the paper's height and friction. Their papers are old but are still the basis of pencil
  rendering. Lee, Kwon & Lee (2006) light such a height field for real-time pencil rendering.
  The same idea is used for wax crayons (Rudolf et al., "A bidirectional deposition model of wax
  crayons", 2005). That paper also makes deposits depend on contact force and direction.
- **New: "The physics of pencil drawing" (Bertin, preprint, 2026).**
  - It measures pencil drawing as **wear**: graphite breaks off the lead where it rubs on the
    rough paper.
  - The graphite laid grows **linearly with the load**, as in **Archard's law** of wear, across
    pencil grades.
  - Measured with a profilometer, the paper's surface is **self-affine** (fractal).
  - The graphite lands unevenly, along the fibrous surface.
  - Debris acts as a **third body** between lead and paper (crumbs that carry load and smear).

  It is a preprint, not yet peer-reviewed. I could only read its summary: the full text was not
  reachable from here.
- **Paper roughness.** Studies of pencil-drawn electronics agree that paper needs some roughness
  for the lead to wear off at all (about 1–5 µm). Smooth glossy paper takes almost none, and
  rougher paper takes more graphite.

How the owner's aspects compare:

| Aspect | Supported by | Notes |
|---|---|---|
| 1 paper shape | Sousa & Buchanan; Bertin (self-affine, fibres) | Matches. Research adds that the surface is fractal and that fibres matter. |
| 2 colour | Sousa & Buchanan (lead hardness sets darkness) | Matches. Darkness saturates as layers pile up (light passes through less and less). |
| 3 pressure → peaks or valleys | Bertin (linear in load); Sousa & Buchanan (pressure sets contact) | Matches the owner's photo: light is grainy, hard is even. Research adds the third body: crumbs smear into valleys more the harder you press. |
| 4 new direction lays new graphite | Wax-crayon model (direction-dependent deposit); the physics of wear (the leading faces of bumps take the load) | Plausible. I found no study measuring it for graphite. |

## The deposit model

Per pixel, per pass of the lead (a crossing stroke has two passes there):

1. **Paper** (`tooth.rs`): a height field normalised to spread 1. It is made of self-affine
   roughness (Hurst exponent 0.7; wavelengths from about 2.4 px down to 0.3 px), plus 3 500
   fibres (ridges about 0.2 px wide and 7–20 px long, lying a bit more along one direction). Its
   slope is kept too. It repeats every 154 px.
2. **Load**: the pressure (0.2 → 1.0 of full), times the lead's flat face across the stroke
   (full in the middle, falling off at the edge), times ridges on the lead's tip (streaks along
   the stroke).
3. **Reach**: the lead touches the paper above a level that falls with the load. At no load only
   heights above +1.8 spreads touch it; at full load everything above −1.8 spreads does. The
   contact is softened by 0.5 spread, and more when zoomed out, so the average stays right.
4. **Faces**: a bump face sloping up against the lead's motion is touched sooner and takes more
   (`face` = 1.0).
5. **Laid graphite** = deposit (1.4) × load × touched × face, plus smear (0.7) × load² (crumbs in
   the valleys). This is multiplied by the graphite's own flakes (from the owner's photo) and
   by slight broad unevenness.
6. **Passes add up**: thickness = sum of passes. What you see is 1 − e^(−thickness), so layers
   saturate, as light passing through graphite does. A pass in a new direction touches new faces
   and new pixels, so it darkens more than a second pass the same way.
7. **Specular highlight** (`sheen` 0.4): under a heavy load, graphite on the peaks is pressed
   flat into tiny mirrors. Where a peak's side faces the light (top left), it glints lighter.
8. **Valley shadow** (`shadow` 1.2, owner's idea): light falls low from the top left. Under the
   line, slopes facing away from it and deep valleys lie in shade, so the paper showing between
   the graphite is not bright white.
9. **Smear threshold**: crumbs only crush and smear under a firm press (load from 0.55 up), so
   medium pressure stays grainy and hard pressure fills in evenly (`smear` 1.8, load 0.35 → 1.2).
10. **Blend** (`blend`): the deposit model and the look model mixed linearly. 1 is the deposit
    model alone, 0.5 is half each.

Not modelled yet:
- graphite already on the paper changing how the next pass grips;
- the lead wearing flat over a stroke;
- the paper's dent changing the height field (the dent is drawn separately, as before).

11. **Tilted lead** (owner's observation): the pencil leans towards the hand (`hand` 225°,
    up-left, for a left-hander; `lean` 0.8). On the side away from the hand the lead's worn flat
    gives a crisp edge; on the hand's side its rounded flank brushes further out with less load,
    touching only the peaks, so the edge frays.

12. **Width with pressure** (aspect 5): half width × (0.45 + 0.75 × pressure^0.7). That is
    0.45 at no pressure, 0.73 at a quarter, 0.91 at a mouse's half, 1.2 at full. A cone sunk
    into a soft layer touches a circle growing about as the square root of the load, and the
    lead's worn flat adds a little. 0.7 lies between the two. It applies in both models. (Before:
    0.8 → 1.2, linear.)

## Trade-off seen in the comparison

Since the deposit model was made darker, a medium-pressure single pass is already nearly
saturated, so double passes and crossings darken it only a little. The 50/50 blend keeps visible
crossings (from the look model's overlap) and gets the deposit model's grain and pressure
behaviour.

## Status

Built next to the look model and switched off: `physical: false`. Compare them with
`LOOK="physical=1" pencil_sheet …`. It becomes the default if the owner approves it.
