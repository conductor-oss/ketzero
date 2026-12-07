/* qsim4 guide: animation player. Classic script (no modules): works on file://, no dependencies.
 * Defines globalThis.QSimGuide = {ket, barModel, cregText, mount, autoMount}.
 * Safe to load without a DOM (Node vm): nothing here touches document/window at load time
 * except behind typeof checks. */
(function (root) {
  "use strict";

  var STEP_MS = 900;
  var NUM_QUBITS = 4;
  var DIM = 16;

  /* ---------- pure helpers (no DOM) ---------- */

  function ket(k) {
    var s = "";
    for (var b = NUM_QUBITS - 1; b >= 0; b--) s += (k >> b) & 1;
    return "|" + s + ">";
  }

  function barModel(frame) {
    var amps = (frame && frame.amps) || [];
    var probs = (frame && frame.probs) || [];
    var out = [];
    for (var i = 0; i < DIM; i++) {
      var a = amps[i] || [0, 0];
      var re = +a[0] || 0;
      var im = +a[1] || 0;
      var p = 0;
      if (probs[i] !== undefined) {
        p = +probs[i];
      } else {
        p = re * re + im * im;
      }
      if (isNaN(p) || !isFinite(p) || p <= 0) {
        p = 0;
      }
      if (Object.is(p, -0) || p === 0) {
        p = 0;
      }
      var deg = 0;
      if (p >= 1e-12) {
        deg = (Math.atan2(im, re) * 180) / Math.PI;
        if (deg < 0) deg += 360;
        deg = Math.round(deg * 10) / 10;
        if (deg >= 360 || deg === 0) deg = 0; /* also folds -0 into 0 */
      }
      out.push({ index: i, label: ket(i), prob: p, phaseDeg: deg });
    }
    return out;
  }

  function cregText(cbits) {
    var c = cbits || [0, 0, 0, 0];
    return "c3c2c1c0 = " + c[3] + c[2] + c[1] + c[0];
  }

  function pct(p) {
    return (Math.round(p * 1000) / 10).toFixed(1) + "%";
  }

  function captionFor(frame, idx) {
    if (!frame) return "";
    if (idx === 0) return "start: all four qubits in |0000>";
    var parts = [frame.text];
    if (frame.skipped) parts.push("skipped: condition false");
    var m = frame.measured || [];
    for (var i = 0; i < m.length; i++) {
      parts.push("measured qubit " + m[i].qubit + " -> bit " + m[i].bit);
    }
    return parts.join(" — ");
  }

  /* ---------- DOM ---------- */

  function h(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }

  function stopPrev(el) {
    if (el && el.__qsimKeyHandler) {
      el.__qsimKeyHandler = null;
    }
    var prev = el && el.__qsimPlayer;
    if (prev) {
      try { prev.stop(); } catch (e) { /* ignore */ }
      try { delete el.__qsimPlayer; } catch (e2) { el.__qsimPlayer = null; }
    }
  }

  function mount(el, program) {
    if (typeof document === "undefined" || !el) return null;
    stopPrev(el);
    el.textContent = "";
    if (!program || !program.frames || !program.frames.length) {
      el.textContent = "unknown program " + ((el.getAttribute && el.getAttribute("data-program")) || "");
      return null;
    }
    var frames = program.frames;
    var last = frames.length - 1;
    var idx = 0;
    var timer = null;
    var selectedBasis = null;

    el.classList.add("qsim-player-ready");
    var reducedMotion = !!(typeof window !== "undefined" && window.matchMedia &&
        window.matchMedia("(prefers-reduced-motion: reduce)").matches);
    el.classList.toggle("reduced-motion", !!reducedMotion);

    el.setAttribute("tabindex", "0");

    /* Map lines to frames for clickable source lines */
    var lineToFrames = Object.create(null);
    for (var fIdx = 1; fIdx < frames.length; fIdx++) {
      var lno = frames[fIdx].line;
      if (lno > 0) {
        if (!lineToFrames[lno]) lineToFrames[lno] = [];
        lineToFrames[lno].push(fIdx);
      }
    }

    /* source listing */
    var code = h("div", "qp-source");
    code.setAttribute("aria-label", "program source");
    var SEP = "\\r\\n|[\\n\\r\\v\\f\\x1c\\x1d\\x1e\\x85\\u2028\\u2029]";
    var srcLines = String(program.source || "").replace(new RegExp("(" + SEP + ")$"), "").split(new RegExp(SEP));
    var lineEls = [];
    srcLines.forEach(function (t, i) {
      var lineNo = i + 1;
      var row = h("div", "qp-line");
      row.appendChild(h("span", "qp-lno", String(lineNo)));
      row.appendChild(h("span", "qp-code", t === "" ? " " : t));
      if (lineToFrames[lineNo] && lineToFrames[lineNo].length > 0) {
        row.classList.add("qp-clickable");
        row.setAttribute("data-line", String(lineNo));
        (function (matching) {
          row.addEventListener("click", function () {
            stop();
            var curPos = matching.indexOf(idx);
            var nextFrame = curPos >= 0 ? matching[(curPos + 1) % matching.length] : matching[0];
            go(nextFrame);
          });
        })(lineToFrames[lineNo]);
      }
      code.appendChild(row);
      lineEls[lineNo] = row;
    });

    /* qubit wires */
    var wires = h("div", "qp-wires");
    var wireEls = [];
    for (var q = NUM_QUBITS - 1; q >= 0; q--) {
      var w = h("div", "qp-wire");
      w.appendChild(h("span", "qp-wire-label", "q" + q));
      w.appendChild(h("span", "qp-wire-line"));
      wires.appendChild(w);
      wireEls[q] = w;
    }

    var creg = h("div", "qp-creg");
    var top = h("div", "qp-top");
    top.appendChild(code);
    var side = h("div", "qp-side");
    side.appendChild(wires);
    side.appendChild(creg);
    top.appendChild(side);

    /* timeline frame scrubber */
    var scrubber = h("div", "qp-scrubber");
    var dotEls = [];
    for (var sIdx = 0; sIdx < frames.length; sIdx++) {
      var dot = h("span", "qp-dot");
      dot.textContent = "";
      dot.setAttribute("data-frame", String(sIdx));
      var fr = frames[sIdx];
      var dotTitle = (sIdx === 0 ? "start" : String(fr.text || "")).replace(/\r/g, "");
      dot.title = dotTitle;
      (function (targetIdx) {
        dot.addEventListener("click", function () {
          stop();
          go(targetIdx);
        });
      })(sIdx);
      scrubber.appendChild(dot);
      dotEls.push(dot);
    }

    /* amplitude bars */
    var barsBox = h("div", "qp-bars");
    barsBox.setAttribute("role", "img");
    barsBox.setAttribute("aria-label", "probability of each of the 16 basis states; colour shows phase");
    var barEls = [];
    for (var k = 0; k < DIM; k++) {
      var col = h("div", "qp-col");
      var track = h("div", "qp-track");
      var bar = h("div", "qp-bar");
      track.appendChild(bar);
      var pctEl = h("div", "qp-pct", "");
      col.appendChild(pctEl);
      col.appendChild(track);
      var ketEl = h("div", "qp-ket", ket(k));
      col.appendChild(ketEl);
      barsBox.appendChild(col);
      barEls.push({ col: col, bar: bar, pct: pctEl });

      (function (basisIndex) {
        col.addEventListener("click", function () {
          selectedBasis = selectedBasis === basisIndex ? null : basisIndex;
          render();
        });
      })(k);
    }

    /* amplitude inspector */
    var barsPane = h("div", "qp-bars-pane");
    var inspector = h("div", "qp-inspector");
    barsPane.appendChild(inspector);

    var caption = h("div", "qp-caption");
    caption.setAttribute("aria-live", "polite");
    var hist = h("div", "qp-hist");

    /* controls */
    var controls = h("div", "qp-controls");
    var bBack = h("button", "qp-btn", "Back");
    var bPlay = h("button", "qp-btn", "Play");
    var bStep = h("button", "qp-btn", "Step");
    var bReset = h("button", "qp-btn", "Reset");
    [bBack, bPlay, bStep, bReset].forEach(function (b) {
      b.type = "button";
      controls.appendChild(b);
    });
    bPlay.setAttribute("aria-pressed", "false");
    var counter = h("span", "qp-counter", "");
    controls.appendChild(counter);

    el.appendChild(top);
    el.appendChild(scrubber);
    el.appendChild(barsBox);
    el.appendChild(barsPane);
    el.appendChild(caption);
    el.appendChild(controls);
    el.appendChild(hist);

    function renderHist() {
      hist.textContent = "";
      if (idx !== last) {
        hist.style.display = "none";
        return;
      }
      hist.style.display = "";
      var counts = program.counts || {};
      var keys = Object.keys(counts).sort();
      var shots = program.shots || 0;
      var kind = program.measured ? "classical register c3c2c1c0" : "final-state sample q3q2q1q0";
      hist.appendChild(h("div", "qp-hist-title", "Result of " + shots + " shots (" + kind + ")"));
      var mx = 1;
      keys.forEach(function (key) { if (counts[key] > mx) mx = counts[key]; });
      keys.forEach(function (key) {
        var row = h("div", "qp-hist-row");
        row.appendChild(h("span", "qp-hist-key", key));
        var tr = h("span", "qp-hist-track");
        var b = h("span", "qp-hist-bar");
        b.style.width = (100 * counts[key] / mx).toFixed(1) + "%";
        tr.appendChild(b);
        row.appendChild(tr);
        row.appendChild(h("span", "qp-hist-val", counts[key] + " (" + pct(shots ? counts[key] / shots : 0) + ")"));
        hist.appendChild(row);
      });
    }

    function renderInspector(f, model) {
      inspector.textContent = "";
      if (selectedBasis !== null) {
        var selModel = model[selectedBasis];
        var a = (f && f.amps && f.amps[selectedBasis]) || [0, 0];
        var re = +a[0] || 0;
        var im = +a[1] || 0;
        if (Math.abs(re) < 1e-12) re = 0;
        if (Math.abs(im) < 1e-12) im = 0;
        var reSign = re >= 0 ? "+" : "";
        var imSign = im >= 0 ? "+" : "";
        var ampStr = reSign + re.toFixed(6) + imSign + im.toFixed(6) + "i";
        var probStr = pct(selModel.prob) + " (" + selModel.prob.toFixed(4) + ")";
        var phaseStr = selModel.phaseDeg + "°";

        inspector.appendChild(h("span", "qp-insp-label", "State: "));
        inspector.appendChild(h("span", "qp-insp-ket", selModel.label));
        inspector.appendChild(h("span", "qp-insp-amp", "  amp: " + ampStr));
        inspector.appendChild(h("span", "qp-insp-prob", "  p=" + probStr));
        inspector.appendChild(h("span", "qp-insp-phase", "  phase: " + phaseStr));
      } else {
        var active = [];
        for (var k = 0; k < DIM; k++) {
          if (model[k].prob >= 1e-6) {
            active.push(model[k]);
          }
        }
        inspector.appendChild(h("span", "qp-insp-label", "Active states: "));
        if (active.length === 0) {
          inspector.appendChild(h("span", "qp-insp-item", "|0000> (100.0%)"));
        } else {
          for (var ai = 0; ai < active.length; ai++) {
            if (ai > 0) {
              inspector.appendChild(h("span", "qp-insp-sep", "  "));
            }
            inspector.appendChild(h("span", "qp-insp-item", active[ai].label + " (" + pct(active[ai].prob) + ")"));
          }
        }
      }
    }

    function render() {
      var f = frames[idx];
      var model = barModel(f);
      for (var i = 0; i < DIM; i++) {
        var m = model[i];
        var be = barEls[i];
        be.bar.style.height = (m.prob * 100).toFixed(2) + "%";
        be.bar.style.background = "hsl(" + m.phaseDeg + ", 70%, 50%)";
        be.bar.title = m.label + "  p=" + m.prob.toFixed(4) + "  phase " + m.phaseDeg + "°";
        be.pct.textContent = m.prob >= 0.0005 ? pct(m.prob) : "";
        be.col.classList.toggle("qp-on", !!(m.prob >= 1e-6));
        be.col.classList.toggle("qp-selected", !!(selectedBasis === i));
      }
      for (var d = 0; d < dotEls.length; d++) {
        dotEls[d].classList.toggle("qp-dot-active", !!(d === idx));
        dotEls[d].classList.toggle("qp-dot-past", !!(d < idx));
      }
      for (var li = 1; li < lineEls.length; li++) {
        if (lineEls[li]) {
          lineEls[li].classList.toggle("qp-current", !!(idx > 0 && li === f.line));
        }
      }
      var touched = idx > 0 && !f.skipped ? f.qubits || [] : [];
      var near = idx > 0 ? f.qubits || [] : [];
      for (var wq = 0; wq < NUM_QUBITS; wq++) {
        wireEls[wq].classList.toggle("qp-active", !!(touched.indexOf(wq) >= 0));
        wireEls[wq].classList.toggle("qp-skipped", !!(near.indexOf(wq) >= 0 && f.skipped));
      }
      creg.textContent = cregText(f.cbits);
      caption.textContent = captionFor(f, idx);
      counter.textContent = "step " + idx + " / " + last;
      bBack.disabled = idx === 0;
      bStep.disabled = idx === last;
      renderInspector(f, model);
      renderHist();
    }

    function setPlaying(playing) {
      bPlay.textContent = playing ? "Pause" : "Play";
      bPlay.setAttribute("aria-pressed", playing ? "true" : "false");
    }
    function stop() {
      if (timer !== null) {
        clearInterval(timer);
        timer = null;
      }
      setPlaying(false);
    }
    function go(i) {
      idx = Math.max(0, Math.min(last, i));
      render();
    }
    function tick() {
      if (idx >= last) {
        stop();
        return;
      }
      go(idx + 1);
      if (idx >= last) stop();
    }

    function togglePlay() {
      if (timer !== null) {
        stop();
        return;
      }
      if (idx >= last) go(0);
      if (last === 0) return;
      setPlaying(true);
      timer = setInterval(tick, STEP_MS);
    }

    bBack.addEventListener("click", function () { stop(); go(idx - 1); });
    bStep.addEventListener("click", function () { stop(); go(idx + 1); });
    bReset.addEventListener("click", function () { stop(); go(0); });
    bPlay.addEventListener("click", togglePlay);

    el.__qsimKeyHandler = function (ev) {
      var tgt = ev && ev.target;
      var tag = tgt && tgt.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      var key = ev && (ev.key || ev.code);
      if (key === "ArrowRight") {
        if (ev && typeof ev.preventDefault === "function") ev.preventDefault();
        stop();
        go(idx + 1);
      } else if (key === "ArrowLeft") {
        if (ev && typeof ev.preventDefault === "function") ev.preventDefault();
        stop();
        go(idx - 1);
      } else if (key === " " || key === "Space" || key === "Spacebar") {
        if (tag === "BUTTON") return;
        if (ev && typeof ev.preventDefault === "function") ev.preventDefault();
        togglePlay();
      } else if (key === "Home") {
        if (ev && typeof ev.preventDefault === "function") ev.preventDefault();
        stop();
        go(0);
      }
    };
    if (!el.__qsimKeyBound) {
      el.__qsimKeyBound = true;
      el.addEventListener("keydown", function (ev) {
        if (el.__qsimKeyHandler) el.__qsimKeyHandler(ev);
      });
    }

    render();
    var player = { go: go, stop: stop, frame: function () { return idx; } };
    el.__qsimPlayer = player;
    return player;
  }

  function autoMount(rootEl, traces) {
    if (!rootEl || !rootEl.querySelectorAll) return [];
    var programs = (traces && traces.programs) || {};
    var els = rootEl.querySelectorAll(".qsim-player[data-program]");
    var mounted = [];
    for (var i = 0; i < els.length; i++) {
      var name = els[i].getAttribute("data-program");
      var prog = Object.prototype.hasOwnProperty.call(programs, name) ? programs[name] : null;
      if (!prog) {
        stopPrev(els[i]);
        els[i].textContent = "unknown program " + name;
        continue;
      }
      var p = mount(els[i], prog);
      if (p) mounted.push(p);
    }
    return mounted;
  }

  var api = { ket: ket, barModel: barModel, cregText: cregText, mount: mount, autoMount: autoMount };
  root.QSimGuide = api;

  if (typeof document !== "undefined" && typeof window !== "undefined" && document.addEventListener) {
    var start = function () { autoMount(document, window.QSIM_TRACES); };
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", start);
    } else {
      start();
    }
  }
})(typeof globalThis !== "undefined" ? globalThis : this);
