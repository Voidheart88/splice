#import "@preview/not-tudabeamer-2023:0.2.1": *
#import "@preview/zap:0.6.0"
#import "@preview/cetz:0.3.4"

// Stamp colour coding: one colour per resistor.
#let c-blue = rgb("#1F6FBF")
#let c-green = rgb("#2E8B57")
#let c-red = rgb("#C0392B")
#let c-navy = rgb("#1F4E79")

// Filled block cell for the MNA block matrix.
#let mna-block(letter, colour) = rect(
  fill: colour.lighten(85%),
  stroke: none,
  inset: 9pt,
  radius: 2pt,
  text(fill: colour, weight: "bold", size: 20pt, letter),
)

// Stage box for the SpliceSolver pipeline.
#let stage-box(main, sub, colour) = block(
  width: 100%,
  fill: colour.lighten(90%),
  stroke: 0.9pt + colour,
  radius: 4pt,
  inset: 9pt,
  align(center, text(size: 12pt, weight: "bold", fill: colour, main) + linebreak() + text(size: 11pt, sub)),
)

#show: not-tudabeamer-2023-theme.with(
  config-info(
    title: [Splice as a Simulation Engine],
    short-title: [Splice],
    subtitle: [From nodal analysis with stamps to a supernodal sparse solver],
    author: "Dominik Stolte",
    short-author: "D. Stolte",
    date: datetime.today(),
    department: [],
    institute: [TU Darmstadt],
    logo: text(fill: rgb("#1F4E79"), weight: "bold", size: 0.5in)[Splice],
  ),
)

// The theme disables glyph fallback; re-enable it so symbols render even
// though Roboto lacks them.
#set text(fallback: true)

#title-slide()

#outline-slide()

= Why another simulator?

== Circuit simulation

#align(center + horizon)[
  #text(size: 30pt, weight: "bold")[“I thought I could write one myself.”]
  #v(8pt)
  #text(size: 30pt, weight: "bold")[“I thought it would be easy.”]
  #v(24pt)
  #set text(size: 18pt)
  Ohm's law, KCL, a matrix, a solve - how hard can it be?
  #v(8pt)
  #text(size: 22pt, weight: "bold", fill: c-red)[Spoiler: it was not.] #text(size: 20pt)[😅]
]

== A research engine

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    column-gutter: 12pt,
    align: (horizon + left, horizon + center),
    [
      #set text(size: 16pt)
      - A simulator is *five research fields* in a trench coat:
        parsing, device models, formulation, nonlinear iteration,
        sparse linear algebra.
      - Not a product - a *lab*: try ideas, measure them, keep what
        survives.
      - The point is not to beat ngspice - it is to *understand*
        every line.
      - Everything is *measured*: deterministic tests, mutation
        testing, Monte Carlo benchmarks.
    ],
    grid(
      columns: 1,
      row-gutter: 5pt,
      stage-box([Parsing], [netlists in], c-navy),
      stage-box([Devices], [R, sources, diodes, ...], c-navy),
      stage-box([MNA], [the stamps], c-navy),
      stage-box([Newton], [companion models], c-green),
      stage-box([Sparse LU], [the core], c-navy),
    ),
  )
]

== Splice in one view

#align(center + horizon)[
  #table(
    columns: (auto, auto),
    align: (left, left),
    stroke: (bottom: 0.4pt + luma(190)),
    inset: 9pt,
    text(size: 15pt, weight: "bold", fill: c-navy)[Language], text(size: 15pt)[Rust],
    text(size: 15pt, weight: "bold", fill: c-navy)[Input], text(size: 15pt)[SPICE netlists (KiCad exports)],
    text(size: 15pt, weight: "bold", fill: c-navy)[Analysis], text(size: 15pt)[DC operating point],
    text(size: 15pt, weight: "bold", fill: c-navy)[Nonlinear], text(size: 15pt)[diodes - Newton with companion models],
    text(size: 15pt, weight: "bold", fill: c-navy)[Linear core], text(size: 15pt)[SpliceSolver - splice-klu - Auto],
    text(size: 15pt, weight: "bold", fill: c-navy)[Frontends], text(size: 15pt)[CLI - MCP server],
    text(size: 15pt, weight: "bold", fill: c-navy)[Quality], text(size: 15pt)[deterministic seeds - Monte Carlo bench - mutation-tested],
    text(size: 15pt, weight: "bold", fill: c-navy)[Status], text(size: 15pt)[v0.9.x],
  )
]

= Electrical circuits

== A first circuit

- A current source $I_1$ and a load resistor $R_1$ -
  the smallest circuit that still has everything we need.

== Schematic

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    align: horizon + center,
    zap.circuit(length: 1.8cm, {
      import zap: *
      isource("i1", (0, 0), (0, 3), i: $I_1$)
      wire("i1.out", (3, 3))
      resistor("r1", (3, 3), (3, 0), label: $R_1$)
      wire("r1.out", "i1.in")
    }),
    [
      $ i = I_1 $
      #v(6pt)
      $ v = R_1 dot I_1 $
    ],
  )
]

== A T-network

#align(center + horizon)[
  #grid(
    columns: (58%, 38%),
    align: horizon + center,
    zap.circuit(length: 1.4cm, {
      import zap: *
      isource("i1", (0, 0), (0, 3), i: $I_1$)
      resistor("r1", (0, 3), (2, 3), label: $R_1$)
      resistor("r2", (2, 3), (4, 3), label: $R_2$)
      resistor("r3", (2, 3), (2, 0), label: $R_3$)
      isource("i2", (4, 3), (4, 0), i: (content: $I_2$, invert: true))
      node("na", (0, 3), label: "1")
      node("nm", (2, 3), label: "2")
      node("nb", (4, 3), label: "3")
      node("n0", (2, 0), label: (content: "0", anchor: "south"))
      wire((4, 0), (0, 0))
    }),
    [
      $ i_(R_1) = I_1 $
      #v(6pt)
      $ i_(R_2) = I_2 $
      #v(6pt)
      $ i_(R_3) = I_1 + I_2 $
    ],
  )
]

