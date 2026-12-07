# Architecture: qsim4 — a 4-qubit quantum computer simulator

> **Implementation: Rust** (see `design/rust.md`). The behaviour below is binding; Python names (`qsim4.*`, argparse, `random.Random`) map to the Rust crates and names listed there. The Python package was deleted after parity was verified.

## What it is
A pure-Python (stdlib only, no numpy) state-vector simulator for exactly 4 qubits and
4 classical bits, driven by a small line-oriented assembly language (`.q4` files), with a
CLI, an interactive REPL, and 12 example programs. A TLA+ model (written by the harness's
spec architect under `spec/`) describes the same machine against the seams below.

Request flow:
```
qsim4 run prog.q4 --shots 1000 --seed 7
  cli  ──read text──▶ lang.parse(text, source) ─▶ Program
  cli  ──Program────▶ lang.run(program, shots, seed) ─▶ RunResult
                         └─ per instruction: core.apply_gate / core.measure / core.reset
  cli  ◀─RunResult── format + print; on QSimError print message+hint, exit 2
```
REPL: each line is parsed with `lang.parse_line` and executed with `lang.step` on a live
`Machine`; a bad line prints the error and leaves the machine state untouched (the
"failure and recovery" journey).

## Shared decisions
- Language: Python >= 3.11, stdlib only (cmath, random, dataclasses, argparse). No deps.
- Package: `qsim4/` at the repo root; `pyproject.toml` (owned by `cli`) declares the console
  script `qsim4 = "qsim4.cli.main:main"`. Always runnable as `python3 -m qsim4 ...`.
- Layout: `qsim4/errors.py` (owned by `core`, shared), `qsim4/core/`, `qsim4/lang/`,
  `qsim4/cli/`, `qsim4/__main__.py` (cli), `examples/` (examples), tests in
  `tests/<part>/test_*.py` run with `python3 -m unittest discover -s tests -t .`
  (stdlib unittest; no pytest dependency).
- Qubit numbering: qubits 0..3. Basis index `k = sum(b_q << q)`: qubit 0 is the least
  significant bit. Bitstrings are printed big-endian `q3q2q1q0` (classical: `c3c2c1c0`).
- Numerics: amplitudes are Python `complex`; tolerance `EPS = 1e-9` (in `qsim4/core`).
  Norm must stay within `1 ± 1e-9` after every operation.
- Randomness: only through a `random.Random(seed)` instance passed in; same seed + same
  program ⇒ identical output. Default seed when none given: `None` (OS entropy).
- Exit codes: 0 success, 2 user input error (any `QSimError`), 1 unexpected internal error.

## SEAMS (fixed)

### S1. Errors — `qsim4/errors.py` (owner: core; used by all)
```python
class QSimError(Exception):
    code: str        # stable machine code, e.g. "E_PARSE", "E_QUBIT_RANGE"
    message: str     # what is wrong
    hint: str        # what to change, always non-empty
    line: int | None # 1-based source line, None when not from source
    col: int | None  # 1-based column, None when unknown
    def __init__(self, code, message, hint, line=None, col=None): ...
    def __str__(self) -> str  # "line L, col C: E_CODE: message\n  hint: hint" (prefix omitted when line is None)
```
Codes (complete list): `E_PARSE` (bad syntax), `E_UNKNOWN_GATE`, `E_ARITY` (wrong number of
qubits/params), `E_QUBIT_RANGE` (index not in 0..3), `E_DUP_QUBIT` (same qubit twice in one
gate), `E_PARAM` (param not a finite number/expression), `E_CBIT_RANGE` (classical bit not
in 0..3), `E_SHOTS` (shots not in 1..100000), `E_FILE` (cannot read file), `E_EXAMPLE`
(unknown example name).

### S2. Core engine — `qsim4/core/__init__.py` (owner: core)
```python
NUM_QUBITS = 4; DIM = 16; EPS = 1e-9
GATES: dict[str, GateSpec]          # name (upper case) -> spec
@dataclass(frozen=True)
class GateSpec: name: str; n_qubits: int; n_params: int
State = tuple[complex, ...]         # length 16, immutable
def zero_state() -> State                                   # |0000>
def apply_gate(state: State, name: str, qubits: tuple[int, ...],
               params: tuple[float, ...] = ()) -> State     # raises QSimError E_UNKNOWN_GATE/E_ARITY/E_QUBIT_RANGE/E_DUP_QUBIT/E_PARAM
def measure(state: State, qubit: int, rng: random.Random) -> tuple[int, State]  # collapse + renormalise
def reset(state: State, qubit: int, rng: random.Random) -> State                # measure, then X if 1
def probabilities(state: State) -> tuple[float, ...]        # length 16, sums to 1
def sample(state: State, shots: int, rng: random.Random) -> dict[str, int]      # "q3q2q1q0" -> count, no collapse
```
Gate set (names, qubit count, param count): `I X Y Z H S SDG T TDG SX` (1,0);
`RX RY RZ P` (1,1, radians); `U` (1,3: theta, phi, lambda); `CX CY CZ CH SWAP` (2,0);
`CP CRZ` (2,1); `CCX CSWAP CCZ` (3,0). For controlled gates the leading qubits are
controls and the last is the target (SWAP/CSWAP: last two are swapped). Matrices follow
the OpenQASM 2 / Qiskit conventions.

