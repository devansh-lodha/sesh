// Sesh client: live refresh, countdowns, confirm sheets, sharing, and small form helpers.
// No dependencies. Without it every screen still works as plain links and forms.
(function () {
  "use strict";

  var root = document.documentElement;
  // Server clock minus device clock, so countdowns match the server even on a skewed phone.
  var clockOffsetMs = 0;
  var refreshTimer = null;
  var refreshing = false;
  var refreshQueued = false;
  var submitting = false;
  var expiredHandled = {};
  var lastInteraction = 0;
  var hiddenSince = 0;
  var scrollState = "";
  var wakeLock = null;
  var wakeLockPending = false;
  var pendingConfirm = null;
  var liveSource = null;
  // Safari before 15.4 has no submitter on submit events, so remember the tapped button.
  var lastSubmitButton = null;

  // A refresh that lands mid-tap would swap the button away under the finger.
  var INTERACTION_QUIET_MS = 1500;
  // Shorter absences keep the live connection, so there is nothing to catch up on.
  var STALE_AFTER_HIDDEN_MS = 30000;
  // Banners leave on their own after this many seconds on screen.
  var NOTICE_SECONDS = 8;
  var IST_OFFSET_SECS = 19800;
  // Quick end times round to the nearest quarter hour, as the server does.
  var QUICK_END_STEP_SECS = 900;
  var START_STEP_SECS = 300;
  // The list of past seshes is opt-in and lives only in this device's storage; the server
  // keeps none.
  var HISTORY_KEY = "sesh-history";
  var HISTORY_ON_KEY = "sesh-history-on";
  var HISTORY_MAX = 200;

  // Phones set to a 24-hour clock get "18:30"; everyone else keeps the server's "6:30 PM".
  var use24h = (function () {
    try {
      var cycle = new Intl.DateTimeFormat(undefined, { hour: "numeric" }).resolvedOptions().hourCycle;
      return cycle === "h23" || cycle === "h24";
    } catch (err) {
      return false;
    }
  })();

  function readClock() {
    var now = parseInt(document.body.getAttribute("data-now"), 10);
    if (!isNaN(now)) clockOffsetMs = now * 1000 - Date.now();
  }

  function serverNow() {
    return Math.floor((Date.now() + clockOffsetMs) / 1000);
  }

  function clockFormat(secs) {
    if (secs < 0) secs = 0;
    var h = Math.floor(secs / 3600);
    var m = Math.floor((secs % 3600) / 60);
    var s = secs % 60;
    var ss = (s < 10 ? "0" : "") + s;
    if (h > 0) return h + ":" + (m < 10 ? "0" : "") + m + ":" + ss;
    return m + ":" + ss;
  }

  function wordsFormat(secs) {
    if (secs <= 0) return "now";
    var mins = Math.ceil(secs / 60);
    if (mins < 60) return mins + " min";
    var h = Math.floor(mins / 60);
    var m = mins % 60;
    return m === 0 ? h + " h" : h + " h " + m + " min";
  }

  // The time of day in IST, matching the server's wording.
  function clockText(secs) {
    var d = new Date((secs + IST_OFFSET_SECS) * 1000);
    var h = d.getUTCHours();
    var m = d.getUTCMinutes();
    var mm = (m < 10 ? "0" : "") + m;
    if (use24h) return (h < 10 ? "0" : "") + h + ":" + mm;
    return (h % 12 === 0 ? 12 : h % 12) + ":" + mm + (h < 12 ? " AM" : " PM");
  }

  function clockInputText(secs) {
    var d = new Date((secs + IST_OFFSET_SECS) * 1000);
    var h = d.getUTCHours();
    var m = d.getUTCMinutes();
    return (h < 10 ? "0" : "") + h + ":" + (m < 10 ? "0" : "") + m;
  }

  // Reads a datetime-local value ("2026-11-03T18:30") as IST.
  function parseIstLocal(value) {
    var m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})/.exec(value || "");
    if (!m) return null;
    return Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]) / 1000 - IST_OFFSET_SECS;
  }

  function tick() {
    var now = serverNow();
    var nodes = document.querySelectorAll("[data-until]");
    for (var i = 0; i < nodes.length; i++) {
      var node = nodes[i];
      var until = parseInt(node.getAttribute("data-until"), 10);
      if (isNaN(until)) continue;
      var left = until - now;
      var style = node.getAttribute("data-format");
      if (style === "words") node.textContent = wordsFormat(left);
      else if (style !== "silent") node.textContent = clockFormat(left);
      // Each deadline triggers one refresh, even if the server still shows it a moment later.
      if (left <= 0 && !expiredHandled[until]) {
        expiredHandled[until] = true;
        scheduleRefresh(700);
      }
    }
    updateUntilLabels(now);
    ageNotices();
  }

  // The post sheet's quick end times follow the chosen start, computed as the server will.
  function updateUntilLabels(now) {
    var form = document.getElementById("post-form");
    if (!form) return;
    var start = now;
    var later = document.getElementById("start-later");
    var input = form.querySelector("[data-start-input]");
    if (later && later.checked && input) {
      var picked = parseIstLocal(input.value);
      if (picked !== null) {
        var rounded = Math.round(picked / START_STEP_SECS) * START_STEP_SECS;
        if (rounded > now) start = rounded;
      }
    }
    var labels = form.querySelectorAll("[data-minutes]");
    for (var i = 0; i < labels.length; i++) {
      var mins = parseInt(labels[i].getAttribute("data-minutes"), 10);
      var end = Math.round((start + mins * 60) / QUICK_END_STEP_SECS) * QUICK_END_STEP_SECS;
      var text = clockText(end);
      if (labels[i].textContent !== text) labels[i].textContent = text;
    }
    var endInput = form.querySelector('[name="end_time"]');
    if (endInput && !endInput.hasAttribute("data-user-edited")) {
      var defaultEnd = Math.round((start + 90 * 60) / QUICK_END_STEP_SECS) * QUICK_END_STEP_SECS;
      endInput.value = clockInputText(defaultEnd);
    }
  }

  function validateStartInput(input) {
    if (!input || typeof input.setCustomValidity !== "function") return;
    if (input.disabled) {
      input.setCustomValidity("");
      return;
    }
    var now = serverNow();
    var picked = parseIstLocal(input.value);
    if (picked === null) {
      input.setCustomValidity("Pick a start date and time.");
    } else if (picked + 300 < now) {
      input.setCustomValidity("Start time cannot be in the past.");
    } else if (picked > now + 7 * 86400) {
      input.setCustomValidity("Start time must be within the next 7 days.");
    } else {
      input.setCustomValidity("");
    }
  }

  // Fields for the choice not taken are disabled: the browser then skips validating them,
  // so a stale hidden value can never block posting without saying why.
  function syncPostFields() {
    var form = document.getElementById("post-form");
    if (!form) return;
    var later = document.getElementById("start-later");
    var other = document.getElementById("until-other");
    var start = form.querySelector('[name="start_at"]');
    var end = form.querySelector('[name="end_time"]');
    if (start) {
      start.disabled = !(later && later.checked);
      validateStartInput(start);
    }
    if (end) end.disabled = !(other && other.checked);
  }

  function ageNotices() {
    if (document.hidden) return;
    var notices = document.querySelectorAll("#notices [data-notice]");
    for (var i = 0; i < notices.length; i++) {
      var notice = notices[i];
      if (notice.contains(document.activeElement)) continue;
      notice.secondsShown = (notice.secondsShown || 0) + 1;
      if (notice.secondsShown >= NOTICE_SECONDS) dismissNotice(notice);
    }
  }

  function dismissNotice(notice) {
    if (notice.classList.contains("notice-out")) return;
    notice.classList.add("notice-out");
    setTimeout(function () { notice.remove(); }, 250);
  }

  function isEditing() {
    var el = document.activeElement;
    if (!el) return false;
    if (el.tagName === "TEXTAREA" || el.tagName === "SELECT") return true;
    return el.tagName === "INPUT" && ["radio", "checkbox", "submit", "button"].indexOf(el.type) === -1;
  }

  function scheduleRefresh(delay) {
    if (refreshTimer) return;
    refreshTimer = setTimeout(function () {
      refreshTimer = null;
      refresh();
    }, delay || 0);
  }

  // Runs a refresh that was held back, once whatever held it back is over.
  function resumeRefresh() {
    if (!refreshQueued || refreshing) return;
    refreshQueued = false;
    scheduleRefresh(400);
  }

  // Fetches the current page and swaps it in place. Holds off while someone is typing, has
  // a disclosure or sheet open, or is submitting, so live updates never eat input.
  function refresh() {
    if (submitting) return;
    var sinceInteraction = Date.now() - lastInteraction;
    if (sinceInteraction < INTERACTION_QUIET_MS) {
      scheduleRefresh(INTERACTION_QUIET_MS - sinceInteraction);
      return;
    }
    if (refreshing || isEditing() || document.querySelector("#main details[open], dialog[open]")) {
      refreshQueued = true;
      return;
    }
    refreshing = true;
    fetch(location.href, { credentials: "same-origin", cache: "no-store" })
      .then(function (res) {
        if (!res.ok) return null;
        if (res.redirected) history.replaceState(null, "", res.url);
        return res.text();
      })
      .then(function (html) {
        if (html && !submitting) swap(html);
      })
      .catch(function () {})
      .then(function () {
        refreshing = false;
        resumeRefresh();
      });
  }

  function swap(html) {
    var doc = new DOMParser().parseFromString(html, "text/html");
    if (!doc.getElementById("main")) return;
    var shown = Array.prototype.slice.call(document.querySelectorAll("#notices [data-notice]"));

    document.title = doc.title;
    ["class", "data-now", "data-version", "data-live"].forEach(function (name) {
      var value = doc.body.getAttribute(name);
      if (value === null) document.body.removeAttribute(name);
      else document.body.setAttribute(name, value);
    });
    var incoming = Array.prototype.slice.call(doc.body.childNodes);
    if (document.body.replaceChildren) {
      document.body.replaceChildren.apply(document.body, incoming);
    } else {
      while (document.body.firstChild) document.body.removeChild(document.body.firstChild);
      for (var n = 0; n < incoming.length; n++) document.body.appendChild(incoming[n]);
    }

    // Banners already on screen stay until they time out; new ones join them.
    var holder = document.getElementById("notices");
    for (var i = shown.length - 1; holder && i >= 0; i--) {
      shown[i].classList.add("seen");
      holder.insertBefore(shown[i], holder.firstChild);
    }

    readClock();
    enhance();
    tick();
  }

  function connectLive() {
    if (!("EventSource" in window) || !document.body.hasAttribute("data-live") || liveSource) return;
    var since = document.body.getAttribute("data-version") || "0";
    var source = new EventSource("/events?since=" + encodeURIComponent(since));
    liveSource = source;
    source.addEventListener("change", function (ev) {
      var scope = document.body.getAttribute("data-live");
      if (!scope) return;
      var ids = String(ev.data || "0").split(",");
      var mine = scope.indexOf("sesh:") === 0 ? scope.slice(5) : null;
      if (scope === "board" || ids.indexOf("0") !== -1 || (mine && ids.indexOf(mine) !== -1)) {
        scheduleRefresh(150);
      }
    });
  }

  // The large title scrolls away under a bar that shows the page name, as on iOS.
  function syncScroll() {
    var y = window.scrollY;
    var state = y > 44 ? "title" : y > 2 ? "edge" : "";
    if (state === scrollState) return;
    scrollState = state;
    if (state) root.setAttribute("data-scroll", state);
    else root.removeAttribute("data-scroll");
  }

  // The host's badge sits on the table for people to spot, so the screen stays on while
  // it shows. Phones release the lock when the page hides; it is taken again on return.
  function syncWakeLock() {
    if (!("wakeLock" in navigator)) return;
    var wanted = !document.hidden && document.querySelector("[data-keep-awake]") !== null;
    if (wanted && !wakeLock && !wakeLockPending) {
      wakeLockPending = true;
      navigator.wakeLock.request("screen").then(function (lock) {
        wakeLockPending = false;
        wakeLock = lock;
        lock.addEventListener("release", function () {
          if (wakeLock === lock) wakeLock = null;
        });
        syncWakeLock();
      }, function () {
        wakeLockPending = false;
      });
    } else if (!wanted && wakeLock) {
      var held = wakeLock;
      wakeLock = null;
      held.release().catch(function () {});
    }
  }

  // Shows the confirmation sheet for a destructive button. Returns false when the browser
  // has no dialog support, so the form submits as it would without scripts.
  function askToConfirm(form, button) {
    var sheet = document.getElementById("confirm-sheet");
    if (!sheet || typeof sheet.showModal !== "function") return false;
    var question = button.getAttribute("data-confirm") || "";
    var split = question.indexOf("? ");
    document.getElementById("confirm-title").textContent = split < 0 ? question : question.slice(0, split + 1);
    document.getElementById("confirm-message").textContent = split < 0 ? "" : question.slice(split + 2);
    document.getElementById("confirm-yes").textContent = button.getAttribute("data-confirm-action") || "Confirm";
    pendingConfirm = { form: form, button: button };
    sheet.returnValue = "";
    sheet.showModal();
    return true;
  }

  function applyTheme(theme) {
    root.setAttribute("data-theme", theme);
    var scheme = document.querySelector('meta[name="color-scheme"]');
    if (scheme) scheme.setAttribute("content", theme === "system" ? "light dark" : theme);
    var old = document.querySelectorAll('meta[name="theme-color"]');
    for (var i = 0; i < old.length; i++) old[i].remove();
    var add = function (color, media) {
      var meta = document.createElement("meta");
      meta.name = "theme-color";
      meta.content = color;
      if (media) meta.media = media;
      document.head.appendChild(meta);
    };
    if (theme === "light") add("#f2f2f7");
    else if (theme === "dark") add("#000000");
    else {
      add("#f2f2f7", "(prefers-color-scheme: light)");
      add("#000000", "(prefers-color-scheme: dark)");
    }
  }

  // Storage can be missing or throw (private modes, blocked site data), so every access is
  // guarded and history simply stays unavailable.
  function storageGet(key) {
    try {
      return window.localStorage.getItem(key);
    } catch (err) {
      return null;
    }
  }

  function storageSet(key, value) {
    try {
      window.localStorage.setItem(key, value);
      return true;
    } catch (err) {
      return false;
    }
  }

  function storageWorks() {
    if (!storageSet("sesh-probe", "1")) return false;
    try { window.localStorage.removeItem("sesh-probe"); } catch (err) {}
    return true;
  }

  function historyOn() {
    return storageGet(HISTORY_ON_KEY) === "1";
  }

  function readHistory() {
    try {
      var list = JSON.parse(storageGet(HISTORY_KEY) || "[]");
      return Array.isArray(list) ? list : [];
    } catch (err) {
      return [];
    }
  }

  function clearHistory() {
    try {
      window.localStorage.removeItem(HISTORY_KEY);
      window.localStorage.removeItem(HISTORY_ON_KEY);
    } catch (err) {}
  }

  // Copies the page's sesh into the list: a live host page as hosted, the in-sesh screen as
  // attended. A host's joined count keeps its highest value, so someone leaving early still
  // counts as having joined.
  function recordHistory() {
    var marker = document.querySelector("[data-history]");
    if (!marker || !historyOn()) return;
    var id = marker.getAttribute("data-history");
    var role = marker.getAttribute("data-role") === "hosted" ? "hosted" : "attended";
    var joined = parseInt(marker.getAttribute("data-joined"), 10) || 0;
    var list = readHistory();
    var kept = [];
    for (var i = 0; i < list.length; i++) {
      var item = list[i];
      if (!item || typeof item !== "object") continue;
      if (item.id === id && (item.role || "hosted") === role) joined = Math.max(joined, item.joined || 0);
      else kept.push(item);
    }
    var entry = {
      id: id,
      role: role,
      what: marker.getAttribute("data-what") || "",
      start: parseInt(marker.getAttribute("data-start"), 10) || 0,
      end: parseInt(marker.getAttribute("data-end"), 10) || 0
    };
    if (role === "hosted") entry.joined = joined;
    kept.unshift(entry);
    storageSet(HISTORY_KEY, JSON.stringify(kept.slice(0, HISTORY_MAX)));
  }

  function deleteHistoryEntry(key) {
    var list = readHistory();
    var kept = [];
    for (var i = 0; i < list.length; i++) {
      var item = list[i];
      if (item && typeof item === "object" && historyKey(item) !== key) kept.push(item);
    }
    storageSet(HISTORY_KEY, JSON.stringify(kept));
  }

  function historyKey(item) {
    return (item.role || "hosted") + ":" + item.id;
  }

  function historyDay(secs) {
    try {
      return new Intl.DateTimeFormat(undefined, {
        timeZone: "Asia/Kolkata", weekday: "short", day: "numeric", month: "short"
      }).format(new Date(secs * 1000));
    } catch (err) {
      return new Date((secs + IST_OFFSET_SECS) * 1000).toISOString().slice(0, 10);
    }
  }

  function renderHistory() {
    var section = document.querySelector("[data-history-section]");
    if (!section || !storageWorks()) return;
    section.hidden = false;
    var on = historyOn();
    var radio = section.querySelector('input[name="history"][value="' + (on ? "on" : "off") + '"]');
    if (radio) radio.checked = true;
    var list = section.querySelector("[data-history-list]");
    var empty = section.querySelector("[data-history-empty]");
    var items = on ? readHistory().filter(function (item) {
      return item && typeof item === "object";
    }) : [];
    items.sort(function (a, b) { return (b.start || 0) - (a.start || 0); });
    while (list.firstChild) list.removeChild(list.firstChild);
    for (var i = 0; i < items.length; i++) {
      var item = items[i];
      var li = document.createElement("li");
      li.className = "row";
      var text = document.createElement("span");
      text.className = "row-text";
      var title = document.createElement("span");
      title.className = "row-title";
      title.textContent = String(item.what || "");
      var sub = document.createElement("span");
      sub.className = "row-sub";
      var when = historyDay(item.start) + ", " + clockText(item.start) + " to " + clockText(item.end);
      if (item.role === "attended") {
        sub.textContent = "Attended, " + when;
      } else {
        var count = item.joined || 0;
        sub.textContent = "Hosted, " + when + ", " + (count === 0 ? "nobody joined" : count + " joined");
      }
      text.appendChild(title);
      text.appendChild(sub);
      li.appendChild(text);
      var remove = document.createElement("button");
      remove.type = "button";
      remove.className = "button button-plain button-small destructive";
      remove.setAttribute("data-history-delete", historyKey(item));
      remove.setAttribute("aria-label", "Delete " + String(item.what || "this sesh"));
      remove.textContent = "Delete";
      li.appendChild(remove);
      list.appendChild(li);
    }
    list.hidden = items.length === 0;
    var clearForm = section.querySelector("[data-history-clear-form]");
    if (clearForm) clearForm.hidden = items.length === 0;
    empty.hidden = !on || items.length > 0;
  }

  function toast(text) {
    var el = document.createElement("div");
    el.className = "toast glass";
    el.setAttribute("role", "status");
    el.textContent = text;
    document.body.appendChild(el);
    setTimeout(function () {
      el.classList.add("toast-out");
      setTimeout(function () { el.remove(); }, 300);
    }, 1800);
  }

  function copyText(text) {
    var fallback = function () { window.prompt("Copy this link", text); };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () { toast("Link copied"); }, fallback);
    } else {
      fallback();
    }
  }

  function share(button) {
    var url = location.origin + button.getAttribute("data-share-path");
    var text = button.getAttribute("data-share-text") || "";
    if (navigator.share) {
      navigator.share({ title: "Sesh", text: text, url: url }).catch(function () {});
      return;
    }
    copyText(text + "\n" + url);
  }

  // Google refuses sign-in inside other apps' built-in browsers (Instagram, Facebook, and
  // similar). Installed home screen apps also lack "Safari/" on iOS, so they are excluded.
  function inAppBrowser() {
    var ua = navigator.userAgent || "";
    if (/Instagram|FBAN|FBAV|FB_IAB|Line\/|Snapchat|LinkedInApp|BytedanceWebview|musical_ly/.test(ua)) return true;
    if (/Android/.test(ua) && /; wv\)/.test(ua)) return true;
    var standalone = navigator.standalone === true ||
      (window.matchMedia && window.matchMedia("(display-mode: standalone)").matches);
    return /iPhone|iPad|iPod/.test(ua) && !/Safari\//.test(ua) && !standalone;
  }

  // Wires up elements that need per-page setup; safe to run again after each swap.
  function enhance() {
    var inputs = document.querySelectorAll("[data-autosubmit]");
    for (var i = 0; i < inputs.length; i++) {
      (function (input) {
        input.addEventListener("input", function () {
          var digits = input.value.replace(/\D/g, "").slice(0, 3);
          if (digits !== input.value) input.value = digits;
          if (digits.length === 3 && input.form && !submitting) {
            if (input.form.requestSubmit) input.form.requestSubmit();
            else input.form.submit();
          }
        });
      })(inputs[i]);
    }

    // Character counts appear only near the limit, as on iOS.
    var counted = document.querySelectorAll("[data-counter]");
    for (var c = 0; c < counted.length; c++) {
      (function (input) {
        var label = document.getElementById(input.getAttribute("data-counter"));
        var max = parseInt(input.getAttribute("maxlength"), 10);
        var update = function () {
          var left = max - input.value.length;
          if (label) label.textContent = left <= 20 ? String(left) : "";
        };
        input.addEventListener("input", update);
        update();
      })(counted[c]);
    }

    // Code freshness bars drain over each minute, in step with the server clock.
    var bars = document.querySelectorAll("[data-code-bar]");
    var elapsed = serverNow() % 60;
    for (var b = 0; b < bars.length; b++) {
      bars[b].style.animationDelay = "-" + elapsed + "s";
    }

    if (use24h) {
      var clocks = document.querySelectorAll("[data-clock]");
      for (var k = 0; k < clocks.length; k++) {
        var secs = parseInt(clocks[k].getAttribute("data-clock"), 10);
        if (!isNaN(secs)) clocks[k].textContent = clockText(secs);
      }
    }

    var hint = document.querySelector("[data-embedded-hint]");
    if (hint && inAppBrowser()) hint.hidden = false;

    var startInputs = document.querySelectorAll("[data-start-input]");
    for (var s = 0; s < startInputs.length; s++) {
      (function (input) {
        input.addEventListener("input", function () {
          validateStartInput(input);
          if (input.form && input.form.id === "post-form") updateUntilLabels(serverNow());
        });
        validateStartInput(input);
      })(startInputs[s]);
    }

    var endInput = document.querySelector('#post-form [name="end_time"]');
    if (endInput) {
      endInput.addEventListener("input", function () {
        endInput.setAttribute("data-user-edited", "1");
      });
    }

    recordHistory();
    renderHistory();
    syncPostFields();
    syncScroll();
    syncWakeLock();
    syncBackGuard();
  }

  function logicalBackTarget() {
    var backBtn = document.querySelector(".float-bar a.float-button[href], .sheet-bar a.float-button[href]");
    if (backBtn) return backBtn.getAttribute("href");
    if (location.pathname === "/you") return "/";
    return null;
  }

  // Ensures hardware/swipe Back on a sub-screen or tab always steps logically back to its
  // parent screen (such as Now) instead of cycling through intermediate form submissions.
  function syncBackGuard() {
    var target = logicalBackTarget();
    if (!target || !window.history || !history.replaceState) return;
    var state = history.state || {};
    if (state.seshGuardInstalled) return;
    var currentUrl = location.pathname + location.search + location.hash;
    history.replaceState({ seshLogicalRedirect: target }, "", target);
    history.pushState({ seshGuardInstalled: true, seshBackTo: target }, "", currentUrl);
  }

  function openCalendarSheet(link) {
    var sheet = document.getElementById("calendar-sheet");
    if (!sheet || typeof sheet.showModal !== "function") return false;
    var g = document.getElementById("calendar-google");
    var o = document.getElementById("calendar-outlook");
    var i = document.getElementById("calendar-ics");
    var seshUrl = location.origin + (link.getAttribute("data-calendar-ics") || "").replace(/\/calendar\.ics$/, "");
    var details = "&details=" + encodeURIComponent("Open on Sesh: " + seshUrl);
    var bodyParam = "&body=" + encodeURIComponent("Open on Sesh: " + seshUrl);
    if (g) g.href = (link.getAttribute("data-calendar-google") || "/") + details;
    if (o) o.href = (link.getAttribute("data-calendar-outlook") || "/") + bodyParam;
    if (i) i.href = link.getAttribute("data-calendar-ics") || "/";
    sheet.showModal();
    return true;
  }

  document.addEventListener("click", function (ev) {
    var target = ev.target;
    if (!(target instanceof Element)) return;
    // A tap on the dimmed area around a dialog cancels it.
    if (target.id === "confirm-sheet" || target.id === "calendar-sheet") {
      target.close("cancel");
      return;
    }
    if (target.closest("#calendar-sheet a")) {
      var calDialog = document.getElementById("calendar-sheet");
      if (calDialog && calDialog.open) calDialog.close();
      return;
    }
    var calLink = target.closest("[data-calendar-ics]");
    if (calLink && openCalendarSheet(calLink)) {
      ev.preventDefault();
      return;
    }
    var submitButton = target.closest("button");
    if (submitButton && submitButton.type === "submit") lastSubmitButton = submitButton;
    var shareButton = target.closest("[data-share-path]");
    if (shareButton) {
      ev.preventDefault();
      share(shareButton);
      return;
    }
    var copyLink = target.closest("[data-copy-link]");
    if (copyLink) {
      copyText(location.origin + (copyLink.getAttribute("data-copy-link") || "/"));
      return;
    }
    var forget = target.closest("[data-history-delete]");
    if (forget) {
      deleteHistoryEntry(forget.getAttribute("data-history-delete"));
      renderHistory();
      return;
    }
    var dismiss = target.closest("[data-dismiss]");
    if (dismiss) {
      var notice = dismiss.closest("[data-notice]");
      if (notice) dismissNotice(notice);
    }
  });

  document.addEventListener("submit", function (ev) {
    var form = ev.target;
    if (!(form instanceof HTMLFormElement) || form.getAttribute("method") === "dialog") return;
    if (form.hasAttribute("data-history-form")) {
      ev.preventDefault();
      return;
    }
    if (form.hasAttribute("data-history-clear-form")) {
      ev.preventDefault();
      var clearButton = form.querySelector("button[data-confirm]");
      var clearConfirmed = form.hasAttribute("data-confirmed");
      form.removeAttribute("data-confirmed");
      if (!clearConfirmed && clearButton && askToConfirm(form, clearButton)) return;
      try { window.localStorage.removeItem(HISTORY_KEY); } catch (err) {}
      renderHistory();
      return;
    }
    var startInputs = form.querySelectorAll("[data-start-input]");
    for (var s = 0; s < startInputs.length; s++) {
      validateStartInput(startInputs[s]);
      if (typeof startInputs[s].reportValidity === "function" && !startInputs[s].checkValidity()) {
        ev.preventDefault();
        startInputs[s].reportValidity();
        return;
      }
    }
    var button = ev.submitter || (lastSubmitButton && lastSubmitButton.form === form ? lastSubmitButton : null);
    lastSubmitButton = null;
    var confirmed = form.hasAttribute("data-confirmed");
    form.removeAttribute("data-confirmed");
    if (!confirmed && button && button.hasAttribute("data-confirm") && askToConfirm(form, button)) {
      ev.preventDefault();
      return;
    }
    submitting = true;
    var formAction = form.getAttribute("action") || "";
    if (formAction.indexOf("/signout") !== -1 || formAction.indexOf("/you/end-all") !== -1) clearHistory();
    // Submit post-redirect-get forms via fetch and replace the current history entry so
    // back gestures never step through stale form submissions or /post sheets.
    var method = (form.getAttribute("method") || "get").toLowerCase();
    var action = form.getAttribute("action") || location.href;
    if (method === "post" && window.fetch && action.indexOf("/signout") === -1 && action.indexOf("/you/end-all") === -1 && action.indexOf("/auth/") === -1) {
      ev.preventDefault();
      var body = new URLSearchParams(new FormData(form));
      if (button && button.name) body.append(button.name, button.value || "");
      if (button) {
        button.disabled = true;
        button.setAttribute("data-busy", "");
      }
      fetch(form.action, {
        method: "POST",
        body: body,
        credentials: "same-origin"
      })
        .then(function (res) {
          return res.text().then(function (html) {
            return { url: res.url, html: html };
          });
        })
        .then(function (result) {
          submitting = false;
          if (!result || !result.html) return;
          if (liveSource) {
            liveSource.close();
            liveSource = null;
          }
          var destPath = new URL(result.url, location.origin).pathname;
          history.replaceState({ seshGuardInstalled: false }, "", destPath);
          swap(result.html);
          connectLive();
          window.scrollTo(0, 0);
        })
        .catch(function () {
          submitting = false;
          form.submit();
        });
      return;
    }
    // Disable after the form data is collected, to stop double taps without losing values.
    setTimeout(function () {
      if (!button) return;
      button.disabled = true;
      button.setAttribute("data-busy", "");
    }, 0);
  });

  window.addEventListener("popstate", function (ev) {
    if (ev.state && ev.state.seshLogicalRedirect) {
      location.replace(ev.state.seshLogicalRedirect);
    }
  });

  // "close" does not bubble, so listen while it travels down.
  document.addEventListener("close", function (ev) {
    var sheet = ev.target;
    if (!(sheet instanceof Element) || sheet.id !== "confirm-sheet") return;
    var pending = pendingConfirm;
    pendingConfirm = null;
    if (pending && sheet.returnValue === "confirm") {
      pending.form.setAttribute("data-confirmed", "");
      if (pending.form.requestSubmit) pending.form.requestSubmit(pending.button);
      else pending.form.submit();
      return;
    }
    resumeRefresh();
  }, true);

  // "toggle" does not bubble either; a closed disclosure lets held-back refreshes run.
  document.addEventListener("toggle", function (ev) {
    if (ev.target instanceof HTMLDetailsElement && !ev.target.open) resumeRefresh();
  }, true);

  document.addEventListener("focusout", function () {
    setTimeout(function () {
      if (!isEditing()) resumeRefresh();
    }, 0);
  });

  document.addEventListener("change", function (ev) {
    var input = ev.target;
    if (!(input instanceof HTMLInputElement) || !input.form) return;
    var form = input.form;
    if (form.hasAttribute("data-history-form")) {
      if (input.value === "on") storageSet(HISTORY_ON_KEY, "1");
      else clearHistory();
      renderHistory();
      return;
    }
    if (form.hasAttribute("data-autosave")) {
      if (input.name === "theme") applyTheme(input.value);
      fetch(form.action, {
        method: "POST",
        body: new URLSearchParams(new FormData(form)),
        credentials: "same-origin",
        redirect: "manual"
      }).catch(function () {});
      return;
    }
    if (form.id === "post-form") {
      syncPostFields();
      updateUntilLabels(serverNow());
    }
  });

  window.addEventListener("pageshow", function (ev) {
    submitting = false;
    var busy = document.querySelectorAll("button[data-busy]");
    for (var i = 0; i < busy.length; i++) {
      busy[i].disabled = false;
      busy[i].removeAttribute("data-busy");
    }
    if (ev.persisted) {
      connectLive();
      scheduleRefresh(0);
    }
  });

  // An open connection keeps browsers from saving the page for an instant Back, so it
  // closes on the way out and reopens if the page comes back.
  window.addEventListener("pagehide", function () {
    if (!liveSource) return;
    liveSource.close();
    liveSource = null;
  });

  document.addEventListener("visibilitychange", function () {
    syncWakeLock();
    if (document.hidden) {
      hiddenSince = Date.now();
      return;
    }
    var away = hiddenSince ? Date.now() - hiddenSince : 0;
    if (away > STALE_AFTER_HIDDEN_MS && document.body.hasAttribute("data-live")) scheduleRefresh(0);
  });

  window.addEventListener("scroll", syncScroll, { passive: true });

  // Glass buttons glow from where the finger lands.
  document.addEventListener("pointerdown", function (ev) {
    lastInteraction = Date.now();
    var target = ev.target instanceof Element ? ev.target.closest(".float-button, .post-button") : null;
    if (!target) return;
    var box = target.getBoundingClientRect();
    target.style.setProperty("--press-x", ev.clientX - box.left + "px");
    target.style.setProperty("--press-y", ev.clientY - box.top + "px");
  }, true);
  document.addEventListener("keydown", function () { lastInteraction = Date.now(); }, true);
  // iOS applies :active press styles only when a touch listener exists.
  document.addEventListener("touchstart", function () {}, { passive: true });

  if ("serviceWorker" in navigator) {
    navigator.serviceWorker.register("/sw.js").catch(function () {});
  }

  readClock();
  enhance();
  tick();
  setInterval(tick, 1000);
  connectLive();
})();
