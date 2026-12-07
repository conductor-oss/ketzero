------------------------------- MODULE QSim4 -------------------------------
(***************************************************************************)
(* Semantic core of qsim4: one live Machine (S3) = 4-qubit state + 4 cbits, *)
(* driven by REPL statements.  Amplitudes are kept EXACT: the model's gate *)
(* set {I X Z H CX CZ SWAP CCX} keeps every amplitude of the form          *)
(*        (pos[i] - neg[i]) / sqrt(2)^k        (pos, neg, k naturals)      *)
(* stored in canonical form (see Canon).  Global sign is unobservable and  *)
(* canonicalised (first nonzero amplitude positive).  Basis index           *)
(* i = sum(b_q * 2^q): qubit 0 is the least significant bit; sequence       *)
(* position i+1 holds basis index i.  cbits[c+1] holds classical bit c.     *)
(* Measurement/reset outcomes are explicit action parameters o.            *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Qubits,    \* qubits the model drives (subset of 0..3)
          CBits,     \* classical bits the model measures into (subset of 0..3)
          Gate1,     \* 1-qubit gate names driven unconditionally
          Gate2,     \* 2-qubit gate names driven unconditionally
          IfGates,   \* 1-qubit gate names driven under IF
          BadQubits, \* out-of-range qubit indices (e.g. 4)
          BadCbits,  \* out-of-range classical bit indices (e.g. 4)
          BadGates   \* unknown gate names

VARIABLES qstate,     \* [pos |-> Seq16 Nat, neg |-> Seq16 Nat, k |-> Nat]
          cbits,      \* <<c0, c1, c2, c3>>
          result,     \* observable result of the last action
          atomicOk,   \* ghost: the last failing action left the machine unchanged
          collapseOk  \* ghost: the last measure/reset left its qubit definite

vars == <<qstate, cbits, result, atomicOk, collapseOk>>

Basis     == 0..15
AllQubits == 0..3
AllCbits  == 0..3
MaxK      == 6
KnownGates == {"I", "X", "Z", "H", "CX", "CZ", "SWAP", "CCX"}
Arity(g) == IF g \in {"I", "X", "Z", "H"} THEN 1
            ELSE IF g \in {"CX", "CZ", "SWAP"} THEN 2 ELSE 3
Errors  == {"E_UNKNOWN_GATE", "E_ARITY", "E_QUBIT_RANGE", "E_DUP_QUBIT", "E_CBIT_RANGE"}
Results == {"none", "ok"} \cup Errors

Bit(i, q)  == (i \div (2^q)) % 2
Flip(i, q) == IF Bit(i, q) = 1 THEN i - 2^q ELSE i + 2^q

(* signed integers as canonical pairs <<p, n>> meaning p - n *)
SNorm(a)   == IF a[1] >= a[2] THEN <<a[1] - a[2], 0>> ELSE <<0, a[2] - a[1]>>
SAdd(a, b) == SNorm(<<a[1] + b[1], a[2] + b[2]>>)
SNeg(a)    == <<a[2], a[1]>>

Amp(st, i) == <<st.pos[i + 1], st.neg[i + 1]>>
Mk(A, k) == [pos |-> [j \in 1..16 |-> A[j - 1][1]],
             neg |-> [j \in 1..16 |-> A[j - 1][2]],
             k   |-> k]

SumSq(st) == LET f[n \in 0..16] ==
                   IF n = 0 THEN 0
                   ELSE f[n - 1] + st.pos[n] * st.pos[n] + st.neg[n] * st.neg[n]
             IN f[16]
NonZero(st, j) == st.pos[j] + st.neg[j] > 0
AllEven(st) == \A j \in 1..16 : st.pos[j] % 2 = 0 /\ st.neg[j] % 2 = 0

RECURSIVE Halve(_)
Halve(st) == IF st.k >= 2 /\ AllEven(st)
             THEN Halve([pos |-> [j \in 1..16 |-> st.pos[j] \div 2],
                         neg |-> [j \in 1..16 |-> st.neg[j] \div 2],
                         k   |-> st.k - 2])
             ELSE st

FirstNZ(st) == CHOOSE j \in 1..16 : NonZero(st, j) /\ \A i \in 1..(j - 1) : ~NonZero(st, i)
SignFix(st) == IF (\E j \in 1..16 : NonZero(st, j)) /\ st.neg[FirstNZ(st)] > 0
               THEN [pos |-> st.neg, neg |-> st.pos, k |-> st.k]
               ELSE st
Canon(st) == SignFix(Halve(st))

(* permutation / sign gates: new amplitude at i = +/- old amplitude at Src *)
Src(g, qs, i) ==
  CASE g = "X"    -> Flip(i, qs[1])
    [] g = "CX"   -> IF Bit(i, qs[1]) = 1 THEN Flip(i, qs[2]) ELSE i
    [] g = "CCX"  -> IF Bit(i, qs[1]) = 1 /\ Bit(i, qs[2]) = 1 THEN Flip(i, qs[3]) ELSE i
    [] g = "SWAP" -> IF Bit(i, qs[1]) = Bit(i, qs[2]) THEN i
                     ELSE Flip(Flip(i, qs[1]), qs[2])
    [] OTHER      -> i
NegAt(g, qs, i) ==
  CASE g = "Z"  -> Bit(i, qs[1]) = 1
    [] g = "CZ" -> Bit(i, qs[1]) = 1 /\ Bit(i, qs[2]) = 1
    [] OTHER    -> FALSE

PVec(st, g, qs) == [i \in Basis |-> IF NegAt(g, qs, i) THEN SNeg(Amp(st, Src(g, qs, i)))
                                    ELSE Amp(st, Src(g, qs, i))]
HVec(st, q) == [i \in Basis |->
                 IF Bit(i, q) = 0 THEN SAdd(Amp(st, i), Amp(st, Flip(i, q)))
                 ELSE SAdd(Amp(st, Flip(i, q)), SNeg(Amp(st, i)))]

(* F selects a deliberate fault for the mutant Next relations; "none" = correct *)
ApplyF(st, g, qs, F) ==
  IF g = "H"
  THEN LET q   == IF F = "endian" THEN 3 - qs[1] ELSE qs[1]
           raw == Mk(HVec(st, q), IF F = "noscale" THEN st.k ELSE st.k + 1)
       IN IF F = "nohalve" THEN SignFix(raw) ELSE Canon(raw)
  ELSE Canon(Mk(PVec(st, g, qs), st.k))
Apply(st, g, qs) == ApplyF(st, g, qs, "none")

ValidQubits(qs) == \A j \in 1..Len(qs) : qs[j] \in AllQubits
Distinct(qs) == \A j1, j2 \in 1..Len(qs) : j1 # j2 => qs[j1] # qs[j2]
(* validation precedence is fixed here *)
GateError(g, qs) ==
  IF g \notin KnownGates THEN "E_UNKNOWN_GATE"
  ELSE IF Len(qs) # Arity(g) THEN "E_ARITY"
  ELSE IF ~ValidQubits(qs) THEN "E_QUBIT_RANGE"
  ELSE IF ~Distinct(qs) THEN "E_DUP_QUBIT"
  ELSE "ok"

(* measurement: project on qubit q = o, renormalise exactly *)
Proj(st, q, o) == [pos |-> [j \in 1..16 |-> IF Bit(j - 1, q) = o THEN st.pos[j] ELSE 0],
                   neg |-> [j \in 1..16 |-> IF Bit(j - 1, q) = o THEN st.neg[j] ELSE 0],
                   k   |-> st.k]
IsPow2(n) == \E j \in 0..MaxK : 2^j = n
Log2(n)   == CHOOSE j \in 0..MaxK : 2^j = n
CanCollapse(st, q, o) == LET s == SumSq(Proj(st, q, o)) IN s > 0 /\ IsPow2(s)
Collapse(st, q, o) == LET p == Proj(st, q, o) IN Canon([p EXCEPT !.k = Log2(SumSq(p))])
Definite(st, q, o) == \A j \in 1..16 : NonZero(st, j) => Bit(j - 1, q) = o

-----------------------------------------------------------------------------
Done(st, cb, res, aok, cok) ==
  /\ qstate' = st
  /\ cbits' = cb
  /\ result' = res
  /\ atomicOk' = aok
  /\ collapseOk' = cok
Fail(code, st, cb) == Done(st, cb, code, st = qstate /\ cb = cbits, TRUE)

Init ==
  /\ qstate = Mk([i \in Basis |-> IF i = 0 THEN <<1, 0>> ELSE <<0, 0>>], 0)
  /\ cbits = <<0, 0, 0, 0>>
  /\ result = "none"
  /\ atomicOk = TRUE
  /\ collapseOk = TRUE

(* "G q..." *)
GateF(g, qs, F) ==
  LET err == GateError(g, qs) IN
  IF err = "ok" THEN Done(ApplyF(qstate, g, qs, F), cbits, "ok", TRUE, TRUE)
  ELSE IF F = "dirtyfail" /\ err = "E_DUP_QUBIT"
       THEN Fail(err, Apply(qstate, "X", <<qs[Len(qs)]>>), cbits)
       ELSE Fail(err, qstate, cbits)
Gate(g, qs) == GateF(g, qs, "none")

(* "MEASURE q -> c" with outcome o *)
MeasureF(q, c, o, F) ==
  IF c \notin AllCbits THEN Fail("E_CBIT_RANGE", qstate, cbits)
  ELSE IF q \notin AllQubits THEN Fail("E_QUBIT_RANGE", qstate, cbits)
  ELSE (/\ CanCollapse(qstate, q, o)
        /\ LET st == IF F = "nocollapse" THEN qstate ELSE Collapse(qstate, q, o)
               ci == IF F = "wrongcbit" THEN c + 2 ELSE c + 1
               v  == IF F = "badvalue" THEN o + 1 ELSE o
           IN Done(st, [cbits EXCEPT ![ci] = v], "ok", TRUE, Definite(st, q, o)))
Measure(q, c, o) == MeasureF(q, c, o, "none")

(* "RESET q" whose internal measurement gave o *)
Reset(q, o) ==
  IF q \notin AllQubits THEN Fail("E_QUBIT_RANGE", qstate, cbits)
  ELSE (/\ CanCollapse(qstate, q, o)
        /\ LET st == IF o = 1 THEN Apply(Collapse(qstate, q, o), "X", <<q>>)
                     ELSE Collapse(qstate, q, o)
           IN Done(st, cbits, "ok", TRUE, Definite(st, q, 0)))

(* "IF c == v G q..." : validated even when the condition is false *)
IfGate(c, v, g, qs) ==
  IF c \notin AllCbits THEN Fail("E_CBIT_RANGE", qstate, cbits)
  ELSE LET err == GateError(g, qs) IN
       IF err # "ok" THEN Fail(err, qstate, cbits)
       ELSE IF cbits[c + 1] = v THEN Done(Apply(qstate, g, qs), cbits, "ok", TRUE, TRUE)
       ELSE Done(qstate, cbits, "ok", TRUE, TRUE)

Next ==
  \/ \E g \in Gate1, q \in Qubits : Gate(g, <<q>>)
  \/ \E g \in Gate2, a \in Qubits, b \in Qubits : Gate(g, <<a, b>>)
  \/ \E q \in BadQubits : Gate("H", <<q>>)
  \/ \E g \in BadGates : Gate(g, <<0>>)
  \/ \E q \in Qubits, c \in CBits, o \in {0, 1} : Measure(q, c, o)
  \/ \E c \in BadCbits : Measure(0, c, 0)
  \/ \E q \in Qubits, o \in {0, 1} : Reset(q, o)
  \/ \E c \in CBits, v \in {0, 1}, g \in IfGates, q \in Qubits : IfGate(c, v, g, <<q>>)

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
TypeOK ==
  /\ qstate.pos \in [1..16 -> 0..64]
  /\ qstate.neg \in [1..16 -> 0..64]
  /\ qstate.k \in 0..MaxK
  /\ cbits \in [1..4 -> {0, 1}]
  /\ result \in Results
  /\ atomicOk \in BOOLEAN
  /\ collapseOk \in BOOLEAN

Normalized == SumSq(qstate) = 2^qstate.k

Canonical ==
  /\ \A j \in 1..16 : qstate.pos[j] = 0 \/ qstate.neg[j] = 0
  /\ ~(qstate.k >= 2 /\ AllEven(qstate))
  /\ \E j \in 1..16 : NonZero(qstate, j)
  /\ qstate.neg[FirstNZ(qstate)] = 0

IdleQubitsStayZero ==
  \A i \in Basis : (\E q \in AllQubits \ Qubits : Bit(i, q) = 1) =>
                     qstate.pos[i + 1] = 0 /\ qstate.neg[i + 1] = 0

IdleCbitsStayZero == \A j \in 1..4 : (j - 1) \notin CBits => cbits[j] = 0

ErrorsAreAtomic == atomicOk

MeasurementCollapses == collapseOk

-----------------------------------------------------------------------------
(* Mutants: one action deliberately wrong each *)
NextF(F) ==
  \/ \E g \in Gate1, q \in Qubits : GateF(g, <<q>>, F)
  \/ \E g \in Gate2, a \in Qubits, b \in Qubits : GateF(g, <<a, b>>, F)
  \/ \E q \in BadQubits : GateF("H", <<q>>, F)
  \/ \E g \in BadGates : GateF(g, <<0>>, F)
  \/ \E q \in Qubits, c \in CBits, o \in {0, 1} : MeasureF(q, c, o, F)
  \/ \E c \in BadCbits : MeasureF(0, c, 0, F)
  \/ \E q \in Qubits, o \in {0, 1} : Reset(q, o)
  \/ \E c \in CBits, v \in {0, 1}, g \in IfGates, q \in Qubits : IfGate(c, v, g, <<q>>)

NextBadValue   == NextF("badvalue")    \* MEASURE stores o+1        -> TypeOK
NextNoScale    == NextF("noscale")     \* H forgets the 1/sqrt2     -> Normalized
NextNoHalve    == NextF("nohalve")     \* H skips reduction         -> Canonical
NextBigEndian  == NextF("endian")      \* H indexes qubit 3-q       -> IdleQubitsStayZero
NextWrongCbit  == NextF("wrongcbit")   \* MEASURE writes cbit c+1   -> IdleCbitsStayZero
NextDirtyFail  == NextF("dirtyfail")   \* CX q q flips q, then fails -> ErrorsAreAtomic
NextNoCollapse == NextF("nocollapse")  \* MEASURE keeps superposition -> MeasurementCollapses
=============================================================================
