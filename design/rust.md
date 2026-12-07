# Design: qsim4 in Rust (the machine reimplemented)

The simulator (seams S1-S5 of `design/architecture.md`) is reimplemented in Rust with **no external
crates** (std only; builds offline). Behaviour is unchanged: the Python package `qsim4/` was the
reference implementation and every observable output (stdout, stderr, exit code) of the Rust binary
must match it. Parity was captured from Python into `specs/parity/golden.json` before the Python
artifacts were deleted. `design/core.md`, `lang.md`, `cli.md`, `examples.md` still describe the
behaviour; their Python names map to the Rust names below.

## Layout (Cargo workspace at the repo root)
| path | crate (lib name) | contents |
|---|---|---|
| `Cargo.toml`, `Cargo.lock`, `.gitignore` (`/target/`) | workspace | members = the five crates below; `[profile.release]` defaults |
| `crates/qsim4-core/` | `qsim4_core` | `errors.rs` (S1), `complex.rs`, `gates.rs`, `state.rs` (S2), `rng.rs` (CPython-compatible Mersenne Twister), `pyfmt.rs` (Python-compatible text formatting) |
| `crates/qsim4-lang/` | `qsim4_lang` | `model.rs`, `lexer.rs`, `expr.rs`, `parser.rs`, `interp.rs` (S3) |
| `crates/qsim4-examples/` | `qsim4_examples` | `lib.rs`: the 12-example registry and `check_example` (S5) |
| `crates/qsim4-cli/` | bin `qsim4` | `main.rs` (dispatch, error boundary), `args.rs` (argparse-compatible parsing), `format.rs`, `files.rs` (`load_program`), `commands.rs` (run / examples), `repl.rs`, `machine.rs` + `json.rs` (JSON-lines machine protocol) |
| `crates/qsim4-guide/` | bin `qsim4-guide-traces` | writes `guide/assets/traces.js` (replaces `guide/tools/build_traces.py`) |

Build: `cargo build --release --offline` (binaries in `$CARGO_TARGET_DIR/release/`, default `target/release/`).

