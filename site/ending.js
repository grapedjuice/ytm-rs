/* The end of the home page: the name in the footer. Runs after home.js. */
(() => {
  "use strict";

  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  // says whether an element is on the screen, in a tab that's showing
  const watch = (el, opts, fn) => {
    let inside = false;
    const tell = () => fn(inside && !document.hidden);
    new IntersectionObserver((es) => { inside = es[es.length - 1].isIntersecting; tell(); }, opts).observe(el);
    document.addEventListener("visibilitychange", tell);
  };

  /* ---------------- the name in the footer ---------------- */
  const mark = $("[data-mark]");
  if (mark) {
    // [picture, height of the picture in letters, the part that shows, what it looks like from afar]. The first four are the
    // ones the letters start with (home.css has them too, for when this doesn't run). None may be dark all over.
    const PICS = [
      ["np-purple-power", 170, "44% 34%", "stripes"], ["home-dynamic-remix", 190, "30% 18%", "sky"], ["home-petal", 190, "62% 72%", "plum"], ["np-dynamic-background-blue-fanty-edit", 170, "64% 36%", "blue"],
      ["np-aeri", 150, "16% 20%", "stripes"], ["home-catppuccin-mocha", 170, "34% 46%", "slate"], ["np-carnaval", 160, "4% 42%", "plum"],
    ];
    // the file the striped Home page has loaded already, or else the smallest one with a real pixel for every one it covers
    const url = ([name, zoom]) => {
      const px = mark.offsetHeight * zoom / 100 * 16 / 9 * devicePixelRatio, strip = $(`.slice img[src*='${name}']`), had = strip && strip.complete && strip.currentSrc;
      return had && +had.match(/(\d+)\.webp/)[1] >= px ? had : `img/looks/${name}-${px < 862 ? 800 : px < 1640 ? 1600 : 2560}.webp`;
    };
    // Two pictures lie on each other in a letter. The lower one is always solid: the upper one fades in over it, or, when it
    // is the one showing, away from it. A letter changes once at a time, and rests a little after.
    const FADE = 850, REST = 450, INTENT = 80, EVERY = 2600, AFTER = 1500;
    const letters = $$(".end-l", mark).map((el, i) => ({ el, faces: $$("i", el), upper: false, pic: i, busy: true, timer: 0 }));
    const pause = (ms) => new Promise((r) => setTimeout(r, ms));
    const frame = () => new Promise((r) => requestAnimationFrame(r));
    // Loaded pictures are kept and handed from letter to letter, so they stay decoded. A second copy of one is only made when
    // the first is still fading out of another letter.
    const pool = PICS.map(() => []);
    const load = (n) => { const img = new Image(); img.alt = ""; img.src = url(PICS[n]); pool[n].push(img); return img; };
    const seen = (img, l) => letters.some((x) => x.faces.includes(img.parentNode) && ((x !== l && x.busy) || img.parentNode === x.faces[+x.upper]));
    const idle = (n, l) => pool[n].find((img) => !seen(img, l));
    const dress = async (l, face, n) => {
      const [, zoom, at] = PICS[n], [px, py] = at.split(" ");
      const img = idle(n, l) || load(n);
      if (img.parentNode !== face) face.replaceChildren(img);
      face.style.setProperty("--zoom", `${zoom}%`); face.style.setProperty("--px", px); face.style.setProperty("--py", py);
      try { await img.decode(); } catch (e) { pool[n] = pool[n].filter((x) => x !== img); throw e; } // a broken one is not handed on
    };
    let turn = 0, next = letters.length - 1;
    // the next theme that looks different from the other three letters, if possible one whose picture is free. There is always
    // one: five looks, four letters.
    const spare = (l) => {
      const free = PICS.map((_, i) => (next + 1 + i) % PICS.length).filter((n) => n !== l.pic && !letters.some((x) => x !== l && PICS[x.pic][3] === PICS[n][3]));
      return next = free.find((n) => idle(n, l)) ?? free[0];
    };
    const change = async (l) => {
      if (l.busy) return;
      l.busy = true;
      const before = l.pic, top = l.faces[1], up = !l.upper;
      l.pic = spare(l);
      try {
        await dress(l, l.faces[+up], l.pic);
        await frame(); await frame(); // on the graphics card before it is needed
        const fade = top.animate({ opacity: up ? [0, 1] : [1, 0] }, { duration: reduced.matches ? 180 : FADE, easing: "cubic-bezier(.45, 0, .4, 1)", fill: "forwards" });
        await fade.finished;
        top.style.opacity = up ? 1 : 0; fade.cancel();
        l.upper = up;
        await pause(REST);
      } catch { l.pic = before; }
      l.busy = false;
    };
    const near = new IntersectionObserver(async (es) => {
      if (!es.some((e) => e.isIntersecting)) return;
      near.disconnect();
      await Promise.all(letters.map(async (l) => {
        for (let tries = 0; tries < 4; tries++) {
          try { await dress(l, l.faces[0], l.pic); break; } catch { l.pic = spare(l); } // a picture that doesn't load: another one
        }
        l.busy = false;
      }));
      for (let n = letters.length; n < PICS.length; n++) await load(n).decode().catch(() => {}); // the rest, so that no swap waits for one
    }, { rootMargin: "100% 0px" });
    near.observe(mark);

    // by themselves they change one after another, while nobody is pointing at them
    let on = false, over = false, id = 0;
    const order = [2, 0, 3, 1];
    const wait = (ms) => { clearTimeout(id); if (on && !over && !reduced.matches) id = setTimeout(tick, ms); };
    const tick = () => {
      if (letters.some((l) => l.busy)) return wait(300);
      change(letters[order[turn++ % 4]]); wait(EVERY);
    };
    mark.addEventListener("pointerenter", () => { over = true; clearTimeout(id); });
    mark.addEventListener("pointerleave", () => { over = false; wait(AFTER); });
    letters.forEach((l) => {
      l.el.addEventListener("pointerenter", () => { clearTimeout(l.timer); l.timer = setTimeout(() => change(l), INTENT); });
      l.el.addEventListener("pointerleave", () => clearTimeout(l.timer));
      l.el.addEventListener("click", () => change(l));
    });
    reduced.addEventListener("change", () => wait(EVERY));
    watch(mark, { threshold: 0.35 }, (yes) => {
      if (yes) mark.classList.add("up");
      on = yes; wait(EVERY);
    });
  }

  window.aeriEnding = true; // see the end of home.js
})();
