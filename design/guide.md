# Design: the qsim4 guide (`guide/`)

A static, dependency-free HTML guide, opened straight from disk (`guide/index.html`, works on
`file://`, no server, no build step for the reader). It teaches (1) how a quantum computer works,
animated with real state-vector traces produced by this simulator, (2) the 12 supplied examples,
step by step, and (3) how to write `.q4` programs for qsim4. The simulator code (`qsim4/`) does
not change; the guide reads it only through the public seams S3/S5.

## Layout
| file | owner item | contents |
|---|---|---|
| `crates/qsim4-guide/` (bin `qsim4-guide-traces`) | rust-guide-traces | generator: runs every program step by step, writes `guide/assets/traces.js` (was `guide/tools/build_traces.py`; see `design/rust.md`) |
| `guide/demos/*.q4` | guide-traces | the 5 concept demos (below) |
| `guide/assets/traces.js` | guide-traces | GENERATED, committed; `window.QSIM_TRACES = {...};` |
| `guide/assets/player.js` | guide-theme-player | animation player with clickable lines, frame scrubber, basis-state inspector, and keyboard shortcuts (classic script) |
| `guide/assets/sandbox.js` | guide-sandbox | client-side 4-qubit `.q4` simulator, live `.qsim-playground` editor, and `.qsim-explorer` gate pad (classic script) |
| `guide/assets/guide-ui.js` | guide-stepper-ui | step-by-step lesson stepper, mobile step drawer, theme toggle, check-your-understanding quizzes, and live code toolbars (classic script) |
| `guide/assets/guide.css` | guide-theme-player | polished light/dark design system, responsive step-by-step layout, mobile controls, and interactive widget styles |
| `guide/index.html` + `README.md` "Guide" section | guide-pages-concepts | interactive course hub with module progress cards, live gate explorer, and Bell preview |
| `guide/how-quantum-computers-work.html` | guide-pages-concepts | 10-step interactive concept walkthrough with gate explorer, 5 animated demos, and quizzes |
| `guide/examples-foundations.html` | guide-pages-examples | 6-step guided lab: bell ghz4 qrng superdense teleport deutsch-jozsa |
| `guide/examples-algorithms.html` | guide-pages-examples | 6-step guided lab: bernstein-vazirani grover2 grover3 qft4 phase-estimation full-adder |
| `guide/writing-programs.html` | guide-page-programming | 10-step `.q4` tutorial, live playground, gate/error reference, CLI, REPL, and quizzes |

Branding: the guide is titled **KetZero**; every page has `<link rel="icon" href="assets/logo.svg">` and a
`<a class="guide-brand" href="index.html" aria-label="KetZero home">` (`.guide-logo` = `|0⟩`, `.guide-brand-name` = `KetZero`) as the first child of `nav.guide-nav`.

Every page: `<link rel="stylesheet" href="assets/guide.css">`, `<meta name="viewport" content="width=device-width, initial-scale=1">`,
and a `<nav class="guide-nav">` linking all five pages (`index.html`, `how-quantum-computers-work.html`,
`examples-foundations.html`, `examples-algorithms.html`, `writing-programs.html`). Immediately after `</main>` (and before the scripts), every page includes `<footer class="guide-footer">` reading `"Built by Conductor Software Factory"` linked to `https://github.com/conductor-oss/conductor-software-factory`. Every page loads at the end of
`<body>`: `assets/traces.js`, `assets/player.js`, `assets/sandbox.js`, then `assets/guide-ui.js`.
A precomputed trace player is placed with `<div class="qsim-player" data-program="NAME"></div>`.

## Programs in the traces
- Examples (kind `"example"`): the 12 names of S5, source = `examples/<name>.q4` verbatim.
- Demos (kind `"demo"`), files `guide/demos/<name>.q4`, exactly:
  - `superposition`: `H 0`
  - `interference`: `H 0` / `H 0` (back to |0000>)
  - `phase-kickback`: `H 0` / `Z 0` / `H 0` (ends in |0001>)
  - `entanglement`: `H 0` / `CX 0 1`
  - `measurement`: `H 0` / `CX 0 1` / `MEASURE 0 -> 0` / `MEASURE 1 -> 1`
  Each demo file starts with a `#` comment line saying what it shows.