= From nodal analysis to MNA

== Nodal analysis

#align(center + horizon)[
  #grid(
    columns: (42%, 54%),
    align: horizon + center,
    zap.circuit(length: 1.1cm, {
      import zap: *
      isource("i1", (0, 0), (0, 3), i: $I_1$)
      resistor("r1", (0, 3), (2, 3), label: $R_1$)
      resistor("r2", (2, 3), (4, 3), label: $R_2$)
      resistor("r3", (2, 3), (2, 0), label: $R_3$)
      isource("i2", (4, 3), (4, 0), i: (content: $I_2$, invert: true))
      node("na", (0, 3), label: "1")
      node("nm", (2, 3), label: "2")
      node("nb", (4, 3), label: "3")
      node("n0", (2, 0), label: (content: "0", anchor: "south"))
      wire((4, 0), (0, 0))
    }),
    [
      #grid(
        columns: 1,
        row-gutter: 16pt,
        align: left,
        [*N1:* $I_1 = (v_1 - v_2)/R_1$],
        [*N2:* $(v_1 - v_2)/R_1 + (v_3 - v_2)/R_2 = v_2/R_3$],
        [*N3:* $I_2 = (v_3 - v_2)/R_2$],
      )
    ],
  )
]

== Matrix form

#align(center + horizon)[
  #grid(
    columns: (46%, 50%),
    align: horizon + center,
    [
      #grid(
        columns: 1,
        row-gutter: 16pt,
        align: left,
        [*N1:* $I_1 = (v_1 - v_2)/R_1$],
        [*N2:* $(v_1 - v_2)/R_1 + (v_3 - v_2)/R_2 = v_2/R_3$],
        [*N3:* $I_2 = (v_3 - v_2)/R_2$],
      )
    ],
    [#set text(size: 17pt)
      $ mat(
        1/R_1, -1/R_1, 0;
        -1/R_1, (1/R_1 + 1/R_2 + 1/R_3), -1/R_2;
        0, -1/R_2, 1/R_2;
      )
      mat(v_1; v_2; v_3) = mat(I_1; 0; -I_2) $],
  )
]

== Stamps

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    column-gutter: 12pt,
    align: (horizon + center, horizon + left),
    [#set text(size: 17pt)
      $ mat(
        #text(fill: c-blue)[$1/R_1$] , #text(fill: c-blue)[$-1/R_1$] , 0 ;
        #text(fill: c-blue)[$-1/R_1$] , (#text(fill: c-blue)[$1/R_1$] + #text(fill: c-green)[$1/R_2$] + #text(fill: c-red)[$1/R_3$]) , #text(fill: c-green)[$-1/R_2$] ;
        0 , #text(fill: c-green)[$-1/R_2$] , #text(fill: c-green)[$1/R_2$] ;
      )
      mat(v_1; v_2; v_3) = mat(I_1; 0; -I_2) $],
    [
      #set text(size: 16pt)
      - Every element writes a fixed pattern into the matrix - its
        *stamp*: $R_i$ between nodes $a$, $b$ stamps
        $mat(g_i, -g_i; -g_i, g_i)$ at rows/columns $(a, b)$.
      - $R_3$ connects node 2 to ground - only the diagonal entry
        survives.
      - The sources stamp the right-hand side: $I_1$ at node 1,
        $-I_2$ at node 3.
      - The matrix is the *sum of all stamps* - and most entries stay
        zero.
    ],
  )
]

== Non-zero entries

#align(center + horizon)[
  #grid(
    columns: (46%, 50%),
    align: horizon + center,
    zap.circuit(length: 1.4cm, {
      import zap: *
      isource("i1", (0, 0), (0, 3), i: $I_1$)
      resistor("r1", (0, 3), (2, 3), label: $R_1$)
      resistor("r2", (2, 3), (4, 3), label: $R_2$)
      resistor("r3", (2, 3), (2, 0), label: $R_3$)
      isource("i2", (4, 3), (4, 0), i: (content: $I_2$, invert: true))
      node("na", (0, 3), label: "1")
      node("nm", (2, 3), label: "2")
      node("nb", (4, 3), label: "3")
      node("n0", (2, 0), label: (content: "0", anchor: "south"))
      wire((4, 0), (0, 0))
    }),
    grid(
      columns: (16pt, 46pt, 46pt, 46pt),
      rows: (12pt, 46pt, 46pt, 46pt),
      align: center + horizon,
      [], [*1*], [*2*], [*3*],
      [*1*],
        rect(fill: rgb("#1F4E79"), stroke: 0.6pt + luma(170), width: 100%, height: 100%),
        rect(fill: rgb("#1F4E79"), stroke: 0.6pt + luma(170), width: 100%, height: 100%),
        rect(stroke: 0.6pt + luma(170), width: 100%, height: 100%),
      [*2*],
        rect(fill: rgb("#1F4E79"), stroke: 0.6pt + luma(170), width: 100%, height: 100%),
        rect(fill: rgb("#1F4E79"), stroke: 0.6pt + luma(170), width: 100%, height: 100%),
        rect(fill: rgb("#1F4E79"), stroke: 0.6pt + luma(170), width: 100%, height: 100%),
      [*3*],
        rect(stroke: 0.6pt + luma(170), width: 100%, height: 100%),
        rect(fill: rgb("#1F4E79"), stroke: 0.6pt + luma(170), width: 100%, height: 100%),
        rect(fill: rgb("#1F4E79"), stroke: 0.6pt + luma(170), width: 100%, height: 100%),
    ),
  )
]

