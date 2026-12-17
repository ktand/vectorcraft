# Cutting with VectorCraft: user guide

> **For:** anyone using this fork to prepare and cut designs on a Silhouette cutter · **Machines:** the Cameo 4
> family first (Cameo 3, 4, 4 Plus, 4 Pro, 5, 5 Plus and Portrait 3, 4 are recognised) · **Status:** tested on a Cameo 4 (sending, cutting, the
> origin, curves); a few steps are still to be confirmed on the machine ([hardware checks](hardware-validation.md))

VectorCraft can send a design straight to a cutting machine. This guide walks through it in the order you'd
usually work: set up the mat, choose what is cut and how, make cut lines, arrange the pieces, check the job,
send it.

## Your first cut

1. Open or draw your design. (An SVG from the web may come in at the wrong size: see section 2, "Is it the right
   size?")
2. Window › Workspace › **Cutting**.
3. In the **Cutting Mat** panel, choose your mat. The panel says in red if the artboard doesn't fit on it.
4. Every object is cut along its lines at first (Cut Settings › Whole Job › **Default**: Cut). For stickers you
   print first, see Contour and Sticker sheets (section 5) and Print & Cut (section 7).
5. Click **Send to Cutter…** at the top of Cut Settings. Switch the machine on, plug it in by USB and close
   Silhouette Studio; the machine shows under **Cutter** (click **Find Cutters** if it doesn't).
6. Under **Tool Settings**, choose the **Material**, and the **Tool** that's in the machine.
7. Load the mat with the machine's load button. Click **Test Cut**: a small square with a triangle inside is cut
   in a corner. Raise or lower **Force** until the triangle lifts out cleanly without cutting the backing.
8. Click **Send**. When it's done, unload the mat with the machine's button.

### Projects: a guided start

For the usual kinds of job, the **Projects** panel (first in the strip of icons) walks you through it. Choose
what you're making:

- **Iron-On (Heat Transfer Vinyl):** a design pressed onto fabric.
- **Vinyl Decal (Adhesive Vinyl):** a sticker of vinyl for a window, a wall or a mug, moved with transfer tape.
- **Sticker Sheet (Print & Cut):** printed stickers cut out round their edges.
- **Stencil:** a sheet with the design cut out, the middles of letters kept by bridges.

The panel lists the project's steps, from preparing the design to pressing or applying it. A step VectorCraft can
do has a button: **Set Up** sets the cut for the project in one go (an iron-on is cut mirrored with a weed box; a
decal as drawn with a weed box and weed lines; either, with several fill colours, colour by colour with
Knockout and Align Marks, and the matching material unless you have chosen one of the right kind), **Make
Sticker Sheet** and **Add Bridges** work on the selected designs, and **Print…** and **Send to Cutter…** open
those windows. Tick each step as you finish it; a set-up step ticks itself while its settings are on the
document. **Start Over** clears the ticks, not the document.

If the Projects icon isn't in your strip (a Cutting workspace saved with an older version), choose Window ›
Workspace › Reset Cutting, or open it from Window › Cutting › Projects.

## 1. The Cutting workspace

Window › Workspace › **Cutting**. It turns on Cutting View (the mat drawn behind your artboard) and arranges the
panels on the right:

- **Layers** at the top. Cutting by layer is set up here.
- **Cut Settings** below it: what you change for each cut, and Send to Cutter….
- Beside them, a strip of icons, one for each feature: **Projects** first, then **Cutting Mat**, then **Contour**, **Stencil**,
  **Weeding**, **Sketch Fill**, **Rhinestones**, **Puzzle**, **Pop Up**, **Templates**, **Tiles**, **Nesting** and **Print & Cut**. Click an icon to
  open that feature's panel beside it, and again (or anywhere else) to close it. Hover an icon for its name.

If your Cutting workspace looks different (you moved its panels, or saved it with an older version), Window ›
Workspace › Reset Cutting brings back this layout. Any panel can also be dragged out of the strip and docked open.

The panels (each also on the Window › Cutting menu):

- **Cut Settings:** how things are cut. At the top, a summary of the job ("2 paths · 392 mm · 5 s") and **Send
  to Cutter…**. Below it, under **Selection**, what the selected objects are cut as and along; under **Whole
  Job**, the default and the groups; with groups, **Cutting Order**, each group's own setup; then **Advanced**.
  The material and tool settings are in the Send window, beside the test cut that tunes them (section 4).
- Each feature panel starts with a line saying what it does; a button that needs a selection says so under it
  while nothing is selected.
- **Contour**, **Stencil** and **Weeding:** what adds cut lines to cut the art out: a contour round it, stencil
  bridges, weeding's box and lines (section 5).
- **Sketch Fill**, **Rhinestones**, **Puzzle** and **Pop Up:** designs made from the art: lines for the pen, a
  rhinestone template, a puzzle, a pop-up card (section 5).
- **Templates:** boxes and other nets made to the size you give, ready to cut and fold (section 5).
- **Cutting Mat:** the mat and where the artboard sits on it. **Tiles** cuts a design larger than the mat in parts,
  **Nesting** packs the pieces onto it (section 2).
- **Print & Cut:** printing with registration marks and cutting round the print.

The line above Cut Settings can be dragged to give it or Layers more room.

<!-- shot: workspace -->

## 2. Setting up the mat

<!-- shot: mat -->

In the **Cutting Mat** panel:

- **Mat:** Silhouette 12 × 12 in, 12 × 24 in, the Portrait's 8 × 12 in, 8.5 × 12 in, 15 × 15 in and 24 × 24 in
  (the last two for the wider models; a mat wider than your machine is refused when you send), or Custom (type
  its size). A **≈** beside it means the cut area
  was measured rather than taken from the maker's specifications: hover it, and check the area on your own mat.
- **Roll (no mat):** for vinyl fed straight into the machine from the roll. Set the roll's **Width** and the
  **Length** to cut (up to 3,000 mm); the canvas shows a strip instead of a mat, and the machine is told there
  is no mat. What the machine does at the end (feeding the material out, cutting it off) is still to be checked
  on the machine.
- **Orientation:** Portrait or Landscape, as the mat goes into the machine.
- **Artboard:** with more than one artboard, which one goes on the mat.
- **Offset:** moves the artboard on the mat, in mm from the cut area's top-left corner: **X** across, **Y** down.
  To cut into a corner of the mat whatever the artboard says, use **Placement** in the Send window
  ([section 9](#9-sending-the-job)).
- **Clip to Mat:** lines that run off the cut area are cut up to its edge. Without it, a job that runs off the
  mat isn't sent.

If the artboard runs off the mat, the panel says so in red. It says nothing while all is well.

### Designs larger than the mat: tiles

**Tiles** cuts a design too large for the mat in parts, each on its own sheet:

1. Select the design (or nothing, for the whole artboard) and set **Overlap**: how far neighbouring tiles overlap,
   so the pieces can be joined (default 5 mm).
2. Press **Tile onto Mats**. Artboards named Tile 1, Tile 2… are added over the design, each the size the mat can
   cut, row by row from the top left. **Clip to Mat** is turned on and the cutting artboard set to Tile 1. Undo
   takes it all back.
3. Cut Tile 1, then choose Tile 2 as the **Artboard**, load the next sheet and cut again, and so on. Each tile cuts
   what lies on it, up to its edges.

### Is it the right size?

An SVG that gives its size in mm, cm or inches opens at that size. One with no units, or in pixels (most SVGs
from the web and from icon sites), opens with a pixel as 1/72 in, and is cut at that size. Most of them were drawn
at 96 pixels to the inch, so they would cut a third larger than meant.

For such a document, Cut Settings says **Measured in pixels: cut at 72 per inch.** under the job line:

- **Scale from 96 px/in** shrinks the whole document to three quarters (art, line widths, artboards) and measures
  it in mm from then on. Undo puts it back.
- If 72 per inch is what you meant, change the document's units in File › Document Setup instead, and the warning
  goes.

### Where the cut starts

Every job is cut from the top-left corner of the mat's cut area. **Moving the head with the machine's arrows**
changes that: where you leave it is the place the next cut starts from. The job is cut from there instead of the mat's corner, and the preview doesn't show the difference. Switch the machine
off and on to start from the corner again.

## 3. What gets cut, and how

Every object is cut in one of these ways:

| Operation | What the blade does |
|---|---|
| **Cut** | Cuts along every line. |
| **Cut Outline** | Shapes set to it are joined, and only the outline of the joined shape is cut: overlapping letters come out as one piece. |
| **Score** | A light line that doesn't cut through, for folds. Scores are cut before cuts. |
| **Perforate** | Cuts in dashes, so the sheet tears along the line: the object's own dash pattern if its stroke is dashed, else 3 mm cuts with 1 mm gaps (Cut Settings › Advanced › Perforate). |
| **No Cut** | Not cut at all: printed art, notes, guides. |

- **Default** (Cut Settings › Whole Job) is what everything is cut as unless something says otherwise.
- **Cut As** (Cut Settings › Selection) appears when something is selected. It sets the selected objects'
  operation, or **As Its Group or Layer** to follow their group or layer. Setting a layer to No Cut turns off
  everything on it.

### Along the path or round the stroke

A line drawn with a thick stroke is cut down its middle at first: the blade follows the path, whatever the
stroke's width. **Cut Along** (under Cut As) changes that for the selected objects:

- **Path:** along the path itself. Right for shapes whose edge *is* the path: filled shapes, thin lines.
- **Stroke Edge:** round the edge of what the object paints, its stroke as wide as it is drawn (with its caps,
  corners and dashes) and its fill. A 3 mm line becomes a 3 mm strip, and outlined lettering is cut as it looks.
  An object with no stroke is cut along its path still.
- **Stroke Outline:** round the stroke alone, on both sides, whatever the fill. A filled circle with a thick
  border cuts as a ring, as Stroke Edge cuts it with no fill, but the fill stays (it still prints for Print &
  Cut). An object with no stroke is cut along its path.

Set it on a layer (select the layer's objects) to change everything on it. It's kept in the document and in SVG
(`cut:edge`).

Inside shapes are cut before the shapes around them, so a letter's counter (the hole in an O) is cut before the
O, while the sheet still holds.

### Cutting in groups

**Groups** › By Layer, By Line Colour or By Fill Colour cuts the job in groups: each top-level layer, each stroke
colour (else fill colour), or each fill colour (else stroke colour), one after the other. The machine **pauses
before each group** after the first: change the blade or the material, then press **Continue** in the Send window.
Each group's name has a box beside it (clear it and the group isn't cut) and, after the first, **Pause before**
(clear it and the group is cut straight after the one before, with its own settings).

While cutting in groups, Cut Settings lists each group under **Cutting Order**. Give a group its own **Material**,
or its own **Force** and **Passes**. A group left on "Document's setup" uses the tool settings in the Send window. When a group has a
material, the pause says what to load ("Paused before Gold. Load Cardstock, then Continue.").

#### Knockout: layered vinyl without the bulk

When a design has several colours of vinyl on top of each other (heat transfer vinyl above all), each colour is
normally cut whole, and wherever two colours overlap there are two layers of vinyl, which is thick, stiff and
can peel. **Knockout** (Cut Settings › Whole Job, shown once the job is cut in groups) cuts each colour only where
it shows: the parts covered by colours painted above it are taken out of it. Most of the design is then one layer
thick. The document doesn't change, only what's cut.

An example: a red circle with a yellow star on top of it. Without Knockout the red circle is cut whole and the
star is pressed on top of it, two layers where the star is. With Knockout, the red circle is cut with a star-shaped
hole in it, and the yellow star fills that hole.

**Overlap** (under Knockout, 0.5 mm at first) makes the hole a little smaller than the star, so the red still runs
that far under the star's edge. Then no gap shows if the layers are pressed a little off. Make it larger (1 mm)
if you find the colours hard to line up.

<!-- shot: knockout -->

How to use it:

1. Draw each colour of vinyl as its own fill colour (or put each colour on its own layer). Stack them as they will
   be pressed: what goes on top is above in the Layers panel.
2. In Cut Settings › Whole Job, set **Groups** to **By Fill Colour** (or **By Layer**), so each colour is cut as a
   group, with a pause to load the next colour's vinyl.
3. Tick **Knockout**. Tick **Align Marks** too, if you'd like help lining the colours up (below).
4. Look at the cut lines on the canvas, or in the Send window: a lower colour now has holes where the colours above
   it sit.
5. Send. At each pause, load that colour's vinyl (heat transfer vinyl shiny side down, with **Cut Mirrored**
   on), then Continue.
6. Weed each colour. Press the lowest colour first, briefly, just enough to hold it; then lay each colour above in
   its place and press it; finish with the full press.

Only closed shapes set to Cut are knocked out; shapes of the same colour don't cut holes in each other. A colour
that's covered completely isn't cut at all, and the Send window says so.

#### Vinyl Layers: a design made into layered vinyl

Knockout works on shapes already drawn one colour each. Most designs aren't: a cartoon has a skin-coloured fill
with a thick black border, white eyes with black pupils, black lines for the mouth. **Window › Cutting › Vinyl
Layers** makes such a design into layered vinyl in one step:

1. Select the design.
2. Choose the **Base**. **Automatic** takes the colour along most of the design's outer edge (the black border in
   the cartoon). Or choose one of the design's colours, or **No Base**.
3. **Overlap** (0 at first) makes each colour run that far under the colours above it. With a base it's rarely
   needed, as the base fills any gap.
4. Press **Make Vinyl Layers**.

The design is replaced by one filled shape for each colour, each on a layer of its own (named after the colour,
numbered bottom first), and **Groups** is set to **By Layer**, so each colour is cut with a pause to load its vinyl.
Strokes count as what they paint, as wide as they're drawn, and type as its letters:

- The **base** is the design's whole outline in one piece, with no holes except the design's own (the inside of an
  O). Everything else is pressed on top of it.
- Each **other colour** is just what shows of it: the cartoon's skin has holes where the eyes and the mouth line
  are, and the eyes' whites have holes for the pupils. The base's colour shows through those holes, so the black
  lines and pupils are never cut as pieces of their own.
- Shapes of one colour that touch become one piece.

Gradients and patterns are each cut as one colour, and images aren't cut. Undo (Ctrl+Z) brings the design back.

**Align Marks** (also shown once the job is cut in groups) cuts a small cross in the same place on every colour,
just outside the design's corner. Weed the cross with the design; when pressing or applying, lay each colour's
cross exactly over the one before, and the layers line up.

## 4. Tools and materials

### The tool table

In the Send window (**Send to Cutter…**), under **Tool Settings**: the **Material**, then a table with a **Cut**
column and a **Score** column, then **Cut Mirrored**. Hover a row's name for its range. They are there, not in Cut Settings, because
they belong to what is on the mat today: test, adjust, test again, then send, without leaving the window.

| Row | What it sets |
|---|---|
| **Tool** | Which tool cuts. It decides the holder: see below. |
| **Force** | Blade pressure, in the machine's own steps (1–33 on the Cameo 4). |
| **Speed** | In the machine's own steps (1–30). |
| **Passes** | How many times each line is cut (1–10). |
| **Overcut** | How far a closed shape's cut runs on past its start, so it lifts out cleanly. |
| **Blade depth** | The AutoBlade's depth, 1–10 (higher is deeper). **Auto** sends no depth: the blade stays at whatever depth it was last set to, by the job before or by Silhouette Studio, so set a number when you want to be sure. Choosing a material sets its depth. Other blades are set by hand and show "—". |

**Cut Mirrored** cuts the design flipped left to right, for material cut from the back such as heat transfer
vinyl (iron-on). Your art stays as you drew it, and the canvas's toolpaths stay on it; the Send window's mat
shows the cut mirrored, as the material lies. Print & Cut is never
cut mirrored (the marks are read as printed): print the art mirrored instead.

The Send window's **Advanced** (closed at first, under the table) holds tool settings most cuts leave alone:

- **Accel.:** gentler or faster moves.
- **Corners:** the blade runs a little past each sharp corner and back, for crisp corners.
- **Blade offset:** how far the blade's tip trails its axis; the machine turns the blade round corners with it.
  A pen shows "—".
- **Track Enhancing:** the machine grips the material harder. On a Cameo 4 with a mat it made no visible
  difference in our tests; it may matter from the roll.

Cut Settings has an **Advanced** of its own, for the design: **Perforate** (the cut and gap lengths for objects
set to Perforate), **Slow Details** (section 8), and **Send Curves** and **Cut Order** (below).

**Send Curves** (on at first) sends the curves of your design to the machine as curves, which it cuts smoother
and rounder than the short straight lines they are otherwise broken into. A path cut up to the mat's edge (Clip to
Mat) or given corner runs (**Corners**) is still sent as straight lines. Turn it off to cut everything as straight
lines, as earlier versions did. The preview looks the same either way.

With Send Curves on, the machine can also cut a perforation by itself, in one smooth run, when its dashes are
close to one of the three kinds the machine knows. There's nothing to set: the dashes are adjusted slightly to the
machine's (the usual 3 mm cut and 1 mm gap become 3.125 mm and 0.875 mm), and the preview shows them as cut.
Other dashes, and a perforation cut more than once (**Passes**), are cut dash by dash.

**Cut Order** decides the order the lines are cut in. Scoring always comes before cutting, and with the first two
choices a shape inside another (the counter of an O) is cut before it, so the piece around it stays held:

- **Shortest Travel** (at first): the blade's moves between lines kept short.
- **Fewest Roller Moves:** the mat is cut in bands 30 mm deep from the top, each finished before the next, so
  the rollers take the material one way instead of back and forth. Good for long designs and for thin material
  that the rollers might shift or crease.
- **As in the Document:** the order the objects are stacked in, bottom first.

After the last line the head goes home, to the top left (with Print & Cut, to the top-left mark), and the mat
stays loaded.

### Tools and holders

The Cameo 4 has two tool holders:

| Holder | Tools |
|---|---|
| **1 (left)** | AutoBlade (comes with the machine), Pen, and older Silhouette tools in their adapters: Ratchet blade, Deep-cut blade, Kraft 2 mm |
| **2 (right, much more force)** | Kraft 3 mm (leather, balsa, chipboard), Rotary blade (fabric), Punch tool (marks what to weed) |

Choose the tool in the **Tool** row; the holder follows from it. When one is a holder 2 tool, the panel says which
holder each column uses. The Cameo 3 can't use holder 2's tools.

The tool belongs to the machine, not the material: choosing a material leaves your tool as it is.

The machine tells which tool is fitted from a small piece of metal in the holder, not from the blade. A tool in an
adapter, or a home-made holder built like the ratchet blade's, shows as the **Ratchet blade**: choose its settings
for what is really in it.

### Materials

**Material** picks a set of cut and score settings. The built-in ones (Paper (light), Cardstock, Vinyl, …) are
starting points only: make a test cut before trusting them.

The Material field opens a list with a filter at the top: type part of a name (or of a group, such as "vinyl")
to narrow it. The materials are listed under groups: Vinyl, Sticker & Label, Magnet, Film & Foil, Plastic,
Fabric, Leather, Wood & Cork, Foam & Rubber, Card & Board, Paper, then groups of your own, Other, and the
built-in **Starting Points** last. A material goes in the group its name suggests ("Glossy Vinyl" in Vinyl,
"Sticker Paper" in Sticker & Label) until you choose another under **Group** in its Material Details. A group's
material, in Cut Settings › Cutting Order, is picked from the same list.

- Change a setting after choosing a material and the panel says "Changed since the material was chosen".
- **Save as Material…** keeps the current settings under a name of your own. For a built-in material it offers
  "name (copy)".
- **Update "name"** saves your changes into one of your own materials in one click.
- **Delete** removes one of your own.
- **Import…** adds the materials of Silhouette Studio's list (below).

A material of your own also has **Material Details** (closed at first): its **Group** (by its name until you
choose one; **New Group…** names one of your own), its **Price** for the job's quote,
**Pressing** (tick **Heat press** for the temperature, time and peel on the job sheet) and, cut on a roll,
**Roll Left**.

A material keeps settings for each tool. Choose the tool for Cut or Score and the material's settings for that
tool are used: choose **Pen** and you get its sketch settings, **Punch tool** and its punch settings. If you
change the tool after choosing the material, the numbers follow, unless you have already changed them by
hand. When a material has no settings for the tool you chose, the panel says so and its cut settings are used.
**Save as Material…** saves the numbers for the tool you are using and keeps the material's other tools.

Some materials are cut from the back, such as **Heat Transfer Vinyl** (iron-on): choosing one turns **Cut
Mirrored** on, and choosing another turns it off. When you press **Send** with such a material, a dialog asks
**Cut Mirrored** (the default, also Enter) or **As Is** before anything moves; **Cancel** sends nothing. It
doesn't ask with Print & Cut (never cut mirrored) or for a test cut. A material you save while Cut Mirrored is
on is marked as cut from the back too.

Your materials are kept in `%APPDATA%\VectorCraft\Cutting\Materials.json` and are there in every document.

#### Importing materials from Silhouette Studio

If you have a material list exported from Silhouette Studio (a CSV file), its materials can become your own:

1. Click **Import…** under the Material and choose the file.
2. If some of the list's materials are already yours, the panel asks: **Replace Mine** takes the list's settings
   (your price, pressing and roll stay), **Keep Mine** adds only the new ones.
3. The line under the buttons says how many were added, replaced and kept, and which were skipped and why.

What comes in:

- The Cameo 4's settings for each tool the material has them for: the AutoBlade's cut and score, the pen's
  sketch, the punch, and the Kraft, Deep-Cut and rotary blades.
- The AutoBlade's depth (Studio gives it in millimetres; each step of the 1–10 is 0.1 mm).
- For a blade you set by hand (Kraft, Deep-Cut, ratchet), the depth to set it to: the panel shows it under the
  material, for example "Set the blade by hand to 0.9 mm."
- Not: materials with no settings for the Cameo 4, or only for things VectorCraft doesn't do (such as
  embossing), nor the actions it doesn't do (such as stipple). The line under the buttons lists them.