## Trace format (`guide/assets/traces.js`)
One line `window.QSIM_TRACES = ` + `json.dumps(obj, sort_keys=True, separators=(",", ":"))` + `;\n`.
```
{"version": 1, "seed": 7,
 "programs": {NAME: {
   "name": NAME, "kind": "example"|"demo", "title": str, "problem": str,   # examples: from S5; demos: title = name, problem = the first comment line without "# "
   "source": str,                      # the whole .q4 text
   "counts": {key: int}, "shots": int, "measured": bool,   # lang.run(program, shots, seed): examples use ex.shots/ex.seed, demos shots 1000 seed 7
   "frames": [FRAME, ...]}}}
FRAME = {"line": int,                  # source line (1-based) of the instruction; 0 for the start frame
         "text": str,                  # that source line with comments cut and whitespace stripped; "start" for frame 0
         "op": str|null, "qubits": [int], "params": [float],   # from the Instruction; null/[]/[] for frame 0
         "skipped": bool,              # IF whose condition was false (gate not applied)
         "measured": [{"qubit": q, "cbit": c, "bit": b}],      # MEASURE outcomes of this step; [] otherwise (RESET: [])
         "cbits": [c0, c1, c2, c3],    # after the step, index = cbit number
         "amps": [[re, im] x16],       # after the step, index = basis k (qubit 0 = LSB), rounded to 6 decimals, -0.0 -> 0.0
         "probs": [16 floats]}         # |amp|^2 from core.probabilities, rounded to 6 decimals
```
Frames: frame 0 = |0000>, then one frame per Instruction of `lang.parse(source)`, executed with
`lang.step` on one `new_machine()` and one `random.Random(7)` (so measurements in the animation
are one reproducible shot). `cargo run --release --offline -q -p qsim4-guide -- ` (binary `qsim4-guide-traces`) rewrites the file;
`--check` rewrites nothing and exits 1 (with a message) when the file differs, 0 when identical.
No external crates; run from the repo root.

## Player (`guide/assets/player.js`)
Defines `globalThis.QSimGuide` and never throws when `document`/`window` are absent (Node `vm`):
- `ket(k)` -> `"|" + 4-bit big-endian q3q2q1q0 + ">"`, e.g. `ket(3) === "|0011>"`.
- `barModel(frame)` -> 16 objects `{index, label: ket(index), prob, phaseDeg}`; `phaseDeg` =
  atan2(im, re) in degrees normalised to [0, 360), rounded to 1 decimal, 0 when `prob < 1e-12`.
- `cregText(cbits)` -> `"c3c2c1c0 = " + cbits[3]+cbits[2]+cbits[1]+cbits[0]` (same as the REPL).
- `mount(el, program)` renders one player into `el`; `autoMount(root, traces)` mounts every
  `.qsim-player[data-program]` under `root`, writing "unknown program NAME" into the element for a
  name not in `traces.programs`. On `DOMContentLoaded` it calls `autoMount(document, window.QSIM_TRACES)`.
- A player shows: the program source with the current line highlighted (executable `.qp-line` rows are
  `.qp-clickable` to jump directly to that frame), 16 amplitude bars (height = probability, colour hue = phase,
  CSS transitions animate changes), a `.qp-inspector` readout displaying active basis states or a tapped/selected
  `.qp-col` bar's exact ket, complex amplitude, probability and phase (essential on touch screens), a `.qp-scrubber`
  timeline of `.qp-dot` step indicators, a qubit-wire strip marking the qubits the current op touches, the classical
  register (`cregText`), a caption with the frame's `text` (and "skipped: condition false" /
  "measured qubit q -> bit b"), buttons whose visible text is exactly `Back`, `Play` (toggles to `Pause`), `Step`,
  `Reset`, a frame counter `step i / n`, keyboard shortcuts (`ArrowLeft`, `ArrowRight`, `Space`, `Home`), and, after
  the last frame, the `counts` histogram over `shots`.
  Play advances one frame every 900 ms; `prefers-reduced-motion: reduce` disables transitions.

