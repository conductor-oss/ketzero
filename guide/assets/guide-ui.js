/* qsim4 guide: step-by-step stepper, mobile drawer, quizzes, theme toggle, and live code toolbars.
 * Classic script (no ES modules): works over file://, no external dependencies.
 * Defines globalThis.QSimGuideUI = {
 *   initStepper,
 *   initQuizzes,
 *   initTheme,
 *   initCodeEnhancements,
 *   initHubProgress,
 *   initAll
 * }.
 * Safe to load in a DOM-less Node vm (nothing touches document/window at load time).
 */
(function (root) {
  "use strict";

  /* ---------- DOM helper utilities ---------- */

  function hasClass(el, cls) {
    if (!el) return false;
    if (el.classList && typeof el.classList.contains === "function") {
      return el.classList.contains(cls);
    }
    var cn = el.className || "";
    return (" " + cn + " ").indexOf(" " + cls + " ") !== -1;
  }

  function addClass(el, cls) {
    if (!el) return;
    if (el.classList && typeof el.classList.add === "function") {
      el.classList.add(cls);
    } else {
      if (!hasClass(el, cls)) {
        el.className = (el.className ? el.className + " " : "") + cls;
      }
    }
  }

  function removeClass(el, cls) {
    if (!el) return;
    if (el.classList && typeof el.classList.remove === "function") {
      el.classList.remove(cls);
    } else {
      var cn = (" " + (el.className || "") + " ").replace(" " + cls + " ", " ");
      el.className = cn.trim();
    }
  }

  function createEl(doc, tag, cls, text) {
    var e = doc.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined && text !== null) e.textContent = text;
    return e;
  }

  /* Safe storage access (handles file:// security exceptions) */
  function getStorageObj() {
    try {
      if (typeof localStorage !== "undefined" && localStorage) return localStorage;
    } catch (e) {}
    try {
      if (typeof window !== "undefined" && window && window.localStorage) return window.localStorage;
    } catch (e2) {}
    return null;
  }

  function getStored(key) {
    try {
      var st = getStorageObj();
      if (st && typeof st.getItem === "function") {
        return st.getItem(key);
      }
    } catch (e) {}
    return null;
  }

  function setStored(key, val) {
    try {
      var st = getStorageObj();
      if (st && typeof st.setItem === "function") {
        st.setItem(key, String(val));
        return true;
      }
    } catch (e) {}
    return false;
  }

  function removeStored(key) {
    try {
      var st = getStorageObj();
      if (st && typeof st.removeItem === "function") {
        st.removeItem(key);
        return true;
      }
    } catch (e) {}
    return false;
  }

  /* ---------- 1. Theme Management (initTheme) ---------- */

  function initTheme(doc) {
    doc = doc || (typeof document !== "undefined" ? document : null);
    if (!doc || !doc.documentElement) {
      return {
        getTheme: function () { return "light"; },
        setTheme: function () { return "light"; },
        toggle: function () { return "light"; }
      };
    }

    var win = (typeof window !== "undefined" ? window : null) || doc.defaultView || null;
    var savedTheme = getStored("qsim4-theme");
    var activeTheme = "light";

    if (savedTheme === "dark" || savedTheme === "light") {
      activeTheme = savedTheme;
    } else {
      try {
        if (win && win.matchMedia && win.matchMedia("(prefers-color-scheme: dark)").matches) {
          activeTheme = "dark";
        }
      } catch (e) {}
    }

    // Set document attribute
    doc.documentElement.setAttribute("data-theme", activeTheme);

    // Inject or wire theme button inside nav.guide-nav (MUST be a <button>, NEVER an <a> and NEVER nested <nav>)
    var nav = doc.querySelector ? doc.querySelector("nav.guide-nav") : null;
    var themeBtn = null;
    if (nav) {
      themeBtn = nav.querySelector("button[data-action='toggle-theme'], button.guide-theme-btn");
      if (!themeBtn) {
        themeBtn = createEl(doc, "button", "guide-theme-btn");
        themeBtn.type = "button";
        themeBtn.setAttribute("data-action", "toggle-theme");
        nav.appendChild(themeBtn);
      }
      themeBtn.setAttribute("aria-label", "Switch to " + (activeTheme === "dark" ? "light" : "dark") + " mode");
      themeBtn.textContent = activeTheme === "dark" ? "☀️ Light" : "🌙 Dark";
      if (!themeBtn.__themeWired) {
        themeBtn.__themeWired = true;
        themeBtn.addEventListener("click", function () {
          toggle();
        });
      }
    }

    function applyTheme(t) {
      activeTheme = (t === "dark") ? "dark" : "light";
      try {
        doc.documentElement.setAttribute("data-theme", activeTheme);
      } catch (e) {}
      setStored("qsim4-theme", activeTheme);
      if (themeBtn) {
        themeBtn.textContent = activeTheme === "dark" ? "☀️ Light" : "🌙 Dark";
        themeBtn.setAttribute("aria-label", "Switch to " + (activeTheme === "dark" ? "light" : "dark") + " mode");
      }
      return activeTheme;
    }

    function getTheme() {
      var cur = null;
      try {
        cur = doc.documentElement.getAttribute("data-theme");
      } catch (e) {}
      return (cur === "dark") ? "dark" : "light";
    }

    function setTheme(t) {
      return applyTheme(t);
    }

    function toggle() {
      return setTheme(getTheme() === "dark" ? "light" : "dark");
    }

    return {
      getTheme: getTheme,
      setTheme: setTheme,
      toggle: toggle
    };
  }

  /* ---------- 2. Step-by-Step Stepper (initStepper) ---------- */

  function initStepper(mainEl, opts) {
    if (!mainEl || typeof mainEl.getAttribute !== "function") return null;
    var doc = mainEl.ownerDocument || (typeof document !== "undefined" ? document : null);
    if (!doc) return null;

    opts = opts || {};
    var chapter = mainEl.getAttribute("data-guide-chapter") || "concepts";
    var prevPage = mainEl.getAttribute("data-prev-page");
    var nextPage = mainEl.getAttribute("data-next-page");

    // Direct <section id="..."> children (also idempotent if already wrapped in .guide-main-col)
    var mainCol = mainEl.querySelector ? mainEl.querySelector(".guide-main-col") : null;
    var searchParent = mainCol || mainEl;
    var sections = [];
    var children = searchParent.children || [];
    for (var i = 0; i < children.length; i++) {
      var child = children[i];
      if (child && String(child.tagName || "").toUpperCase() === "SECTION" && (child.getAttribute("id") || child.id)) {
        sections.push(child);
      }
    }

    if (sections.length < 2) return null;

    addClass(mainEl, "guide-layout");

    var rail = mainEl.querySelector ? mainEl.querySelector("aside.guide-step-rail") : null;

    if (!mainCol) {
      mainCol = createEl(doc, "div", "guide-main-col");
      var existingChildren = Array.prototype.slice.call(mainEl.children || []);
      for (var ec = 0; ec < existingChildren.length; ec++) {
        if (existingChildren[ec] !== rail) {
          mainCol.appendChild(existingChildren[ec]);
        }
      }
      mainEl.appendChild(mainCol);
    }

    var curIdx = 0;
    var mode = opts.mode === "all" ? "all" : "step";
    var visitedSet = {};

    // Load persisted visited steps
    var rawProg = getStored("qsim4-progress");
    if (rawProg) {
      try {
        var progObj = JSON.parse(rawProg);
        if (progObj && Array.isArray(progObj[chapter])) {
          for (var p = 0; p < progObj[chapter].length; p++) {
            visitedSet[progObj[chapter][p]] = true;
          }
        }
      } catch (e) {}
    }

    // Top progress bar
    var progBar = mainEl.querySelector ? mainEl.querySelector(".guide-progress-bar") : null;
    var statusEl = null;
    var fillEl = null;
    var drawerBtn = null;
    var modeBtn = null;

    if (!progBar) {
      progBar = createEl(doc, "div", "guide-progress-bar");
      statusEl = createEl(doc, "div", "guide-step-status", "Step 1 of " + sections.length);
      var trackEl = createEl(doc, "div", "guide-progress-track");
      fillEl = createEl(doc, "div", "guide-progress-fill");
      trackEl.appendChild(fillEl);

      var actionsEl = createEl(doc, "div", "guide-progress-actions");
      drawerBtn = createEl(doc, "button", "guide-mobile-drawer-btn", "Steps");
      drawerBtn.type = "button";
      drawerBtn.setAttribute("data-action", "toggle-drawer");
      drawerBtn.setAttribute("aria-label", "Toggle steps list drawer");

      modeBtn = createEl(doc, "button", "guide-mode-btn", "All steps");
      modeBtn.type = "button";
      modeBtn.setAttribute("data-action", "toggle-view-mode");
      modeBtn.setAttribute("aria-label", "Toggle between step-by-step and all-steps mode");

      actionsEl.appendChild(drawerBtn);
      actionsEl.appendChild(modeBtn);

      progBar.appendChild(statusEl);
      progBar.appendChild(trackEl);
      progBar.appendChild(actionsEl);

      mainCol.insertBefore(progBar, sections[0]);
    } else {
      statusEl = progBar.querySelector(".guide-step-status");
      fillEl = progBar.querySelector(".guide-progress-fill");
      drawerBtn = progBar.querySelector("[data-action='toggle-drawer'], .guide-mobile-drawer-btn");
      modeBtn = progBar.querySelector("[data-action='toggle-view-mode'], .guide-mode-btn");
    }

    // Sidebar / Drawer (<aside class="guide-step-rail"> - MUST be <aside>, NEVER <nav>)
    var railItems = [];

    if (!rail) {
      rail = createEl(doc, "aside", "guide-step-rail");
      rail.setAttribute("aria-label", "Step navigation sidebar");

      var railHeader = createEl(doc, "div", "guide-rail-header");
      var railTitle = createEl(doc, "div", "guide-step-rail-title", "Contents");
      railHeader.appendChild(railTitle);

      var closeBtn = createEl(doc, "button", "guide-drawer-close-btn", "✕");
      closeBtn.type = "button";
      closeBtn.setAttribute("aria-label", "Close steps drawer");
      railHeader.appendChild(closeBtn);

      rail.appendChild(railHeader);

      var railList = createEl(doc, "div", "guide-step-list");
      for (var sIdx = 0; sIdx < sections.length; sIdx++) {
        var sec = sections[sIdx];
        var sId = sec.getAttribute("id") || sec.id || ("sec-" + sIdx);
        var sTitle = sec.getAttribute("data-step-title");
        if (!sTitle) {
          var h2 = sec.querySelector ? sec.querySelector("h2") : null;
          if (h2) sTitle = h2.textContent;
        }
        if (!sTitle) sTitle = "Step " + (sIdx + 1);

        var itemBtn = createEl(doc, "button", "guide-step-item");
        itemBtn.type = "button";
        itemBtn.setAttribute("data-step-index", String(sIdx));
        itemBtn.setAttribute("data-step-id", sId);
        itemBtn.textContent = (sIdx + 1) + ". " + sTitle;

        if (visitedSet[sId]) {
          addClass(itemBtn, "step-done");
        }

        railList.appendChild(itemBtn);
        railItems.push(itemBtn);
      }
      rail.appendChild(railList);

      mainEl.insertBefore(rail, mainCol);
    } else {
      railItems = Array.prototype.slice.call(rail.querySelectorAll(".guide-step-item"));
      var existingHeader = rail.querySelector ? rail.querySelector(".guide-rail-header") : null;
      if (!existingHeader) {
        existingHeader = createEl(doc, "div", "guide-rail-header");
        var railTitle = createEl(doc, "div", "guide-step-rail-title", "Contents");
        existingHeader.appendChild(railTitle);
        var closeBtn = createEl(doc, "button", "guide-drawer-close-btn", "✕");
        closeBtn.type = "button";
        closeBtn.setAttribute("aria-label", "Close steps drawer");
        existingHeader.appendChild(closeBtn);
        if (rail.firstChild) {
          rail.insertBefore(existingHeader, rail.firstChild);
        } else {
          rail.appendChild(existingHeader);
        }
      } else {
        var closeBtn = existingHeader.querySelector ? existingHeader.querySelector(".guide-drawer-close-btn") : null;
        if (!closeBtn) {
          closeBtn = createEl(doc, "button", "guide-drawer-close-btn", "✕");
          closeBtn.type = "button";
          closeBtn.setAttribute("aria-label", "Close steps drawer");
          existingHeader.appendChild(closeBtn);
        }
      }
    }

    var drawerCloseBtn = rail ? (rail.querySelector ? rail.querySelector(".guide-drawer-close-btn") : null) : null;
    if (drawerCloseBtn && !drawerCloseBtn.__closeWired) {
      drawerCloseBtn.__closeWired = true;
      drawerCloseBtn.addEventListener("click", function () {
        closeDrawer();
      });
    }

    var backdrop = mainEl.querySelector ? mainEl.querySelector(".guide-drawer-backdrop") : null;
    if (!backdrop) {
      backdrop = createEl(doc, "div", "guide-drawer-backdrop");
      backdrop.setAttribute("aria-hidden", "true");
      mainEl.appendChild(backdrop);
    }
    if (backdrop && !backdrop.__backdropWired) {
      backdrop.__backdropWired = true;
      backdrop.addEventListener("click", function () {
        closeDrawer();
      });
    }

    function closeDrawer() {
      removeClass(rail, "drawer-open");
      removeClass(mainEl, "drawer-open");
      if (backdrop) {
        removeClass(backdrop, "drawer-open");
      }
    }

    function openDrawer() {
      addClass(rail, "drawer-open");
      addClass(mainEl, "drawer-open");
      if (backdrop) {
        addClass(backdrop, "drawer-open");
      }
    }

    if (drawerBtn && !drawerBtn.__drawerWired) {
      drawerBtn.__drawerWired = true;
      drawerBtn.addEventListener("click", function () {
        var isOpen = hasClass(rail, "drawer-open") || hasClass(mainEl, "drawer-open");
        if (isOpen) {
          closeDrawer();
        } else {
          openDrawer();
        }
      });
    }

    // Bottom step navigation (.guide-step-nav)
    var stepNav = mainEl.querySelector ? mainEl.querySelector(".guide-step-nav") : null;
    var prevBtn = null;
    var nextBtn = null;
    var crossChapterLink = null;
    var nextLabel = mainEl.getAttribute("data-next-label") || "Next chapter →";

    if (!stepNav) {
      stepNav = createEl(doc, "div", "guide-step-nav");
      prevBtn = createEl(doc, "button", "guide-prev-btn", "← Previous");
      prevBtn.type = "button";
      prevBtn.setAttribute("data-action", "prev-step");
      stepNav.appendChild(prevBtn);

      nextBtn = createEl(doc, "button", "guide-next-btn", "Next →");
      nextBtn.type = "button";
      nextBtn.setAttribute("data-action", "next-step");
      stepNav.appendChild(nextBtn);

      if (nextPage) {
        crossChapterLink = createEl(doc, "a", "guide-next-chapter", nextLabel);
        crossChapterLink.setAttribute("href", nextPage);
        crossChapterLink.style.display = "none";
        stepNav.appendChild(crossChapterLink);
      }

      mainCol.appendChild(stepNav);
    } else {
      prevBtn = stepNav.querySelector("[data-action='prev-step'], .guide-prev-btn");
      nextBtn = stepNav.querySelector("[data-action='next-step'], .guide-next-btn");
      crossChapterLink = stepNav.querySelector("a.guide-next-chapter");
      if (!crossChapterLink && nextPage) {
        crossChapterLink = createEl(doc, "a", "guide-next-chapter", nextLabel);
        crossChapterLink.setAttribute("href", nextPage);
        crossChapterLink.style.display = "none";
        stepNav.appendChild(crossChapterLink);
      } else if (crossChapterLink) {
        if (mainEl.getAttribute("data-next-label") || !crossChapterLink.textContent) {
          crossChapterLink.textContent = nextLabel;
        }
      }
    }

    function markVisited(idx) {
      if (idx < 0 || idx >= sections.length) return;
      var secId = sections[idx].getAttribute("id") || sections[idx].id;
      if (!secId) return;
      visitedSet[secId] = true;
      if (railItems[idx]) {
        addClass(railItems[idx], "step-done");
      }
      try {
        var raw = getStored("qsim4-progress");
        var data = {};
        if (raw) {
          try { data = JSON.parse(raw); } catch (e2) { data = {}; }
        }
        if (!data || typeof data !== "object") data = {};
        var list = Array.isArray(data[chapter]) ? data[chapter] : [];
        if (list.indexOf(secId) === -1) {
          list.push(secId);
        }
        data[chapter] = list;
        setStored("qsim4-progress", JSON.stringify(data));
      } catch (e3) {}
    }

    function pausePlayersInSection(sec) {
      if (!sec) return;
      if (sec.__qsimPlayer && typeof sec.__qsimPlayer.stop === "function") {
        try { sec.__qsimPlayer.stop(); } catch (e) {}
      }
      if (sec.querySelectorAll) {
        try {
          var players = sec.querySelectorAll(".qsim-player");
          for (var pIdx = 0; pIdx < players.length; pIdx++) {
            var p = players[pIdx];
            if (p && p.__qsimPlayer && p.__qsimPlayer.stop) {
              try { p.__qsimPlayer.stop(); } catch (e2) {}
            }
          }
        } catch (e3) {}
      }
    }

    function render() {
      var total = sections.length;
      var isLast = (curIdx >= total - 1);
      var isFirst = (curIdx === 0);

      if (mode === "step") {
        if (modeBtn) modeBtn.textContent = "All steps";
        for (var i = 0; i < sections.length; i++) {
          if (i === curIdx) {
            addClass(sections[i], "step-active");
            removeClass(sections[i], "step-hidden");
          } else {
            removeClass(sections[i], "step-active");
            addClass(sections[i], "step-hidden");
            pausePlayersInSection(sections[i]);
          }
        }
        if (statusEl) {
          statusEl.textContent = "Step " + (curIdx + 1) + " of " + total;
        }
        if (fillEl) {
          var pct = Math.round(((curIdx + 1) / total) * 100);
          fillEl.style.width = pct + "%";
        }
        if (prevBtn) {
          prevBtn.disabled = isFirst;
        }
        if (nextBtn) {
          nextBtn.disabled = isLast;
          nextBtn.style.display = isLast ? "none" : "";
        }
        if (crossChapterLink) {
          crossChapterLink.style.display = isLast ? "" : "none";
        }
      } else {
        // "all" mode
        if (modeBtn) modeBtn.textContent = "Step-by-step";
        for (var j = 0; j < sections.length; j++) {
          addClass(sections[j], "step-active");
          removeClass(sections[j], "step-hidden");
        }
        if (statusEl) {
          statusEl.textContent = "All " + total + " steps";
        }
        if (fillEl) {
          fillEl.style.width = "100%";
        }
        if (prevBtn) {
          prevBtn.disabled = true;
        }
        if (nextBtn) {
          nextBtn.disabled = true;
          nextBtn.style.display = "none";
        }
        if (crossChapterLink) {
          crossChapterLink.style.display = "";
        }
      }

      // Update rail items
      for (var r = 0; r < railItems.length; r++) {
        var rItem = railItems[r];
        if (r === curIdx) {
          addClass(rItem, "is-active");
        } else {
          removeClass(rItem, "is-active");
        }
        var secEl = sections[r];
        var sId = secEl ? (secEl.getAttribute("id") || secEl.id) : "";
        if (sId && visitedSet[sId]) {
          addClass(rItem, "step-done");
        } else {
          removeClass(rItem, "step-done");
        }
      }
    }

    function scrollToTop() {
      var win = (typeof window !== "undefined" ? window : null) || doc.defaultView;
      var rm = false;
      if (win && win.matchMedia) {
        try {
          rm = !!win.matchMedia("(prefers-reduced-motion: reduce)").matches;
        } catch (e) {}
      }
      var behavior = rm ? "auto" : "smooth";
      try {
        if (progBar && typeof progBar.scrollIntoView === "function") {
          progBar.scrollIntoView({ behavior: behavior, block: "start" });
        } else if (win && typeof win.scrollTo === "function") {
          win.scrollTo({ top: 0, behavior: behavior });
        }
      } catch (err) {
        try {
          if (progBar && typeof progBar.scrollIntoView === "function") {
            progBar.scrollIntoView(true);
          } else if (win && typeof win.scrollTo === "function") {
            win.scrollTo(0, 0);
          }
        } catch (err2) {}
      }
    }

    function activateStep(idx, keepMode, userInitiated) {
      if (idx < 0) idx = 0;
      if (idx >= sections.length) idx = sections.length - 1;
      curIdx = idx;
      if (!keepMode) {
        mode = "step";
      }
      markVisited(curIdx);
      render();

      if (userInitiated) {
        scrollToTop();
      }

      var win = (typeof window !== "undefined" ? window : null) || doc.defaultView;
      var secId = sections[curIdx].getAttribute("id") || sections[curIdx].id;
      if (win && win.history && win.history.replaceState && secId) {
        try {
          if (win.location && win.location.hash !== "#" + secId) {
            win.history.replaceState(null, "", "#" + secId);
          }
        } catch (e) {}
      }
    }

    function goTo(idx, userInitiated) {
      activateStep(idx, false, !!userInitiated);
    }

    function findSectionIndexForId(targetId) {
      for (var i = 0; i < sections.length; i++) {
        var s = sections[i];
        var sId = s.getAttribute("id") || s.id;
        if (sId === targetId) {
          return i;
        }
      }
      if (doc.getElementById) {
        var el = doc.getElementById(targetId);
        while (el) {
          for (var j = 0; j < sections.length; j++) {
            if (el === sections[j]) return j;
          }
          el = el.parentNode;
        }
      }
      for (var k = 0; k < sections.length; k++) {
        if (sections[k].querySelector) {
          try {
            if (sections[k].querySelector("#" + targetId)) return k;
          } catch (e) {}
        }
      }
      return -1;
    }

    function goToHash(h) {
      if (!h) return false;
      var targetId = String(h).replace(/^#/, "");
      if (!targetId) return false;
      try { targetId = decodeURIComponent(targetId); } catch (e) {}

      var idx = findSectionIndexForId(targetId);
      if (idx !== -1) {
        goTo(idx, false);
        return true;
      }
      return false;
    }

    function setMode(m) {
      mode = (m === "all") ? "all" : "step";
      render();
    }

    function getMode() {
      return mode;
    }

    function currentStep() {
      return curIdx;
    }

    function count() {
      return sections.length;
    }

    // Wire rail item clicks
    for (var k = 0; k < railItems.length; k++) {
      (function (itemIdx) {
        var it = railItems[itemIdx];
        if (!it.__railWired) {
          it.__railWired = true;
          it.addEventListener("click", function () {
            goTo(itemIdx, true);
            closeDrawer();
          });
        }
      })(k);
    }

    // Wire prev/next buttons
    if (prevBtn && !prevBtn.__navWired) {
      prevBtn.__navWired = true;
      prevBtn.addEventListener("click", function () {
        goTo(curIdx - 1, true);
      });
    }

    if (nextBtn && !nextBtn.__navWired) {
      nextBtn.__navWired = true;
      nextBtn.addEventListener("click", function () {
        goTo(curIdx + 1, true);
      });
    }

    if (modeBtn && !modeBtn.__modeWired) {
      modeBtn.__modeWired = true;
      modeBtn.addEventListener("click", function () {
        setMode(mode === "step" ? "all" : "step");
      });
    }

    // Hash deep-linking
    var win = (typeof window !== "undefined" ? window : null) || doc.defaultView;
    var initialHash = (win && win.location && win.location.hash) ? win.location.hash : "";
    var foundFromHash = false;
    if (initialHash) {
      var hashIdx = findSectionIndexForId(String(initialHash).replace(/^#/, ""));
      if (hashIdx !== -1) {
        activateStep(hashIdx, true, false);
        foundFromHash = true;
      }
    }
    if (!foundFromHash) {
      activateStep(0, true, false);
    }

    if (win) {
      win.__qsimActiveStepper = { goToHash: goToHash, closeDrawer: closeDrawer };
      if (win.addEventListener && !win.__qsimHashWired) {
        win.__qsimHashWired = true;
        win.addEventListener("hashchange", function () {
          if (win.location && win.location.hash && win.__qsimActiveStepper) {
            win.__qsimActiveStepper.goToHash(win.location.hash);
          }
        });
        win.addEventListener("keydown", function (ev) {
          if (ev && ev.key === "Escape" && win.__qsimActiveStepper) {
            win.__qsimActiveStepper.closeDrawer();
          }
        });
      }
    }

    return {
      goTo: goTo,
      goToHash: goToHash,
      currentStep: currentStep,
      count: count,
      getMode: getMode,
      setMode: setMode
    };
  }

  /* ---------- 3. Interactive Quizzes (initQuizzes) ---------- */

  function initQuizzes(root) {
    root = root || (typeof document !== "undefined" ? document : null);
    if (!root) return [];

    var doc = root.ownerDocument || (root.createElement ? root : (typeof document !== "undefined" ? document : null));
    var quizzes = [];
    if (root.matches && root.matches(".guide-quiz[data-answer]")) {
      quizzes.push(root);
    }
    if (root.querySelectorAll) {
      var found = root.querySelectorAll(".guide-quiz[data-answer]");
      for (var f = 0; f < found.length; f++) {
        quizzes.push(found[f]);
      }
    }

    var controllers = [];
    for (var i = 0; i < quizzes.length; i++) {
      var quiz = quizzes[i];
      var answer = (quiz.getAttribute("data-answer") || "").trim().toLowerCase();
      var explanation = quiz.querySelector ? quiz.querySelector(".quiz-explanation") : null;
      var feedback = quiz.querySelector ? quiz.querySelector(".quiz-feedback") : null;

      if (!feedback && doc) {
        feedback = createEl(doc, "div", "quiz-feedback");
        quiz.appendChild(feedback);
      }

      if (explanation && !quiz.__answered) {
        addClass(explanation, "quiz-hidden");
      }

      var options = quiz.querySelectorAll ? quiz.querySelectorAll(".quiz-option[data-choice]") : [];
      (function (qEl, qAns, qExp, qFb, qOpts) {
        for (var o = 0; o < qOpts.length; o++) {
          var opt = qOpts[o];
          if (opt.__quizWired) continue;
          opt.__quizWired = true;
          opt.addEventListener("click", function (ev) {
            var clicked = ev.currentTarget || this;
            var choice = (clicked.getAttribute("data-choice") || "").trim().toLowerCase();
            var isCorrect = (choice === qAns);

            for (var k = 0; k < qOpts.length; k++) {
              removeClass(qOpts[k], "quiz-selected");
              removeClass(qOpts[k], "quiz-correct");
              removeClass(qOpts[k], "quiz-wrong");
            }

            addClass(clicked, "quiz-selected");
            if (isCorrect) {
              addClass(clicked, "quiz-correct");
              if (qFb) {
                addClass(qFb, "is-correct");
                removeClass(qFb, "is-wrong");
                var customFb = clicked.getAttribute("data-feedback");
                qFb.textContent = customFb ? ("Correct! " + customFb) : "Correct!";
              }
            } else {
              addClass(clicked, "quiz-wrong");
              if (qFb) {
                addClass(qFb, "is-wrong");
                removeClass(qFb, "is-correct");
                qFb.textContent = "Not quite — try another option or review the hint below.";
              }
            }

            if (qExp) {
              removeClass(qExp, "quiz-hidden");
            }
            qEl.__answered = true;
          });
        }
      })(quiz, answer, explanation, feedback, options);

      controllers.push(quiz);
    }

    return controllers;
  }

  /* ---------- 4. Live Code Toolbars (initCodeEnhancements) ---------- */

  function initCodeEnhancements(root) {
    root = root || (typeof document !== "undefined" ? document : null);
    if (!root) return;
    var doc = root.ownerDocument || (root.createElement ? root : (typeof document !== "undefined" ? document : null));
    if (!doc) return;

    // 1. Toolbars for <pre class="q4"> and <pre class="q4-error">
    // MUST NOT mutate <pre> attributes, children, or text content!
    var preNodes = [];
    if (root.querySelectorAll) {
      preNodes = root.querySelectorAll("pre.q4, pre.q4-error");
    }

    for (var i = 0; i < preNodes.length; i++) {
      var pre = preNodes[i];
      // Check if toolbar sibling already exists
      var next = pre.nextSibling;
      var prev = pre.previousSibling;
      if ((next && hasClass(next, "code-toolbar")) || (prev && hasClass(prev, "code-toolbar"))) {
        continue;
      }

      var toolbar = createEl(doc, "div", "code-toolbar");
      var copyBtn = createEl(doc, "button", "code-copy-btn", "Copy");
      copyBtn.type = "button";
      copyBtn.setAttribute("aria-label", "Copy code snippet");

      var tryBtn = createEl(doc, "button", "code-try-btn", "Try live");
      tryBtn.type = "button";
      tryBtn.setAttribute("aria-label", "Open live code runner");

      toolbar.appendChild(copyBtn);
      toolbar.appendChild(tryBtn);

      (function (targetPre, cBtn, tBtn) {
        var copyTimer = null;
        cBtn.addEventListener("click", function () {
          var code = targetPre.textContent || "";
          var win = (typeof window !== "undefined" ? window : null) || doc.defaultView;
          if (win && win.navigator && win.navigator.clipboard && win.navigator.clipboard.writeText) {
            try {
              var cp = win.navigator.clipboard.writeText(code);
              if (cp && typeof cp.catch === "function") cp.catch(function () {});
            } catch (e) {}
          }
          cBtn.textContent = "Copied!";
          if (typeof clearTimeout === "function" && copyTimer) {
            clearTimeout(copyTimer);
          }
          if (typeof setTimeout === "function") {
            copyTimer = setTimeout(function () {
              copyTimer = null;
              cBtn.textContent = "Copy";
            }, 1500);
          }
        });

        var inlinePlayground = null;
        tBtn.addEventListener("click", function () {
          if (inlinePlayground) {
            var nowHidden = (inlinePlayground.style.display !== "none");
            inlinePlayground.style.display = nowHidden ? "none" : "";
            tBtn.textContent = nowHidden ? "Try live" : "Hide sandbox";
            return;
          }
          inlinePlayground = createEl(doc, "div", "qsim-playground");
          if (targetPre.parentNode) {
            targetPre.parentNode.insertBefore(inlinePlayground, targetPre.nextSibling);
          }
          var code = targetPre.textContent || "";
          var sb = (typeof globalThis !== "undefined" && globalThis.QSimSandbox) ||
                   (typeof window !== "undefined" && window.QSimSandbox);
          if (sb && typeof sb.mountPlayground === "function") {
            sb.mountPlayground(inlinePlayground, code);
          }
          tBtn.textContent = "Hide sandbox";
        });
      })(pre, copyBtn, tryBtn);

      // Insert sibling directly before pre (matches guide.css margin-bottom: -10px) without touching pre internals
      if (pre.parentNode) {
        pre.parentNode.insertBefore(toolbar, pre);
      }
    }

    // 2. Fork bar for static .qsim-player[data-program]
    // MUST NOT mutate .qsim-player internals or add buttons inside it!
    var players = [];
    if (root.querySelectorAll) {
      players = root.querySelectorAll(".qsim-player[data-program]");
    }

    for (var p = 0; p < players.length; p++) {
      var playerEl = players[p];
      var pNext = playerEl.nextSibling;
      var pPrev = playerEl.previousSibling;
      if ((pNext && hasClass(pNext, "player-sandbox-bar")) || (pPrev && hasClass(pPrev, "player-sandbox-bar"))) {
        continue;
      }

      var bar = createEl(doc, "div", "player-sandbox-bar");
      var forkBtn = createEl(doc, "button", "player-fork-btn", "Edit & experiment live");
      forkBtn.type = "button";
      forkBtn.setAttribute("aria-label", "Open editable sandbox for this program");
      bar.appendChild(forkBtn);

      (function (targetPlayer, fBtn, bEl) {
        var playerPlayground = null;
        fBtn.addEventListener("click", function () {
          if (playerPlayground) {
            var nowHidden = (playerPlayground.style.display !== "none");
            playerPlayground.style.display = nowHidden ? "none" : "";
            fBtn.textContent = nowHidden ? "Edit & experiment live" : "Hide sandbox";
            return;
          }
          var progName = targetPlayer.getAttribute("data-program");
          var progSource = "";
          var traces = (typeof window !== "undefined" && window.QSIM_TRACES) ||
                       (typeof globalThis !== "undefined" && globalThis.QSIM_TRACES);
          if (traces && traces.programs && progName && traces.programs[progName]) {
            progSource = traces.programs[progName].source || "";
          }
          playerPlayground = createEl(doc, "div", "qsim-playground");
          if (bEl.parentNode) {
            bEl.parentNode.insertBefore(playerPlayground, bEl.nextSibling);
          }
          var sb = (typeof globalThis !== "undefined" && globalThis.QSimSandbox) ||
                   (typeof window !== "undefined" && window.QSimSandbox);
          if (sb && typeof sb.mountPlayground === "function") {
            sb.mountPlayground(playerPlayground, progSource);
          }
          fBtn.textContent = "Hide sandbox";
        });
      })(playerEl, forkBtn, bar);

      if (playerEl.parentNode) {
        playerEl.parentNode.insertBefore(bar, playerEl.nextSibling);
      }
    }
  }

  /* ---------- 5. Course Hub Progress (initHubProgress) ---------- */

  var CHAPTER_TOTAL_STEPS = {
    concepts: 10,
    foundations: 6,
    algorithms: 6,
    programming: 10
  };

  function initHubProgress(root) {
    root = root || (typeof document !== "undefined" ? document : null);
    if (!root) return;
    var doc = root.ownerDocument || (root.createElement ? root : (typeof document !== "undefined" ? document : null));

    var cards = root.querySelectorAll ? root.querySelectorAll("[data-module-chapter]") : [];
    var stored = {};
    var raw = getStored("qsim4-progress");
    if (raw) {
      try { stored = JSON.parse(raw); } catch (e) { stored = {}; }
    }
    if (!stored || typeof stored !== "object") stored = {};

    var anyVisited = false;
    for (var i = 0; i < cards.length; i++) {
      var card = cards[i];
      var ch = card.getAttribute("data-module-chapter");
      var customTotal = parseInt(card.getAttribute("data-total-steps") || "", 10);
      var total = (!isNaN(customTotal) && customTotal > 0) ? customTotal : (CHAPTER_TOTAL_STEPS[ch] || 0);
      var visitedList = (stored && Array.isArray(stored[ch])) ? stored[ch] : [];
      var visitedCount = visitedList.length;
      if (visitedCount > 0) anyVisited = true;

      var badge = card.querySelector ? card.querySelector(".module-progress, .guide-badge") : null;
      if (!badge && doc) {
        badge = createEl(doc, "div", "module-progress");
        card.appendChild(badge);
      }

      if (badge) {
        if (visitedCount > 0) {
          badge.textContent = visitedCount + " of " + total + " steps completed";
          if (visitedCount >= total && total > 0) {
            addClass(card, "module-completed");
          } else {
            removeClass(card, "module-completed");
          }
        } else {
          badge.textContent = total ? (total + " steps") : "Not started";
          removeClass(card, "module-completed");
        }
      }
    }

    // Reset progress button (wire existing or inject after module cards container)
    var resetBtn = root.querySelector ? root.querySelector("[data-action='reset-progress'], .reset-progress-btn") : null;
    if (!resetBtn && cards.length > 0 && doc) {
      var gridParent = cards[0].parentNode;
      if (gridParent && gridParent.parentNode) {
        var resetBar = createEl(doc, "div", "module-progress-actions");
        resetBtn = createEl(doc, "button", "reset-progress-btn", "Reset progress");
        resetBtn.type = "button";
        resetBtn.setAttribute("data-action", "reset-progress");
        resetBar.appendChild(resetBtn);
        gridParent.parentNode.insertBefore(resetBar, gridParent.nextSibling);
      }
    }
    if (resetBtn) {
      resetBtn.disabled = !anyVisited;
      if (!resetBtn.__resetWired) {
        resetBtn.__resetWired = true;
        resetBtn.addEventListener("click", function () {
          removeStored("qsim4-progress");
          initHubProgress(root);
        });
      }
    }
  }

  /* ---------- 6. Orchestrator (initAll) ---------- */

  function initAll(doc) {
    doc = doc || (typeof document !== "undefined" ? document : null);
    if (!doc) return;

    initTheme(doc);

    var mainEl = doc.querySelector ? doc.querySelector("main[data-guide-chapter]") : null;
    if (mainEl) {
      initStepper(mainEl);
    }

    initQuizzes(doc);
    initCodeEnhancements(doc);
    initHubProgress(doc);
  }

  /* ---------- Export & Auto-Init ---------- */

  var api = {
    initStepper: initStepper,
    initQuizzes: initQuizzes,
    initTheme: initTheme,
    initCodeEnhancements: initCodeEnhancements,
    initHubProgress: initHubProgress,
    initAll: initAll
  };

  root.QSimGuideUI = api;

  if (typeof document !== "undefined" && typeof window !== "undefined" && document.addEventListener) {
    var start = function () {
      initAll(document);
    };
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", start);
    } else {
      start();
    }
  }
})(typeof globalThis !== "undefined" ? globalThis : this);