A list imported by an earlier version kept a material cut with a hand-set blade under a name such as "Chipboard
(Kraft Blade)". Import it again and choose **Replace Mine**: it becomes one "Chipboard" with the settings for
each of its tools. As with any material, make a test cut before trusting it.

### The test cut

In the Send window, **Test at** (a corner of the mat) and **Test Cut** cut a 10 mm square with a triangle inside
it, 3 mm in from that corner. The test uses the Cut column's settings, or a group's own setup. If the design is in
that corner, the window warns before cutting.

To tune a material: test, then raise or lower Force until the triangle lifts out cleanly without cutting the
backing. Then **Save as Material…** (or **Update**).

**Calibrate** (under the test cut, closed at first) finds a setting by cutting a row of tests instead of one at
a time:

1. Choose the **Setting**: **Force** (seven cells, a step apart, round the force you have now), **Speed**,
   **Blade Depth** (the AutoBlade's), **Overcut** or **Corners**. The line under it lists each cell's number and
   value.
2. **Cut Calibration Row** cuts the row at the test cut's corner: one test shape for each value, the rest of
   each cut as the tool settings have it. A short line beside the first cell shows where the row starts; count
   from there.
3. Look at the cells and choose the **Best** one: for force, the one whose triangle lifts out cleanly with the
   backing whole, at the lowest force that does.
4. **Use It** puts that value in the tool settings. If the material chosen is one of your own, it is saved in
   it; otherwise **Save as Material…** keeps it.

Calibrate force first, then the others if you need to, each row with the value found before.

**Origin Adjustment** (under the test cut, closed at first): if the cuts land a little off the mat's grid, the
same amount everywhere, move them back. Cut a test, measure from the grid's corner where it landed against where
the preview shows it, and set the difference: **Across** + moves the cuts to the right, **Down** + toward you
(at most 10 mm each way, in steps of 0.1 mm). It belongs to your machine and mat, not to the document, so it is
kept with your preferences and used for every send until you change it; the heading shows it while it isn't 0.
A mat that isn't Silhouette's may put its grid a little differently: check it when you change mats. With Print &
Cut the machine measures from the marks, so the adjustment only moves where it starts looking for them.

**Curve Test** (under Origin Adjustment, closed at first) is a check for the machine, not for a material.
**Cut Curve Test** cuts a 10 mm circle and a 50 mm S-curve in three rows from the top-left corner (about
75 × 80 mm), each sent its own way:
- **top row:** as short straight moves, as a job is sent with **Send Curves** off;
- **middle row:** as the machine's own Bézier curves, as a job is sent with Send Curves on;
- **bottom row:** the circle as the machine's own circle command.

Compare how round and smooth each row is. **Rows** cuts just one of them. Each row is cut once, without overcut,
and the test isn't kept in the history. If the curved rows come out worse than the straight one on your machine,
turn **Send Curves** off (Cut Settings › Advanced).

**Add Calibration Sheet** (in the **Curve Test** fold) adds a sheet of lines and shapes to measure your machine by:
100 mm lines both ways, a square and a circle that must close, and small sharp corners; with Print & Cut on,
rings round printed crosses to show how well the cut lines up with the print. The
[hardware checks](hardware-validation.md#step-21-the-calibration-sheet-c412) say what to measure.

## 5. Making cut lines

### Contour: a cut line round your art

<!-- shot: contour -->

For stickers and shapes printed and cut out. Select the art, then open **Contour**:

- **Offset:** how far out the line runs (default 2 mm). Corners are rounded.
- **Keep Holes:** also cut round the holes inside the art. Off, only the outside is cut.
- **Follow Pictures:** a placed image (a PNG, a JPEG) is cut round its picture, not round the rectangle it came
  in. In an image with transparency, the picture is what isn't transparent. In one without, its plain background
  is taken away: the colour most of the image's edge has, in from the edge as far as that colour goes, so white
  inside the picture stays. Off, the image is cut round its frame.
- **Background Tolerance:** how far from the background's colour a pixel may be and still count as background
  (default 10 %). Raise it when bits of background are left round the picture (a JPEG's noise, a soft shadow);
  lower it when the cut eats into light parts of the picture.
- **Set Background Color:** the background is the colour in the **Background** well, not the one most of the
  image's edge has. Click the well to pick a colour or type its hex value. For a picture that covers most of its
  edge, where the guess goes wrong. The well starts at the colour the last contour read from an image, white before any.
- **Add Contour:** adds the line.

Pieces closer together than twice the offset share one line. The line goes on a **Cut Contour** layer (thin
magenta, set to Cut), and the art itself is set to No Cut, so only the line round it is cut. Undo takes the
contour away and puts the art's operation back.

An image with no plain background (a photo to its edges) is cut round its frame, and the panel says so under
the button. Specks of picture under a millimetre get no line of their own.

### Stencils: bridges

Cut a letter O out of a stencil sheet and its middle falls out with it. **Stencil** › **Add Bridges** keeps such
middles joined to the sheet by narrow bridges (the **Stencil** panel):

- **Bridge Width:** how wide each bridge is (default 1.5 mm). Wider holds better; narrower shows less.
- **Direction:** **Vertical** puts a bridge above and below each hole, **Horizontal** one either side.

The art is taken as filled shapes, as it is cut: a closed shape counts as filled whatever its paint, an object set
to Cut Along › Stroke Edge counts as its stroke, and open lines add nothing. The bridged
shape, named **Stencil**, is added above the art and is what's cut. The art is hidden and set to No Cut, so you
see what will be cut. Undo takes the stencil away and brings the art back. If the panel says holes were missed
(a bar through a hole's middle doesn't cross the art beside it, as in some odd shapes), try the other direction.

### Rhinestones

A rhinestone template is a sheet with a hole for each stone. Select the art, then open **Rhinestones**:

- **Stone:** the stones' size, SS6 to SS30; the hole is made 0.2 mm larger than the stone. Choose Custom and set
  **Hole** for any other size.
- **Hole:** each hole's diameter (default 3 mm, for SS10 stones).
- **Gap:** the material left between two holes (default 1 mm).
- **Fill Inside:** Outline Only (holes along the outline); Grid (a staggered grid inside too); or Radial (rows
  following the outline inward, ring after ring). Holes that would come too close where a row turns sharply are
  left out. The note under the button says how many holes there are, so you know how many stones you'll need.
- **Add Template:** the holes are added as a path named Rhinestones, and that's what is cut. The art is hidden and
  set to No Cut. Undo brings it back.

### Puzzles

The **Puzzle** panel cuts a jigsaw over the selected art (a printed picture, say), or over the whole artboard
when nothing is selected:

- **Rows** and **Columns:** how many pieces (up to 50 each way).
- **Curvature:** knobs and waves; off, a plain grid of rectangles.
- **Curve:** the knobs' size. **Ripple:** how much each side waves either side of its knob. **Wobble:** how far
  the corners and knobs stray from even, so no two pieces are alike (all 100 % at first).
- **Add Puzzle:** adds the cut lines on top as one path. The art stays as it is, to be printed (Print & Cut).
- With the puzzle selected, **Apply to Selected Puzzle** makes it again with the settings, and **Randomize
  Selected Puzzle** with another layout.

### Sticker sheets

**Make Sticker Sheet** in the Contour panel makes the selected designs into a sticker sheet in one step (the
kiss cut at the panel's **Offset**): Print & Cut on, a cut contour round each design (the kiss cut, through the sticker but not its
backing), a print bleed, and if asked a cut round the whole sheet on a **Sheet Cut** layer that is cut last with
a stronger setup of its own, through the backing.

An example: four designs, made into a sticker sheet with a cut round the whole sheet. Each design has a kiss cut
just outside it, the print spreads a little under each cut (the bleed) so no white edge shows, the registration
marks sit in the corners, and the rectangle round all four is cut last, through the backing. Print the page, put
it on the mat with the square mark at the top left, and send.

<!-- shot: stickers -->

### Pop-up cards

The **Pop Up** panel makes the selected design (text converted to outlines, shapes, or several together) into a
card that folds in half, the design standing up when the card is opened at a right angle:

- **Base Width:** a bar under the design, as a share of its height, so every part stands on one straight fold.
- **Strut Width:** a narrow strip rises from the top of each part of the design to a fold on the back of the card,
  holding it upright.
- **Dash Pitch:** the folds are cut as dashes this long, with gaps as long, so the card bends along them.
- **Margin:** how much larger than the pop-up the card is on each side.
- **Make Pop Up:** adds a group on top: the card's outline, the design's cut (open where it joins the card) and
  the folds, each set to Cut. The design itself is set to No Cut, left to be printed (Print & Cut) or as a guide.
  With the pop-up alone selected, the button reads **Apply to Selected Pop Up** and makes it again with the new
  settings. If the card is larger than the mat's cut area where it lies, the panel says so.

Each selected object stands up as a layer of its own, on a fold of its own: a design lower on the sheet stands
further forward, in front of the ones above it. Group objects (or convert text to outlines as one) to stand them
up together. Designs whose struts would run into each other are refused: move them apart.

Fold the card along its middle fold first, then push each design forward along its folds.

### Templates: boxes made to size

<!-- shot: templates -->

The **Templates** panel makes a flat net you cut out and fold up, at the size you ask for:

| Group | Templates |
|---|---|
| **Boxes** | **Tuck End Box** (a card-deck box, both ends tucked in from the back); **Reverse Tuck End Box** (the bottom tucked in from the front); **Open Tray**; **Tray with Lid** (the lid slides over the tray, with the **Clearance** you give); **Shipping Carton (0201)** (flaps that meet in the middle; give the board's **Thickness**); **Drawer Box** (a drawer with a finger hole and the sleeve it slides into); **Gable Box** (a peaked box with a carry handle; its top locks shut); **Heart Box** (a band rolled round a heart-shaped floor, and a lid); **Star Box** (the same round a star of 4 to 12 points); **Mailer (0427)** (one piece, a hinged lid that tucks in at the front; no glue); **Pillow Box** (curved ends that fold in; **Depth** is how far they bow) |
| **Cards & Envelopes** | **Envelope** and **Pointed Envelope** (give the card's size and the **Ease** round it); **Place Card**; **Gift Tag**; **Earring Card** (with a **Hang Slot** you can switch off); **Gift Card Holder** |
| **Solids** | **Cube**, **Tetrahedron**, **Octahedron**, **Dodecahedron**, **Icosahedron** (give the **Edge**); **Pyramid** and **Prism** of 3 to 24 sides; **Cylinder** and **Cone** (a **Top Diameter** above 0 cuts it off flat). One piece with a glue tab on every cut edge; a cylinder's or cone's ends are pieces of their own |
| **Party** | **Bunting** (any number of pennants, pointed or **Swallowtail**); **Paper Lantern**; **Party Hat**; **Cake Topper** (a disc, plain or **Scalloped**, with a tab to tape a skewer behind); the **Bunny**, **Cat**, **Bear** and **Fox Treat Box** (a small tray with a tuck-in lid and ears, its face printed on the front: print it with Print & Cut) |

- **Template:** which one. A picture of its net shows under it (the outline, the folds dashed in blue, the glue
  tabs shaded), with the net's size, and changes as you change the sizes.
- **Length**, **Width**, **Height:** the inside sizes, what has to fit in it.
- **Thickness:** the material's. Each fold takes up some of it, so the panels are made slightly larger for what
  you put in to fit. Turn on **Outside Sizes** to give the finished size instead.
- **Glue Tab:** how far each corner's tab reaches along the wall it is glued inside.
- **Size to Selected Art:** with art selected (a label, a picture), the template's face (a box's front, a tray's
  base, an envelope's or a card's face) is made as large as the art plus 2 mm all round, and the net is placed
  so that face lies under the art: print it with Print & Cut, then cut, fold and glue. Solids have no one face to
  size.
- **Folds:** **Score** (the default) or **Perforate**, cut in dashes with the perforation settings, for card too
  stiff to score or a fold that should also tear.
- **Add Template:** adds a group, centred on the artboard: the outline set to Cut, the folds set to Score or
  Perforate (in a blue of their own, so cutting by colour can send them to a pen or an embosser instead), and the glue tabs
  shaded and not cut. With the template alone selected, the button reads **Apply to Selected Template** and makes
  it again where it is with the new sizes. If the net is larger than the mat's cut area, the panel says so.

Fold up along the scored lines, then glue each tab inside the wall next to it.

**Papercraft from a 3D model.** Under the templates, set the **Model Size** (the model's longest side) and click
**Papercraft from 3D Model…** to choose an `.obj` or `.stl` file. The model is unfolded into flat pieces laid out
in rows the mat's width: the outlines are cut, the **Mountain Folds** (blue) and **Valley Folds** (green) scored,
and the glue tabs shaded. Every edge that's cut has a small number printed on both sides: glue the tab on one to
the matching number. Fold mountains away from you and valleys toward you, with the printed side out. Large
models with many faces come out in many small pieces; simplify a model to a few hundred faces first (in a 3D
program) for something you'd want to build. Models of more than 2,000 faces are refused.

### Sketch fill: shading for the pen

A pen draws lines, not areas. The **Sketch Fill** panel fills the selected shapes with lines for the pen to draw:

- **Pattern:** Lines (straight lines across); Concentric (rings following the outline inward); or Spiral (one line
  from the middle out).
- **Spacing:** how far apart the lines, rings or turns are (default 2 mm).
- **Angle:** the lines' slope (default 45°; Lines only).
- **Cross-Hatch:** a second set of lines across the first (Lines only).
- **Add Sketch Fill:** adds the lines as a path just above the art. Holes are left empty.

To draw them, choose the **Pen** as the tool in the Send window's Tool Settings (or cut by colour, with the lines in a colour of their
own and the pen in that group's setup).

### Weeding

In the **Weeding** panel, for vinyl and heat-transfer material, where the waste around the design is peeled away:

- **Weed Box:** a box cut round the design, **Margin** mm out.
- **Weed Lines:** cuts across the waste so it comes off in strips instead of one sheet.
  - **Smart Placement** (on at first) lays each line right across the waste through a gap between the design's
    pieces, never closer than a millimetre to them, until no strip is larger than **Strip Size** (10–200 mm,
    or 0 for 50 mm). Where there's no gap to go through, lines come in from both sides and stop just short of
    the design.
  - **Between Pieces** (on at first, with Smart Placement) also puts a line through every gap between the
    design's pieces, such as between letters, however small the strips already are.
  - Off, the lines are evenly spaced, each from the box in towards the design, stopping just short of it:
    **Spacing** sets how far apart they are (0: one from the middle of each side).

**Weeding Map…** in the Send window shows what to pull away: the waste inside the weed box grey, the pieces that
stay white, and the weed lines dashed, so you can see the strips.

When cutting in groups, each group gets its own box and lines.

## 6. Arranging the pieces: nesting

The **Nesting** panel packs pieces close together on the mat by their real shapes, not their bounding boxes,
so a small piece can sit in a larger one's hole:

- **Gap:** the least space between pieces.
- **Turn Pieces:** **Quarter Turns** (the usual) lets each piece be turned by 90° steps where that fits better;
  **Every 15°** tries more angles, which packs odd shapes (stars, leaves, crescents) tighter but takes longer;
  **Off** keeps every piece as drawn.
- **Onto New Sheets:** what doesn't fit goes onto new artboards ("Sheet 2", "Sheet 3", …) to the right, each cut
  on its own.
- **Extra Copies:** Replicate: this many more of each piece are made and nested with them, to fill a sheet with
  stickers or labels. Copies that don't fit are left out, or with Onto New Sheets go onto more sheets.
- **Nest Selected** / **Nest All:** each top-level object or group is one piece. Pieces too large for the mat stay
  where they were.

With more than one sheet, the Send window shows "Sheet 1 of 3", with **Previous Sheet** and **Next Sheet**. Cut a
sheet, load the next, go to the next sheet, Send.

**A batch from data sets.** For name tags, team shirts or place cards: make one design, bind the text that
changes (a name, a number) to a text variable in Window › Variables, and add a data set for each record. Then,
with the design selected, the Nesting panel's **Batch from Data Sets** makes one copy of the design for each data
set, named after it and with its text, and nests the copies onto as few sheets as hold them (with the panel's Gap
and Turn Pieces). The design itself is hidden, so it isn't cut too. A record that makes the design too large for
the mat is named, and nothing is changed. One Undo takes the whole batch back.

**Moving a piece to another sheet.** With pieces selected and more than one sheet, the Nesting panel's
**Move to** moves them to another sheet (artboard), each keeping its place relative to its sheet.

## 7. Print & Cut

<!-- shot: print -->

To print a design and then cut round the print (for stickers, **Make Sticker Sheet** in section 5 adds the
marks, the contours and the bleed in one step):

1. In the **Print & Cut** panel, tick **Print & Cut**, then **Add Marks**. Registration marks are added round the artboard on a
   locked layer of their own. Their settings, best left as they are:
   - **Mark length** (5–20 mm, default 20) and **Thickness** (0.3–1 mm, default 0.5);
   - **Inset**, how far in from the edges they go (10–84 mm, default 15.88), or under **Each Edge** one for each
     side;
   - **Restore Defaults** puts the usual marks back.

   The marks follow the artboard: change its size, or a mark setting, and they are drawn again (one undo puts
   back both). A sheet printed before that has to be printed again.
2. Print the artboard at 100 % (no "fit to page").
3. Put the sheet on the mat at its top-left corner, the square mark at the top left. Load it.
4. Send. The Send window says it is a Print & Cut job and how far apart the marks are, and draws the sheet on
   the mat with its marks and, dashed, the area between them, the only part that can be cut. While the machine
   looks for the marks (about 20 s) it says "Looking for the registration marks…". The machine finds the marks,
   then cuts where the print is. If it can't find them (a sheet turned round,
   marks too faint), the job stops before anything is cut.

**Print bleed.** A cut a little off the print leaves a thin white edge. In the Print & Cut panel, **Print
Bleed** › **Add Bleed** spreads each printed object's outer colour (its outline's colour, else its fill's) past
its edge, by **Bleed** mm (default 1.27), on a locked layer at the bottom called Print Bleed. Behind the art only
the spread shows, and it isn't cut. The bleed follows the art: move or change it and the bleed is made again (one
undo puts back both). A thin outline (narrower than the bleed) doesn't colour it: the fill's colour is spread. An
image bleeds its own edge pixels, stretched outward, inside its clipping mask when it has one. With more than 200
printed objects the bleed isn't remade on every change: the job says when to press **Update Bleed**.

**Keep the hatched areas clear.** With Print & Cut on, the page shows hatched areas: a band across the top, down
to the marks' line, and a square round each mark. The machine's sensor looks there for the marks, so anything printed or cut there can stop it
finding them. The job warns about each object that comes into one, and nesting keeps pieces out of them.

**Cut lines that don't print.** With Print & Cut on, a stroke 0.25 pt wide or thinner (a hairline, about
0.09 mm) on an object that is cut or scored isn't printed, in File › Print and its preview: give a shape a
hairline stroke to see where it's cut, and a cut that lands a little off doesn't leave a printed line beside
it. The object's fill and any wider stroke print as usual, and the hairline stays on the canvas.

A contour (section 5) is the usual cut line for printed stickers.

## 8. Checking the job before you cut

- **Cutting View** (View menu): the mat behind the art, with a millimetre grid.
- **Show Cut Border** (View menu, on at first): what can be cut, as a thin red line: between the marks for Print
  & Cut, otherwise the mat's cut area.
- **Show Toolpaths** (View menu): the job's lines in cutting order, numbered, with the moves between them dashed.
- **Playback:** the **Play**, **Previous** and **Next** buttons at the foot of the canvas play the blade's run, ten
  times faster than the machine. They step from line to line, or open a slider to scrub along it. **Done** puts
  it away.

The summary at the top of Cut Settings gives the number of lines, the cut length and the estimated time.
Warnings show there and in the Send window, such as lines off the mat.

### Slow details

Cut Settings › Advanced › **Slow Details**: paths no larger than the size given (default 10 mm) either way, the
letters of small text, a star's points, are cut at the slower speed beside it (default 30 mm/s), the rest at
full speed. Fine vinyl lifts and tears less in tight curves cut slowly.

### What it takes and costs

Under the job's numbers the Send window says how much material the job takes (a sheet on a mat; on a roll,
the length to the end of the last path and 10 mm more) and, when the material has a price, what that costs.
Give one of your own materials a **Price** (Send window › Tool Settings › Material Details), per sheet or per metre (a roll's length gets 10%
added for waste). A built-in material can't be priced: save it as your own first. Each group of a job cut in
groups counts its own material.

### What's left of a roll

Cutting from a roll (mat **Roll**), tick **Roll Left** in one of your own materials' **Material Details** and give
the length left on the roll. Each send takes off what it cuts (when it starts, so a cancelled send counts), and
the Send window warns when a job needs more than is left.

### Pressing and the job sheet

For heat transfer vinyl, tick **Heat press** in one of your own materials' **Material Details** and give the
heat press's temperature and time and when to peel the carrier. **Job Sheet…** in the Send window saves a page
(SVG, to print) listing each group in cutting order with its material, cut settings and pressing.

### Weeding map

**Weeding Map…** in the Send window saves a page of the cut sheet: grey is what to pull away, white what stays.
It is drawn as the job is cut, so for a mirrored job (heat transfer vinyl) it matches the material as it lies
on the mat.

### Checks before cutting

The job is looked over for what usually spoils a cut, and the Send window says so (click a warning to select
the object): an open path set to Cut (it cuts a slit, not a piece), pieces or holes 2 mm or smaller (hard to
weed), the same line twice (two copies on top of each other cut through the backing), parts narrower than
0.5 mm (the blade tears them), and an object whose pieces overlap (script letters that cut through each other:
set it to Cut Outline to weld them). They are warnings: the job can still be sent.

## 9. Sending the job

**Send to Cutter…** (top of Cut Settings, or File › Send to Cutter…, **Ctrl+Alt+Shift+X**) opens the Send
window. It doesn't block the rest of the app: you can keep it open beside your art, and drag its corner to make
it larger.

Before you press Send: switch the machine on and plug it in, close Silhouette Studio (it holds the machine), and
load the mat with the machine's load button.

<!-- shot: send -->

- **Left:** the mat as the machine takes it, with the job's lines on it, and under it the playback (**Play**,
  **Previous**, **Next**) that runs the blade over it. Scroll over the mat to zoom in round the pointer (up to
  40 times), drag to move, double-click (or **Mat**) for the whole mat again; **−** and **+** in its corner zoom
  too, and **Fit** zooms onto the cut, as large as the preview shows it. Zoomed in, **Follow** keeps the blade in view while the run plays or is stepped.
