/* Aeri home page. No framework, no build step. The WebGL scene is in scene.js, the lyrics demo in demo.js,
   the name in the footer in ending.js. */
(() => {
  "use strict";

  const me = document.currentScript;
  const root = document.documentElement;
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  // this file came so late that the page already shows all its text (see the head script): carry on, without fading text in
  const late = /no-js|slow/.test(root.className);
  if (late) { $$(".f").forEach((el) => el.classList.add("on", "now")); window.aeriShow("js"); }

  /* ---------------- header (the menu is in index.html) ---------------- */
  const nav = $("#nav");
  const stick = () => nav.classList.toggle("stuck", scrollY > 24);
  addEventListener("scroll", stick, { passive: true });
  stick();
  const load = (src) => new Promise((ok, no) => {
    const s = document.createElement("script");
    s.src = src; s.onload = ok; s.onerror = no; document.head.append(s);
  });

  /* ---------------- text racks into focus ---------------- */
  const reveal = $$(".f");
  if ("IntersectionObserver" in window && !reduced.matches && !late) {
    const io = new IntersectionObserver((es) => es.forEach((e) => {
      if (!e.isIntersecting) return;
      if (glide) e.target.classList.add("now"); // flying past: no fade that nobody would see
      e.target.classList.add("on"); io.unobserve(e.target);
    }), { rootMargin: "0px 0px -10% 0px" });
    reveal.forEach((el) => io.observe(el));
  } else reveal.forEach((el) => el.classList.add("on"));
  // following a link to a section: its text is there at once
  const land = (hash) => {
    const el = hash.length > 1 && document.getElementById(hash.slice(1));
    if (el) $$(".f", el.closest("section") || el).forEach((f) => f.classList.add("on", "now"));
  };
  addEventListener("hashchange", () => land(location.hash));
  land(location.hash);

  /* ---------------- the line-up: one window, four themes ---------------- */
  const line = $("#themes"), stage = $(".stage"), poster = $(".poster");
  const stops = $$("[data-stop]");
  const looks = stops.map((b) => ({ ...b.dataset, color: b.style.getPropertyValue("--c"), light: b.style.getPropertyValue("--g") || b.style.getPropertyValue("--c") }));
  const N = looks.length;
  const SWAP = 0.85, SLACK = 0.07; // how far into a stop the next theme takes over, and how far back before it returns
  const LOOK_MS = 800; // one change, however fast the page moves
  let top = 0, room = 1;
  const measure = () => { top = line.offsetTop; room = Math.max(1, line.offsetHeight - innerHeight); };
  // where the page is at scroll position y: the dive (0 to 1), the stop with its fraction, and how far past the end
  const at = (y) => ({
    hero: clamp(y / innerHeight),
    dive: clamp((y - innerHeight * 0.15) / (top - innerHeight * 0.15)),
    f: clamp((y - top) / room) * (N - 0.3),
    past: clamp((y - top - room) / innerHeight),
  });
  // where the window rests under the header, in pixels: its height and its middle (the same numbers as .stage in home.css)
  const dock = () => { const h = Math.min(innerWidth * 0.36, innerHeight - 300); return { h, y: (innerHeight - h - 40) / 2 + h / 2 }; };

  // Scrolling only picks the theme (goal); time plays the change. k runs from 0 to 1 while the window goes from one to
  // the other, and is 0 at rest. dir is 1 going down the line-up and -1 going back up.
  const look = { from: 0, to: 0, k: 0, dir: 1 };
  const tn = $("[data-tn]"), words = $("[data-words]");
  let goal = 0, said = -1;
  const paint = () => { // the name goes out with the old theme and comes in with the new one
    const { from, to, k, dir } = look, n = k < 0.46 ? from : to, l = looks[n];
    if (n !== said) {
      said = n;
      tn.textContent = l.name; tn.style.color = l.color; tn.classList.toggle("long", l.name.length > 18);
      stage.style.setProperty("--g", l.light);
      words.textContent = l.by ? `Theme by ${l.by}` : "The default look";
      stops.forEach((b, j) => (j === n ? b.setAttribute("aria-current", "true") : b.removeAttribute("aria-current")));
    }
    const pic = `img/looks/np-${l.slug}-${dock().h * 16 / 9 * devicePixelRatio > 1600 ? 2560 : 1600}.webp`; // until the scene is there
    if (scrollY > innerHeight && !root.classList.contains("gl-on") && poster.getAttribute("src") !== pic) poster.src = pic;
    const t = k === 0 ? 1 : k < 0.46 ? 1 - k / 0.46 : (k - 0.46) / 0.54, on = t * t * (3 - 2 * t), y = (k < 0.46 ? -12 : 20) * dir * (1 - on);
    for (const el of [tn, words]) { el.style.opacity = on.toFixed(3); el.style.transform = y ? `translateY(${y.toFixed(1)}px)` : ""; }
  };
  const dress = (n) => { goal = look.from = look.to = n; look.k = 0; paint(); }; // at once, for when nobody can see it
  // the scene passes its own, slower dive
  const caption = (y, dive) => {
    const p = at(y); if (dive !== undefined) p.dive = dive;
    stage.classList.toggle("showing", p.dive > 0.985 && p.past < 0.12);
    return p;
  };

  /* ---------------- moving the page: links glide, wheels are smoothed, themes change ---------------- */
  let lenis = null, glide = null, raf = 0, drove = -1, last = 0, lastY = scrollY, speed = 0, dest = scrollY, since = 0;
  const jump = (y) => scrollTo({ top: y, behavior: "instant" });
  const letGo = () => { glide = null; if (lenis) lenis.reset(); }; // the reader takes over
  // aim() is asked on every frame, so the page lands where the target is by then, whatever loaded on the way
  const glideTo = (aim) => {
    const y = scrollY, far = Math.abs(aim() - y), v = glide || (lenis && lenis.isSmooth) ? speed : 0;
    letGo();
    if (reduced.matches || far < 2) return jump(aim());
    glide = { aim, from: y, v, t: 0, ms: 700 + 200 * Math.min(1, far / (innerHeight * 6)) }; // v: carry on at the speed the page already has
    start();
  };
  const theme = (ms, dt) => {
    if (!root.classList.contains("gl")) return false;
    const y = scrollY, to = glide ? clamp(glide.aim(), 0, 1e9) : lenis && lenis.isSmooth ? lenis.targetScroll : y; // where the page is going
    if (Math.abs(to - dest) > 1) { dest = to; since = ms; }
    const q = at(to), n = q.f + 1 - SWAP;
    const want = n > goal + 1 + SLACK || n < goal - SLACK ? clamp(Math.floor(n), 0, N - 1) : goal;
    if (at(y).past >= 1) { if (want !== look.to || look.k) dress(want); return false; }
    // on the way out of the line-up the window keeps what it wears; in a hard flick it waits to see where that ends
    const slow = Math.abs(speed) < innerHeight * 0.0012, open = q.past < 0.5 || (slow && !glide);
    if (want !== goal && open && (slow || ms - since > 90)) goal = want;
    if (look.from === look.to && goal !== look.to) { look.to = goal; look.dir = Math.sign(goal - look.from); }
    if (look.from !== look.to) {
      if (goal !== look.from && goal !== look.to && look.k < 0.05) { look.to = goal; look.dir = Math.sign(goal - look.from); }
      const back = goal === look.from, step = Math.min(dt, 40) / LOOK_MS * (back || goal === look.to ? 1 : 1.6); // a third theme waits for a quicker end to this change
      look.k = clamp(look.k + (back ? -step : step));
      if (look.k === 0) look.to = look.from;
      if (look.k === 1) { look.from = look.to; look.k = 0; }
      paint();
    }
    return look.from !== look.to || goal !== look.to || (want !== goal && !glide);
  };
  // once per frame, from whichever loop comes first: the scene's or the one below. Says whether it moved the page itself.
  let moved = false, busy = false;
  const drive = (ms) => {
    if (ms === drove) return moved;
    const dt = last && ms - last < 200 ? Math.max(1, ms - last) : 16; drove = last = ms; moved = false;
    if (glide) {
      const g = glide, t = clamp((g.t += Math.min(dt, 90)) / g.ms), s = t ** 1.35, cap = root.scrollHeight - innerHeight, w = clamp(1 - g.t / 260);
      moved = true;
      if (t === 1) { glide = null; jump(g.aim()); }
      else jump(clamp(g.from + (clamp(g.aim(), 0, cap) - g.from) * (1 - (1 - s) ** 3) + g.v * g.t * w ** 3, 0, cap));
    } else if (lenis && lenis.isSmooth) {
      if (!lenis.time || ms - lenis.time > 100) lenis.time = ms - Math.min(dt, 16);
      moved = true; lenis.raf(ms);
    }
    const y = scrollY; speed += ((y - lastY) / dt - speed) * 0.4; lastY = y;
    if (Math.abs(speed) < 0.01) speed = 0;
    busy = theme(ms, dt) || !!glide || !!(lenis && lenis.isSmooth);
    return moved;
  };
  const start = () => { if (!raf) raf = requestAnimationFrame((ms) => { raf = 0; drive(ms); if (busy) start(); }); };
  addEventListener("scroll", start, { passive: true });

  // links within the page: a quick glide, then the address and the keyboard's place, as a plain link would do
  const goTo = (hash) => {
    const el = document.getElementById(hash.slice(1));
    if (!el) return false;
    const lift = parseFloat(getComputedStyle(el).scrollMarginTop) + parseFloat(getComputedStyle(root).scrollPaddingTop);
    land(hash);
    if (location.hash !== hash) history.pushState(null, "", hash); // before moving, so that Back returns here
    if (!el.hasAttribute("tabindex")) { el.tabIndex = -1; el.addEventListener("blur", () => el.removeAttribute("tabindex"), { once: true }); }
    el.focus({ preventScroll: true });
    glideTo(() => el.getBoundingClientRect().top + scrollY - lift);
    return true;
  };
  document.addEventListener("click", (e) => {
    const a = e.target.closest('a[href^="#"]');
    if (a && !e.defaultPrevented && e.button === 0 && !e.ctrlKey && !e.metaKey && !e.shiftKey && !e.altKey && goTo(a.hash)) e.preventDefault();
  });
  stops.forEach((b, i) => b.addEventListener("click", () => { measure(); glideTo(() => top + ((i + 0.3) / (N - 0.3)) * room); }));

  // anything the reader does stops a glide at once
  addEventListener("wheel", () => { if (glide) letGo(); start(); }, { passive: true, capture: true });
  addEventListener("touchstart", () => { if (glide) letGo(); }, { passive: true });
  addEventListener("keydown", (e) => { if (/^(Arrow|Page|Home|End|Tab| )/.test(e.key)) letGo(); }, { capture: true });
  addEventListener("pointerdown", (e) => { if (e.clientX >= root.clientWidth) letGo(); }); // the scroll bar
  addEventListener("popstate", letGo);

  // Notched mouse wheels get a short glide. Touch is left alone, and so are trackpads, which are smooth already: a
  // gesture that starts with a small step is one.
  if (me.dataset.lenis && matchMedia("(any-pointer: fine)").matches && !reduced.matches) load(me.dataset.lenis).then(() => {
    if (reduced.matches) return;
    let at = 0, wheel = false;
    lenis = new window.Lenis({ lerp: 0.18, virtualScroll: ({ event: e }) => {
      if (!e.type.includes("wheel")) return true;
      if (e.timeStamp - at > 180) { wheel = e.deltaMode === 1 || (Math.abs(e.wheelDeltaY || 0) >= 100 && Math.abs(e.deltaY) >= 30); if (!wheel && lenis.isSmooth) lenis.reset(); }
      at = e.timeStamp;
      return wheel;
    } });
    reduced.addEventListener("change", () => { if (lenis) { lenis.destroy(); lenis = null; } glide = null; }, { once: true });
  }).catch(() => {}); // without it the wheel scrolls as the browser has it

  /* ---------------- keeping the reader's place when the page changes length ---------------- */
  const parts = $$("main > section");
  let place = null, wide = innerWidth, tall = innerHeight;
  const mark = () => {
    if (innerWidth !== wide || innerHeight !== tall) return; // mid-resize: the place from before it is the one to keep
    const el = parts.filter((s) => s.getBoundingClientRect().top <= 120).pop();
    if (el) place = { el, off: el.getBoundingClientRect().top, f: clamp((scrollY - top) / room), look: goal };
  };
  addEventListener("scroll", mark, { passive: true });

  const swipe = $(".looks"), dots = $("[data-dots]");
  const still = () => { // the page without the scene: a plain list, swiped sideways on phones
    const was = root.classList.contains("gl");
    if (was) mark();
    letGo();
    root.classList.remove("gl", "gl-on", "gl-off", "still", "own-word");
    swipe.tabIndex = swipe.scrollWidth > swipe.clientWidth ? 0 : -1;
    if (!was || !place || place.el === parts[0]) return;
    const { el, off, look } = place, y = el.getBoundingClientRect().top;
    if (el === line) {
      const li = swipe.children[look], box = li.getBoundingClientRect();
      if (swipe.tabIndex === 0) swipe.scrollTo({ left: li.offsetLeft - swipe.children[0].offsetLeft, behavior: "instant" });
      jump(scrollY + box.top - 110);
    } else jump(scrollY + y - Math.max(off, 160 - el.offsetHeight));
    place = null;
  };

  // phones: which theme of the four is in view
  dots.append(...looks.map((l) => { const i = document.createElement("i"); i.style.setProperty("--c", l.color); return i; }));
  const count = () => {
    const step = swipe.children[1].offsetLeft - swipe.children[0].offsetLeft, end = swipe.scrollLeft + swipe.clientWidth > swipe.scrollWidth - 4;
    const n = end ? N - 1 : clamp(Math.round(swipe.scrollLeft / (step || 1)), 0, N - 1);
    [...dots.children].forEach((d, i) => d.classList.toggle("on", i === n));
  };
  swipe.addEventListener("scroll", count, { passive: true });
  count();

  // the still windows are 800 pixels wide, enough for phones and most screens; where they are shown larger, they get more
  const crisp = () => { if (innerWidth > 899) $$(".orbit img").forEach((el) => { const src = el.getAttribute("src"); el.sizes = `${el.style.getPropertyValue("--w")}vh`; el.srcset = `${src} 800w, ${src.replace("-800", "-1600")} 1600w`; }); };

  let scene = null;
  if (root.classList.contains("gl")) {
    measure();
    new ResizeObserver(measure).observe(document.body);
    addEventListener("scroll", () => { if (!scene) paint(); if (!scene || !scene.running()) caption(scrollY); }, { passive: true });
    caption(scrollY);
    dress(clamp(Math.floor(at(scrollY).f + 1 - SWAP), 0, N - 1));
    mark();

    let over = false; // gone to the still version, for good
    const leave = new AbortController(); // stops the scene, however far it has come, and lets go of what it holds
    const plain = () => {
      over = true; leave.abort(); scene = null;
      Object.values(pics).forEach((p) => p.then((im) => im.close(), () => {}));
      still(); crisp();
    };
    // ten seconds in front of the reader without a scene is a stall
    const stall = () => new Promise((_, no) => {
      let left = 10;
      const id = setInterval(() => { if (!document.hidden && --left <= 0) { clearInterval(id); no(new Error("stalled")); } }, 1000);
    });
    // How the scene comes in, asked when it is ready: the windows fly in on a page opened at the top, take over from the
    // still ones where those show already, and are simply there on a page opened or scrolled further down.
    const arrive = () => (scrollY > innerHeight * 0.3 || (location.hash.length > 1 && location.hash !== "#top") ? "there" : root.classList.contains("still") ? "over" : "fly");
    // pictures for the scene, decoded away from the main thread; the ring's are the still windows', on their way already
    const bitmap = async (url) => createImageBitmap(await (await fetch(url)).blob(), { imageOrientation: "flipY", premultiplyAlpha: "none", colorSpaceConversion: "none" });
    const pics = {};
    $$(".orbit img").forEach((el) => { const url = el.getAttribute("src"); (pics[url] = bitmap(url)).catch(() => {}); });
    const start = () => {
      const made = load(me.dataset.three).then(() => load(me.dataset.scene)).then(() => window.aeriScene({ canvas: $("#gl"), looks, look, at, caption, drive, dock, arrive, bitmap, pics, signal: leave.signal, onLost: plain }));
      Promise.race([made, stall()]).then((s) => { if (over) return; scene = s; root.classList.add("gl-on"); }).catch(() => { if (!over) plain(); });
    };
    requestAnimationFrame(() => setTimeout(() => { if (!over) start(); })); // right after the first paint

    // a window made small, or reduced motion turned on, goes to the still version (and stays there until a reload)
    const small = matchMedia("(max-width: 899px), (max-height: 599px)");
    const quit = () => { if (!over && (small.matches || reduced.matches)) plain(); };
    small.addEventListener("change", quit);
    reduced.addEventListener("change", quit);
    quit(); // it may have happened before this file was here
    addEventListener("resize", () => {
      if (over) return;
      if (small.matches) quit();
      else if (place && place.el === line) { letGo(); measure(); jump(top + place.f * room); } // the same theme at the new size
    });
  } else { still(); crisp(); }
  addEventListener("resize", () => { wide = innerWidth; tall = innerHeight; if (!root.classList.contains("gl")) still(); count(); });

  /* ---------------- one Home page in strips ---------------- */
  // the strip under the pointer, or the one tapped or chosen with the keyboard, opens and says whose theme it is
  const cut = $("[data-cut]"), slices = $$(".slice", cut), cutNow = $("[data-cut-now]");
  const narrow = matchMedia("(max-width: 899px)");
  const open = (n) => {
    const wide = narrow.matches ? 52 : 45, thin = (100 - wide) / (slices.length - 1);
    let x = 0;
    slices.slice(1).forEach((_, i) => { x += n < 0 ? 100 / slices.length : i === n ? wide : thin; cut.style.setProperty(`--b${i + 1}`, `${x.toFixed(2)}%`); });
    const { name, by } = n < 0 ? {} : slices[n].dataset;
    cutNow.textContent = !name ? "" : by ? `${name} by ${by}` : `${name}, the default look`;
    shown = n;
    slices.forEach((s, i) => s.setAttribute("aria-pressed", i === n));
  };
  let shown = -1;
  const toggle = (i) => open(shown === i ? -1 : i);
  slices.forEach((s, i) => { // buttons, named by their pictures; without this file they are only pictures
    s.tabIndex = 0; s.setAttribute("role", "button"); s.setAttribute("aria-pressed", "false");
    s.addEventListener("pointerenter", (e) => { if (e.pointerType === "mouse") open(i); });
    s.addEventListener("click", (e) => { if (e.pointerType !== "mouse") toggle(i); });
    s.addEventListener("keydown", (e) => {
      if ((e.key !== "Enter" && e.key !== " ") || e.ctrlKey || e.metaKey || e.altKey) return;
      e.preventDefault(); if (!e.repeat) toggle(i);
    });
  });
  cut.addEventListener("pointerleave", (e) => { if (e.pointerType === "mouse") open(-1); });

  /* ---------------- copy button ---------------- */
  $$("[data-copy]").forEach((btn) => btn.addEventListener("click", async () => {
    const text = $(btn.dataset.copy).textContent.trim();
    try { await navigator.clipboard.writeText(text); btn.textContent = "Copied"; }
    catch { btn.textContent = "Select and copy"; getSelection().selectAllChildren($(btn.dataset.copy)); }
    setTimeout(() => (btn.textContent = "Copy"), 1800);
  }));

  /* ---------------- the visitor's own system ---------------- */
  // Its download card is highlighted and leads, and the main buttons name it. Anything unknown gets the plain page.
  const agent = navigator.userAgent, platform = navigator.userAgentData?.platform || navigator.platform || agent;
  const os = /Android/i.test(agent) || platform === "Android" ? "android"
    : /iPhone|iPad|iPod/i.test(agent) || (/mac/i.test(platform) && navigator.maxTouchPoints > 1) ? "ios" // an iPad says it is a Mac
    : /mac/i.test(platform) ? "macos" : /win/i.test(platform) ? "windows" : /linux|x11/i.test(platform) ? "linux" : null;
  if (os) {
    const name = { windows: "Download for Windows", macos: "Download for macOS", linux: "Download for Linux", android: "Get it for Android", ios: "Get it for your computer" }[os];
    $$("[data-os-label]").forEach((el) => (el.textContent = name));
    $$(`[data-os="${os}"]`).forEach((el) => el.classList.add("me"));
  }
  // the last button on the page goes straight to the visitor's file
  const finish = $("[data-end-os]"), mine = $(`.end-card[data-os="${os}"]`);
  if (mine) finish.href = mine.href;
  if (os === "android") $$('[data-os-label], .nav > .btn, .menu-out [href="#download"]').forEach((a) => { a.href = mine.href; a.rel = "noopener"; }); // no single file: every release is a prerelease, with one APK per processor

  /* ---------------- live GitHub data ---------------- */
  const REPO = "grapedjuice/aeri";
  const cached = (key, url) => {
    try {
      const hit = JSON.parse(sessionStorage.getItem(key) || "null");
      if (hit && Date.now() - hit.at < 10 * 60 * 1000) return Promise.resolve(hit.data);
    } catch {}
    return fetch(url, { headers: { Accept: "application/vnd.github+json" } })
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then((data) => { try { sessionStorage.setItem(key, JSON.stringify({ at: Date.now(), data })); } catch {} return data; });
  };
  const SAVED_MAX_AGE = 7 * 24 * 60 * 60 * 1000; // an older saved release is ignored, so it never lingers
  const fresh = (savedAt) => typeof savedAt === "number" && savedAt <= Date.now() + 60000 && Date.now() - savedAt < SAVED_MAX_AGE;
  // The last release we saw is named at once; with nothing saved, or if the fetch fails, no version is shown.
  const showRelease = (tag) => {
    if (!tag) return;
    $$("[data-version]").forEach((el) => (el.textContent = tag));
    $$("[data-rel]").forEach((el) => (el.hidden = false));
  };
  try {
    const saved = JSON.parse(localStorage.getItem("ytmrs-release-seen") || "null");
    if (saved && typeof saved.tag === "string" && fresh(saved.savedAt)) showRelease(saved.tag);
  } catch {}
  cached("ytmrs-release", `https://api.github.com/repos/${REPO}/releases/latest`).then((rel) => {
    if (!rel || !rel.tag_name) return;
    showRelease(rel.tag_name);
    try { localStorage.setItem("ytmrs-release-seen", JSON.stringify({ tag: rel.tag_name, savedAt: Date.now() })); } catch {}
    const assets = rel.assets || [];
    // Each file is there under the app's name and its old one (ytm-rs-...); older releases have only the old.
    const find = (re) => { const hits = assets.filter((a) => re.test(a.name)); return hits.find((a) => a.name.startsWith("aeri")) || hits[0]; };
    const builds = {
      windows: { x86: find(/setup-[\d.]+\.exe$/i), arm: find(/setup-[\d.]+-arm64\.exe$/i) },
      macos: { arm: find(/setup-[\d.]+-macos-aarch64\.dmg$/i), x86: find(/setup-[\d.]+-macos-x86_64\.dmg$/i) },
    };
    const show = (system, file, chip) => {
      if (!file) return;
      $$(`[data-os="${system}"]`).forEach((a) => (a.href = file.browser_download_url));
      if (system === os) finish.href = file.browser_download_url;
      $$(`[data-size="${system}"]`).forEach((el) => { el.textContent = `${chip}, ${(file.size / 1e6).toFixed(1)} MB`; });
    };
    // Macs default to Apple silicon, everything else to x64; Chromium reports the CPU and corrects it.
    show("windows", builds.windows.x86, "x64");
    show("macos", builds.macos.arm, "Apple silicon");
    if (builds.macos.x86) $("[data-intel]").href = builds.macos.x86.browser_download_url; // Safari and Firefox don't say which Mac it is
    // Linux keeps the releases page: its card names formats (.deb, .rpm, Arch, AppImage) that no single file matches.
    navigator.userAgentData?.getHighEntropyValues?.(["architecture"]).then((h) => {
      if (os === "windows" && h.architecture === "arm") show("windows", builds.windows.arm, "ARM");
      if (os === "macos" && h.architecture === "x86") show("macos", builds.macos.x86, "Intel");
    }).catch(() => {});
  }).catch(() => {});

  // ending.js failed: the name in the footer is dressed by home.css, as it is without scripts
  addEventListener("load", () => { if (!window.aeriEnding) root.classList.add("no-ending"); }, { once: true });

  // demo.js is late or failed: a still picture stands in for the lyrics demo, until the demo says that it is ready
  let demo = false;
  const stand = (on) => {
    if (on === root.classList.contains("no-demo")) return;
    if (lenis && lenis.isSmooth) lenis.reset(); // it would go on to where the page was before the change
    const names = [...root.classList].filter((c) => c !== "no-demo");
    const top = (s) => $(s).getBoundingClientRect().top, past = top(on ? ".player" : ".lyr-still") < 80, below = top(".lyrics .after");
    window.aeriShow([...names, ...(on ? ["no-demo"] : [])].join(" "));
    if (past) scrollBy(0, top(".lyrics .after") - below); // it starts above the screen, or under the header: what follows it stays in place
  };
  const wait = () => { if (!demo) stand(true); };
  window.aeriDemo = () => { demo = true; stand(false); };
  setTimeout(wait, 2000);
  addEventListener("load", wait, { once: true });

  window.aeriReady = true; // the head script leaves the page alone from here
})();
