# Design: CLI, REPL and packaging (seam S4)

> **Product name: ketzero** (logo `|0⟩`). The binary `ketzero` is the primary command; `qsim4` is an alias built from the same source, behaving identically except the program name in usage/help/internal-error/E_FILE-hint text (see `specs/design.md` K1).

> **Implementation: Rust** (see `design/rust.md`). The behaviour below is binding; Python names (`qsim4.*`, argparse, `random.Random`) map to the Rust crates and names listed there. The Python package was deleted after parity was verified.

Builds only against S1-S3 and S5 of `design/architecture.md`. Nothing here touches amplitudes
or parsing; the CLI is glue, formatting and error presentation.

## Files (all owned by this subsystem)
```
pyproject.toml            setuptools backend, requires-python>=3.11, dependencies=[],
                          [project.scripts] qsim4="qsim4.cli.main:main", packages = find qsim4*
qsim4/__init__.py         __version__ = "0.1.0" only (no imports: keeps `import qsim4.core` cheap)
qsim4/__main__.py         `import sys; from qsim4.cli.main import main; sys.exit(main())`
qsim4/cli/__init__.py     empty
qsim4/cli/main.py         argparse, dispatch, error boundary, file reading
qsim4/cli/format.py       pure text/JSON renderers (no I/O, no argparse)
qsim4/cli/repl.py         REPL loop + meta-commands
tests/__init__.py, tests/cli/__init__.py, tests/cli/test_{format,main,repl}.py
README.md
```

## format.py (fixed signatures, so `main` and `repl` can be built in parallel)
```python
def render_counts(result: RunResult) -> str
def render_state(state: State, cbits: list[int] | None = None) -> str
def render_probs(probs: tuple[float, ...]) -> str
def render_json(result: RunResult, with_state: bool = False) -> str
```
- `render_counts`: first line `shots: N  outcomes: classical register c3c2c1c0` when
  `result.measured`, else `shots: N  outcomes: final-state sample q3q2q1q0`. Then one line per
  key in sorted order: `  {key}  {count:>W}  {pct:5.1f}%  {bar}` (W = width of N, bar = `#` x
  round(40*count/max_count), at least 1). ASCII only, no ANSI colour, no trailing newline.
- `render_state`: one line per basis state with p >= 1e-12: `|0011>  +0.707107+0.000000i  p=0.500000`
  (ket is big-endian `q3q2q1q0`; amplitude `{re:+.6f}{im:+.6f}i`). If `cbits` is given, append
  `classical: c3c2c1c0 = 0000`. Normalise `-0.000000` to `+0.000000`.
- `render_probs`: same ket labels, `|0011>  0.500000`, skipping p < 1e-12.
- `render_json`: single line, `json.dumps(..., separators=(",", ":"))`, keys in the order of S4
  (`shots, counts, measured, probabilities`), probabilities `round(p, 12)`. With `with_state` it
  adds a trailing `"state": [[re, im] x 16]` key (additive; the four S4 keys are never changed).

## main.py
- `main(argv=None) -> int` never raises: it builds the parser, runs the command inside
  `try/except QSimError` (prints `str(e)` to **stderr**, returns 2) and `except Exception`
  (prints `qsim4: internal error: <type>: <msg>` to stderr, returns 1). stdout stays empty on
  error: render only after `lang.run` has succeeded. argparse usage errors already exit 2.
- `--shots` is declared `type=str` and converted by the CLI so a bad value raises
  `QSimError("E_SHOTS", ..., hint="use an integer from 1 to 100000")`; range checking stays in
  `lang.run`. `--seed` is `type=int` (argparse error on junk). Defaults: shots 1024, seed None.
- File reading: `open(path, encoding="utf-8")`; `OSError` or `UnicodeDecodeError` becomes
  `QSimError("E_FILE", "cannot read '<path>': <reason>", "check the path, or run `qsim4 examples list` for built-in programs")`.
  Pass `source=path` to `lang.parse` so messages can name the file. One shared helper
  `load_program(path) -> Program` serves `run`, `examples run` and `:load`.
- Output by command:
  - `run` / `examples run`: `render_counts`, then if `--state` a blank line plus
    `render_state(result.final_state)` and `render_probs` is NOT printed in text mode (the state
    block already carries p). `--json` prints `render_json` only (no problem text, no banners).
  - `examples run NAME`: default shots = `ex.shots`, seed = `--seed` or None (not `ex.seed`);
    in text mode prints `ex.title`, then `ex.problem`, a blank line, then the counts.
  - `examples list`: one line per example `{name:<14}{shots:>6}  {title}`.
  - `examples check`: per example `PASS name` or `FAIL name: <message from check_example>`,
    then `N/12 passed`; returns 0 only if all pass, else 1 (this is a check result, not an
    internal error). A `QSimError` raised while checking one example is reported as that
    example's FAIL and does not stop the loop.
- Import `qsim4.examples_registry`, `qsim4.lang` lazily inside the command handlers so
  `qsim4 --help` and `qsim4 repl` work even while a sibling module has an import error.

## repl.py
`run_repl(seed: int | None, stdin, stdout, stderr) -> int` (streams injected for tests; `main`
passes `sys.stdin/stdout/stderr`). Prompt `q4> ` is written only when `stdin.isatty()`, so piped
scripts produce clean output. EOF or `:quit` returns 0. Owns one `Machine` (`new_machine()`)
and one `random.Random(seed)` for the whole session.
- Plain line: `parse_line(text, line=n)` (n = 1-based count of lines read), then
  `step(machine, ins, rng)`. Any `QSimError` prints `str(e)` to stderr and the loop continues;
  `step` is atomic and a parse failure never reaches `step`, so the machine is unchanged. This
  is the failure-and-recovery journey. After a successful `MEASURE`/`RESET` print
  `c3c2c1c0 = 0101` to stdout; other statements print nothing.
- Meta-commands start with `:` (case-insensitive): `:state` (`render_state(m.state, m.cbits)`),
  `:probs`, `:reset` (new Machine, keep rng and print `machine reset to |0000>`), `:load FILE`,
  `:help` (list of commands), `:quit`. Unknown meta: `QSimError("E_PARSE", "unknown command ':x'", "type :help for the list of commands")`
  with line=None.
- `:load FILE` is all-or-nothing: `load_program` (parse errors leave the machine alone), then
  snapshot `(m.state, list(m.cbits))`, `step` every instruction, and on any `QSimError` restore
  the snapshot before reporting. On success print `loaded N instructions`.

## README.md
Sections: what it is, install-free quick start (`python3 -m qsim4 examples run bell --seed 1`),
language cheat-sheet (link to nothing generated; 10 lines max), the 12 examples table (read
from `qsim4 examples list`, do not invent), the failure and recovery walkthrough, tests
command, TLA+ model pointer (`spec/`). Walkthrough = two parts, with transcripts pasted from
real runs: (1) `qsim4 run bad.q4` with a typo gate prints `line 2, col 1: E_UNKNOWN_GATE ...`
plus `hint:` and exits 2, then the fixed file runs; (2) REPL: `H 0`, `CX 0 1`, a bad
line (`CX 0 7`), `:state` still shows the Bell state, continue with `MEASURE ALL`.

## Decisions the seams leave open
- Exit 1 is used for a failed `examples check` and for internal errors only.
- Text output never includes the seed; `--json` stays machine-parseable (nothing else on stdout).
- No colour, no dependency on terminal width, no network, no files written.
- Ctrl-C in `run` exits 130 quietly; in the REPL it clears the current line and continues.