- **Right, from the top** (this part scrolls when the window is short):
  - **Job:** the job's numbers (paths, size, cut length, travel, estimated time, material and cost), **Job
    Sheet…**, **Weeding Map…** and any warnings; which sheet, when there are several. **Size** is how wide and
    tall the cut is, weeding and alignment cross included: the least material to have ready. The mat on the left
    shows it as a dashed box round the cut;
  - **Placement:** where the cut goes on the mat. **As on Artboard** (the usual) cuts each line where it lies on
    the artboard. **Top Left**, **Top Right**, **Bottom Left** or **Bottom Right** moves the whole cut into that
    corner of the cut area, **Margin** in from both edges (5 mm unless you change it). Use it for a small piece of
    material, such as one layer of a layered design or an offcut: push the material into that corner of the mat,
    and the cut lands on it. Only the cut moves; your document stays as it is, and the setting is saved with it.
    - The pieces keep their places relative to one another. With weeding on, the weed box goes into the corner.
    - Cutting in groups with some switched off, only what is cut is measured, so each layer you cut on its own
      goes into the corner by its own size.
    - A cut too large for the margin goes as near the corner as it fits, with a warning.
    - On the canvas, **Show Toolpaths** still draws the lines over your art, to check them against the design.
      The Cutting View says **Cut into the … corner: see Send to Cutter**, and the Send window's mat shows where
      the cut really goes.
    - Print & Cut is always cut where the registration marks are, so Placement is greyed out for it;
  - **Cutter:** the machine, with **Find Cutters** beside it to look again after you plug it in; what is in each
    holder, as the machine reports it ("Holder 1: AutoBlade · Holder 2: empty"), with **Check Tools**. The window
    warns when the job needs a tool that isn't fitted;
  - **Tool Settings** (section 4);
  - **Test Cut** (section 4);
  - **History** (section 10).