== A bigger ladder

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    align: horizon + center,
    zap.circuit(length: 0.5cm, {
      import zap: *
      isource("i1", (0, 0), (0, 3), i: $I_1$)
      resistor("r1", (0, 3), (2, 3))
      resistor("r2", (2, 3), (4, 3))
      resistor("r3", (4, 3), (6, 3))
      resistor("r4", (6, 3), (8, 3))
      resistor("r5", (8, 3), (10, 3))
      resistor("r6", (10, 3), (12, 3))
      resistor("r7", (12, 3), (14, 3))
      resistor("r8", (14, 3), (16, 3))
      resistor("r9", (16, 3), (18, 3))
      isource("i2", (18, 3), (18, 0), i: (content: $I_2$, invert: true))
      resistor("s2", (2, 3), (2, 0))
      resistor("s3", (4, 3), (4, 0))
      resistor("s4", (6, 3), (6, 0))
      resistor("s5", (8, 3), (8, 0))
      resistor("s6", (10, 3), (10, 0))
      resistor("s7", (12, 3), (12, 0))
      resistor("s8", (14, 3), (14, 0))
      resistor("s9", (16, 3), (16, 0))
      node("n1", (0, 3), label: "1")
      node("n2", (2, 3), label: "2")
      node("n3", (4, 3), label: "3")
      node("n4", (6, 3), label: "4")
      node("n5", (8, 3), label: "5")
      node("n6", (10, 3), label: "6")
      node("n7", (12, 3), label: "7")
      node("n8", (14, 3), label: "8")
      node("n9", (16, 3), label: "9")
      node("n10", (18, 3), label: "10")
      node("ng", (9, 0), label: (content: "0", anchor: "south"))
      wire((18, 0), (0, 0))
    }),
    {
      let navy = rgb("#1F4E79")
      let lab(n) = text(size: 11pt, weight: "bold")[#n]
      let cell(filled) = rect(
        fill: if filled { navy } else { white },
        stroke: 0.5pt + luma(170),
        width: 100%,
        height: 100%,
      )
      grid(
        columns: (16pt,) + (24pt,) * 10,
        rows: (14pt,) + (24pt,) * 10,
        align: center + horizon,
        [], ..range(1, 11).map(n => lab(n)),
        ..range(1, 11).map(r => (
          lab(r),
          ..range(1, 11).map(c => cell(calc.abs(r - c) <= 1))
        )).flatten(),
      )
    },
  )
]

== The voltage source

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    align: (horizon + center, horizon + left),
    zap.circuit(length: 1.6cm, {
      import zap: *
      vsource("v1", (0, 0), (0, 3), u: $V_1$)
      resistor("r1", (0, 3), (2, 3), label: $R_1$)
      resistor("r2", (2, 3), (2, 0), label: $R_2$)
      node("na", (0, 3), label: "1")
      node("nm", (2, 3), label: "2")
      node("n0", (1, 0), label: (content: "0", anchor: "south"))
      wire((2, 0), (0, 0))
    }),
    [
      #grid(
        columns: 1,
        row-gutter: 16pt,
        align: left,
        [*N1:* $i_(V_1) = (v_1 - v_2)/R_1$],
        [*N2:* $(v_1 - v_2)/R_1 = v_2/R_2$],
      )
      #v(10pt)
      The source fixes $v_1 = V_1$ - but its current $i_(V_1)$
      is #text(fill: c-red)[*unknown*].
    ],
  )
]

== Modified nodal analysis

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    column-gutter: 12pt,
    align: (horizon + center, horizon + left),
    [#set text(size: 17pt)
      $ mat(
        1/R_1 , -1/R_1 , #text(fill: c-red)[$-1$] ;
        -1/R_1 , (1/R_1 + 1/R_2) , 0 ;
        #text(fill: c-red)[$1$] , 0 , 0 ;
      )
      mat(v_1; v_2; #text(fill: c-red)[$i_(V_1)$]) = mat(0; 0; #text(fill: c-red)[$V_1$]) $],
    [
      #set text(size: 16pt)
      - The unknown current $i_(V_1)$ gets its own *column*.
      - The source equation $v_1 = V_1$ is appended as an extra
        *row*.
      - One voltage source = one row + one column - the matrix stays
        *sparse*.
      - *Modified nodal analysis* - the formulation SPICE uses to
        this day.
    ],
  )
]

== Block form

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    column-gutter: 12pt,
    align: (horizon + center, horizon + left),
    [#set text(size: 17pt)
      $ mat(
        #text(fill: c-navy)[$1/R_1$] , #text(fill: c-navy)[$-1/R_1$] , #text(fill: c-red)[$-1$] ;
        #text(fill: c-navy)[$-1/R_1$] , #text(fill: c-navy)[$(1/R_1 + 1/R_2)$] , 0 ;
        #text(fill: c-red)[$1$] , 0 , 0 ;
      )
      mat(
        #text(fill: c-navy)[$v_1$] ;
        #text(fill: c-navy)[$v_2$] ;
        #text(fill: c-red)[$i_(V_1)$] ;
      )
      = mat(
        #text(fill: c-navy)[$0$] ;
        #text(fill: c-navy)[$0$] ;
        #text(fill: c-red)[$V_1$] ;
      ) $],
    [#set text(size: 17pt)
      $ mat(
        #mna-block($G$, c-navy) , #mna-block($B$, c-red) ;
        #mna-block($C$, c-red) , #mna-block($D$, luma(120)) ;
      )
      mat(
        #text(fill: c-navy)[$v$] ;
        #text(fill: c-red)[$i$] ;
      )
      = mat(
        #text(fill: c-navy)[$i_s$] ;
        #text(fill: c-red)[$e$] ;
      ) $
      #v(12pt)
      #set text(size: 15pt)
      #grid(
        columns: 1,
        row-gutter: 6pt,
        align: left,
        [$G$ - the stamps, $B$, $C$ - the voltage sources, $C = B^T$],
        [$D$ - zero for linear sources],
        [$v$ - node voltages, $i$ - branch currents],
        [$i_s$ - injected currents, $e$ - source voltages],
      )],
  )
]

== Ground

= Solving nonlinear circuits

== A nonlinear problem

