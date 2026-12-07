/* qsim4 guide: client-side 4-qubit .q4 simulator, live playground, and gate explorer.
 * Classic script (no ES modules): works on file:// and loads cleanly in a DOM-less Node vm.
 * Defines globalThis.QSimSandbox = { GATES, simulate, mountPlayground, mountExplorer, autoMount }.
 * Safe when document/window are undefined. */
(function (root) {
  "use strict";

  var NUM_QUBITS = 4;
  var DIM = 16;
  var EPS = 1e-9;
  var R2 = Math.SQRT1_2; // 0.7071067811865476

  var GATES = Object.freeze([
    "I", "X", "Y", "Z", "H", "S", "SDG", "T", "TDG", "SX",
    "RX", "RY", "RZ", "P", "U", "CX", "CY", "CZ", "CH", "SWAP",
    "CP", "CRZ", "CCX", "CSWAP", "CCZ"
  ]);

  var GATE_SPECS = {
    "I": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "X": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "Y": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "Z": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "H": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "S": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "SDG": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "T": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "TDG": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "SX": { nQubits: 1, nParams: 0, nControls: 0, nTargets: 1 },
    "RX": { nQubits: 1, nParams: 1, nControls: 0, nTargets: 1 },
    "RY": { nQubits: 1, nParams: 1, nControls: 0, nTargets: 1 },
    "RZ": { nQubits: 1, nParams: 1, nControls: 0, nTargets: 1 },
    "P": { nQubits: 1, nParams: 1, nControls: 0, nTargets: 1 },
    "U": { nQubits: 1, nParams: 3, nControls: 0, nTargets: 1 },
    "CX": { nQubits: 2, nParams: 0, nControls: 1, nTargets: 1 },
    "CY": { nQubits: 2, nParams: 0, nControls: 1, nTargets: 1 },
    "CZ": { nQubits: 2, nParams: 0, nControls: 1, nTargets: 1 },
    "CH": { nQubits: 2, nParams: 0, nControls: 1, nTargets: 1 },
    "SWAP": { nQubits: 2, nParams: 0, nControls: 0, nTargets: 2 },
    "CP": { nQubits: 2, nParams: 1, nControls: 1, nTargets: 1 },
    "CRZ": { nQubits: 2, nParams: 1, nControls: 1, nTargets: 1 },
    "CCX": { nQubits: 3, nParams: 0, nControls: 2, nTargets: 1 },
    "CSWAP": { nQubits: 3, nParams: 0, nControls: 1, nTargets: 2 },
    "CCZ": { nQubits: 3, nParams: 0, nControls: 2, nTargets: 1 }
  };
  for (var gi = 0; gi < GATES.length; gi++) {
    GATE_SPECS[GATES[gi]].name = GATES[gi];
  }

  /* ---------- formatting & error helpers ---------- */

  function pyStrRepr(s) {
    return "'" + String(s).replace(/\\/g, "\\\\").replace(/'/g, "\\'") + "'";
  }

  function round6(x) {
    var v = Number(x.toFixed(6));
    return Object.is(v, -0) || Math.abs(v) === 0 ? 0 : v;
  }

  function makeError(code, message, hint, line, col) {
    line = typeof line === "number" && line >= 1 ? line : 1;
    col = typeof col === "number" && col >= 1 ? col : 1;
    return {
      code: code,
      message: message,
      hint: hint,
      line: line,
      col: col,
      formatted: "line " + line + ", col " + col + ": " + code + ": " + message + "\n  hint: " + hint
    };
  }

  function closeMatch(word, possibilities) {
    var up = word.toUpperCase();
    var best = null;
    var bestDist = Infinity;
    for (var i = 0; i < possibilities.length; i++) {
      var target = possibilities[i];
      var d = levDist(up, target);
      if (d < bestDist && d <= 2) {
        bestDist = d;
        best = target;
      }
    }
    return best;
  }

  function levDist(s1, s2) {
    var m = s1.length, n = s2.length;
    var d = [];
    for (var i = 0; i <= m; i++) {
      d[i] = [i];
      for (var j = 1; j <= n; j++) {
        if (i === 0) d[i][j] = j;
        else {
          var cost = s1.charAt(i - 1) === s2.charAt(j - 1) ? 0 : 1;
          d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + cost);
        }
      }
    }
    return d[m][n];
  }

  /* ---------- MT19937 PRNG (Python random.Random parity) ---------- */

  function createPyRandom(seed) {
    var N = 624;
    var M = 397;
    var mt = new Uint32Array(N);
    var idx = N;

    function initGenrand(s) {
      mt[0] = s >>> 0;
      for (var i = 1; i < N; i++) {
        var prev = mt[i - 1];
        var s1 = (prev ^ (prev >>> 30)) >>> 0;
        mt[i] = (Math.imul(1812433253, s1) + i) >>> 0;
      }
    }

    function initByArray(key) {
      initGenrand(19650218);
      var i = 1, j = 0;
      var klen = key.length;
      var k = N > klen ? N : klen;
      while (k > 0) {
        var prev = mt[i - 1];
        var s1 = (prev ^ (prev >>> 30)) >>> 0;
        mt[i] = ((mt[i] ^ Math.imul(s1, 1664525)) + key[j] + j) >>> 0;
        i++;
        j++;
        if (i >= N) {
          mt[0] = mt[N - 1];
          i = 1;
        }
        if (j >= klen) j = 0;
        k--;
      }
      k = N - 1;
      while (k > 0) {
        var prev2 = mt[i - 1];
        var s2 = (prev2 ^ (prev2 >>> 30)) >>> 0;
        mt[i] = ((mt[i] ^ Math.imul(s2, 1566083941)) - i) >>> 0;
        i++;
        if (i >= N) {
          mt[0] = mt[N - 1];
          i = 1;
        }
        k--;
      }
      mt[0] = 0x80000000 >>> 0;
      idx = N;
    }

    var sNum = typeof seed === "number" && isFinite(seed) ? Math.floor(Math.abs(seed)) : 7;
    var lo = sNum >>> 0;
    var hi = sNum > 0xffffffff ? Math.floor(sNum / 0x100000000) >>> 0 : 0;
    var key = hi === 0 ? [lo] : [lo, hi];
    initByArray(key);

    function twist() {
      for (var kk = 0; kk < N; kk++) {
        var y = ((mt[kk] & 0x80000000) | (mt[(kk + 1) % N] & 0x7fffffff)) >>> 0;
        var mag = (y & 1) ? 0x9908b0df : 0;
        mt[kk] = (mt[(kk + M) % N] ^ (y >>> 1) ^ mag) >>> 0;
      }
      idx = 0;
    }

    function nextU32() {
      if (idx >= N) twist();
      var y = mt[idx++];
      y ^= (y >>> 11);
      y ^= ((y << 7) & 0x9d2c5680) >>> 0;
      y ^= ((y << 15) & 0xefc60000) >>> 0;
      y ^= (y >>> 18);
      return y >>> 0;
    }

    function random() {
      var a = nextU32() >>> 5;
      var b = nextU32() >>> 6;
      return (a * 67108864.0 + b) * (1.0 / 9007199254740992.0);
    }

    function clone() {
      var c = createPyRandom(0);
      for (var k = 0; k < N; k++) c._mt[k] = mt[k];
      c._setIdx(idx);
      return c;
    }

    return {
      random: random,
      clone: clone,
      _mt: mt,
      _setIdx: function (newIdx) { idx = newIdx; }
    };
  }

  /* ---------- complex arithmetic and state-vector simulator ---------- */

  function cMake(re, im) {
    return { re: re || 0, im: im || 0 };
  }

  function cScale(c, s) {
    return { re: c.re * s, im: c.im * s };
  }

  function cAdd(a, b) {
    return { re: a.re + b.re, im: a.im + b.im };
  }

  function cMul(a, b) {
    return { re: a.re * b.re - a.im * b.im, im: a.re * b.im + a.im * b.re };
  }

  function zeroState() {
    var s = [];
    for (var i = 0; i < DIM; i++) {
      s.push(cMake(i === 0 ? 1 : 0, 0));
    }
    return s;
  }

  function cloneState(s) {
    var out = [];
    for (var i = 0; i < DIM; i++) {
      out.push(cMake(s[i].re, s[i].im));
    }
    return out;
  }

  function probabilities(state) {
    var p = [];
    var sum = 0;
    for (var k = 0; k < DIM; k++) {
      var a = state[k];
      var prob = a.re * a.re + a.im * a.im;
      p.push(prob);
      sum += prob;
    }
    if (sum > 0) {
      for (var j = 0; j < DIM; j++) {
        p[j] /= sum;
      }
    }
    return p;
  }

  function sample(state, shots, rng) {
    var probs = probabilities(state);
    var cum = [];
    var acc = 0;
    for (var k = 0; k < DIM; k++) {
      acc += probs[k];
      cum.push(acc);
    }
    var last = DIM - 1;
    for (var rev = DIM - 1; rev >= 0; rev--) {
      if (probs[rev] > 0) {
        last = rev;
        break;
      }
    }
    var counts = {};
    for (var s = 0; s < shots; s++) {
      var r = rng.random();
      var idx = 0;
      while (idx < DIM && cum[idx] <= r) {
        idx++;
      }
      if (idx > last) idx = last;
      var bitstr = (idx).toString(2).padStart(4, "0");
      counts[bitstr] = (counts[bitstr] || 0) + 1;
    }
    // Return with sorted keys
    var sorted = {};
    Object.keys(counts).sort().forEach(function (k) {
      sorted[k] = counts[k];
    });
    return sorted;
  }

  function measure(state, qubit, rng) {
    var bit = 1 << qubit;
    var n = 0;
    var p1 = 0;
    for (var k = 0; k < DIM; k++) {
      var p = state[k].re * state[k].re + state[k].im * state[k].im;
      n += p;
      if ((k & bit) !== 0) p1 += p;
    }
    var r = rng.random();
    var outcome = (r * n < p1) ? 1 : 0;
    var pBranch = outcome === 1 ? p1 : (n - p1);
    if (pBranch < EPS * EPS) {
      outcome ^= 1;
      pBranch = outcome === 0 ? (n - p1) : p1;
    }
    var scale = Math.sqrt(pBranch);
    var out = [];
    for (var i = 0; i < DIM; i++) {
      if (((i & bit) !== 0) === (outcome !== 0)) {
        out.push(cMake(state[i].re / scale, state[i].im / scale));
      } else {
        out.push(cMake(0, 0));
      }
    }
    return { outcome: outcome, state: out };
  }

  function reset(state, qubit, rng) {
    var mRes = measure(state, qubit, rng);
    var st = mRes.state;
    if (mRes.outcome === 1) {
      var bit = 1 << qubit;
      var out = [];
      for (var k = 0; k < DIM; k++) {
        out.push(st[k ^ bit]);
      }
      return out;
    }
    return st;
  }

  function matrixFor(name, p) {
    var I_POS = cMake(0, 1);
    var I_NEG = cMake(0, -1);
    switch (name) {
      case "I":
        return [[cMake(1, 0), cMake(0, 0)], [cMake(0, 0), cMake(1, 0)]];
      case "X":
      case "CX":
      case "CCX":
        return [[cMake(0, 0), cMake(1, 0)], [cMake(1, 0), cMake(0, 0)]];
      case "Y":
      case "CY":
        return [[cMake(0, 0), I_NEG], [I_POS, cMake(0, 0)]];
      case "Z":
      case "CZ":
      case "CCZ":
        return [[cMake(1, 0), cMake(0, 0)], [cMake(0, 0), cMake(-1, 0)]];
      case "H":
      case "CH":
        return [[cMake(R2, 0), cMake(R2, 0)], [cMake(R2, 0), cMake(-R2, 0)]];
      case "S":
        return [[cMake(1, 0), cMake(0, 0)], [cMake(0, 0), I_POS]];
      case "SDG":
        return [[cMake(1, 0), cMake(0, 0)], [cMake(0, 0), I_NEG]];
      case "T":
        return [[cMake(1, 0), cMake(0, 0)], [cMake(0, 0), cMake(Math.cos(Math.PI / 4), Math.sin(Math.PI / 4))]];
      case "TDG":
        return [[cMake(1, 0), cMake(0, 0)], [cMake(0, 0), cMake(Math.cos(-Math.PI / 4), Math.sin(-Math.PI / 4))]];
      case "SX":
        return [[cMake(0.5, 0.5), cMake(0.5, -0.5)], [cMake(0.5, -0.5), cMake(0.5, 0.5)]];
      case "P":
      case "CP": {
        var lam = p[0] || 0;
        return [[cMake(1, 0), cMake(0, 0)], [cMake(0, 0), cMake(Math.cos(lam), Math.sin(lam))]];
      }
      case "RX": {
        var t = p[0] || 0;
        var c = Math.cos(t / 2);
        var s = Math.sin(t / 2);
        return [[cMake(c, 0), cMake(0, -s)], [cMake(0, -s), cMake(c, 0)]];
      }
      case "RY": {
        var t2 = p[0] || 0;
        var c2 = Math.cos(t2 / 2);
        var s2 = Math.sin(t2 / 2);
        return [[cMake(c2, 0), cMake(-s2, 0)], [cMake(s2, 0), cMake(c2, 0)]];
      }
      case "RZ":
      case "CRZ": {
        var t3 = p[0] || 0;
        var lo = cMake(Math.cos(-t3 / 2), Math.sin(-t3 / 2));
        var hi = cMake(Math.cos(t3 / 2), Math.sin(t3 / 2));
        return [[lo, cMake(0, 0)], [cMake(0, 0), hi]];
      }
      case "U": {
        var th = p[0] || 0;
        var ph = p[1] || 0;
        var lm = p[2] || 0;
        var cu = Math.cos(th / 2);
        var su = Math.sin(th / 2);
        var el = cMake(Math.cos(lm), Math.sin(lm));
        var ep = cMake(Math.cos(ph), Math.sin(ph));
        var epl = cMul(ep, el);
        var m00 = cMake(cu, 0);
        var m01 = cMake(-el.re * su, -el.im * su);
        var m10 = cMake(ep.re * su, ep.im * su);
        var m11 = cMake(epl.re * cu, epl.im * cu);
        return [[m00, m01], [m10, m11]];
      }
      default:
        return null;
    }
  }

  function applyGate(state, name, qubits, params) {
    var spec = GATE_SPECS[name];
    var nc = spec.nControls;
    var cmask = 0;
    for (var c = 0; c < nc; c++) {
      cmask |= (1 << qubits[c]);
    }
    var targets = qubits.slice(nc);
    var out = cloneState(state);
    var m = matrixFor(name, params);
    if (m) {
      var bit = 1 << targets[0];
      for (var k = 0; k < DIM; k++) {
        if ((k & bit) !== 0 || (k & cmask) !== cmask) continue;
        var j = k | bit;
        var ak = state[k];
        var aj = state[j];
        out[k] = cAdd(cMul(m[0][0], ak), cMul(m[0][1], aj));
        out[j] = cAdd(cMul(m[1][0], ak), cMul(m[1][1], aj));
      }
    } else {
      // SWAP / CSWAP permutation
      var ba = 1 << targets[0];
      var bb = 1 << targets[1];
      for (var k2 = 0; k2 < DIM; k2++) {
        if ((k2 & ba) !== 0 && (k2 & bb) === 0 && (k2 & cmask) === cmask) {
          var j2 = k2 ^ ba ^ bb;
          out[k2] = state[j2];
          out[j2] = state[k2];
        }
      }
    }
    return out;
  }

  /* ---------- Lexer and Parser ---------- */

  function splitLines(text) {
    var lines = [];
    var start = 0;
    var i = 0;
    var n = text.length;
    while (i < n) {
      var c = text.charAt(i);
      var isSep = (c === '\n' || c === '\r' || c === '\v' || c === '\f' ||
                   c === '\x1c' || c === '\x1d' || c === '\x1e' ||
                   c === '\x85' || c === '\u2028' || c === '\u2029');
      if (isSep) {
        lines.push(text.slice(start, i));
        var next = i + 1;
        if (c === '\r' && next < n && text.charAt(next) === '\n') {
          next++;
        }
        start = next;
        i = next;
      } else {
        i++;
      }
    }
    if (start < n) {
      lines.push(text.slice(start));
    }
    return lines;
  }

  function stripLine(s) {
    return s.replace(/^[\s\v\f\x1c\x1d\x1e\x1f\x85\u2028\u2029]+|[\s\v\f\x1c\x1d\x1e\x1f\x85\u2028\u2029]+$/g, "");
  }

  function tokenize(code, lineNo) {
    var tokens = [];
    var pos = 0;
    var n = code.length;
    var space = false;

    function isDigit(ch) { return ch >= '0' && ch <= '9'; }
    function isAlpha(ch) {
      return (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') || ch === '_';
    }
    function isAlnum(ch) { return isAlpha(ch) || isDigit(ch); }

    while (pos < n) {
      var ch = code.charAt(pos);
      if (ch === ' ' || ch === '\t' || ch === '\r' || ch === '\f' || ch === '\v') {
        var p = pos;
        while (p < n && (code.charAt(p) === ' ' || code.charAt(p) === '\t' || code.charAt(p) === '\r' || code.charAt(p) === '\f' || code.charAt(p) === '\v')) {
          p++;
        }
        space = true;
        pos = p;
        continue;
      }

      // Check for number
      var isNumStart = isDigit(ch) || (ch === '.' && pos + 1 < n && isDigit(code.charAt(pos + 1)));
      if (isNumStart) {
        var pNum = pos;
        while (pNum < n && isDigit(code.charAt(pNum))) pNum++;
        if (pNum < n && code.charAt(pNum) === '.') {
          pNum++;
          while (pNum < n && isDigit(code.charAt(pNum))) pNum++;
        }
        if (pNum < n && (code.charAt(pNum) === 'e' || code.charAt(pNum) === 'E')) {
          var pExp = pNum + 1;
          if (pExp < n && (code.charAt(pExp) === '+' || code.charAt(pExp) === '-')) pExp++;
          if (pExp < n && isDigit(code.charAt(pExp))) {
            while (pExp < n && isDigit(code.charAt(pExp))) pExp++;
            pNum = pExp;
          }
        }
        var numStr = code.slice(pos, pNum);
        var kind = (numStr.includes(".") || numStr.includes("e") || numStr.includes("E")) ? "NUM" : "INT";
        tokens.push({ kind: kind, text: numStr, col: pos + 1, spaceBefore: space });
        space = false;
        pos = pNum;
        continue;
      }

      // Check for word
      if (isAlpha(ch)) {
        var pWord = pos + 1;
        while (pWord < n && isAlnum(code.charAt(pWord))) pWord++;
        tokens.push({ kind: "WORD", text: code.slice(pos, pWord), col: pos + 1, spaceBefore: space });
        space = false;
        pos = pWord;
        continue;
      }

      // Operators and punctuation
      if (ch === '-' && pos + 1 < n && code.charAt(pos + 1) === '>') {
        tokens.push({ kind: "ARROW", text: "->", col: pos + 1, spaceBefore: space });
        space = false;
        pos += 2;
        continue;
      }
      if (ch === '=' && pos + 1 < n && code.charAt(pos + 1) === '=') {
        tokens.push({ kind: "EQEQ", text: "==", col: pos + 1, spaceBefore: space });
        space = false;
        pos += 2;
        continue;
      }
      if (ch === ',') {
        tokens.push({ kind: "COMMA", text: ",", col: pos + 1, spaceBefore: space });
        space = false;
        pos++;
        continue;
      }
      if (ch === '(') {
        tokens.push({ kind: "LPAREN", text: "(", col: pos + 1, spaceBefore: space });
        space = false;
        pos++;
        continue;
      }
      if (ch === ')') {
        tokens.push({ kind: "RPAREN", text: ")", col: pos + 1, spaceBefore: space });
        space = false;
        pos++;
        continue;
      }
      if (ch === '+' || ch === '-' || ch === '*' || ch === '/') {
        tokens.push({ kind: "OP", text: ch, col: pos + 1, spaceBefore: space });
        space = false;
        pos++;
        continue;
      }

      // Unexpected character
      return {
        ok: false,
        error: makeError(
          "E_PARSE",
          "unexpected character " + pyStrRepr(ch),
          "use only letters, digits, spaces, commas, parentheses, `+ - * /`, `->`, `==` and `#` comments",
          lineNo,
          pos + 1
        )
      };
    }

    return { ok: true, tokens: tokens };
  }

  function toInt(text) {
    var t = text.replace(/^0+/, "");
    if (!t) t = "0";
    if (t.length > 18) return 1000000000;
    return parseInt(t, 10);
  }

  function readInt(tokens, i) {
    if (i >= tokens.length) return null;
    var t = tokens[i];
    if (t.kind === "INT") {
      return { val: toInt(t.text), tok: t, nextIdx: i + 1 };
    }
    if (t.kind === "OP" && (t.text === "+" || t.text === "-") && i + 1 < tokens.length) {
      var nextT = tokens[i + 1];
      if (nextT.kind === "INT" && !nextT.spaceBefore) {
        var v = toInt(nextT.text);
        return { val: (t.text === "-" ? -v : v), tok: t, nextIdx: i + 2 };
      }
    }
    return null;
  }

  function splitParams(tokens, lineNo) {
    var chunks = [];
    var cur = [];
    var depth = 0;
    for (var k = 0; k < tokens.length; k++) {
      var t = tokens[k];
      if (t.kind === "COMMA" && depth === 0) {
        chunks.push({ tokens: cur, endCol: t.col });
        cur = [];
        continue;
      }
      if (cur.length > 0) {
        var prev = cur[cur.length - 1];
        var ends = (prev.kind === "INT" || prev.kind === "NUM" || prev.kind === "WORD" || prev.kind === "RPAREN");
        var starts = (t.kind === "INT" || t.kind === "NUM" || t.kind === "WORD" || t.kind === "LPAREN");
        if (ends && starts && !t.spaceBefore) {
          return {
            ok: false,
            error: makeError(
              "E_PARSE",
              pyStrRepr(prev.text) + " and " + pyStrRepr(t.text) + " are glued together",
              "write 2*pi, with an explicit '*'",
              lineNo,
              t.col
            )
          };
        }
        if (depth === 0 && t.spaceBefore && ends) {
          var opStarts = starts;
          if (t.kind === "OP" && (t.text === "+" || t.text === "-")) {
            var nxt = tokens[k + 1];
            opStarts = nxt ? !nxt.spaceBefore : false;
          }
          if (opStarts) {
            chunks.push({ tokens: cur, endCol: t.col });
            cur = [];
          }
        }
      }
      if (t.kind === "LPAREN") depth++;
      else if (t.kind === "RPAREN") depth = Math.max(0, depth - 1);
      cur.push(t);
    }
    if (cur.length > 0 || chunks.length > 0) {
      var endCol = cur.length > 0 ? (cur[cur.length - 1].col + cur[cur.length - 1].text.length) : 1;
      chunks.push({ tokens: cur, endCol: endCol });
    }
    return { ok: true, chunks: chunks };
  }

  function evaluateExpr(tokens, lineNo, endCol) {
    if (tokens.length === 0) {
      return {
        ok: false,
        error: makeError("E_PARAM", "empty expression", "write a number or expression such as `pi/2`", lineNo, endCol)
      };
    }
    var i = 0;
    var depth = 0;
    var MAX_DEPTH = 50;

    function peek() {
      return tokens[i] || null;
    }

    function err(msg, hint, tok) {
      var col = tok ? tok.col : endCol;
      return { ok: false, error: makeError("E_PARAM", msg, hint, lineNo, col) };
    }

    function checkFinite(v, tok) {
      if (!isFinite(v)) {
        return err("expression is not a finite number", "use values that stay finite, e.g. `pi/4`", tok);
      }
      return { ok: true, val: v };
    }

    function parseE() {
      var leftRes = parseT();
      if (!leftRes.ok) return leftRes;
      var v = leftRes.val;
      while (true) {
        var tok = peek();
        if (tok && tok.kind === "OP" && (tok.text === "+" || tok.text === "-")) {
          i++;
          var rightRes = parseT();
          if (!rightRes.ok) return rightRes;
          v = (tok.text === "+") ? (v + rightRes.val) : (v - rightRes.val);
          var chk = checkFinite(v, tok);
          if (!chk.ok) return chk;
        } else {
          break;
        }
      }
      return { ok: true, val: v };
    }

    function parseT() {
      var leftRes = parseU();
      if (!leftRes.ok) return leftRes;
      var v = leftRes.val;
      while (true) {
        var tok = peek();
        if (tok && tok.kind === "OP" && (tok.text === "*" || tok.text === "/")) {
          i++;
          var rightRes = parseU();
          if (!rightRes.ok) return rightRes;
          if (tok.text === "*") {
            v = v * rightRes.val;
            var chk = checkFinite(v, tok);
            if (!chk.ok) return chk;
          } else {
            if (rightRes.val === 0) {
              return err("division by zero", "divide by a non-zero value", tok);
            }
            v = v / rightRes.val;
            var chk2 = checkFinite(v, tok);
            if (!chk2.ok) return chk2;
          }
        } else {
          break;
        }
      }
      return { ok: true, val: v };
    }

    function parseU() {
      var tok = peek();
      if (tok && tok.kind === "OP" && (tok.text === "+" || tok.text === "-")) {
        i++;
        depth++;
        if (depth > MAX_DEPTH) {
          return err("expression is nested too deeply", "keep nesting under 50 levels", tok);
        }
        var res = parseU();
        depth--;
        if (!res.ok) return res;
        return { ok: true, val: tok.text === "-" ? -res.val : res.val };
      }
      return parseA();
    }

    function parseA() {
      var tok = peek();
      if (!tok) {
        return err("expression ends unexpectedly", "add a number, `pi`, or `(...)`", null);
      }
      if (tok.kind === "NUM" || tok.kind === "INT") {
        i++;
        var num = parseFloat(tok.text);
        return checkFinite(num, tok);
      }
      if (tok.kind === "WORD") {
        if (tok.text.toLowerCase() === "pi") {
          i++;
          return { ok: true, val: Math.PI };
        }
        return err("unknown identifier " + pyStrRepr(tok.text), "only `pi` is defined", tok);
      }
      if (tok.kind === "LPAREN") {
        i++;
        depth++;
        if (depth > MAX_DEPTH) {
          return err("expression is nested too deeply", "keep nesting under 50 levels", tok);
        }
        var subRes = parseE();
        depth--;
        if (!subRes.ok) return subRes;
        var closeTok = peek();
        if (closeTok && closeTok.kind === "RPAREN") {
          i++;
          return subRes;
        }
        return err("unbalanced parenthesis", "add the missing `)`", closeTok || tok);
      }
      return err("unexpected " + pyStrRepr(tok.text) + " in expression", "write a number, `pi`, or `(...)`", tok);
    }

    var res = parseE();
    if (!res.ok) return res;
    if (i < tokens.length) {
      return err(
        "unexpected " + pyStrRepr(tokens[i].text) + " in expression",
        "separate parameters with a comma or fix the operator",
        tokens[i]
      );
    }
    return checkFinite(res.val, null);
  }

  function usageExample(spec) {
    var qs = [];
    for (var i = 0; i < spec.nQubits; i++) qs.push(String(i));
    var sampleParams = ["pi/2", "0", "pi"];
    var ps = sampleParams.slice(0, Math.min(spec.nParams, 3)).join(" ");
    var ex = spec.name + " " + qs.join(" ");
    if (ps) ex += " " + ps;
    return ex;
  }

  function usage(spec) {
    var nq = spec.nQubits;
    var np = spec.nParams;
    var q = nq + " qubit" + (nq === 1 ? "" : "s");
    var p = np === 0 ? "no parameters" : (np + " parameter" + (np === 1 ? "" : "s"));
    return spec.name + " takes " + q + " and " + p + ", e.g. `" + usageExample(spec) + "`";
  }

  function parseReset(tokens, lineNo, code) {
    var u = "RESET takes 1 qubit, e.g. `RESET 0`";
    if (tokens.length < 2) {
      return {
        ok: false,
        error: makeError("E_ARITY", "RESET needs 1 qubit operand, found 0", u, lineNo, tokens[0].col + tokens[0].text.length)
      };
    }
    var intRes = readInt(tokens, 1);
    if (!intRes) {
      var tok = tokens[1];
      return {
        ok: false,
        error: makeError("E_PARSE", "expected a qubit number, found " + pyStrRepr(tok.text), u, lineNo, tok.col)
      };
    }
    var q = intRes.val;
    var qt = intRes.tok;
    var nextIdx = intRes.nextIdx;
    if (nextIdx < tokens.length) {
      var extra = tokens[nextIdx];
      return {
        ok: false,
        error: makeError("E_PARSE", "unexpected " + pyStrRepr(extra.text) + " after the qubit", u, lineNo, extra.col)
      };
    }
    if (qt.kind === "OP" || q < 0 || q > 3) {
      return {
        ok: false,
        error: makeError("E_QUBIT_RANGE", "qubit " + q + " is out of range", "qubits are numbered 0 to 3", lineNo, qt.col)
      };
    }
    return {
      ok: true,
      ins: { op: "RESET", qubits: [q], params: [], cbit: null, cond: null, line: lineNo, rawText: stripLine(code) }
    };
  }

  function parseMeasure(tokens, lineNo, code) {
    var u = "write `MEASURE 0 -> 0` or `MEASURE ALL`";
    if (tokens.length >= 2 && tokens[1].kind === "WORD" && tokens[1].text.toUpperCase() === "ALL") {
      if (tokens.length > 2) {
        return {
          ok: false,
          error: makeError("E_PARSE", "unexpected " + pyStrRepr(tokens[2].text) + " after MEASURE ALL", u, lineNo, tokens[2].col)
        };
      }
      return {
        ok: true,
        ins: { op: "MEASURE", qubits: [0, 1, 2, 3], params: [], cbit: null, cond: null, line: lineNo, rawText: stripLine(code) }
      };
    }
    var qRes = readInt(tokens, 1);
    if (!qRes) {
      var tok = tokens[1] || tokens[0];
      var found = tokens[1] ? pyStrRepr(tokens[1].text) : "end of line";
      return {
        ok: false,
        error: makeError("E_PARSE", "expected a qubit number or ALL, found " + found, u, lineNo, tok.col)
      };
    }
    var q = qRes.val;
    var qt = qRes.tok;
    var idx = qRes.nextIdx;
    if (idx >= tokens.length || tokens[idx].kind !== "ARROW") {
      var arrTok = tokens[idx] || qt;
      return {
        ok: false,
        error: makeError("E_PARSE", "expected '->' after the qubit", u, lineNo, arrTok.col)
      };
    }
    idx++; // skip ARROW
    var cRes = readInt(tokens, idx);
    if (!cRes) {
      var cTok = tokens[idx] || tokens[idx - 1];
      var cFound = tokens[idx] ? pyStrRepr(tokens[idx].text) : "end of line";
      return {
        ok: false,
        error: makeError("E_PARSE", "expected a classical bit number, found " + cFound, u, lineNo, cTok.col)
      };
    }
    var cb = cRes.val;
    var ct = cRes.tok;
    idx = cRes.nextIdx;
    if (idx < tokens.length) {
      var extra = tokens[idx];
      return {
        ok: false,
        error: makeError("E_PARSE", "unexpected " + pyStrRepr(extra.text) + " after the classical bit", u, lineNo, extra.col)
      };
    }
    // Classical bit range is validated before qubit range
    if (ct.kind === "OP" || cb < 0 || cb > 3) {
      return {
        ok: false,
        error: makeError("E_CBIT_RANGE", "classical bit " + cb + " is out of range", "classical bits are numbered 0 to 3", lineNo, ct.col)
      };
    }
    if (qt.kind === "OP" || q < 0 || q > 3) {
      return {
        ok: false,
        error: makeError("E_QUBIT_RANGE", "qubit " + q + " is out of range", "qubits are numbered 0 to 3", lineNo, qt.col)
      };
    }
    return {
      ok: true,
      ins: { op: "MEASURE", qubits: [q], params: [], cbit: cb, cond: null, line: lineNo, rawText: stripLine(code) }
    };
  }

  function parseIf(tokens, lineNo, code) {
    var u = "write `IF 0 == 1 X 2`";
    var cRes = readInt(tokens, 1);
    if (!cRes) {
      var tok = tokens[1] || tokens[0];
      return {
        ok: false,
        error: makeError("E_PARSE", "expected a classical bit number, found " + (tokens[1] ? pyStrRepr(tokens[1].text) : "end of line"), u, lineNo, tok.col)
      };
    }
    var cb = cRes.val;
    var ct = cRes.tok;
    var idx = cRes.nextIdx;
    if (ct.kind === "OP" || cb < 0 || cb > 3) {
      return {
        ok: false,
        error: makeError("E_CBIT_RANGE", "classical bit " + cb + " is out of range", "classical bits are numbered 0 to 3", lineNo, ct.col)
      };
    }
    if (idx >= tokens.length || tokens[idx].kind !== "EQEQ") {
      var eqTok = tokens[idx] || ct;
      return {
        ok: false,
        error: makeError("E_PARSE", "expected '==' after the classical bit", u, lineNo, eqTok.col)
      };
    }
    idx++; // skip EQEQ
    var vRes = readInt(tokens, idx);
    if (!vRes) {
      var vTok = tokens[idx] || tokens[idx - 1];
      return {
        ok: false,
        error: makeError("E_PARSE", "expected 0 or 1, found " + (tokens[idx] ? pyStrRepr(tokens[idx].text) : "end of line"), "v is 0 or 1", lineNo, vTok.col)
      };
    }
    var v = vRes.val;
    var vt = vRes.tok;
    idx = vRes.nextIdx;
    if (vt.kind === "OP" || (v !== 0 && v !== 1)) {
      return {
        ok: false,
        error: makeError("E_PARSE", "condition value " + v + " is not 0 or 1", "v is 0 or 1", lineNo, vt.col)
      };
    }
    if (idx >= tokens.length) {
      return {
        ok: false,
        error: makeError("E_PARSE", "IF needs a gate after the condition", u, lineNo, vt.col + vt.text.length)
      };
    }
    var gTok = tokens[idx];
    if (gTok.kind !== "WORD") {
      return {
        ok: false,
        error: makeError("E_PARSE", "expected a gate name, found " + pyStrRepr(gTok.text), u, lineNo, gTok.col)
      };
    }
    var up = gTok.text.toUpperCase();
    if (up === "MEASURE" || up === "RESET" || up === "BARRIER" || up === "IF") {
      return {
        ok: false,
        error: makeError("E_PARSE", "IF cannot guard " + up, "IF only guards a gate, e.g. `IF 0 == 1 X 2`", lineNo, gTok.col)
      };
    }
    return parseGate(tokens, idx, [cb, v], lineNo, code);
  }

  function parseGate(tokens, startIdx, cond, lineNo, code) {
    var word = tokens[startIdx];
    var name = word.text.toUpperCase();
    var spec = GATE_SPECS[name];
    if (!spec) {
      var sugg = closeMatch(name, GATES);
      var hint = (sugg ? "did you mean " + sugg + "? " : "") + "available gates: " + GATES.join(" ");
      return {
        ok: false,
        error: makeError("E_UNKNOWN_GATE", "unknown gate " + pyStrRepr(word.text), hint, lineNo, word.col)
      };
    }
    var i = startIdx + 1;
    var qs = [];
    for (var k = 0; k < spec.nQubits; k++) {
      if (k > 0 && i < tokens.length && tokens[i].kind === "COMMA") {
        i++;
      }
      if (i >= tokens.length) {
        return {
          ok: false,
          error: makeError(
            "E_ARITY",
            name + " needs " + spec.nQubits + " qubit operand(s), found " + k,
            usage(spec),
            lineNo,
            i > startIdx ? tokens[i - 1].col + tokens[i - 1].text.length : word.col
          )
        };
      }
      var intRes = readInt(tokens, i);
      if (!intRes) {
        var tok = tokens[i];
        return {
          ok: false,
          error: makeError(
            "E_PARSE",
            "expected a qubit number, found " + pyStrRepr(tok.text),
            "qubits are integers 0 to 3, `" + usageExample(spec) + "`",
            lineNo,
            tok.col
          )
        };
      }
      qs.push(intRes);
      i = intRes.nextIdx;
    }

    if (i < tokens.length && tokens[i].kind === "COMMA") {
      if (i + 1 >= tokens.length) {
        return {
          ok: false,
          error: makeError("E_PARSE", "unexpected ',' at end of line", "remove the trailing comma", lineNo, tokens[i].col)
        };
      }
      i++;
    } else if (spec.nParams > 0 && i < tokens.length && !tokens[i].spaceBefore) {
      var prevTok = tokens[i - 1];
      return {
        ok: false,
        error: makeError(
          "E_PARSE",
          pyStrRepr(prevTok.text) + " and " + pyStrRepr(tokens[i].text) + " are glued together",
          "separate the qubit from the parameter with a space or comma",
          lineNo,
          tokens[i].col
        )
      };
    }

    var rest = tokens.slice(i);
    var chunks = [];
    if (spec.nParams === 0) {
      if (rest.length > 0) {
        return {
          ok: false,
          error: makeError(
            "E_ARITY",
            name + " needs " + spec.nQubits + " qubit operand(s), found extra operands",
            usage(spec),
            lineNo,
            rest[0].col
          )
        };
      }
    } else {
      var splitRes = splitParams(rest, lineNo);
      if (!splitRes.ok) return splitRes;
      chunks = splitRes.chunks;
      if (chunks.length !== spec.nParams) {
        var errCol = chunks.length > spec.nParams && chunks[spec.nParams].tokens.length > 0
          ? chunks[spec.nParams].tokens[0].col
          : (rest.length > 0 ? rest[rest.length - 1].col : word.col);
        return {
          ok: false,
          error: makeError(
            "E_ARITY",
            name + " got " + chunks.length + " parameter(s), expected " + spec.nParams,
            usage(spec),
            lineNo,
            errCol
          )
        };
      }
    }

    for (var qi = 0; qi < qs.length; qi++) {
      var qVal = qs[qi].val;
      var qTok = qs[qi].tok;
      if (qTok.kind === "OP" || qVal < 0 || qVal > 3) {
        return {
          ok: false,
          error: makeError("E_QUBIT_RANGE", "qubit " + qVal + " is out of range", "qubits are numbered 0 to 3", lineNo, qTok.col)
        };
      }
    }

    var seenQ = {};
    for (var dj = 0; dj < qs.length; dj++) {
      var qv = qs[dj].val;
      var qt2 = qs[dj].tok;
      if (seenQ[qv]) {
        return {
          ok: false,
          error: makeError(
            "E_DUP_QUBIT",
            name + " uses the same qubit twice",
            "use a different qubit for each operand",
            lineNo,
            qt2.col
          )
        };
      }
      seenQ[qv] = true;
    }

    var parsedParams = [];
    for (var ci = 0; ci < chunks.length; ci++) {
      var evalRes = evaluateExpr(chunks[ci].tokens, lineNo, chunks[ci].endCol);
      if (!evalRes.ok) return evalRes;
      parsedParams.push(evalRes.val);
    }

    var qubitIndices = qs.map(function (item) { return item.val; });
    return {
      ok: true,
      ins: {
        op: name,
        qubits: qubitIndices,
        params: parsedParams,
        cbit: null,
        cond: cond,
        line: lineNo,
        rawText: stripLine(code)
      }
    };
  }

  function parseLine(rawLine, lineNo) {
    var hashIdx = rawLine.indexOf("#");
    var code = hashIdx >= 0 ? rawLine.slice(0, hashIdx) : rawLine;
    var tokRes = tokenize(code, lineNo);
    if (!tokRes.ok) return tokRes;
    var tokens = tokRes.tokens;
    if (tokens.length === 0) return { ok: true, ins: null };
    var first = tokens[0];
    if (first.kind !== "WORD") {
      return {
        ok: false,
        error: makeError(
          "E_PARSE",
          "a statement must start with a gate or keyword, found " + pyStrRepr(first.text),
          "start the line with a gate such as `H 0`, or MEASURE, RESET, BARRIER, IF",
          lineNo,
          first.col
        )
      };
    }
    var kw = first.text.toUpperCase();
    if (kw === "BARRIER") {
      if (tokens.length > 1) {
        return {
          ok: false,
          error: makeError("E_PARSE", "BARRIER takes no operands", "write just `BARRIER`", lineNo, tokens[1].col)
        };
      }
      return {
        ok: true,
        ins: { op: "BARRIER", qubits: [], params: [], cbit: null, cond: null, line: lineNo, rawText: stripLine(code) }
      };
    }
    if (kw === "RESET") return parseReset(tokens, lineNo, code);
    if (kw === "MEASURE") return parseMeasure(tokens, lineNo, code);
    if (kw === "IF") return parseIf(tokens, lineNo, code);
    return parseGate(tokens, 0, null, lineNo, code);
  }

  /* ---------- Simulator ---------- */

  function makeFrame(m, ins, text, measured, skipped, line) {
    var amps = [];
    for (var k = 0; k < DIM; k++) {
      amps.push([round6(m.state[k].re), round6(m.state[k].im)]);
    }
    var probs = [];
    var rawProbs = probabilities(m.state);
    for (var p = 0; p < DIM; p++) {
      probs.push(round6(rawProbs[p]));
    }
    return {
      amps: amps,
      cbits: m.cbits.slice(),
      line: line,
      measured: measured.slice(),
      op: ins ? ins.op : null,
      params: ins ? ins.params.slice() : [],
      probs: probs,
      qubits: ins ? ins.qubits.slice() : [],
      skipped: !!skipped,
      text: text
    };
  }

  function simulate(source, opts) {
    opts = opts || {};
    var shots = opts.shots !== undefined ? opts.shots : 256;
    if (typeof shots !== "number" || !Number.isInteger(shots) || shots < 1 || shots > 100000) {
      return {
        ok: false,
        error: makeError("E_SHOTS", "shots must be an integer in 1..100000, got " + shots, "choose 1 to 100000", 1, 1)
      };
    }
    var seed = opts.seed !== undefined ? opts.seed : 7;
    var name = opts.name || "sandbox";
    var title = opts.title || "Live Sandbox";
    var problem = opts.problem !== undefined ? String(opts.problem) : "";
    var src = source !== undefined && source !== null ? String(source) : "";

    var lines = splitLines(src);
    var instructions = [];
    for (var li = 0; li < lines.length; li++) {
      var pRes = parseLine(lines[li], li + 1);
      if (!pRes.ok) return pRes;
      if (pRes.ins) instructions.push(pRes.ins);
    }

    var m = { state: zeroState(), cbits: [0, 0, 0, 0] };
    var rng = createPyRandom(seed);
    var frames = [makeFrame(m, null, "start", [], false, 0)];

    for (var i = 0; i < instructions.length; i++) {
      var ins = instructions[i];
      var skipped = false;
      if (ins.cond) {
        var condCbit = ins.cond[0];
        var condVal = ins.cond[1];
        if (m.cbits[condCbit] !== condVal) {
          skipped = true;
        }
      }

      var measuredEvents = [];
      if (ins.op === "BARRIER") {
        // no-op
      } else if (ins.op === "MEASURE") {
        if (ins.cbit === null) {
          // MEASURE ALL
          for (var q = 0; q < NUM_QUBITS; q++) {
            var mResAll = measure(m.state, q, rng);
            m.cbits[q] = mResAll.outcome;
            m.state = mResAll.state;
            measuredEvents.push({ bit: mResAll.outcome, cbit: q, qubit: q });
          }
        } else {
          var mRes = measure(m.state, ins.qubits[0], rng);
          m.cbits[ins.cbit] = mRes.outcome;
          m.state = mRes.state;
          measuredEvents.push({ bit: mRes.outcome, cbit: ins.cbit, qubit: ins.qubits[0] });
        }
      } else if (ins.op === "RESET") {
        m.state = reset(m.state, ins.qubits[0], rng);
      } else {
        // Gate
        if (!skipped) {
          m.state = applyGate(m.state, ins.op, ins.qubits, ins.params);
        }
      }

      frames.push(makeFrame(m, ins, ins.rawText, measuredEvents, skipped, ins.line));
    }

    // Dynamic vs static run semantics for shots
    var hasMeasure = instructions.some(function (inItem) { return inItem.op === "MEASURE"; });
    var isDynamic = instructions.some(function (inItem) {
      return inItem.op === "MEASURE" || inItem.op === "RESET" || inItem.cond !== null;
    });

    var counts = {};
    if (!isDynamic) {
      counts = sample(m.state, shots, rng);
    } else {
      // Find index of first dynamic instruction
      var firstDyn = 0;
      while (
        firstDyn < instructions.length &&
        instructions[firstDyn].cond === null &&
        instructions[firstDyn].op !== "MEASURE" &&
        instructions[firstDyn].op !== "RESET"
      ) {
        firstDyn++;
      }
      var staticPrefix = instructions.slice(0, firstDyn);
      var dynamicSuffix = instructions.slice(firstDyn);

      var baseM = { state: zeroState(), cbits: [0, 0, 0, 0] };
      for (var sp = 0; sp < staticPrefix.length; sp++) {
        var spIns = staticPrefix[sp];
        if (spIns.op === "BARRIER") continue;
        baseM.state = applyGate(baseM.state, spIns.op, spIns.qubits, spIns.params);
      }

      var shotRng = createPyRandom(seed);
      // Run each shot
      for (var s = 0; s < shots; s++) {
        var shotM = { state: cloneState(baseM.state), cbits: [0, 0, 0, 0] };
        for (var di = 0; di < dynamicSuffix.length; di++) {
          var dIns = dynamicSuffix[di];
          var dSkipped = false;
          if (dIns.cond) {
            if (shotM.cbits[dIns.cond[0]] !== dIns.cond[1]) {
              dSkipped = true;
            }
          }
          if (dIns.op === "BARRIER") {
            // no-op
          } else if (dIns.op === "MEASURE") {
            if (dIns.cbit === null) {
              for (var qA = 0; qA < NUM_QUBITS; qA++) {
                var mRA = measure(shotM.state, qA, shotRng);
                shotM.cbits[qA] = mRA.outcome;
                shotM.state = mRA.state;
              }
            } else {
              var mR = measure(shotM.state, dIns.qubits[0], shotRng);
              shotM.cbits[dIns.cbit] = mR.outcome;
              shotM.state = mR.state;
            }
          } else if (dIns.op === "RESET") {
            shotM.state = reset(shotM.state, dIns.qubits[0], shotRng);
          } else {
            if (!dSkipped) {
              shotM.state = applyGate(shotM.state, dIns.op, dIns.qubits, dIns.params);
            }
          }
        }

        var key = "";
        if (hasMeasure) {
          key = String(shotM.cbits[3]) + String(shotM.cbits[2]) + String(shotM.cbits[1]) + String(shotM.cbits[0]);
        } else {
          var singleSample = sample(shotM.state, 1, shotRng);
          key = Object.keys(singleSample)[0] || "0000";
        }
        counts[key] = (counts[key] || 0) + 1;
      }

      var sortedCounts = {};
      Object.keys(counts).sort().forEach(function (k) {
        sortedCounts[k] = counts[k];
      });
      counts = sortedCounts;
    }

    var program = {
      name: name,
      kind: "sandbox",
      title: title,
      problem: problem,
      source: src,
      shots: shots,
      counts: counts,
      measured: hasMeasure,
      frames: frames
    };

    return { ok: true, program: program };
  }

  /* ---------- DOM helper ---------- */

  function h(tag, cls, text) {
    if (typeof document === "undefined") return null;
    var el = document.createElement(tag);
    if (cls) el.className = cls;
    if (text !== undefined) el.textContent = text;
    return el;
  }

  function getGuide() {
    return (typeof root !== "undefined" && root.QSimGuide) ||
           (typeof globalThis !== "undefined" && globalThis.QSimGuide) ||
           (typeof window !== "undefined" && window.QSimGuide) ||
           null;
  }

  function stopChildPlayer(el) {
    var prev = el && el.__qsbPlayerEl && el.__qsbPlayerEl.__qsimPlayer;
    if (prev && typeof prev.stop === "function") {
      try { prev.stop(); } catch (e) { /* ignore */ }
    }
    var prevEx = el && el.__qexPlayerEl && el.__qexPlayerEl.__qsimPlayer;
    if (prevEx && typeof prevEx.stop === "function") {
      try { prevEx.stop(); } catch (e2) { /* ignore */ }
    }
  }

  /* A failed playground run must leave no old result available to play.  Do
   * this locally rather than mounting an invalid program: the player uses an
   * invalid mount to render an "unknown program" message, whereas a syntax
   * error belongs in the playground diagnostic alone. */
  function clearChildPlayer(playerEl) {
    if (!playerEl) return;
    var player = playerEl.__qsimPlayer;
    if (player && typeof player.stop === "function") {
      try { player.stop(); } catch (e) { /* ignore cleanup failures */ }
    }
    try { delete playerEl.__qsimPlayer; } catch (e2) { playerEl.__qsimPlayer = null; }
    playerEl.textContent = "";
  }

  /* ---------- UI: mountPlayground ---------- */

  function mountPlayground(el, initialSource, opts) {
    if (typeof document === "undefined" || !el) return null;
    opts = opts || {};
    stopChildPlayer(el);
    var dataSrc = el.getAttribute ? el.getAttribute("data-source") : null;
    var initial = initialSource !== undefined ? String(initialSource) :
                  (dataSrc || (el.textContent && el.textContent.trim()) || "H 0\nCX 0 1");
    el.textContent = "";

    var editor = h("textarea", "qsb-editor");
    editor.value = initial;
    editor.setAttribute("spellcheck", "false");
    editor.setAttribute("aria-label", "quantum program editor");

    var toolbar = h("div", "qsb-toolbar");
    var runBtn = h("button", "qsb-run-btn", "Run");
    runBtn.type = "button";
    var resetBtn = h("button", "qsb-reset-btn", "Reset code");
    resetBtn.type = "button";
    toolbar.appendChild(runBtn);
    toolbar.appendChild(resetBtn);

    var errPre = h("pre", "qsb-error", "");
    errPre.style.display = "none";
    errPre.setAttribute("role", "alert");
    errPre.setAttribute("aria-live", "assertive");

    var playerDiv = h("div", "qsim-player");
    el.__qsbPlayerEl = playerDiv;

    el.appendChild(editor);
    el.appendChild(toolbar);
    el.appendChild(errPre);
    el.appendChild(playerDiv);

    var lastRes = null;

    function run() {
      var src = editor.value;
      var simOpts = {
        shots: opts.shots !== undefined ? opts.shots : 256,
        seed: opts.seed !== undefined ? opts.seed : 7,
        name: opts.name || "playground",
        title: opts.title || "Live Playground",
        problem: opts.problem || ""
      };
      var res = simulate(src, simOpts);
      lastRes = res;
      if (ctrl) ctrl.lastResult = res;
      if (res.ok) {
        errPre.textContent = "";
        errPre.style.display = "none";
        var guide = getGuide();
        if (guide && guide.mount) {
          guide.mount(playerDiv, res.program);
        }
      } else {
        clearChildPlayer(playerDiv);
        errPre.textContent = res.error.formatted;
        errPre.style.display = "";
      }
      return res;
    }

    function reset() {
      editor.value = initial;
      return run();
    }

    function setSource(src) {
      editor.value = String(src);
    }

    function getSource() {
      return editor.value;
    }

    runBtn.addEventListener("click", function () { run(); });
    resetBtn.addEventListener("click", function () { reset(); });
    editor.addEventListener("keydown", function (e) {
      if ((e.ctrlKey || e.metaKey) && (e.key === "Enter" || e.keyCode === 13)) {
        if (e.preventDefault) e.preventDefault();
        run();
      }
    });

    var ctrl = {
      run: run,
      reset: reset,
      setSource: setSource,
      getSource: getSource,
      lastResult: null
    };

    run();
    el.__qsbController = ctrl;
    return ctrl;
  }

  /* ---------- UI: mountExplorer ---------- */

  function mountExplorer(el, opts) {
    if (typeof document === "undefined" || !el) return null;
    opts = opts || {};
    stopChildPlayer(el);
    el.textContent = "";

    var activeTarget = 0;
    var activeCtrl = 1;
    var lines = [];

    // Qubit selector (target + control)
    var qubitsPane = h("div", "qex-qubits");
    qubitsPane.setAttribute("aria-label", "Target and control qubit selection");
    var targetLabel = h("span", "qex-label", "Target:");
    qubitsPane.appendChild(targetLabel);
    var qubitBtns = [];
    for (var q = 0; q < NUM_QUBITS; q++) {
      (function (qi) {
        var btn = h("button", "qex-qubit-btn", "q" + qi);
        btn.type = "button";
        btn.setAttribute("data-qubit", String(qi));
        btn.setAttribute("data-role", "target");
        btn.classList.toggle("is-active", qi === activeTarget);
        btn.addEventListener("click", function () {
          if (qi === activeCtrl) {
            activeCtrl = activeTarget;
          }
          activeTarget = qi;
          updateQubitButtons();
        });
        qubitsPane.appendChild(btn);
        qubitBtns.push(btn);
      })(q);
    }

    var ctrlLabel = h("span", "qex-label", "Control:");
    qubitsPane.appendChild(ctrlLabel);
    var ctrlBtns = [];
    for (var cq = 0; cq < NUM_QUBITS; cq++) {
      (function (ci) {
        var cBtn = h("button", "qex-qubit-btn qex-ctrl-btn", "q" + ci);
        cBtn.type = "button";
        cBtn.setAttribute("data-qubit", String(ci));
        cBtn.setAttribute("data-role", "control");
        cBtn.classList.toggle("is-active", ci === activeCtrl);
        cBtn.addEventListener("click", function () {
          if (ci === activeTarget) {
            activeTarget = activeCtrl;
          }
          activeCtrl = ci;
          updateQubitButtons();
        });
        qubitsPane.appendChild(cBtn);
        ctrlBtns.push(cBtn);
      })(cq);
    }

    function updateQubitButtons() {
      for (var qi = 0; qi < qubitBtns.length; qi++) {
        qubitBtns[qi].classList.toggle("is-active", qi === activeTarget);
      }
      for (var ci = 0; ci < ctrlBtns.length; ci++) {
        ctrlBtns[ci].classList.toggle("is-active", ci === activeCtrl);
      }
    }

    // Gate buttons pad
    var gatesPane = h("div", "qex-gates");
    gatesPane.setAttribute("aria-label", "Quantum gates");
    var gateDefs = [
      { label: "H", fn: function () { return "H " + activeTarget; } },
      { label: "X", fn: function () { return "X " + activeTarget; } },
      { label: "Y", fn: function () { return "Y " + activeTarget; } },
      { label: "Z", fn: function () { return "Z " + activeTarget; } },
      { label: "S", fn: function () { return "S " + activeTarget; } },
      { label: "T", fn: function () { return "T " + activeTarget; } },
      { label: "RX(pi/2)", fn: function () { return "RX " + activeTarget + " pi/2"; } },
      { label: "RY(pi/2)", fn: function () { return "RY " + activeTarget + " pi/2"; } },
      {
        label: "CX",
        fn: function () {
          var c = activeCtrl === activeTarget ? (activeTarget + 1) % NUM_QUBITS : activeCtrl;
          return "CX " + c + " " + activeTarget;
        }
      },
      {
        label: "CZ",
        fn: function () {
          var c = activeCtrl === activeTarget ? (activeTarget + 1) % NUM_QUBITS : activeCtrl;
          return "CZ " + c + " " + activeTarget;
        }
      },
      {
        label: "SWAP",
        fn: function () {
          var c = activeCtrl === activeTarget ? (activeTarget + 1) % NUM_QUBITS : activeCtrl;
          return "SWAP " + c + " " + activeTarget;
        }
      },
      { label: "MEASURE ALL", fn: function () { return "MEASURE ALL"; } }
    ];

    gateDefs.forEach(function (def) {
      var gBtn = h("button", "qex-gate-btn", def.label);
      gBtn.type = "button";
      gBtn.addEventListener("click", function () {
        var line = def.fn();
        applyLine(line);
      });
      gatesPane.appendChild(gBtn);
    });

    // Actions (Undo / Clear)
    var actionsPane = h("div", "qex-actions");
    var undoBtn = h("button", "qex-undo-btn", "Undo");
    undoBtn.type = "button";
    var clearBtn = h("button", "qex-clear-btn", "Clear");
    clearBtn.type = "button";
    actionsPane.appendChild(undoBtn);
    actionsPane.appendChild(clearBtn);

    var toolbar = h("div", "qex-toolbar");
    toolbar.appendChild(qubitsPane);
    toolbar.appendChild(gatesPane);
    toolbar.appendChild(actionsPane);

    // Live program display
    var progPre = h("pre", "qex-program", "");
    progPre.setAttribute("aria-label", "circuit program");

    // Live player
    var playerDiv = h("div", "qsim-player");
    el.__qexPlayerEl = playerDiv;

    el.appendChild(toolbar);
    el.appendChild(progPre);
    el.appendChild(playerDiv);

    function syncProgram() {
      var src = lines.join("\n");
      progPre.textContent = src;
      var simOpts = {
        shots: opts.shots !== undefined ? opts.shots : 256,
        seed: opts.seed !== undefined ? opts.seed : 7,
        name: opts.name || "explorer",
        title: opts.title || "Gate Explorer"
      };
      var res = simulate(src, simOpts);
      if (res.ok) {
        var guide = getGuide();
        if (guide && guide.mount) {
          var p = guide.mount(playerDiv, res.program);
          if (p && typeof p.go === "function") {
            p.go(res.program.frames.length - 1);
          }
        }
      }
    }

    function applyLine(line) {
      if (typeof line === "string" && line.trim()) {
        lines.push(line.trim());
        syncProgram();
      }
    }

    function undo() {
      if (lines.length > 0) {
        lines.pop();
        syncProgram();
      }
    }

    function clear() {
      lines = [];
      syncProgram();
    }

    function getSource() {
      return lines.join("\n");
    }

    undoBtn.addEventListener("click", function () { undo(); });
    clearBtn.addEventListener("click", function () { clear(); });

    syncProgram();

    var ctrl = {
      apply: applyLine,
      undo: undo,
      clear: clear,
      getSource: getSource
    };
    el.__qexController = ctrl;
    return ctrl;
  }

  /* ---------- autoMount ---------- */

  function autoMount(rootEl) {
    var doc = rootEl || (typeof document !== "undefined" ? document : null);
    if (!doc || !doc.querySelectorAll) return [];
    var mounted = [];
    var pgs = doc.querySelectorAll(".qsim-playground, [data-sandbox]");
    for (var i = 0; i < pgs.length; i++) {
      if (!pgs[i].__qsbController && !(pgs[i].querySelector && pgs[i].querySelector(".qsb-editor"))) {
        var ctrl = mountPlayground(pgs[i]);
        if (ctrl) mounted.push(ctrl);
      }
    }
    var exps = doc.querySelectorAll(".qsim-explorer");
    for (var j = 0; j < exps.length; j++) {
      if (!exps[j].__qexController && !(exps[j].querySelector && exps[j].querySelector(".qex-qubits"))) {
        var expCtrl = mountExplorer(exps[j]);
        if (expCtrl) mounted.push(expCtrl);
      }
    }
    return mounted;
  }

  /* ---------- exports & initialization ---------- */

  var api = {
    GATES: GATES,
    simulate: simulate,
    mountPlayground: mountPlayground,
    mountExplorer: mountExplorer,
    autoMount: autoMount
  };

  root.QSimSandbox = api;
  if (typeof window !== "undefined") {
    window.QSimSandbox = api;
  }

  if (typeof document !== "undefined" && typeof window !== "undefined" && document.addEventListener) {
    var start = function () { autoMount(document); };
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", start);
    } else {
      start();
    }
  }
})(typeof globalThis !== "undefined" ? globalThis : this);