### S3. Language — `qsim4/lang/__init__.py` (owner: lang)
Source grammar (case-insensitive keywords, one statement per line, `#` comment to EOL,
blank lines ignored):
```
GATE q[,q...] [param[,param...]]   e.g.  H 0 | CX 0 1 | RZ 2 pi/4 | CCX 0 1 3 | U 0 pi/2 0 pi
MEASURE q -> c                      e.g.  MEASURE 0 -> 0
MEASURE ALL                         (qubit i -> cbit i)
RESET q
BARRIER                             (no-op)
IF c == v GATE ...                  v in {0,1}; any gate statement (not MEASURE/IF)
```
Qubits are whitespace- or comma-separated integers; params are numbers or expressions over
`pi`, numbers, `+ - * /`, parentheses (no `eval`).
```python
@dataclass(frozen=True)
class Instruction:
    op: str                       # gate name, "MEASURE", "RESET", "BARRIER"
    qubits: tuple[int, ...]
    params: tuple[float, ...] = ()
    cbit: int | None = None       # MEASURE target
    cond: tuple[int, int] | None = None  # (cbit, value) for IF
    line: int = 0
@dataclass(frozen=True)
class Program: instructions: tuple[Instruction, ...]; source: str   # source = file name or "<repl>"
def parse(text: str, source: str = "<string>") -> Program          # raises QSimError with line/col
def parse_line(text: str, line: int = 1) -> Instruction | None     # None for blank/comment
@dataclass
class Machine: state: State; cbits: list[int]   # cbits length 4, starts [0,0,0,0]
def new_machine() -> Machine
def step(m: Machine, ins: Instruction, rng: random.Random) -> None   # atomic: on QSimError m is unchanged
@dataclass(frozen=True)
class RunResult:
    shots: int
    counts: dict[str, int]        # key "c3c2c1c0" if the program measures, else "q3q2q1q0" sampled from final state; sorted keys
    final_state: State | None     # state after the last shot's run (always set)
    probabilities: tuple[float, ...]  # of final_state
    measured: bool
def run(program: Program, shots: int = 1024, seed: int | None = None) -> RunResult  # E_SHOTS
```
Semantics of `run`: if the program contains no MEASURE/RESET/IF, execute once and
`sample` the final state `shots` times; otherwise re-execute the whole program per shot
with one shared `random.Random(seed)` and count the classical register.

### S4. CLI — `qsim4/cli/main.py` (owner: cli)
```
qsim4 run FILE [--shots N] [--seed S] [--state] [--json]
qsim4 repl [--seed S]
qsim4 examples list
qsim4 examples run NAME [--shots N] [--seed S] [--state] [--json]
qsim4 examples check                 # runs all 12, compares to expected, exit 0/1
def main(argv: list[str] | None = None) -> int
```
`--json` prints `{"shots":N,"counts":{...},"measured":bool,"probabilities":[16 floats]}`.
Errors go to stderr as `str(QSimError)`; exit 2. REPL commands: any statement, plus
`:state`, `:probs`, `:reset`, `:load FILE`, `:help`, `:quit`.

### S5. Examples — `examples/` (owner: examples), read by cli via:
```python
# qsim4/examples_registry.py  (owner: examples)
@dataclass(frozen=True)
class Example:
    name: str          # slug, e.g. "bell"
    title: str
    problem: str       # one paragraph: what is solved
    path: str          # absolute path to examples/<name>.q4
    shots: int         # default shots for check
    seed: int          # fixed seed for check
    expect: dict[str, float]   # outcome bitstring (RunResult.counts key) -> expected probability
    tolerance: float   # max |observed_freq - expected| per key; keys absent from expect must be 0 when tolerance == 0
def list_examples() -> list[Example]        # exactly 12, stable order
def get_example(name: str) -> Example       # E_EXAMPLE
def check_example(ex: Example) -> tuple[bool, str]   # uses lang.parse + lang.run; message explains mismatch
```
Example `.q4` files must be packaged so `python3 -m qsim4 examples ...` works from the
repo root (registry resolves paths relative to its own file: `<repo>/examples/`).

## Review decisions (binding)
1. Param expressions (S3) accept unary `+`/`-` (`-pi/2`, `RX 1 -(pi+1)*2`), as design/lang.md's grammar already does.
2. S5 comparison: `check_example` compares over the UNION of expected and observed keys, absent keys expected 0.0, pass iff every `|freq - expect| <= tolerance + 1e-12`. `examples check` uses `check_example`, no other rule.
3. Error order fixed by the TLA+ spec (spec wins over part docs): `MEASURE q -> c` checks the cbit range (E_CBIT_RANGE) before the qubit range; an `IF` guards a gate that is fully validated even when the condition is false (`step` validates before testing `cond`), so a bad gated gate is always an error and changes nothing.
4. The gate table has 25 names (S2 list); checks must expect 25.