#align(center + horizon)[
  #zap.circuit(length: 1.8cm, {
    import zap: *
    vsource("v1", (0, 0), (0, 3), u: (content: $V_1$, invert: true))
    resistor("r1", (0, 3), (3, 3), label: $R_1$)
    diode("d1", (3, 3), (6, 3), label: $D_1$)
    wire("d1.out", (6, 0))
    wire((6, 0), "v1.in")
    node("n1", (0, 3), label: "1")
    node("n2", (3, 3), label: "2")
    node("n0", (3, 0), label: (content: "0", anchor: "south"))
  })
]

== The diode in MNA

#align(center + horizon)[
  #grid(
    columns: (46%, 50%),
    align: (horizon + center, horizon + center),
    zap.circuit(length: 1.3cm, {
      import zap: *
      vsource("v1", (0, 0), (0, 3), u: (content: $V_1$, invert: true))
      resistor("r1", (0, 3), (3, 3), label: $R_1$)
      diode("d1", (3, 3), (6, 3), label: $D_1$)
      wire("d1.out", (6, 0))
      wire((6, 0), "v1.in")
      node("n1", (0, 3), label: "1")
      node("n2", (3, 3), label: "2")
      node("n0", (3, 0), label: (content: "0", anchor: "south"))
    }),
    [#set text(size: 17pt)
      $ mat(
        1/R_1 , -1/R_1 , #text(fill: c-red)[$-1$] ;
        -1/R_1 , (1/R_1 + #text(fill: c-green)[$g_D$]) , 0 ;
        #text(fill: c-red)[$1$] , 0 , 0 ;
      )
      mat(
        v_1 ;
        v_2 ;
        #text(fill: c-red)[$i_(V_1)$] ;
      )
      = mat(
        0 ;
        0 ;
        #text(fill: c-red)[$V_1$] ;
      ) $
      #v(10pt)
      #set text(size: 15pt)
      The diode enters as a conductance $g_D$ - for now a constant.
    ],
  )
]

== Newton-Raphson

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    align: (horizon + center, horizon + left),
    {
      let f(x) = x*x*x - x - 3
      let df(x) = 3*x*x - 1
      let sy = 0.16
      let x0 = 2.8
      let x1 = x0 - f(x0) / df(x0)
      let x2 = x1 - f(x1) / df(x1)
      let root = 1.6717
      cetz.canvas(length: 2.2cm, {
        import cetz.draw: *
        line((-1.5, 0), (3.2, 0), stroke: 0.6pt + luma(140), mark: (symbol: "stealth", fill: luma(140), scale: 0.5))
        line((0, -0.9), (0, 2.95), stroke: 0.6pt + luma(140), mark: (symbol: "stealth", fill: luma(140), scale: 0.5))
        content((3.3, 0), text(size: 11pt, [$x$]), anchor: "west")
        content((0, 3.05), text(size: 11pt, [$f(x)$]), anchor: "south")
        let pts = ()
        for i in range(71) {
          let x = -1.4 + 4.45 * i / 70
          pts.push((x, f(x) * sy))
        }
        line(..pts, stroke: 1.4pt + c-navy)
        line((x0, f(x0) * sy), (x1, 0), stroke: (paint: c-red, thickness: 1.0pt, dash: "dashed"))
        line((x1, f(x1) * sy), (x2, 0), stroke: (paint: c-red, thickness: 1.0pt, dash: "dashed"))
        line((x2, f(x2) * sy), (root + 0.01, 0), stroke: (paint: c-red, thickness: 1.0pt, dash: "dashed"))
        circle((x0, f(x0) * sy), radius: 0.05, fill: c-red)
        circle((x1, f(x1) * sy), radius: 0.05, fill: c-red)
        circle((root, 0), radius: 0.06, stroke: 1.2pt + c-navy, fill: white)
        content((x0, -0.2), text(size: 11pt, [$x_0$]))
        content((x1, -0.2), text(size: 11pt, [$x_1$]))
        content((root, -0.5), text(size: 11pt, [$x^*$]))
      })
    },
    [
      #set text(size: 16pt)
      #grid(
        columns: 1,
        row-gutter: 14pt,
        align: left,
        [*Linearize* at the current guess: replace $f$ by its tangent.],
        [Follow it to zero: $x_(k+1) = x_k - frac(f(x_k), f'(x_k))$],
        [*Repeat* - the number of correct digits doubles every step.],
      )
    ],
  )
]

== Newton in practice

#align(center + horizon)[
  #grid(
    columns: (46%, 50%),
    align: (horizon + center, horizon + center),
    zap.circuit(length: 1.1cm, {
      import zap: *
      vsource("v1", (0, 0), (0, 3), u: (content: $V_1$, invert: true))
      resistor("r1", (0, 3), (3, 3), label: $R_1$)
      wire((3, 3), (6, 3))
      isource("ieq", (3, 3), (3, 0), i: $i_"eq"$)
      resistor("gd", (6, 3), (6, 0), label: $g_D$)
      node("n1", (0, 3), label: "1")
      node("n2", (3, 3), label: "2")
      node("n0", (4.5, 0), label: (content: "0", anchor: "south"))
      wire((6, 0), (0, 0))
    }),
    [#set text(size: 17pt)
      $ mat(
        1/R_1 , -1/R_1 , #text(fill: c-red)[$-1$] ;
        -1/R_1 , (1/R_1 + #text(fill: c-green)[$g_D$]) , 0 ;
        #text(fill: c-red)[$1$] , 0 , 0 ;
      )
      mat(
        v_1 ;
        v_2 ;
        #text(fill: c-red)[$i_(V_1)$] ;
      )
      = mat(
        0 ;
        #text(fill: c-green)[$-i_"eq"$] ;
        #text(fill: c-red)[$V_1$] ;
      ) $
      #v(10pt)
      #set text(size: 15pt)
      Tangent at $v_k$: $i_D (v) = g_D dot v + i_"eq"$ - re-evaluated
      every iteration.
    ],
  )
]