## Client-side `.q4` sandbox & gate explorer (`guide/assets/sandbox.js`)
Classic script defining `globalThis.QSimSandbox` (safe without DOM; works offline on `file://`):
- `simulate(source, opts)` parses and simulates 4-qubit `.q4` code across all 25 gates, `MEASURE`, `MEASURE ALL`,
  `RESET`, `BARRIER`, `IF c == v`, and `pi` arithmetic expressions, returning `{ok: true, program}` in the exact
  `QSIM_TRACES` program schema (mountable by `QSimGuide.mount`) or `{ok: false, error: {code, message, hint, line, col, formatted}}`.
- `mountPlayground(el, initialSource, opts)` renders an editable `.q4` live runner (`.qsb-editor`, `Run` / `Reset code`
  buttons, `.qsb-error` diagnostic banner, and live `QSimGuide` player).
- `mountExplorer(el, opts)` renders a touch-friendly 4-qubit interactive gate pad (`q0..q3` selector + gate buttons +
  `Undo` / `Clear` + live `QSimGuide` display).

## Step-by-step guide UI, quizzes & theme (`guide/assets/guide-ui.js`, `guide/assets/guide.css`)
Classic script defining `globalThis.QSimGuideUI` (safe without DOM; progressive enhancement):
- **Step-by-step pagination (`initStepper`)**: transforms `<main data-guide-chapter="...">` sections (`<section id="..." data-step-title="...">`)
  from one long page into focused one-step-at-a-time cards (`.step-active` / `.step-hidden`), accompanied by a top
  `.guide-progress-bar` (`Step K of N` + `"All steps"` / `"Step-by-step"` mode toggle), a sticky desktop `.guide-step-rail`
  and mobile slide-over step drawer (`.guide-mobile-drawer-btn`), and a `.guide-step-nav` footer (`← Previous`, `Next →`,
  and cross-chapter `.guide-next-chapter` link on the final step, sticky on mobile viewports with 44px+ touch targets).
  Deep-links cleanly via `#section-id` URL hashes and tracks step progress in `localStorage` for `index.html` module cards.
- **Interactive check-your-understanding quizzes (`initQuizzes`)**: upgrades `.guide-quiz[data-answer]` cards with
  clickable `.quiz-option` buttons, instant `.quiz-feedback` (`Correct!` / `Not quite`), and `.quiz-explanation` reveal.
- **Live code toolbars & theme (`initCodeEnhancements`, `initTheme`)**: adds sibling `.code-toolbar` (`Copy` + `Try live`)
  outside `<pre class="q4">` / `<pre class="q4-error">` blocks and `"Edit & experiment live"` sandbox drawers below
  `.qsim-player` widgets without mutating `<pre>` or `.qsim-player` internals; provides a persisted light/dark theme toggle
  (`data-theme="light"|"dark"`).

## Programming page contract (`guide/writing-programs.html`)
Sections with ids `build`, `tutorial`, `statements`, `gates`, `parameters`, `measurement`, `conditionals`,
`cli`, `repl`, `errors`. Every `<pre class="q4">` holds a program that `lang.parse` accepts
(text read after HTML unescaping: write `-&gt;`); every `<pre class="q4-error" data-error="E_CODE">`
holds a program whose `lang.parse` raises a QSimError with exactly that code. The `gates` section
has a table naming all 25 gates; the `errors` section names all 10 error codes.

## Fired-clay and patina UX follow-up