- **Esc** closes the window (a cut carries on), unless a text field or an open list is using Esc.
- **At the foot, always in sight:** **Send**, then the progress, **Continue** at a pause, and **Cancel** (the
  machine finishes the piece it's on). Hover a greyed Send for why it can't be pressed.

Closing the window doesn't stop a cut. Cut Settings shows how far it has got, and opening the window again shows
it in full.

On a Cameo 4 each job tells the machine the mat's cut area, so nothing outside it is cut whatever the design
holds, and puts the machine's whole area back at the end. The window then waits for the machine to finish the
last cut (the bar stays full until it has) and asks whether anything lay outside the area; if so it says so
under **Sent.** The [history](#10-history) keeps that note with the send.

## 10. History

Your last 50 sends and test cuts are kept. Send window › **History** lists the latest of them: when, which
document, the material, how long it took and how it ended.

- **Use Settings:** puts that send's tool settings back on the document.
- **Send Again:** cuts this document again exactly as that send was, with a fresh sheet loaded. A test cut is cut
  again at the same corner. Shown only for sends of the document that's open.
- **Clear History:** empties the list.

A send that failed also writes a short report to `%APPDATA%\VectorCraft\Cutting\Reports\`: the machine, the
settings and how far it got, with nothing of the art. It's worth passing on when something goes wrong.

## 11. Saving

- **Save as `.vectorcraft`** to keep everything: the mat, the tool settings, groups, weeding, each object's cut
  operation and the contour and marks layers. Older `.drawcraft` files open too.
- **SVG** keeps each object's cut operation (as a `cut:op` attribute), but not the document's mat and tool
  settings.
- Your materials and history are kept with your preferences, not in the document.

## 12. Trying it without a machine

Start VectorCraft with `--virtual-cutter` and a simulated Cameo 4 is listed as "Cameo 4 (simulated)". It takes
jobs, pauses, cancels, answers the tool check (AutoBlade in holder 1) and finds Print & Cut marks, so the whole
workflow can be tried before the machine is plugged in. Nothing is cut, of course.

## 13. When something goes wrong

| What you see | What to do |
|---|---|
| "No cutter is connected" | Check the cable and that the machine is on; close Silhouette Studio; press **Find Cutters**. |
| "load the mat into the cutter first" | Load the mat with the machine's load button, then Send again. |
| "the cutter didn't answer in time" | Switch the machine off and on, press Find Cutters, and try again. If it keeps happening, pass on the report and the log. |
| "the cutter didn't find the registration marks" | Close any other cutting program, such as Silhouette Studio (it asks the cutter how it is even when idle and can take the answer that the marks were found; the Send window warns while one runs). Check the sheet's position (square mark at the top left), print at 100 %, and that the marks printed dark. |
| The artboard goes off the mat | Move it with **Offset**, choose a larger mat, turn on **Clip to Mat**, nest the pieces, or cut it in **Tiles**. |
| "part of the job lay outside the mat's cut area" | That part wasn't cut. It shouldn't happen (a job that runs off the mat isn't sent): pass on the history entry and the log. |
| A tool warning in the Send window | Fit the tool the job needs in the holder it names, or choose the fitted tool in the Tool row, then **Check Tools**. |

The app's log is in `%APPDATA%\VectorCraft\logs\`. With a failed send's report from
`%APPDATA%\VectorCraft\Cutting\Reports\`, it's what a bug report needs.