== The diode stamp

#align(center + horizon)[
  #grid(
    columns: 1,
    row-gutter: 18pt,
    align: center,
    [*Diode law:* $i_D = I_S (e^(v_D\/(n V_T)) - 1)$],
    [*Conductance:* #text(fill: c-green)[$g_D$] $= I_S/(n V_T) dot e^(v_k\/(n V_T))$],
    [*Current source:* #text(fill: c-green)[$i_"eq"$] $= i_D (v_k) - g_D dot v_k$],
  )
  #v(14pt)
  #set text(size: 15pt)
  Evaluated at $v_k$ every iteration - $g_D$ stamps the diagonal,
  $-i_"eq"$ stamps the right-hand side.
]

== The OP cycle

#align(center + horizon)[
  #grid(
    columns: (42%, 54%),
    align: (horizon + center, horizon + left),
    {
      let navy = c-navy
      let green = c-green
      cetz.canvas(length: 0.85cm, {
        import cetz.draw: *
        let box(y, body) = rect(
          (-2.2, y - 0.45), (2.2, y + 0.45),
          stroke: 0.9pt + navy,
          fill: navy.lighten(90%),
          radius: 0.1,
        ) + content((0, y), text(size: 11pt, body))
        box(6, [Guess $v_k$])
        box(4.4, [Evaluate the stamps])
        box(2.8, [Solve $G dot v = b$])
        box(1.2, [Converged?])
        rect((-2.2, -0.85), (2.2, 0.05), stroke: 0.9pt + green, fill: green.lighten(88%), radius: 0.1)
        content((0, -0.4), text(size: 11pt, fill: green, weight: "bold")[Operating point])
        let seg(y1, y2) = line((0, y1), (0, y2), stroke: 0.9pt + navy)
        let head(x, y, dx, dy, colour) = mark((x, y), (x + dx, y + dy), symbol: "stealth", fill: colour, scale: 0.7)
        seg(5.55, 4.85)
        head(0, 4.85, 0, -1, navy)
        seg(3.95, 3.25)
        head(0, 3.25, 0, -1, navy)
        seg(2.35, 1.65)
        head(0, 1.65, 0, -1, navy)
        seg(0.75, 0.05)
        head(0, 0.05, 0, -1, green)
        line((1.72, 4.4), (3.1, 4.4), (3.1, 1.2), (1.78, 1.2), stroke: 0.8pt + luma(130))
        head(1.72, 4.4, -1, 0, luma(130))
        content((3.35, 2.8), text(size: 11pt, fill: luma(130))[no], anchor: "west")
        content((0.45, 0.4), text(size: 11pt, fill: green)[yes])
      })
    },
    [
      #set text(size: 16pt)
      - *Linear circuit:* the stamps are constant - stamp once, solve
        once: the *operating point* (OP).
      - *Nonlinear circuit:* $g_D$ and $i_"eq"$ depend on $v_k$ - the
        cycle *repeats* until the update vanishes.
      - Every OP is a *sequence of linear solves*.
    ],
  )
]

= The linear core

== Splice

#align(center + horizon)[
  #grid(
    columns: (52%, 44%),
    column-gutter: 12pt,
    align: (horizon + left, horizon + center),
    [
      #set text(size: 16pt)
      - A *research circuit simulation engine*, written in Rust.
      - *Netlist in - solution out*: the deck's T-network is its
        input language.
      - OP and transient via the *Newton cycle* of the last chapter.
      - A *pluggable linear core*: its own sparse solver
        (*SpliceSolver*) or *splice-klu*.
    ],
    block(
      fill: luma(96%),
      inset: 12pt,
      radius: 4pt,
      width: 100%,
      align(left, text(size: 13pt, raw("* T-network
I1 0 1 DC 1m
R1 1 2 1k
R2 2 3 1k
R3 2 0 1k
I2 0 3 DC 1m
.op"))),
    ),
  )
]

== Execution flow

#align(center + horizon)[
  #cetz.canvas(length: 1.05cm, {
    import cetz.draw: *
    let xs = (-8.4, -4.2, 0, 4.2, 8.4)
    let stages = ([Netlist], [Parser], [Circuit], [Newton loop], [Solution])
    for i in range(5) {
      let x = xs.at(i)
      rect((x - 1.7, 1.5), (x + 1.7, 2.5), stroke: 0.9pt + c-navy, fill: c-navy.lighten(90%), radius: 0.1)
      content((x, 2), text(size: 11pt, stages.at(i)))
    }
    for i in range(4) {
      line((xs.at(i) + 1.7, 2), (xs.at(i + 1) - 1.7, 2), stroke: 0.9pt + c-navy)
      mark((xs.at(i + 1) - 1.7, 2), (xs.at(i + 1) - 1.0, 2), symbol: "stealth", fill: c-navy, scale: 0.7)
    }
    rect((1.9, -0.3), (6.5, 0.7), stroke: none, fill: c-navy, radius: 0.1)
    content((4.2, 0.2), align(center, text(size: 11pt, fill: white, weight: "bold")[Linear core] + linebreak() + text(size: 9.5pt, fill: white)[SpliceSolver - splice-klu]))
    line((4.2, 1.5), (4.2, 0.7), stroke: 0.9pt + c-navy)
    mark((4.2, 0.7), (4.2, 0.2), symbol: "stealth", fill: c-navy, scale: 0.7)
  })
  #v(6pt)
  #set text(size: 15pt)
  *Every iteration* descends into the linear core - the next slides
  follow it down.
]