## Public Rust API (the seams between crates)
```rust
// qsim4_core
pub const NUM_QUBITS: usize = 4; pub const DIM: usize = 16; pub const EPS: f64 = 1e-9;
#[derive(Debug, Clone, PartialEq)]
pub struct QSimError { pub code: String, pub message: String, pub hint: String,
                       pub line: Option<usize>, pub col: Option<usize> }
impl QSimError { pub fn new(code: &str, message: impl Into<String>, hint: impl Into<String>) -> Self;
                 pub fn at(self, line: usize, col: usize) -> Self; }
impl std::fmt::Display for QSimError   // exactly qsim4/errors.py __str__:
   // "line L, col C: CODE: message\n  hint: hint" | "line L: CODE: ..." (col None) | "CODE: ..." (line None)
#[derive(Clone, Copy, Debug, PartialEq, Default)] pub struct C64 { pub re: f64, pub im: f64 }
pub type State = [C64; DIM];
#[derive(Debug, Clone, Copy, PartialEq)] pub struct GateSpec { pub name: &'static str, pub n_qubits: usize, pub n_params: usize }
pub static GATES: [GateSpec; 25];   // order: I X Y Z H S SDG T TDG SX RX RY RZ P U CX CY CZ CH SWAP CP CRZ CCX CSWAP CCZ
pub fn gate_spec(name: &str) -> Option<&'static GateSpec>;          // case-insensitive
pub fn zero_state() -> State;
pub fn apply_gate(state: &State, name: &str, qubits: &[i64], params: &[f64]) -> Result<State, QSimError>;
   // order: E_UNKNOWN_GATE -> E_ARITY (qubit count and param count) -> E_QUBIT_RANGE -> E_DUP_QUBIT -> E_PARAM (non-finite)
pub fn measure(state: &State, qubit: i64, rng: &mut PyRandom) -> Result<(u8, State), QSimError>; // one rng.random()
pub fn reset(state: &State, qubit: i64, rng: &mut PyRandom) -> Result<State, QSimError>;
pub fn probabilities(state: &State) -> [f64; DIM];
pub fn sample(state: &State, shots: usize, rng: &mut PyRandom) -> std::collections::BTreeMap<String, usize>; // never a 0-prob outcome
pub struct PyRandom { .. }          // == CPython random.Random
impl PyRandom { pub fn from_u64(seed: u64) -> Self; pub fn from_words(key: &[u32]) -> Self;  // init_by_array
                pub fn from_seed_text(text: &str) -> Option<Self>;  // Python int() syntax, abs value, any length; None = not an int
                pub fn from_entropy() -> Self; pub fn random(&mut self) -> f64; }
pub fn decimal_to_words(digits: &str) -> Vec<u32>;   // little-endian u32 words of a non-negative decimal
// pyfmt
pub fn py_float_repr(x: f64) -> String;   // repr(float): shortest round-trip, "1.0", "1e-05", "1e+16", "inf", "nan"
pub fn py_round(x: f64, ndigits: i32) -> f64;   // round(x, n), correctly rounded
pub fn py_str_repr(s: &str) -> String;    // repr(str)
pub fn py_ascii(s: &str) -> String;       // ascii(str)
pub fn json_str(s: &str) -> String;       // json.dumps(str), ensure_ascii
pub fn py_int_text_repr(text: &str) -> String; // safe_repr of an int given as text: "<N-bit integer>" past 1000 bits

// qsim4_lang
pub enum TokKind { Int, Num, Word, Arrow, EqEq, Comma, LParen, RParen, Op }
pub struct Token { pub kind: TokKind, pub text: String, pub col: usize, pub space_before: bool } // col = 1-based CHARACTER index
pub fn tokenize(code: &str, line: usize) -> Result<Vec<Token>, QSimError>;
pub fn evaluate(tokens: &[Token], line: usize, end_col: usize) -> Result<f64, QSimError>;
#[derive(Debug, Clone, PartialEq)]
pub struct Instruction { pub op: String, pub qubits: Vec<i64>, pub params: Vec<f64>,
                         pub cbit: Option<i64>, pub cond: Option<(i64, i64)>, pub line: usize }
pub struct Program { pub instructions: Vec<Instruction>, pub source: String }
#[derive(Debug, Clone, PartialEq)] pub struct Machine { pub state: State, pub cbits: [u8; 4] }
pub fn new_machine() -> Machine;
pub struct RunResult { pub shots: usize, pub counts: BTreeMap<String, usize>, pub final_state: State,
                       pub probabilities: [f64; DIM], pub measured: bool }
pub fn parse_line(text: &str, line: usize) -> Result<Option<Instruction>, QSimError>;
pub fn parse(text: &str, source: &str) -> Result<Program, QSimError>;   // lines split exactly like str.splitlines()
pub fn step(m: &mut Machine, ins: &Instruction, rng: &mut PyRandom) -> Result<(), QSimError>; // atomic; no rng use on error
pub fn run(program: &Program, shots: i64, rng: PyRandom) -> Result<RunResult, QSimError>;      // E_SHOTS first

// qsim4_examples
pub struct Example { pub name: &'static str, pub title: &'static str, pub problem: &'static str,
                     pub path: std::path::PathBuf, pub shots: usize, pub seed: u64,
                     pub expect: Vec<(&'static str, f64)>, pub tolerance: f64 }
pub fn examples_dir() -> PathBuf;   // $QSIM4_EXAMPLES_DIR, else <CARGO_MANIFEST_DIR>/../../examples if it exists, else <exe dir>/examples
pub fn list_examples() -> Vec<Example>;              // 12, the Python order and metadata verbatim
pub fn get_example(name: &str) -> Result<Example, QSimError>;   // E_EXAMPLE
pub fn check_example(ex: &Example) -> (bool, String);           // never panics; union-of-keys rule

// qsim4 binary internals (one crate, module seams)
files::load_program(path: &str) -> Result<Program, QSimError>             // E_FILE on any read/UTF-8 error
format::{render_counts(&RunResult) -> String, render_state(&State, Option<&[u8; 4]>) -> String,
         render_probs(&[f64; 16]) -> String, render_json(&RunResult, with_state: bool) -> String}
repl::run_repl(rng: PyRandom, stdin: &mut dyn BufRead, stdout: &mut dyn Write, stderr: &mut dyn Write, tty: bool) -> i32
machine::run_machine(stdin: &mut dyn BufRead, stdout: &mut dyn Write) -> i32
```

