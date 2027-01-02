/* The live lyrics demo: さくら さくら in the app's own lyric style. */
(() => {
  "use strict";

  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

  // the demo song's cover: cherry blossoms against a spring dusk, drawn once and reused as the warp texture
  function drawDemoCover(c) {
    const g = c.getContext("2d"), S = c.width;
    let seed = 11; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const sky = g.createLinearGradient(0, 0, 0, S);
    sky.addColorStop(0, "#5b4a8c"); sky.addColorStop(0.45, "#c98bb3"); sky.addColorStop(0.75, "#f7c1b8"); sky.addColorStop(1, "#ffe1c4");
    g.fillStyle = sky; g.fillRect(0, 0, S, S);
    // low sun and haze (kasumi)
    const sun = g.createRadialGradient(S * 0.3, S * 0.7, 0, S * 0.3, S * 0.7, S * 0.42);
    sun.addColorStop(0, "rgba(255,244,226,.95)"); sun.addColorStop(0.18, "rgba(255,236,214,.7)"); sun.addColorStop(1, "rgba(255,220,200,0)");
    g.fillStyle = sun; g.fillRect(0, 0, S, S);
    // distant hills fading into mist
    [["rgba(120,92,140,.55)", 0.78, 0.07], ["rgba(96,70,118,.7)", 0.86, 0.05]].forEach(([col, base, amp], k) => {
      g.fillStyle = col; g.beginPath(); g.moveTo(0, S);
      for (let x = 0; x <= S; x += 8) g.lineTo(x, S * (base - amp * Math.sin(x / S * 5 + k * 2) - amp * 0.5 * Math.sin(x / S * 13 + k)));
      g.lineTo(S, S); g.fill();
    });
    // branches
    const branches = [];
    const branch = (x, y, ang, len, w, depth) => {
      const x2 = x + Math.cos(ang) * len, y2 = y + Math.sin(ang) * len;
      g.strokeStyle = "#2a1620"; g.lineWidth = w; g.lineCap = "round";
      g.beginPath(); g.moveTo(x, y); g.quadraticCurveTo((x + x2) / 2 + (rnd() - 0.5) * len * 0.3, (y + y2) / 2 + (rnd() - 0.5) * len * 0.3, x2, y2); g.stroke();
      branches.push([x2, y2, depth]);
      if (depth > 0) { branch(x2, y2, ang - 0.35 - rnd() * 0.4, len * 0.72, w * 0.62, depth - 1); branch(x2, y2, ang + 0.3 + rnd() * 0.4, len * 0.66, w * 0.58, depth - 1); }
    };
    branch(S * 1.04, S * 0.06, Math.PI * 0.86, S * 0.3, S * 0.032, 4);
    branch(S * 1.02, S * 0.42, Math.PI * 1.04, S * 0.2, S * 0.02, 3);
    // blossoms clustered on the twigs
    const flower = (x, y, r, col) => {
      g.fillStyle = col;
      for (let i = 0; i < 5; i++) { const a = i / 5 * Math.PI * 2 + r; g.beginPath(); g.ellipse(x + Math.cos(a) * r * 0.55, y + Math.sin(a) * r * 0.55, r * 0.5, r * 0.36, a, 0, 7); g.fill(); }
      g.fillStyle = "#c2416a"; g.beginPath(); g.arc(x, y, r * 0.16, 0, 7); g.fill();
    };
    branches.forEach(([x, y, d]) => {
      const n = d < 2 ? 7 : 3;
      for (let i = 0; i < n; i++) {
        const r = S * (0.018 + rnd() * 0.016);
        flower(x + (rnd() - 0.5) * S * 0.09, y + (rnd() - 0.5) * S * 0.07, r, ["#ffd9e6", "#ffc3d6", "#ffe9f0", "#f9a8c4"][Math.floor(rnd() * 4)]);
      }
    });
    // drifting petals
    for (let i = 0; i < 26; i++) {
      g.fillStyle = `rgba(255,${200 + rnd() * 40 | 0},${215 + rnd() * 30 | 0},${0.55 + rnd() * 0.4})`;
      g.beginPath(); g.ellipse(rnd() * S * 0.8, S * 0.25 + rnd() * S * 0.7, S * 0.011, S * 0.006, rnd() * 3, 0, 7); g.fill();
    }
    // title
    g.fillStyle = "rgba(42,22,32,.88)"; g.font = `700 ${S * 0.055}px "Hiragino Sans", "Yu Gothic UI", "Noto Sans JP", "Noto Sans CJK JP", sans-serif`;
    g.fillText("さくら さくら", S * 0.07, S * 0.93);
    return c;
  }

  /* ---------------- WebGL warp (Kawarp-style) ---------------- */
  const VS = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}";
  const FS = `precision mediump float;
uniform sampler2D tex;uniform vec2 res;uniform float t,sat;
vec2 rot(vec2 v,float a){float c=cos(a),s=sin(a);return mat2(c,-s,s,c)*v;}
vec3 layer(vec2 uv,float sp,float sc,float ph){
  vec2 q=rot(uv-.5,t*sp+ph)*sc;
  q+=.09*vec2(sin(q.y*4.+t*.7+ph),cos(q.x*3.5-t*.6+ph));
  return texture2D(tex,q+.5,4.5).rgb;}
void main(){
  vec2 uv=gl_FragCoord.xy/res;float asp=res.x/res.y;
  vec2 u=vec2((uv.x-.5)*max(asp,1.)+.5,(uv.y-.5)*max(1./asp,1.)+.5);
  vec3 c;
  c=layer(u,.05,1.1,0.)*.45+layer(u,-.035,.75,2.1)*.35+layer(u,.022,1.6,4.2)*.2;
  float l=dot(c,vec3(.299,.587,.114));c=mix(vec3(l),c,sat);
  float v=smoothstep(1.25,.25,length(uv-.5));c*=mix(.55,1.,v);
  gl_FragColor=vec4(c,1.);}`;

  function makeWarp(canvas, source, opts = {}) {
    const gl = canvas.getContext("webgl", { antialias: false, alpha: false, preserveDrawingBuffer: false, powerPreference: "low-power" });
    if (!gl) { canvas.style.background = "radial-gradient(circle at 25% 20%, #a5637f, #3d2a52 75%)"; canvas.classList.add("is-ready"); return null; }
    const sh = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return s; };
    const pr = gl.createProgram();
    gl.attachShader(pr, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, FS)); gl.linkProgram(pr);
    if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) return null;
    gl.useProgram(pr);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(pr, "p"); gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    const tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.MIRRORED_REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.MIRRORED_REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    const upload = (src) => { gl.bindTexture(gl.TEXTURE_2D, tex); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, src); gl.generateMipmap(gl.TEXTURE_2D); };
    upload(source);
    const U = (n) => gl.getUniformLocation(pr, n);
    const uRes = U("res"), uT = U("t"), uSat = U("sat");
    const state = { sat: opts.sat ?? 1.3, visible: true, t0: performance.now() - 20000, raf: 0 };
    const scale = opts.scale ?? 0.18; // render small, the GPU's bilinear upscale is the blur
    const resize = () => {
      const r = canvas.getBoundingClientRect();
      canvas.width = Math.max(32, Math.round(r.width * scale));
      canvas.height = Math.max(32, Math.round(r.height * scale));
      gl.viewport(0, 0, canvas.width, canvas.height);
      draw(performance.now());
    };
    const draw = (now) => {
      gl.uniform2f(uRes, canvas.width, canvas.height);
      gl.uniform1f(uT, (now - state.t0) / 1000 * (opts.speed ?? 1));
      gl.uniform1f(uSat, state.sat);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };
    let last = 0;
    const loop = (now) => {
      state.raf = 0;
      if (!state.visible || document.hidden) return;
      if (now - last > 1000 / 30) { draw(now); last = now; } // 30 fps is plenty for a slow warp, same budget as the app
      state.raf = requestAnimationFrame(loop);
    };
    const start = () => { if (!reduced && !state.raf) state.raf = requestAnimationFrame(loop); };
    new ResizeObserver(resize).observe(canvas);
    new IntersectionObserver((es) => { state.visible = es[0].isIntersecting; if (state.visible) start(); }).observe(canvas);
    document.addEventListener("visibilitychange", () => { if (!document.hidden) start(); });
    resize(); start();
    requestAnimationFrame(() => canvas.classList.add("is-ready"));
    return { upload };
  }

  /* ---------------- lyrics demo ---------------- */
  // さくら さくら: traditional Japanese folk song, lyrics first published 1888 (public domain)
  const LINES = [
    { t: 1.4, jp: "さくら さくら", ro: "sakura sakura", tr: "Cherry blossoms, cherry blossoms" },
    { t: 5.2, jp: "弥生の空は", ro: "yayoi no sora wa", tr: "Across the sky of early spring" },
    { t: 8.6, jp: "見わたす限り", ro: "miwatasu kagiri", tr: "As far as the eye can see" },
    { t: 12.0, jp: "かすみか雲か", ro: "kasumi ka kumo ka", tr: "Is it mist, or is it clouds?" },
    { t: 15.6, jp: "匂いぞ出ずる", ro: "nioi zo izuru", tr: "Their fragrance fills the air" },
    { t: 19.2, jp: "いざや いざや", ro: "izaya izaya", tr: "Come now, come now" },
    { t: 22.6, jp: "見にゆかん", ro: "mi ni yukan", tr: "Let's go and see them" },
  ];
  const DUR = 30;
  // the default look's numbers, from the app: how far lines fade ahead (from, less per line, at least) and behind
  const AHEAD = 0.38, STEP = 0.03, LEAST = 0.22, PAST = 0.38;

  const player = $("[data-player]");
  if (player) {
    const track = $("[data-track]", player);
    const box = $("[data-lyrics]", player);
    const playBtn = $("[data-play]", player);
    const fill = $("[data-fill]", player);
    const prog = $("[data-progress]", player);
    const timeEl = $("[data-time]", player);
    $("[data-dur]", player).textContent = "0:30";
    const cover = drawDemoCover($("[data-cover]", player));
    const warp = makeWarp($('[data-warp="player"]', player), cover, { sat: 1.25, scale: 0.12, speed: 1.6 });

    track.innerHTML = LINES.map((l, i) => `<button type="button" class="lyr" data-i="${i}" aria-label="Jump to line ${i + 1}: ${l.tr}"><span class="lyr__jp" lang="ja" data-text="${l.jp}"><span class="lyr__fill">${l.jp}</span></span><span class="lyr__ro">${l.ro}</span><span class="lyr__tr">${l.tr}</span></button>`).join("");
    const rows = $$(".lyr", track);
    player.classList.add("show-romaji", "show-trans");

    let t = 0, playing = !reduced, visible = false, lastNow = 0, active = -2;
    const fmt = (s) => `0:${String(Math.floor(s)).padStart(2, "0")}`;
    const activeAt = (s) => { let a = -1; LINES.forEach((l, i) => { if (s >= l.t) a = i; }); return a; };

    let held = null; // the line the keyboard is on: it stays in view until it is chosen or left
    const layout = () => {
      const anchor = box.clientHeight * 0.42;
      const i = Math.max(0, active);
      const row = held || rows[i];
      const y = anchor - (row.offsetTop + row.offsetHeight / 2);
      track.style.transform = `translateY(${y.toFixed(1)}px)`;
    };
    const paintLines = () => {
      rows.forEach((row, i) => {
        const d = i - active;
        const a = d === 0 ? 1 : d < 0 ? PAST : Math.max(AHEAD - Math.min(d, 6) * STEP, LEAST);
        row.style.setProperty("--a", a);
        row.classList.toggle("is-active", d === 0);
      });
      layout();
    };
    const render = () => {
      const a = activeAt(t);
      if (a !== active) { active = a; paintLines(); }
      if (active >= 0) {
        const start = LINES[active].t, end = (LINES[active + 1]?.t ?? DUR - 3);
        rows[active].style.setProperty("--p", clamp((t - start) / ((end - start) * 0.82), 0, 1.1).toFixed(3));
      }
      fill.style.width = `${(t / DUR) * 100}%`;
      prog.setAttribute("aria-valuenow", Math.round((t / DUR) * 100));
      prog.setAttribute("aria-valuetext", `${Math.floor(t)} of ${DUR} seconds`);
      timeEl.textContent = fmt(t);
    };
    let raf = 0;
    const loop = (now) => {
      raf = 0;
      const dt = lastNow ? (now - lastNow) / 1000 : 0; lastNow = now;
      if (playing) { t += Math.min(dt, 0.1); if (t >= DUR) t = 0; }
      render();
      if (visible && playing && !document.hidden) raf = requestAnimationFrame(loop); else lastNow = 0;
    };
    const kick = () => { if (visible && playing && !raf) { lastNow = 0; raf = requestAnimationFrame(loop); } };
    new IntersectionObserver((es) => { visible = es[0].isIntersecting; kick(); }, { threshold: 0.2 }).observe(player);
    document.addEventListener("visibilitychange", kick);

    const setPlaying = (p) => {
      playing = p; playBtn.classList.toggle("is-paused", !p);
      playBtn.setAttribute("aria-label", p ? "Pause" : "Play"); kick();
    };
    setPlaying(playing);
    playBtn.addEventListener("click", () => setPlaying(!playing));
    rows.forEach((row) => row.addEventListener("click", () => {
      held = null; t = LINES[+row.dataset.i].t + 0.01; render(); layout(); if (!playing) setPlaying(true);
    }));
    track.addEventListener("focusin", (e) => { if (e.target.matches(":focus-visible")) { held = e.target; layout(); requestAnimationFrame(() => { box.scrollTop = 0; }); } });
    track.addEventListener("focusout", () => { if (held) { held = null; layout(); } });
    const seekTo = (clientX) => { const r = prog.getBoundingClientRect(); t = clamp((clientX - r.left) / r.width, 0, 0.999) * DUR; render(); };
    prog.addEventListener("pointerdown", (e) => { seekTo(e.clientX); prog.setPointerCapture(e.pointerId); });
    prog.addEventListener("pointermove", (e) => { if (prog.hasPointerCapture(e.pointerId)) seekTo(e.clientX); });
    prog.addEventListener("keydown", (e) => {
      const to = { ArrowRight: t + 2, ArrowLeft: t - 2, Home: 0, End: DUR - 0.01 }[e.key];
      if (to !== undefined) { t = clamp(to, 0, DUR - 0.01); render(); e.preventDefault(); }
    });

    $$("[data-toggle]", player).forEach((b) => b.addEventListener("click", () => {
      const on = b.getAttribute("aria-pressed") !== "true";
      b.setAttribute("aria-pressed", on);
      player.classList.toggle(b.dataset.toggle === "romaji" ? "show-romaji" : "show-trans", on);
      layout();
    }));
    addEventListener("resize", layout);
    document.fonts?.ready.then(() => { drawDemoCover($("[data-cover]", player)); warp && warp.upload(cover); layout(); });
    render(); paintLines();
    if (window.aeriDemo) { window.aeriDemo(); layout(); } // takes the place of the still picture, if that is there (home.js)
  }

})();