== The linear solve

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    column-gutter: 12pt,
    align: (horizon + center, horizon + center),
    [#set text(size: 17pt)
      $ mat(
        1/R_1 , -1/R_1 , -1 ;
        -1/R_1 , (1/R_1 + g_D) , 0 ;
        1 , 0 , 0 ;
      )
      mat(
        v_1 ;
        v_2 ;
        i_(V_1) ;
      )
      = mat(
        0 ;
        -i_"eq" ;
        V_1 ;
      ) $],
    {
      let navy = c-navy
      let lab(n) = text(size: 11pt, weight: "bold")[#n]
      let cell(filled) = rect(
        fill: if filled { navy } else { white },
        stroke: 0.5pt + luma(170),
        width: 100%,
        height: 100%,
      )
      grid(
        columns: (16pt,) + (24pt,) * 10,
        rows: (14pt,) + (24pt,) * 10,
        align: center + horizon,
        [], ..range(1, 11).map(n => lab(n)),
        ..range(1, 11).map(r => (
          lab(r),
          ..range(1, 11).map(c => cell(calc.abs(r - c) <= 1))
        )).flatten(),
      )
    },
  )
  #v(12pt)
  #set text(size: 15pt)
  Inside the solver the colours are gone - just numbers. The task:
  solve for $v$ by *elimination*, never by $G^(-1)$.
]

== Dense elimination

#align(center + horizon)[
  #grid(
    columns: (44%, 52%),
    column-gutter: 12pt,
    align: (horizon + left, horizon + center),
    [
      #set text(size: 16pt)
      - Factor $G = L dot U$ - *Gaussian elimination*.
      - Then two triangular solves: forward, backward.
      - Dense cost: $approx 2/3 n^3$ operations, $8 n^2$ memory -
        *zeros included*.
      - The ladder: $approx 3n$ non-zeros - dense elimination
        touches the *full square* anyway.
    ],
    [#set text(size: 15pt)
      #table(
        columns: 4,
        align: center,
        stroke: (bottom: 0.4pt + luma(190)),
        inset: 9pt,
        table.header(
          table.cell(fill: c-navy.lighten(85%), text(weight: "bold")[$n$]),
          table.cell(fill: c-navy.lighten(85%), text(weight: "bold")[non-zeros $approx 3n$]),
          table.cell(fill: c-navy.lighten(85%), text(weight: "bold")[flops $approx 2/3 n^3$]),
          table.cell(fill: c-navy.lighten(85%), text(weight: "bold")[memory $8 n^2$]),
        ),
        [$100$], [$3 times 10^2$], [$7 times 10^5$], [80 kB],
        [$10 000$], [$3 times 10^4$], [$7 times 10^11$], [800 MB],
        table.cell(fill: c-red.lighten(85%))[$100 000$],
        table.cell(fill: c-red.lighten(85%))[$3 times 10^5$],
        table.cell(fill: c-red.lighten(85%))[$7 times 10^14$],
        table.cell(fill: c-red.lighten(85%))[*80 GB*],
      )],
  )
  #v(10pt)
  #set text(size: 15pt)
  $n = 100 000$: *80 GB* of memory and $10^15$ operations - to
  eliminate *mostly zeros*.
]

== Can we do better?

#align(center + horizon)[
  #text(size: 36pt, weight: "bold")[#text(fill: c-red)[99.997 %] of the
    work is on zeros]
  #v(20pt)
  #set text(size: 18pt)
  $3 times 10^5$ non-zeros - $10^10$ stored, $10^15$ flops.
]

== Sparsity: SpliceSolver

#align(center + horizon)[
  #grid(
    columns: (46%, 50%),
    column-gutter: 12pt,
    align: (horizon + left, horizon + center),
    [
      #set text(size: 16pt)
      - *Store only the non-zeros*: value, column index, row start -
        compressed sparse row (*CSR*).
      - *Eliminate only the non-zeros*: work $prop$ the non-zeros
        touched.
      - The ladder is tridiagonal: $approx 8n$ operations, *no fill*
        here - general circuits are less kind.
      - *SpliceSolver*: Splice's own sparse solver doing exactly
        this.
    ],
    [#set text(size: 15pt)
      #table(
        columns: 3,
        align: center,
        stroke: (bottom: 0.4pt + luma(190)),
        inset: 10pt,
        table.header(
          table.cell(fill: luma(93%), text(weight: "bold")[$n = 100 000$]),
          table.cell(fill: c-red.lighten(85%), text(weight: "bold")[dense]),
          table.cell(fill: c-green.lighten(85%), text(weight: "bold")[sparse]),
        ),
        [stored], [*80 GB*], [*4 MB*],
        [flops], [$7 times 10^14$], [$8 times 10^5$],
      )],
  )
  #v(10pt)
  #set text(size: 15pt)
  $n = 100 000$: *4 MB* and $10^6$ flops instead of *80 GB* and
  $10^15$ - yes, we can.
]

== Can we do better?

#align(center + horizon)[
  #text(size: 36pt, weight: "bold")[Same structure - #text(fill: c-red)[re-analyzed] every iteration]
  #v(20pt)
  #set text(size: 18pt)
  Every Newton step pays for the *full* solve: ordering, pattern,
  factorization - from scratch.
  #v(8pt)
  Only $g_D$ and $i_"eq"$ change - the *pattern* never does.
]

== Inside SpliceSolver

#align(center + horizon)[
  #grid(
    columns: (42%, 54%),
    column-gutter: 12pt,
    align: (horizon + center, horizon + left),
    grid(
      columns: 1,
      row-gutter: 6pt,
      stage-box([Symbolic - once], [pivot order + elimination lists], c-navy),
      align(center, text(size: 13pt, fill: luma(140))[$arrow.b$]),
      stage-box([Numeric - every iteration], [values only $arrow.r$ $L$, $U$], c-green),
      align(center, text(size: 13pt, fill: luma(140))[$arrow.b$]),
      stage-box([Triangular solves], [forward, then backward], c-navy),
    ),
    [
      #set text(size: 16pt)
      - *Symbolic, once*: pattern only - Markowitz order, per-column
        elimination lists.
      - *Numeric, every iteration*: walk the precomputed structure -
        update *values* into $L$ and $U$.
      - Newton refactors with an *unchanged pattern*: $g_D$ and
        $i_"eq"$ change values, never structure.
      - Pivot too small? *Full-pivoting fallback* keeps it stable.
    ],
  )
  #v(10pt)
  #set text(size: 15pt)
  The pattern never changes across Newton steps - analyze *once*,
  refactor *cheap* every iteration.
]