## Numerics and randomness (parity rules)
- `PyRandom` is MT19937 seeded exactly as CPython `random.Random(n)` for an int `n` (`init_by_array`
  of the 32-bit words of `abs(n)`, `[0]` for 0); `random()` = `(a>>5)*67108864+(b>>6)` over `2**53`.
  `--seed S` therefore gives the same counts as the Python build did.
- Mirror the Python arithmetic order: matrices as in `qsim4/core/gates.py` (real entries multiply
  complex amplitudes component-wise, as Python 3.14 mixed-mode arithmetic does), `abs(a)**2` as
  `hypot(re, im)` squared, float sums with CPython 3.12+ `sum()` (Neumaier compensated summation),
  `U` phase as `exp(i*lam)*exp(i*phi)` (never `phi+lam`), `sample` clamps to the last non-zero outcome.
- Text formatting mirrors Python: `%.6f`/`%5.1f` (correct rounding), `repr(float)` in JSON,
  `round(p, 12)` for `--json` probabilities, `round(x, 6)` and `-0.0 -> 0.0` in traces.

## Machine protocol (`qsim4 machine`)
JSON lines on stdin, one reply line per request on stdout (flushed); a bad line answers
`{"ok":false,"error":"..."}` and the session continues; EOF exits 0. One live `Machine` (starts `new_machine()`).
Floats are written with `py_float_repr`; `params` entries may be numbers or the strings `"nan"`, `"inf"`, `"-inf"`.
Integer fields take any JSON integer (out-of-`i64` values saturate to `i64::MIN`/`i64::MAX`); a non-integer
(bool, float, string, wrong shape) in an integer field is `{"ok":false,...}` and changes nothing.
| request | effect | reply |
|---|---|---|
| `{"op":"reset"}` | machine = `new_machine()` | `{"ok":true}` |
| `{"op":"set","state":[[re,im]x16],"cbits":[c0,c1,c2,c3]}` | load that machine verbatim | `{"ok":true}` |
| `{"op":"step","text":T,"seed":S}` | `parse_line(T,1)` then `step` with `PyRandom::from_u64(S)` (S default 0); blank/comment = no-op | `{"ok":true,"result":"ok"}` or `{"ok":true,"result":"E_CODE","error":"<Display>"}` |
| `{"op":"exec","ins":{"op":..,"qubits":[..],"params":[..],"cbit":int|null,"cond":[c,v]|null,"line":int},"seed":S}` | `step` on that hand-built Instruction (no parsing) | as `step` |
| `{"op":"state"}` | read | `{"ok":true,"state":[[re,im]x16],"cbits":[4 ints],"probs":[16]}` |
| `{"op":"apply","state":[..16],"gate":G,"qubits":[..],"params":[..]}` | `core::apply_gate`, machine untouched | `{"ok":true,"result":"ok","state":[..]}` or error result as `step` |
| `{"op":"run","text":PROGRAM,"shots":N,"seed":S}` | `parse` + `run` (machine untouched) | `{"ok":true,"result":"ok","run":<render_json object>}` or error result |
| `{"op":"sample","state":[..16],"shots":N,"seed":S}` | `core::sample` | `{"ok":true,"counts":{...}}` |

## Guide traces
`qsim4-guide-traces [--check] [--out PATH]` (run from the repo root; default PATH
`guide/assets/traces.js`) produces exactly the format of `design/guide.md` "Trace format", byte for
byte what the Python generator wrote (`json.dumps(sort_keys=True, separators=(",", ":"))`, Python float
repr). `--check` writes nothing: exit 0 if identical, exit 1 and a message naming the first differing
program otherwise.

## Packaging
`start.sh` builds (`cargo build --release --offline`, or uses `$QSIM4_BIN`), runs `qsim4 examples check`,
prints `DONE cli README.md`. `Dockerfile`: multi-stage (`rust` builder, `cargo build --release --locked`;
`debian:bookworm-slim` runtime, non-root uid 10001, `/app/qsim4` + `/app/examples`, ENTRYPOINT `/app/qsim4`,
CMD `examples list`). No Python remains outside `specs/` (harness checks are not part of the product).