The five existing guide pages keep their structure and interactive components. Their shared
stylesheet now presents them as a warm, tactile learning workspace: fired-clay is the supporting
colour family and oxidised green patina is the primary interactive accent. The light theme exposes
`--clay: #b85c3f`, `--clay-deep: #8f3f2c`, `--clay-soft: #f3d8ca`,
`--patina: #277568`, `--patina-deep: #18564d`, and `--patina-soft: #d7ebe5`; it maps
the existing `--accent` interface to patina and uses warm mineral backgrounds, surfaces, borders,
ink, and shadows. The dark theme provides named clay and patina counterparts with sufficient
contrast while preserving the same semantic roles. Cards, progress, code, players, playgrounds,
quizzes, navigation, and focus states consume those shared tokens rather than introducing isolated
colours.

Typography remains dependency-free and works from `file://`: headings and the `ketzero` brand use
a readable editorial system-serif stack headed by `Iowan Old Style`/`Palatino`; body and controls
use a humanist system-sans stack headed by `Avenir Next`; quantum source, amplitudes, and register
values retain the existing system-monospace stack. No remote font request or build step is added.

The player button whose visible text is `Play` starts exactly one 900 ms interval, immediately
changes to `Pause`, advances one frame per tick, returns to `Play` when paused or when the last
frame is reached, and restarts from frame zero when pressed at the end. Remounting or invalidating
the same player stops its prior interval. Its accessible pressed state follows playback.

The playground button whose visible text is `Run` simulates the textarea's current value (not the
initial value) using the existing sandbox options. A successful run clears the diagnostic and
mounts the new program through `QSimGuide.mount`; an invalid run stops any old playback, removes
the stale rendered result, and shows the simulator's formatted diagnostic without changing the
editor. Ctrl+Enter and Command+Enter invoke exactly the same run action. The diagnostic is an
assertive live region and both controls remain ordinary `button[type=button]` elements.

## KetZero brand capitalization, Geist typography, slight rounding & footer

Building on the fired-clay and oxidised-patina palette above without rebuilding any interactive JS
controllers or simulator logic:

1. **Product capitalization (`KetZero`)**: Everywhere in visible prose, document `<title>` tags,
   headings, `.guide-brand-name`, `aria-label`s, `guide/assets/logo.svg` (`<title>KetZero</title>`),
   and `README.md`, the product name is capitalized as **`KetZero`**. The compiled CLI executable
   `ketzero` (and alias `qsim4`) and shell command invocations (`ketzero run`, `ketzero repl`,
   `ketzero examples ...`, `target/release/ketzero`) remain lowercase.
2. **Typography (`Geist` sans stack)**: Both `--sans` and `--display` use the exact stack
   `Geist, ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif` across `body`, headings
   (`h1`–`h4`), `.guide-brand-name`, navigation, and form/button controls. `--mono` continues to
   render quantum source, kets (`|0⟩`), amplitudes, and terminal blocks. No external font imports or
   network requests are introduced (`file://` works offline).
3. **Slight edge rounding (no pill buttons or heavy rounding)**: Corner radii use subtle technical
   rounding (`--radius: 4px`, `--radius-lg: 6px`), and every button, nav item, badge/chip, progress
   track, card, input, and control across `guide/assets/guide.css` and `guide/*.html` uses slight
   rounding (`<= 6px` — no `999px` or `50%` pills). `guide/assets/logo.svg` likewise uses slight
   corner rounding (`rx="6"`) and warm mineral/patina colors matching the theme.
4. **Clean, cohesive UX**: Inline pill styles in `guide/index.html` move to clean `.card-topics` /
   `.topic-tag` theme classes; navigation labels across all five pages use consistent titles
   (`Home`, `How quantum computers work`, `Examples: foundations`, `Examples: algorithms`,
   `Writing programs`); `pre.console` shares the styled terminal treatment of `pre.output` /
   `pre.shell`; and Geist heading tracking, border contrast, and spacing remain crisp in both light
   and dark themes.
5. **Attribution footer**: Every guide page includes `<footer class="guide-footer">` inside `<body>`
   immediately after `</main>` (before `assets/traces.js`) displaying
   `"Built by Conductor Software Factory"` with `"Conductor Software Factory"` (or the full phrase)
   linked to `https://github.com/conductor-oss/conductor-software-factory` (and mirrored at the
   bottom of `README.md`).