== Allocation-free

#align(center + horizon)[
  #grid(
    columns: (46%, 50%),
    column-gutter: 12pt,
    align: (horizon + left, horizon + center),
    [
      #set text(size: 16pt)
      - A naive loop allocates *every iteration*: assembly vectors,
        ordering scratch, factor workspace.
      - Splice sizes everything *at construction*: cached stamp
        positions, elimination patterns, scratch buffers.
      - The hot loop runs *allocation-free*: stamp, factor, solve,
        update.
      - Faster - and *predictable*: the allocator never interrupts.
    ],
    grid(
      columns: 1,
      row-gutter: 6pt,
      stage-box([Construction - once], [stamps, patterns, buffers], c-navy),
      align(center, text(size: 13pt, fill: luma(140))[$arrow.b$]),
      stage-box([Iteration - reuse], [stamp $arrow.r$ factor $arrow.r$ solve - no allocator], c-green),
      align(center, text(size: 13pt, fill: luma(140))[every Newton step]),
    ),
  )
  #v(10pt)
  #set text(size: 15pt)
  The allocator never runs in the loop - *construction* pays once.
]

== AoS $arrow.r$ SoA

#align(center + horizon)[
  #grid(
    columns: (46%, 50%),
    column-gutter: 12pt,
    align: (horizon + center, horizon + left),
    {
      let slot = grid(columns: 1, rows: (7pt, 16pt),
        rect(fill: c-navy, width: 100%, stroke: none),
        rect(fill: luma(228), width: 100%, stroke: none),
      )
      let cells(n, fill) = grid(columns: n, column-gutter: 2pt, ..range(n).map(i => rect(fill: fill, width: 10pt, height: 9pt, stroke: none)))
      grid(
        columns: 1,
        row-gutter: 4pt,
        grid(columns: 3, column-gutter: 4pt, slot, slot, slot),
        text(size: 10.5pt, fill: luma(120))[AoS - one 616 B slot per device],
        v(8pt),
        cells(9, c-navy),
        text(size: 10.5pt, fill: c-navy)[SoA - hot values, packed and contiguous],
        cells(9, luma(215)),
        text(size: 10.5pt, fill: luma(120))[cold names + options, separated],
        v(10pt),
        align(left, text(size: 14pt)[
          *Before:* a 26-variant enum - every Newton assembly walks
          every slot: *one cache miss per device*.

          *After:* frontends produce the store directly - the stamp
          paths never touch the enum.
        ]),
      )
    },
    [#set text(size: 15pt)
      #table(
        columns: 4,
        align: center,
        stroke: (bottom: 0.4pt + luma(190)),
        inset: 8pt,
        table.header(
          table.cell(fill: c-navy.lighten(85%), text(weight: "bold")[deck]),
          table.cell(fill: c-navy.lighten(85%), text(weight: "bold")[AoS]),
          table.cell(fill: c-navy.lighten(85%), text(weight: "bold")[SoA]),
          table.cell(fill: c-navy.lighten(85%), text(weight: "bold")[delta]),
        ),
        [rd-ladder-1k assembly], [253.1 µs], [71.6 µs], table.cell(fill: c-green.lighten(85%))[*-72%*],
        [MC n229 assembly], [94.8 µs], [24.3 µs], table.cell(fill: c-green.lighten(85%))[*-74%*],
        [warm solve (control)], [67.5 µs], [68.4 µs], [unchanged],
      )
      #v(8pt)
      #set text(size: 15pt)
      #grid(
        columns: 1,
        row-gutter: 6pt,
        align: left,
        [End-to-end OP: *-57%* - the target was 15%.],
        [Zero allocations kept, solve untouched as the *control*.],
        [Full suite + vendor references green.],
      )],
  )
  #v(10pt)
  #set text(size: 15pt)
  The hot loop reads only what it needs - shipped in *v0.10.0*.
]

== Typestate

#align(center + horizon)[
  #grid(
    columns: (46%, 50%),
    column-gutter: 12pt,
    align: (horizon + center, horizon + left),
    grid(
      columns: 1,
      row-gutter: 6pt,
      stage-box([`SolverState<SO, Uninitialized>`], [fresh backend, no pattern], c-navy),
      align(center, text(size: 13pt, fill: luma(140))[with_pattern() $arrow.b$]),
      stage-box([`SolverState<SO, PatternReady>`], [pattern set - solves allowed], c-navy),
      align(center, text(size: 13pt, fill: luma(140))[solve(&LinearSystem) $arrow.b$]),
      stage-box([Solution], [the answer], c-green),
    ),
    [
      #set text(size: 16pt)
      - Planned as future work - *obsolete on arrival*: the successor
        already shipped.
      - `with_pattern` consumes `Uninitialized` and produces
        `PatternReady` - setup happens *exactly once*.
      - A solve before the pattern? *Does not compile.*
      - Zero-sized markers - the safety is *free* at runtime.
      - `ModelKind` - the capability typestate for models: dispatch
        skips *provably dead* evaluation.
    ],
  )
  #v(10pt)
  #set text(size: 15pt)
  The symbolic-once invariant of the solver - now enforced by the
  *type system*.
]

== The elimination structure

