// Sesh client: live refresh, countdowns, confirm sheets, sharing, small form helpers, and the
// wide-screen window. No dependencies. Without it every screen still works as plain links
// and forms.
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
  // Bottom of the top strip at its full height, in viewport pixels.
  var edgeBottom = 0;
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

  // Wide screens with scripts show the board as one window: a picked sesh or ask opens in the
  // pane beside the list, and Post and You open as a sheet over it. The stylesheet lays the
  // window out under the same query, so it is right from the first paint; browsers that do
  // not know the query keep the plain board, where every link opens its own page.
  var wideQuery = window.matchMedia
    ? window.matchMedia("(min-width: 1024px) and (scripting: enabled)")
    : null;
  var deskReady = !!(wideQuery && window.fetch && window.DOMParser && window.URL &&
    window.Promise && window.history && history.pushState);
  // board is the board's address with any search, and pane the address the pane shows. pick
  // and load count pane loads and refreshes, so a slow answer never undoes a newer one.
  var desk = { board: "/", pane: null, title: "Sesh", pick: 0, load: 0 };
  var sheetLoad = 0;
  var wasWide = !!(wideQuery && wideQuery.matches);
  // Where #notices belongs while an open sheet holds it, so banners show above the dimmed board.
  var noticesHome = null;
  var pressedBackdrop = false;
  var PANE_PATH = /^\/(?:sesh\/\d+(?:\/on-the-way)?|asks\/\d+)$/;
  var SHEET_PATH = /^\/(?:post|you)$/;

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
    checkWide();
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

  // Shows a banner like the ones the server sends; it leaves on its own.
  function showNotice(title, body) {
    var holder = document.getElementById("notices");
    if (!holder) return;
    var notice = document.createElement("div");
    notice.className = "notice glass";
    notice.setAttribute("data-notice", "");
    var text = document.createElement("div");
    text.className = "notice-text";
    var strong = document.createElement("strong");
    strong.textContent = title;
    var span = document.createElement("span");
    span.textContent = body;
    text.appendChild(strong);
    text.appendChild(span);
    notice.appendChild(text);
    holder.appendChild(notice);
  }

  function dismissNotice(notice) {
    if (notice.classList.contains("notice-out")) return;
    notice.classList.add("notice-out");
    setTimeout(function () { notice.remove(); }, 250);
  }

  function isEditing() {
    var el = document.activeElement;
    if (!el) return false;
    if (el.isContentEditable) return true;
    if (el.tagName === "TEXTAREA" || el.tagName === "SELECT") return true;
    return el.tagName === "INPUT" && ["radio", "checkbox", "submit", "button"].indexOf(el.type) === -1;
  }

  // Whether a refresh must wait: someone is typing, or has a disclosure or sheet open.
  function heldBack() {
    return isEditing() || !!document.querySelector("#main details[open], dialog[open]");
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
  // a disclosure or sheet open, or is submitting, so live updates never eat input. `force`
  // skips the wait for what the person just asked for, such as a search or Back.
  function refresh(force) {
    if (submitting) return;
    if (!force) {
      var sinceInteraction = Date.now() - lastInteraction;
      if (sinceInteraction < INTERACTION_QUIET_MS) {
        scheduleRefresh(INTERACTION_QUIET_MS - sinceInteraction);
        return;
      }
      if (refreshing || heldBack()) {
        refreshQueued = true;
        return;
      }
    }
    refreshing = true;
    (deskOn() ? deskReload(force) : reloadPage())
      .catch(function () {})
      .then(function () {
        refreshing = false;
        resumeRefresh();
      });
  }

  function reloadPage() {
    return fetch(location.href, { credentials: "same-origin", cache: "no-store" })
      .then(function (res) {
        if (!res.ok) return null;
        if (res.redirected) history.replaceState(null, "", res.url);
        return res.text();
      })
      .then(function (html) {
        if (!html || submitting) return;
        // Typing may have started while the page was loading; never replace it.
        if (heldBack() || Date.now() - lastInteraction < INTERACTION_QUIET_MS) {
          refreshQueued = true;
          return;
        }
        swap(html);
        deskAfterSwap();
      });
  }

  // A live refresh keeps the row the person is reading where it was on screen, so a sesh
  // posted above it does not push the list down under their eyes.
  function swap(html) {
    var doc = parsePage(html);
    if (!doc) return;
    var anchor = readingAnchor();
    swapDoc(doc);
    if (anchor) keepAnchor(anchor);
  }

  function readingAnchor() {
    if (window.scrollY < 1) return null;
    var edge = document.querySelector(".edge-top");
    var top = edge ? edge.getBoundingClientRect().bottom : 0;
    var rows = document.querySelectorAll("#main li > a[href]");
    for (var i = 0; i < rows.length; i++) {
      var box = rows[i].getBoundingClientRect();
      if (box.bottom > top) return { href: rows[i].getAttribute("href"), top: box.top };
    }
    return null;
  }

  function keepAnchor(anchor) {
    var rows = document.querySelectorAll("#main li > a[href]");
    for (var i = 0; i < rows.length; i++) {
      if (rows[i].getAttribute("href") !== anchor.href) continue;
      var shift = rows[i].getBoundingClientRect().top - anchor.top;
      if (shift) window.scrollTo(0, window.scrollY + shift);
      return;
    }
  }

  function swapDoc(doc) {
    var shown = toArray(document.querySelectorAll("#notices [data-notice]"));
    // Pane and sheet loads still on their way belong to the page being replaced.
    desk.pick++;
    desk.load++;
    sheetLoad++;
    noticesHome = null;

    document.title = doc.title;
    ["class", "data-now", "data-version", "data-live", "data-wide"].forEach(function (name) {
      var value = doc.body.getAttribute(name);
      if (value === null) document.body.removeAttribute(name);
      else document.body.setAttribute(name, value);
    });
    var incoming = toArray(doc.body.childNodes);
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

  function toArray(list) {
    return Array.prototype.slice.call(list);
  }

  function parsePage(html) {
    var doc = new DOMParser().parseFromString(html, "text/html");
    return doc.getElementById("main") ? doc : null;
  }

  // Loads a page for the window: its final address and parsed document, or null when the
  // answer is not a page to show.
  function loadPage(url) {
    return fetch(url, { credentials: "same-origin", cache: "no-store" }).then(function (res) {
      if (!res.ok) return null;
      return res.text().then(function (html) {
        var doc = parsePage(html);
        return doc ? { url: res.url, doc: doc } : null;
      });
    });
  }

  function pathOf(url) {
    var parsed = new URL(url, location.href);
    return parsed.pathname + parsed.search;
  }

  // The item an address shows, so /sesh/5/on-the-way still marks the row for /sesh/5.
  function itemOf(path) {
    var match = /^\/(?:sesh|asks)\/\d+/.exec(path || "");
    return match ? match[0] : null;
  }

  // Where a page goes in the window: it is the board, it belongs in the pane or a sheet, or
  // it is a page of its own, such as the host badge or the in-sesh timer.
  function roleOf(doc) {
    if (doc.getElementById("pane")) return "board";
    return doc.body.getAttribute("data-wide") || "page";
  }

  function deskOn() {
    return deskReady && wideQuery.matches && !!document.getElementById("pane");
  }

  function replaceKids(target, nodes) {
    var list = toArray(nodes);
    while (target.firstChild) target.removeChild(target.firstChild);
    for (var i = 0; i < list.length; i++) target.appendChild(list[i]);
  }

  // Banners a fetched page brought along join the ones on screen.
  function mergeNotices(doc) {
    var holder = document.getElementById("notices");
    var incoming = doc.getElementById("notices");
    if (!holder || !incoming || holder === incoming) return;
    var fresh = toArray(incoming.children);
    for (var i = 0; i < fresh.length; i++) holder.appendChild(fresh[i]);
  }

  // Records what the window shows, so the address names it and Back returns to it.
  function remember(how) {
    var state = { seshDesk: true, board: desk.board, pane: desk.pane };
    var address = desk.pane || desk.board;
    if (how === "push") history.pushState(state, "", address);
    else history.replaceState(state, "", address);
  }

  function markPicked(item) {
    var rows = document.querySelectorAll(".board-list a.row-link");
    for (var i = 0; i < rows.length; i++) {
      if (item && rows[i].getAttribute("href") === item) rows[i].setAttribute("aria-current", "true");
      else rows[i].removeAttribute("aria-current");
    }
  }

  // Moves the content of `page` (a fetched page, or this document before it becomes the
  // board) into the pane of `target`, with the page's share button beside the close button.
  function fillPane(target, page) {
    var pane = target.getElementById("pane");
    var main = page.getElementById("main");
    if (!pane || !main) return;
    var content = pane.querySelector(".pane-content");
    var trailing = page.querySelector(".float-trailing");
    replaceKids(content, main.childNodes);
    replaceKids(pane.querySelector(".pane-trailing"), trailing ? trailing.childNodes : []);
    pane.querySelector(".pane-bar").hidden = false;
    content.hidden = false;
    pane.querySelector(".pane-empty").hidden = true;
  }

  // Shows a fetched sesh or ask in the pane. A different item starts at its top with a short
  // fade; a refresh of the same one keeps its place.
  function showInPane(page, how) {
    var path = pathOf(page.url);
    var fresh = itemOf(path) !== itemOf(desk.pane);
    fillPane(document, page.doc);
    mergeNotices(page.doc);
    desk.pane = path;
    document.title = page.doc.title;
    markPicked(itemOf(path));
    remember(how);
    var pane = document.getElementById("pane");
    if (fresh && pane) {
      pane.scrollTop = 0;
      var content = pane.querySelector(".pane-content");
      content.classList.remove("pane-in");
      void content.offsetWidth;
      content.classList.add("pane-in");
    }
    enhance();
    tick();
  }

  // Moves focus to the picked item's heading, so a keyboard carries on there and screen
  // readers announce it.
  function focusPane() {
    var heading = document.querySelector("#pane .pane-content h1");
    if (!heading) return;
    heading.setAttribute("tabindex", "-1");
    heading.focus({ preventScroll: true });
  }

  function openPane(url, how) {
    var pick = ++desk.pick;
    var pane = document.getElementById("pane");
    pane.setAttribute("aria-busy", "true");
    markPicked(itemOf(pathOf(url)));
    loadPage(url).then(function (page) {
      if (pick !== desk.pick) return;
      pane.removeAttribute("aria-busy");
      if (!page) {
        location.assign(url);
        return;
      }
      var role = roleOf(page.doc);
      if (role === "pane" && deskOn()) {
        showInPane(page, how);
        focusPane();
      } else if (role === "board" && deskOn()) {
        // The sesh or ask is gone, and the board came back with a banner saying why.
        desk.board = pathOf(page.url);
        applyBoard(page.doc);
        closePane("replace");
        readClock();
        enhance();
        tick();
      } else {
        leaveFor(page, how);
      }
    }, function () {
      if (pick === desk.pick) location.assign(url);
    });
  }

  function closePane(how) {
    desk.pick++;
    desk.pane = null;
    var pane = document.getElementById("pane");
    if (pane) {
      pane.removeAttribute("aria-busy");
      replaceKids(pane.querySelector(".pane-content"), []);
      replaceKids(pane.querySelector(".pane-trailing"), []);
      pane.querySelector(".pane-bar").hidden = true;
      pane.querySelector(".pane-content").hidden = true;
      pane.querySelector(".pane-empty").hidden = false;
    }
    markPicked(null);
    document.title = desk.title;
    if (how) remember(how);
  }

  // Close or Esc: the pane empties and focus goes back to the row it came from.
  function closePaneByPerson() {
    var row = document.querySelector('.board-list a.row-link[aria-current="true"]');
    var pane = document.getElementById("pane");
    var active = document.activeElement;
    var focusWasInPane = !!(pane && active && pane.contains(active));
    closePane("push");
    if (row && (focusWasInPane || document.activeElement === document.body)) row.focus();
  }

  // Swaps in a fresh toolbar and list around the pane, with the banners and clock the new
  // board brought. The pane, the sheet, and the scroll position stay as they are.
  function applyBoard(doc) {
    var active = document.activeElement;
    var searching = !!(active && active.closest && active.closest(".toolbar-search"));
    var parts = ["board-head", "board-list"];
    for (var i = 0; i < parts.length; i++) {
      var current = document.querySelector("#main > ." + parts[i]);
      var incoming = doc.querySelector("#main > ." + parts[i]);
      if (current && incoming) current.parentNode.replaceChild(incoming, current);
    }
    ["data-now", "data-version", "data-live"].forEach(function (name) {
      var value = doc.body.getAttribute(name);
      if (value !== null) document.body.setAttribute(name, value);
    });
    mergeNotices(doc);
    desk.title = doc.title;
    if (!desk.pane) document.title = doc.title;
    markPicked(itemOf(desk.pane));
    if (searching) {
      var input = document.querySelector(".toolbar-search input");
      if (input) {
        input.focus();
        try {
          input.setSelectionRange(input.value.length, input.value.length);
        } catch (err) {
          // Some browsers keep the caret where it was; typing still works.
        }
      }
    }
  }

  // Refreshes the board and whatever the pane shows, each in its place.
  function deskReload(force) {
    var load = ++desk.load;
    var pick = desk.pick;
    var panePath = desk.pane;
    var jobs = [loadPage(desk.board), panePath ? loadPage(panePath) : null];
    return Promise.all(jobs).then(function (pages) {
      var board = pages[0];
      var picked = pages[1];
      if (load !== desk.load || submitting || !deskOn() || !board) return;
      if (!force && (heldBack() || Date.now() - lastInteraction < INTERACTION_QUIET_MS)) {
        refreshQueued = true;
        return;
      }
      if (roleOf(board.doc) !== "board") {
        // Signed out, or similar: show what the board's address gave, as a phone would.
        leaveFor(board, "replace");
        return;
      }
      applyBoard(board.doc);
      if (picked && pick === desk.pick && desk.pane === panePath) {
        var role = roleOf(picked.doc);
        if (role === "pane") {
          showInPane(picked, "replace");
        } else if (role === "board") {
          // The sesh ended or the ask closed; the banner it brought says so.
          mergeNotices(picked.doc);
          closePane("replace");
        } else {
          // The host confirmed this person, say: the timer now takes the window.
          leaveFor(picked, "replace");
          return;
        }
      }
      readClock();
      enhance();
      tick();
    });
  }

  // Shows a page that does not belong in the window as its own page, as on a phone.
  function leaveFor(page, how) {
    closeSheet();
    var path = pathOf(page.url);
    if (how === "push") history.pushState(null, "", path);
    else history.replaceState(null, "", path);
    swapDoc(page.doc);
    if (liveSource) {
      liveSource.close();
      liveSource = null;
    }
    connectLive();
    window.scrollTo(0, 0);
    deskAfterSwap();
  }

  // The board just arrived on a wide screen. Nothing is picked unless the address names a
  // sesh or ask, which happens when the window widens on a page that was picked before.
  function deskStart() {
    var here = location.pathname + location.search;
    desk.title = document.title;
    closePane(null);
    if (PANE_PATH.test(location.pathname)) {
      desk.board = (history.state && history.state.board) || "/";
      openPane(here, "replace");
      return;
    }
    desk.board = location.pathname === "/" ? here : "/";
    remember("replace");
  }

  function deskAfterSwap() {
    if (deskOn()) deskStart();
    else deskUpgrade();
  }

  // A sesh, an ask, Post, or You opened as its own page on a wide screen (a reload, a shared
  // link) moves into the window: the board loads around it, and the page lands in the pane
  // or a sheet with whatever was typed or focused.
  function deskUpgrade() {
    if (!deskReady || !wideQuery.matches) return;
    var role = document.body.getAttribute("data-wide");
    if (role !== "pane" && role !== "sheet") return;
    var here = location.pathname + location.search;
    var state = history.state && history.state.seshDesk ? history.state : null;
    var boardPath = (state && state.board) || "/";
    var load = ++desk.load;
    loadPage(boardPath).then(function (board) {
      if (load !== desk.load || !board || roleOf(board.doc) !== "board") return;
      if (!wideQuery.matches || submitting || document.body.getAttribute("data-wide") !== role) return;
      if (location.pathname + location.search !== here) return;
      var active = document.activeElement;
      var title = document.title;
      var bar = document.querySelector(".sheet-bar-title");
      var barTitle = bar ? bar.textContent : "";
      var kids = toArray(document.getElementById("main").childNodes);
      if (role === "pane") fillPane(board.doc, document);
      swapDoc(board.doc);
      desk.board = boardPath;
      desk.title = document.title;
      if (role === "pane") {
        desk.pane = here;
        document.title = title;
        markPicked(itemOf(here));
        remember("replace");
      } else {
        desk.pane = null;
        remember("replace");
        openSheetWith(kids, barTitle, title);
      }
      if (active && active !== document.body && document.contains(active)) active.focus();
    }).catch(function () {});
  }

  function openSheet(url) {
    var sheet = document.getElementById("desk-sheet");
    if (!sheet || typeof sheet.showModal !== "function") {
      location.assign(url);
      return;
    }
    var load = ++sheetLoad;
    loadPage(url).then(function (page) {
      if (load !== sheetLoad) return;
      if (!page) {
        location.assign(url);
        return;
      }
      if (roleOf(page.doc) === "sheet" && deskOn()) showInSheet(page.doc, new URL(url, location.href).hash);
      else leaveFor(page, "push");
    }, function () {
      if (load === sheetLoad) location.assign(url);
    });
  }

  // Shows a fetched Post or You page in the sheet: scrolled to `hash` when given, otherwise
  // with the first field of a post ready to type in.
  function showInSheet(doc, hash) {
    var bar = doc.querySelector(".sheet-bar-title");
    openSheetWith(toArray(doc.getElementById("main").childNodes), bar ? bar.textContent : "", doc.title);
    mergeNotices(doc);
    var sheet = document.getElementById("desk-sheet");
    // A refused form keeps what was typed, so a stray click outside must not throw it away.
    if (sheet.querySelector(".form-error")) sheet.setAttribute("data-dirty", "");
    var target = null;
    if (hash) {
      try {
        target = sheet.querySelector(hash);
      } catch (err) {
        target = null;
      }
    }
    if (target) {
      target.scrollIntoView({ block: "start" });
      return;
    }
    var field = sheet.querySelector("#description, #text") || sheet.querySelector("[data-sheet-close]");
    if (field) field.focus();
  }

  function openSheetWith(nodes, barTitle, pageTitle) {
    var sheet = document.getElementById("desk-sheet");
    if (!sheet) return;
    var body = sheet.querySelector(".desk-sheet-body");
    replaceKids(body, nodes);
    sheet.querySelector(".desk-sheet-title").textContent = barTitle;
    sheet.setAttribute("aria-label", pageTitle.replace(/ - Sesh$/, ""));
    sheet.removeAttribute("data-dirty");
    body.scrollTop = 0;
    if (!sheet.open) {
      holdNotices(sheet);
      sheet.showModal();
    }
    enhance();
    tick();
  }

  function closeSheet() {
    sheetLoad++;
    var sheet = document.getElementById("desk-sheet");
    if (sheet && sheet.open) sheet.close();
    sheetClosed();
  }

  // Tidies up once the sheet closes, however it closed: banners go back to the page and the
  // sheet's content goes away. Safe to run twice.
  function sheetClosed() {
    releaseNotices();
    var sheet = document.getElementById("desk-sheet");
    if (sheet && !sheet.open) replaceKids(sheet.querySelector(".desk-sheet-body"), []);
  }

  // A modal sheet covers everything outside it, banners included, so the banners move into
  // the sheet while it is open.
  function holdNotices(sheet) {
    var notices = document.getElementById("notices");
    if (!notices || noticesHome) return;
    noticesHome = { el: notices, parent: notices.parentNode, next: notices.nextSibling };
    sheet.appendChild(notices);
  }

  function releaseNotices() {
    var home = noticesHome;
    noticesHome = null;
    if (!home || !home.parent.isConnected) return;
    var next = home.next && home.next.parentNode === home.parent ? home.next : null;
    home.parent.insertBefore(home.el, next);
  }

  // Puts the answer to a form sent from the window where it belongs: Post and You answers
  // stay in the sheet, a sesh or ask goes to the pane, and the board refreshes in place.
  // Anything else, such as the host badge after posting, takes the whole page as on a phone.
  function settleOnDesk(form, result) {
    if (!deskOn()) return false;
    var doc = parsePage(result.html);
    if (!doc) return false;
    var role = roleOf(doc);
    if (role === "sheet" && form.closest("#desk-sheet")) {
      showInSheet(doc, "");
      return true;
    }
    closeSheet();
    if (role === "pane") {
      showInPane({ url: result.url, doc: doc }, form.closest("#pane") ? "replace" : "push");
      focusPane();
      return true;
    }
    if (role === "board") {
      desk.board = pathOf(result.url);
      applyBoard(doc);
      closePane("replace");
      readClock();
      enhance();
      tick();
      return true;
    }
    return false;
  }

  // The toolbar's search refreshes the list and keeps whatever the pane shows.
  function setBoard(path) {
    desk.board = path;
    remember(desk.pane ? "replace" : "push");
    refresh(true);
  }

  // In the window, links to a sesh or an ask open in the pane, Post and You open as a sheet,
  // and the board's own links refresh it in place. Clicks that ask for a new tab or window,
  // and every other link, navigate as usual.
  function routeLink(ev, link) {
    if (!deskOn() || ev.defaultPrevented || ev.button !== 0) return;
    if (ev.metaKey || ev.ctrlKey || ev.shiftKey || ev.altKey) return;
    if (link.target || link.hasAttribute("download") || link.origin !== location.origin) return;
    var path = link.pathname;
    var inSheet = !!link.closest("#desk-sheet");
    if (PANE_PATH.test(path)) {
      ev.preventDefault();
      if (inSheet) closeSheet();
      if (path + link.search === desk.pane) focusPane();
      else openPane(path + link.search, "push");
    } else if (SHEET_PATH.test(path)) {
      ev.preventDefault();
      openSheet(path + link.search + link.hash);
    } else if (path === "/" && !inSheet) {
      ev.preventDefault();
      setBoard(path + link.search);
    }
  }

  // Shows what a history entry in the window recorded: its board and the item in the pane.
  function deskVisit(state) {
    var here = location.pathname + location.search;
    var board = desk.board;
    var pane = null;
    if (state.seshDesk) {
      board = state.board || "/";
      pane = state.pane || null;
    } else if (PANE_PATH.test(location.pathname)) {
      pane = here;
    } else if (location.pathname === "/") {
      board = here;
    } else {
      location.reload();
      return;
    }
    var boardChanged = board !== desk.board;
    desk.board = board;
    if (pane !== desk.pane) {
      if (pane) openPane(pane, "replace");
      else closePane("replace");
    }
    if (boardChanged) refresh(true);
  }

  // Shortcuts work only where the window is showing, so their hints appear only there.
  function deskHints() {
    var hints = [
      [".toolbar-post", "N", "Post (N)"],
      [".toolbar-search input", "/", "Search (/)"],
      ["[data-pane-close]", "Escape", "Close (Esc)"]
    ];
    for (var i = 0; i < hints.length; i++) {
      var el = document.querySelector(hints[i][0]);
      if (!el) continue;
      el.setAttribute("aria-keyshortcuts", hints[i][1]);
      el.setAttribute("title", hints[i][2]);
    }
  }

  // Media query events wait for the page to render, which a hidden window may never do, so
  // the clock tick checks as well. Whichever notices first handles the change once.
  function checkWide() {
    if (!wideQuery || wideQuery.matches === wasWide) return;
    wasWide = wideQuery.matches;
    wideChanged();
  }

  function wideChanged() {
    if (wideQuery.matches) {
      if (document.getElementById("pane")) {
        deskStart();
        enhance();
      } else {
        deskUpgrade();
      }
      return;
    }
    closeSheet();
    // The picked item's address now opens as its own page, as phones see it.
    if (desk.pane && document.getElementById("pane")) {
      desk.pane = null;
      scheduleRefresh(0);
    }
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
  // The page name joins the top strip only once the large title has scrolled under the strip,
  // so a title that wraps to two or three lines never sits half under a blur. On the board the
  // title shares a row with the logo and the way into You, so the whole row has to pass.
  function titleScrolledAway() {
    var heading = document.querySelector("#main h1");
    var edge = document.querySelector(".edge-top");
    if (!heading || !edge) return window.scrollY > 44;
    var block = heading.closest(".board-head") || heading;
    // Measured without data-scroll, the strip has its full height.
    if (!edgeBottom || !root.hasAttribute("data-scroll")) edgeBottom = edge.getBoundingClientRect().bottom;
    return block.getBoundingClientRect().bottom <= edgeBottom;
  }

  function syncScroll() {
    var y = window.scrollY;
    var state = y > 2 ? (titleScrolledAway() ? "title" : "edge") : "";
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
    var dark = theme !== "light";
    root.setAttribute("data-theme", dark ? "dark" : "light");
    var scheme = document.querySelector('meta[name="color-scheme"]');
    if (scheme) scheme.setAttribute("content", dark ? "dark" : "light");
    var color = document.querySelector('meta[name="theme-color"]');
    if (color) color.setAttribute("content", dark ? "#000000" : "#f2f2f7");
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

  // Moves a stepper's number by one, within its bounds.
  function stepBy(button) {
    var stepper = button.closest("[data-stepper]");
    var input = stepper && stepper.querySelector("input");
    if (!input) return;
    var min = parseInt(input.getAttribute("data-min"), 10) || 1;
    var max = parseInt(input.getAttribute("data-max"), 10) || min;
    var current = parseInt(input.value, 10);
    if (isNaN(current)) current = min;
    var next = current + (parseInt(button.getAttribute("data-step"), 10) || 0);
    input.value = String(Math.min(max, Math.max(min, next)));
    syncStepper(stepper);
  }

  // Dims a stepper button that cannot move the number any further.
  function syncStepper(stepper) {
    var input = stepper.querySelector("input");
    if (!input) return;
    var min = parseInt(input.getAttribute("data-min"), 10) || 1;
    var max = parseInt(input.getAttribute("data-max"), 10) || min;
    var value = parseInt(input.value, 10);
    var buttons = stepper.querySelectorAll("[data-step]");
    for (var b = 0; b < buttons.length; b++) {
      var step = parseInt(buttons[b].getAttribute("data-step"), 10);
      buttons[b].disabled = !isNaN(value) && ((step < 0 && value <= min) || (step > 0 && value >= max));
    }
  }

  // True the first time it is asked about an element and a job. Setup runs again after every
  // swap, and content moved into the pane or a sheet keeps its listeners, so this stops the
  // same listener being added twice.
  function once(el, job) {
    var key = "sesh" + job;
    if (el[key]) return false;
    el[key] = true;
    return true;
  }

  // The Show menu is a details element: it opens on its own. Picking a choice, tapping
  // anywhere else, or Esc closes it.
  function closeFilterMenus(except) {
    var open = document.querySelectorAll(".filter-menu[open]");
    for (var i = 0; i < open.length; i++) {
      if (open[i] !== except) open[i].removeAttribute("open");
    }
  }

  document.addEventListener("click", function (ev) {
    var target = ev.target instanceof Element ? ev.target : null;
    if (!target) return;
    var menu = target.closest(".filter-menu");
    if (target.closest(".filter-option")) closeFilterMenus(null);
    else closeFilterMenus(menu);
  });

  document.addEventListener("keydown", function (ev) {
    if (ev.key !== "Escape") return;
    var open = document.querySelector(".filter-menu[open]");
    if (!open) return;
    open.removeAttribute("open");
    var button = open.querySelector("summary");
    if (button) button.focus();
  });

  // The list beside the pane on a wide screen can be made wider or narrower by dragging the
  // edge, or with the arrow keys once it has focus. The width is kept in a cookie on this
  // device, and a double click on the edge forgets it.
  var LIST_COOKIE = "sesh_list_width";
  var LIST_COOKIE_FLAGS = "; Path=/; SameSite=Lax" + (location.protocol === "https:" ? "; Secure" : "");
  var LIST_MIN = 288;
  var LIST_STEP = 24;

  function listMax(main) {
    return Math.max(LIST_MIN, Math.round(main.getBoundingClientRect().width * 0.6));
  }

  function savedListWidth() {
    var match = document.cookie.match(/(?:^|; )sesh_list_width=(\d+)/);
    return match ? parseInt(match[1], 10) : 0;
  }

  function setListWidth(main, width, save) {
    var handle = main.querySelector(".split-handle");
    if (!width) {
      main.style.removeProperty("--list-width");
      if (handle) handle.removeAttribute("aria-valuenow");
      if (save) document.cookie = LIST_COOKIE + "=; Max-Age=0" + LIST_COOKIE_FLAGS;
      return;
    }
    var clamped = Math.round(Math.min(listMax(main), Math.max(LIST_MIN, width)));
    main.style.setProperty("--list-width", clamped + "px");
    if (handle) {
      handle.setAttribute("aria-valuemin", String(LIST_MIN));
      handle.setAttribute("aria-valuemax", String(listMax(main)));
      handle.setAttribute("aria-valuenow", String(clamped));
    }
    if (save) document.cookie = LIST_COOKIE + "=" + clamped + "; Max-Age=31536000" + LIST_COOKIE_FLAGS;
  }

  function currentListWidth(main) {
    var list = main.querySelector(".board-list");
    return list ? list.getBoundingClientRect().width : LIST_MIN;
  }

  function applyListWidth() {
    var main = document.querySelector(".chrome-home .main");
    var width = savedListWidth();
    if (main && width) setListWidth(main, width, false);
  }

  document.addEventListener("pointerdown", function (ev) {
    var handle = ev.target instanceof Element ? ev.target.closest(".split-handle") : null;
    if (!handle || ev.button !== 0) return;
    var main = handle.closest(".main");
    if (!main) return;
    ev.preventDefault();
    var left = main.getBoundingClientRect().left;
    handle.setAttribute("data-dragging", "");
    main.setAttribute("data-resizing", "");
    if (handle.setPointerCapture) handle.setPointerCapture(ev.pointerId);
    var move = function (moveEv) {
      setListWidth(main, moveEv.clientX - left, false);
    };
    var stop = function () {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", stop);
      handle.removeEventListener("pointercancel", stop);
      handle.removeAttribute("data-dragging");
      main.removeAttribute("data-resizing");
      setListWidth(main, currentListWidth(main), true);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", stop);
    handle.addEventListener("pointercancel", stop);
  });

  document.addEventListener("dblclick", function (ev) {
    var handle = ev.target instanceof Element ? ev.target.closest(".split-handle") : null;
    var main = handle && handle.closest(".main");
    if (main) setListWidth(main, 0, true);
  });

  document.addEventListener("keydown", function (ev) {
    var handle = ev.target instanceof Element ? ev.target.closest(".split-handle") : null;
    var main = handle && handle.closest(".main");
    if (!main) return;
    var width = currentListWidth(main);
    if (ev.key === "ArrowLeft") width -= LIST_STEP;
    else if (ev.key === "ArrowRight") width += LIST_STEP;
    else if (ev.key === "Home") width = LIST_MIN;
    else if (ev.key === "End") width = listMax(main);
    else return;
    ev.preventDefault();
    setListWidth(main, width, true);
  });

  // Wires up elements that need per-page setup; safe to run again after each swap.
  function enhance() {
    applyListWidth();
    // Stepper buttons need this script, so they stay hidden without it; typing still works.
    var steppers = document.querySelectorAll("[data-stepper]");
    for (var st = 0; st < steppers.length; st++) {
      (function (stepper) {
        var hiddenButtons = stepper.querySelectorAll("[data-step][hidden]");
        for (var h = 0; h < hiddenButtons.length; h++) hiddenButtons[h].hidden = false;
        var input = stepper.querySelector("input");
        if (input && once(input, "Stepper")) {
          input.addEventListener("input", function () { syncStepper(stepper); });
        }
        syncStepper(stepper);
      })(steppers[st]);
    }

    var inputs = document.querySelectorAll("[data-autosubmit]");
    for (var i = 0; i < inputs.length; i++) {
      (function (input) {
        if (!once(input, "Autosubmit")) return;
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
        if (once(input, "Counter")) input.addEventListener("input", update);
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
        if (once(input, "Start")) {
          input.addEventListener("input", function () {
            validateStartInput(input);
            if (input.form && input.form.id === "post-form") updateUntilLabels(serverNow());
          });
        }
        validateStartInput(input);
      })(startInputs[s]);
    }

    var endInput = document.querySelector('#post-form [name="end_time"]');
    if (endInput && once(endInput, "End")) {
      endInput.addEventListener("input", function () {
        endInput.setAttribute("data-user-edited", "1");
      });
    }

    syncPostFields();
    syncScroll();
    syncWakeLock();
    syncBackGuard();
    if (deskOn()) deskHints();
  }

  function logicalBackTarget() {
    var backBtn = document.querySelector(".float-bar a.float-button[href], .sheet-bar a.float-button[href]");
    if (backBtn) return backBtn.getAttribute("href");
    if (location.pathname === "/you") return "/";
    return null;
  }

  // Ensures hardware/swipe Back on a sub-screen or tab always steps logically back to its
  // parent screen (such as Now) instead of cycling through intermediate form submissions.
  // The wide-screen window keeps its own history instead.
  function syncBackGuard() {
    if (deskOn()) return;
    var target = logicalBackTarget();
    if (!target || !window.history || !history.replaceState) return;
    var state = history.state || {};
    if (state.seshGuardInstalled) return;
    var currentUrl = location.pathname + location.search + location.hash;
    history.replaceState({ seshLogicalRedirect: target }, "", target);
    history.pushState({ seshGuardInstalled: true, seshBackTo: target }, "", currentUrl);
  }

  // Which calendar a device reaches most directly. iPadOS reports itself as a Mac.
  function calendarDevice() {
    var agent = navigator.userAgent || "";
    if (/iPhone|iPad|iPod|Macintosh/.test(agent)) return "apple";
    if (/Android/.test(agent)) return "android";
    return "other";
  }

  function calendarNote(link) {
    var seshUrl = location.origin + (link.getAttribute("data-calendar-ics") || "").replace(/\/calendar\.ics$/, "");
    return encodeURIComponent("Open on Sesh: " + seshUrl);
  }

  function googleCalendarUrl(link) {
    return (link.getAttribute("data-calendar-google") || "/") + "&details=" + calendarNote(link);
  }

  function openCalendarSheet(link) {
    var sheet = document.getElementById("calendar-sheet");
    if (!sheet || typeof sheet.showModal !== "function") return false;
    var g = document.getElementById("calendar-google");
    var o = document.getElementById("calendar-outlook");
    var i = document.getElementById("calendar-ics");
    if (g) g.href = googleCalendarUrl(link);
    if (o) o.href = (link.getAttribute("data-calendar-outlook") || "/") + "&body=" + calendarNote(link);
    if (i) i.href = link.getAttribute("data-calendar-ics") || "/";
    sheet.showModal();
    return true;
  }

  // Takes each device the shortest way into its calendar. Apple devices follow the link to
  // the file, which opens in Calendar with its 10-minute alarm; Android opens Google
  // Calendar with the event filled in; anything else picks from the sheet.
  function addToCalendar(link) {
    var device = calendarDevice();
    if (device === "apple") return false;
    if (device === "android") {
      var url = googleCalendarUrl(link);
      // "noopener" would make window.open return null, so cut the link back by hand instead.
      var opened = window.open(url, "_blank");
      if (opened) opened.opener = null;
      else location.href = url;
      return true;
    }
    return openCalendarSheet(link);
  }

  document.addEventListener("click", function (ev) {
    var target = ev.target;
    if (!(target instanceof Element)) return;
    // A tap on the dimmed area around a dialog cancels it.
    if (target.id === "confirm-sheet" || target.id === "calendar-sheet") {
      target.close("cancel");
      return;
    }
    // The Post or You sheet closes the same way, unless something was typed into it or the
    // press began inside it, as when selecting text runs past its edge.
    if (target.id === "desk-sheet") {
      if (pressedBackdrop && !target.hasAttribute("data-dirty")) closeSheet();
      return;
    }
    if (target.closest("#calendar-sheet a")) {
      var calDialog = document.getElementById("calendar-sheet");
      if (calDialog && calDialog.open) calDialog.close();
      return;
    }
    var calLink = target.closest("[data-calendar-ics]");
    if (calLink) {
      if (addToCalendar(calLink)) ev.preventDefault();
      return;
    }
    var stepButton = target.closest("[data-step]");
    if (stepButton) {
      stepBy(stepButton);
      return;
    }
    if (target.closest("[data-pane-close]")) {
      closePaneByPerson();
      return;
    }
    if (target.closest("[data-sheet-close]")) {
      closeSheet();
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
    var dismiss = target.closest("[data-dismiss]");
    if (dismiss) {
      var notice = dismiss.closest("[data-notice]");
      if (notice) dismissNotice(notice);
      return;
    }
    var link = target.closest("a[href]");
    if (link) routeLink(ev, link);
  });

  document.addEventListener("submit", function (ev) {
    var form = ev.target;
    if (!(form instanceof HTMLFormElement) || form.getAttribute("method") === "dialog") return;
    if (deskOn() && form.classList.contains("toolbar-search")) {
      ev.preventDefault();
      var query = new URLSearchParams(new FormData(form)).toString();
      setBoard(query && query !== "q=" ? "/?" + query : "/");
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
          if (settleOnDesk(form, result)) return;
          if (liveSource) {
            liveSource.close();
            liveSource = null;
          }
          var destPath = new URL(result.url, location.origin).pathname;
          history.replaceState({ seshGuardInstalled: false }, "", destPath);
          swap(result.html);
          connectLive();
          window.scrollTo(0, 0);
          deskAfterSwap();
        })
        .catch(function () {
          // The post may or may not have reached Sesh, and sending it again could apply it
          // twice. Say so instead; live updates show the real state once the connection is back.
          submitting = false;
          if (button) {
            button.disabled = false;
            button.removeAttribute("data-busy");
          }
          showNotice("Couldn't reach Sesh", "Check your connection, then try again.");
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
    var state = ev.state || {};
    if (deskOn()) {
      closeSheet();
      deskVisit(state);
      return;
    }
    if (state.seshLogicalRedirect) {
      location.replace(state.seshLogicalRedirect);
    } else if (state.seshDesk) {
      // An entry the window recorded, reached from a page of its own: load it afresh.
      location.reload();
    }
  });

  // On a wide screen: N posts, / searches, and Esc closes the pane. A sheet closes on Esc by
  // itself. None of them fire while typing, so the letters still reach the field.
  document.addEventListener("keydown", function (ev) {
    if (!deskOn() || ev.defaultPrevented || ev.metaKey || ev.ctrlKey || ev.altKey || ev.isComposing) return;
    if (isEditing() || document.querySelector("dialog[open]")) return;
    if (ev.key === "Escape") {
      if (desk.pane) {
        ev.preventDefault();
        closePaneByPerson();
      }
      return;
    }
    if (ev.repeat) return;
    if (ev.key === "n" || ev.key === "N") {
      ev.preventDefault();
      openSheet("/post");
    } else if (ev.key === "/") {
      var search = document.querySelector(".toolbar-search input");
      if (search) {
        ev.preventDefault();
        search.focus();
        search.select();
      }
    }
  });

  // "close" does not bubble, so listen while it travels down.
  document.addEventListener("close", function (ev) {
    var sheet = ev.target;
    if (!(sheet instanceof Element)) return;
    if (sheet.id === "desk-sheet") {
      sheetClosed();
      resumeRefresh();
      return;
    }
    if (sheet.id !== "confirm-sheet") return;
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

  // Typing into the sheet keeps a stray click outside it from closing it.
  document.addEventListener("input", function (ev) {
    var sheet = ev.target instanceof Element ? ev.target.closest("#desk-sheet") : null;
    if (sheet) sheet.setAttribute("data-dirty", "");
  });

  document.addEventListener("change", function (ev) {
    var input = ev.target;
    if (!(input instanceof HTMLInputElement) || !input.form) return;
    var form = input.form;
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
    pressedBackdrop = ev.target instanceof Element && ev.target.id === "desk-sheet";
    var target = ev.target instanceof Element ? ev.target.closest(".float-button, .post-button") : null;
    if (!target) return;
    var box = target.getBoundingClientRect();
    target.style.setProperty("--press-x", ev.clientX - box.left + "px");
    target.style.setProperty("--press-y", ev.clientY - box.top + "px");
  }, true);
  document.addEventListener("keydown", function () { lastInteraction = Date.now(); }, true);
  // iOS applies :active press styles only when a touch listener exists.
  document.addEventListener("touchstart", function () {}, { passive: true });

  if (wideQuery) {
    if (wideQuery.addEventListener) wideQuery.addEventListener("change", checkWide);
    else if (wideQuery.addListener) wideQuery.addListener(checkWide);
  }

  if ("serviceWorker" in navigator) {
    navigator.serviceWorker.register("/sw.js").catch(function () {});
  }

  readClock();
  enhance();
  tick();
  setInterval(tick, 1000);
  connectLive();
  if (deskOn()) deskStart();
  else deskUpgrade();
})();