#align(center + horizon)[
  #grid(
    columns: (44%, 52%),
    column-gutter: 12pt,
    align: (horizon + center, horizon + left),
    {
      let navy = c-navy
      let red = c-red
      let cell(kind) = rect(
        fill: if kind == "o" { navy } else if kind == "f" { red } else { white },
        stroke: 0.5pt + luma(170),
        width: 100%,
        height: 100%,
      )
      let grid4(pat) = grid(
        columns: (24pt,) * 4,
        rows: (24pt,) * 4,
        align: center + horizon,
        ..pat.map(row => row.map(c => cell(c))).flatten(),
      )
      let before = (
        ("o", "o", "o", "o"),
        ("o", "o", "", ""),
        ("o", "", "o", ""),
        ("o", "", "", "o"),
      )
      let after = (
        ("o", "o", "o", "o"),
        ("o", "o", "f", "f"),
        ("o", "f", "o", "f"),
        ("o", "f", "f", "o"),
      )
      grid(
        columns: (auto, auto, auto),
        column-gutter: 10pt,
        align: horizon + center,
        grid4(before),
        text(size: 20pt, fill: luma(120))[$arrow.r$],
        grid4(after),
        text(size: 13pt, fill: luma(120))[before],
        [],
        text(size: 13pt, fill: luma(120))[after eliminating 1],
      )
      v(8pt)
      text(size: 13pt)[
        #box(rect(fill: navy, width: 9pt, height: 9pt, stroke: none)) #h(4pt) original
        #h(14pt)
        #box(rect(fill: red, width: 9pt, height: 9pt, stroke: none)) #h(4pt) fill
      ]
    },
    [
      #set text(size: 16pt)
      - Eliminating $v_k$: every pair of non-zeros in its row and
        column can *fill*.
      - The tridiagonal ladder: *zero fill* - the lucky case.
      - A hub node first: its neighbours $(2, 3, 4)$ become a
        *clique* - six fills in one step.
      - The *elimination order* decides the damage: *Markowitz* -
        always the cheapest node next.
    ],
  )
  #v(10pt)
  #set text(size: 15pt)
  Same circuit, same solution - the order makes the work.
  *SpliceSolver* computes a fill-reducing order first.
]

== Can we do better?

#align(center + horizon)[
  #text(size: 36pt, weight: "bold")[Markowitz is *greedy* - fill-in can still #text(fill: c-red)[explode]]
  #v(20pt)
  #set text(size: 18pt)
  A world-class sparse LU is *decades* of work - ordering,
  supernodes, refactorization.
  #v(8pt)
  It already exists: *SuiteSparse*.
]

== splice-klu

#align(center + horizon)[
  #grid(
    columns: (42%, 54%),
    column-gutter: 12pt,
    align: (horizon + center, horizon + left),
    grid(
      columns: 1,
      row-gutter: 6pt,
      stage-box([BTF - once], [permute to block triangular], c-navy),
      align(center, text(size: 13pt, fill: luma(140))[$arrow.b$]),
      stage-box([COLAMD - once], [fill-reducing column order], c-navy),
      align(center, text(size: 13pt, fill: luma(140))[$arrow.b$]),
      stage-box([Numeric LU - every iteration], [supernodal values], c-green),
    ),
    [
      #set text(size: 16pt)
      - *KLU* (SuiteSparse): sparse LU *built for circuit matrices*.
      - *BTF* permutes into independent blocks, *COLAMD* orders
        fill-reducing - both decades-tuned.
      - *Refactorization* built in - the symbolic-once trick,
        industrial strength.
      - In Splice: the *splice-klu* backend - the C core, bound from
        Rust.
    ],
  )
  #v(10pt)
  #set text(size: 15pt)
  The answer to "decades of work": *reuse it* - and keep SpliceSolver
  for the well-behaved cases.
]

== Modularity

#align(center + horizon)[
  #grid(
    columns: (46%, 50%),
    column-gutter: 12pt,
    align: (horizon + left, horizon + center),
    [
      #set text(size: 16pt)
      - One *trait* behind the linear core - the engine never sees
        the backend.
      - *Auto* selects from sparsity statistics: variables, nnz per
        column, supernodes.
      - Frontends - CLI, MCP, tests - ride on the same engine, no
        special paths.
      - New backends plug in *without touching the engine*.
    ],
    grid(
      columns: 1,
      row-gutter: 6pt,
      stage-box([Engine - Newton loop], [stamps the MNA matrix, calls solve], c-navy),
      align(center, text(size: 13pt, fill: luma(140))[$arrow.b$]),
      stage-box([The solver seam - one trait], [Auto: picks from sparsity stats], c-navy),
      align(center, text(size: 13pt, fill: luma(140))[$arrow.b$]),
      grid(
        columns: 3,
        column-gutter: 6pt,
        stage-box([SpliceSolver], [own, sparse], c-green),
        stage-box([splice-klu], [SuiteSparse], c-green),
        block(width: 100%, stroke: (paint: luma(150), thickness: 0.9pt, dash: "dashed"), fill: white, radius: 4pt, inset: 9pt, align(center, text(size: 12pt, fill: luma(140), weight: "bold")[next?] + linebreak() + text(size: 11pt, fill: luma(140))[plugs in here])),
      ),
    ),
  )
  #v(10pt)
  #set text(size: 15pt)
  The seam makes the benchmarks honest: same engine, same circuit -
  *only the backend changes*.
]

= Summary

== Coming soon

#align(center + horizon)[
  #grid(
    columns: (48%, 48%),
    column-gutter: 12pt,
    align: (horizon + left, horizon + left),
    [
      #set text(size: 16pt)
      - *More backends* behind the seam: faer, UMFPACK, SuperLU,
        PARDISO - the dashed box gets filled.
      - *Benchmarks*: SpliceSolver vs splice-klu vs ngspice vs Xyce -
        the trade-off, *measured*. #text(fill: c-green)[(Xyce is
        already downloading.)]
      - *Parallel Monte Carlo*: design-space exploration at scale.
    ],
    [
      #set text(size: 16pt)
      - *Transient analysis*: time steps and integration companion
        models - the *time conductance* becomes literal.
      - *AC analysis*: the frequency domain.
      - *More compact models*: MOSFETs, BSIM - the nonlinearity
        grows.
      - *Auto-selector tuning*: learn the thresholds from the
        benchmarks.
    ],
  )
]
