/* The home page's WebGL scene, by Suko: app windows orbiting the wordmark through a lens (bloom, a little color
   fringing, vignette, dust), a dive onto one of them, and that window changing theme in slices.
   Loaded by home.js right after the first paint, with three.js r159 as window.THREE. home.js decides which theme is on
   (look) and moves the page (drive); this file only draws. */
window.aeriScene = async ({ canvas, looks, look, at, caption, drive, dock, arrive, bitmap, pics, signal, onLost }) => {
  if (signal.aborted) throw new Error("too late");
  const T = window.THREE;
  const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), mix = (a, b, k) => a + (b - a) * k;
  const part = (p, a, b) => { const k = clamp((p - a) / (b - a)); return k * k * (3 - 2 * k); };
  const gl = canvas.getContext("webgl2", { antialias: false, powerPreference: "high-performance", failIfMajorPerformanceCaveat: true });
  if (!gl) throw new Error("no WebGL 2 with a graphics card behind it");
  const info = gl.getExtension("WEBGL_debug_renderer_info");
  if (info && /swiftshader|llvmpipe|softpipe|basic render/i.test(gl.getParameter(info.UNMASKED_RENDERER_WEBGL))) throw new Error("WebGL runs on the processor here");
  T.ColorManagement.enabled = false;

  /* ---------------- pictures ---------------- */
  // pics: the ones home.js has under way; close: drop the decoded copy once the graphics card has it
  const loadTex = async (url, close) => {
    let im;
    try { im = await (pics[url] || bitmap(url)); }
    catch { im = new Image(); im.src = url; await im.decode(); }
    if (dead) { if (im.close) im.close(); throw new Error("stopped"); }
    const t = new T.Texture(im); t.flipY = im instanceof Image; if (close && im.close) t.onUpdate = () => { t.onUpdate = null; im.close(); };
    t.colorSpace = T.NoColorSpace; t.anisotropy = 8; t.generateMipmaps = true; t.minFilter = T.LinearMipmapLinearFilter; t.needsUpdate = true;
    return t;
  };
  // the big wide lettering as a texture, so it sits inside the scene and windows can pass in front of it. It is drawn
  // where the page has its own; where the canvas can't set the type as wide as the page does, the page's word stays.
  let ownWord = false, lettering = null;
  const wordTex = (text) => {
    const w = 2400, h = 640, c = document.createElement("canvas"); c.width = w; c.height = h; const x = c.getContext("2d");
    const font = (s) => { x.font = `800 ${s}px Archivo`; x.fontStretch = "expanded"; x.letterSpacing = -0.04 * s + "px"; };
    x.textBaseline = "alphabetic"; x.fillStyle = "#fff";
    font(h); const s = Math.min(h * (w * 0.94) / x.measureText(text).width, h * 1.28); font(s);
    const m = x.measureText(text), at = { x: (w - m.width) / 2, y: h / 2 + m.actualBoundingBoxAscent / 2 };
    x.fillText(text, at.x, at.y);
    lettering = { w, h, s, at, up: m.fontBoundingBoxAscent, wide: m.width };
    const t = new T.CanvasTexture(c); t.colorSpace = T.NoColorSpace; t.anisotropy = 8; return t;
  };

  /* ---------------- materials ---------------- */
  const VERT = "varying vec2 vUv; varying vec3 vN, vV; void main(){ vUv=uv; vN=normalize(normalMatrix*normal); vec4 p=modelViewMatrix*vec4(position,1.); vV=normalize(-p.xyz); gl_Position=projectionMatrix*p; }";
  const RBOX = "float rbox(vec2 p, vec2 b, float r){ vec2 q=abs(p)-b+r; return length(max(q,0.))+min(max(q.x,q.y),0.)-r; }";
  // a real app window: rounded, a thin lit edge, a soft reflection that slides as it turns, and focus blur
  const windowMat = (map, w, h) => new T.ShaderMaterial({
    transparent: true, side: T.DoubleSide, depthWrite: true,
    uniforms: { map: { value: map }, map2: { value: map }, fine: { value: null }, ff: { value: 0 }, k: { value: 0 }, dir: { value: 1 }, size: { value: new T.Vector2(w, h) }, blur: { value: 0 }, dim: { value: 1 }, op: { value: 1 }, gloss: { value: 1 }, rad: { value: 0.07 }, sharp: { value: 0 } },
    vertexShader: VERT,
    fragmentShader: `uniform sampler2D map,map2,fine; uniform vec2 size; uniform float ff,blur,dim,op,gloss,k,dir,rad,sharp; varying vec2 vUv; varying vec3 vN,vV; ${RBOX}
    float h1(float n){ return fract(sin(n*91.7)*4375.5); }
    // it is read four times per pixel from the finer picture (sharp), so small text stays clear on an ordinary screen. Out of
    // focus, it is read no finer than the screen can show, whatever the size of the file: finer than that shimmers.
    vec3 pic(sampler2D m, vec2 uv, vec2 x, vec2 y){ vec3 s=textureGrad(m,uv,x,y).rgb; vec2 X=x*.35, Y=y*.35;
      if(sharp>.0){ vec3 f=textureGrad(m,uv+x*.125+y*.375,X,Y).rgb+textureGrad(m,uv-x*.125-y*.375,X,Y).rgb+textureGrad(m,uv+x*.375-y*.125,X,Y).rgb+textureGrad(m,uv-x*.375+y*.125,X,Y).rgb; s=mix(s,f*.25,sharp); }
      if(blur>=.02){ float n=float(textureSize(m,0).x), L=max(blur*2.2+log2(n/800.),log2(max(length(x),length(y)*.5625)*n)-.3); s=vec3(0.); for(int i=0;i<16;i++){ float a=float(i)*2.4, r=sqrt((float(i)+.5)/16.)*blur*.022; s+=textureLod(m,uv+vec2(cos(a),sin(a))*r*vec2(.56,1.),L).rgb; } s/=16.; } return s; }
    // one slice of a change: a soft edge crosses it, the old theme sliding a little ahead of it and the new one settling
    // behind it. The slices follow each other down the window, or up it on the way back.
    vec3 slice(float row, vec2 uv, vec2 x, vec2 y){ float r=h1(row), wait=mix(1.-(row+.5)/11.,r,.3); if(dir<0.) wait=1.-wait;
      float t=clamp(k*1.9-wait*.9,0.,1.); t=t*t*(3.-2.*t);
      float m=smoothstep(0.,1.,(t*1.55-(dir>0.?uv.x:1.-uv.x))/.55), b=4.*m*(1.-m), o=(r>.5?1.:-1.)*(.012+.026*h1(row+3.)), s=.0014*b;
      vec2 p=vec2(uv.x-o*m,uv.y), q=vec2(uv.x+o*(1.-m),uv.y);
      vec3 A=pic(map,p,x,y), B=pic(map2,q,x,y);
      if(b>.01){ A.r=mix(A.r,textureGrad(map,p+vec2(s,0.),x,y).r,b); B.b=mix(B.b,textureGrad(map2,q-vec2(s,0.),x,y).b,b); }
      return mix(A,B,m); }
    void main(){ vec2 uv=vUv; vec2 p=(vUv-.5)*size; float d=rbox(p,size*.5,rad), aa=max(fwidth(d),blur*.05);
      vec3 c; vec2 x=dFdx(uv), y=dFdy(uv);
      if(k<=0.) { c=pic(map,uv,x,y); if(ff>0.) c=mix(c,pic(fine,uv,x,y),ff); } else if(k>=1.) c=pic(map2,uv,x,y);
      else { float v=uv.y*11.+.24*sin(uv.y*31.), row=floor(v), f=v-row; c=slice(row,uv,x,y); // slices of uneven height, blended where they meet
        float e=min(f,1.-f)/.1; if(e<1.) c=mix(c,slice(row+(f<.5?-1.:1.),uv,x,y),.5-.5*e); }
      vec3 N=normalize(vN); if(!gl_FrontFacing) { N=-N; c*=.12; }
      vec3 R=reflect(-vV,N); float g=smoothstep(.16,.0,abs(R.x+R.y*.45-.42))*.10+smoothstep(.05,.0,abs(R.x+R.y*.45-.70))*.07;
      c=c*dim+g*gloss*dim; float e=smoothstep(.030,.006,-d)*(.25+.75*vUv.y); c+=e*.42*dim*max(gloss,.3);
      float al=(1.-smoothstep(-aa,aa*.2,d))*op; if(al<.004) discard; gl_FragColor=vec4(c,al); }`,
  });
  // the light a screen throws around itself: its own picture, extremely out of focus
  const glowMat = (map) => new T.ShaderMaterial({
    transparent: true, depthWrite: false, blending: T.AdditiveBlending, uniforms: { map: { value: map }, map2: { value: map }, k: { value: 0 }, op: { value: 1 }, lod: { value: 8.5 } }, vertexShader: VERT,
    fragmentShader: "uniform sampler2D map,map2; uniform float op,k,lod; varying vec2 vUv; void main(){ vec2 q=vUv*2.-1.; float f=pow(max(0.,1.-dot(q,q)),2.2); vec2 u=.5+(vUv-.5)*.8; vec3 c=mix(textureLod(map,u,lod).rgb,textureLod(map2,u,lod).rgb,k); float l=dot(c,vec3(.33)); c=max(vec3(0.),mix(vec3(l),c,2.)); gl_FragColor=vec4(c*f*op,1.); }",
  });

  // the room lit by the theme on show: its own color, strongest along the edges of the window
  const aura = new T.Mesh(new T.PlaneGeometry(2, 2), new T.ShaderMaterial({
    transparent: true, depthWrite: false, depthTest: false, blending: T.AdditiveBlending,
    uniforms: { a: { value: new T.Color() }, b: { value: new T.Color() }, k: { value: 0 }, op: { value: 0 }, asp: { value: 1 }, box: { value: new T.Vector3() } }, // box: how far up, half width, half height, in screen heights
    vertexShader: "varying vec2 p; uniform float asp; void main(){ p=position.xy*vec2(asp,1.)*.5; gl_Position=vec4(position.xy,1.,1.); }",
    fragmentShader: `uniform vec3 a,b; uniform float k,op; uniform vec3 box; varying vec2 p; ${RBOX}
    void main(){ float d=max(0.,rbox(p-vec2(0.,box.x),box.yz,.02)); vec3 c=mix(a,b,k); gl_FragColor=vec4(c*(.24*exp(-d*8.)+.17*exp(-d*2.4))*op,1.); }`,
  }));

  /* ---------------- the lens ---------------- */
  const r = new T.WebGLRenderer({ canvas, context: gl, antialias: false });
  r.outputColorSpace = T.LinearSRGBColorSpace; r.setClearColor(0x08090b, 1);
  const scene = new T.Scene(), cam = new T.PerspectiveCamera(32, 1, 0.1, 200); cam.position.z = 15;
  const target = (samples = 0) => new T.WebGLRenderTarget(4, 4, { samples, minFilter: T.LinearFilter, magFilter: T.LinearFilter, type: T.HalfFloatType });
  const A = target(4), B = target(), C = target();
  const quad = new T.Mesh(new T.PlaneGeometry(2, 2)), qs = new T.Scene(), qc = new T.Camera(); qs.add(quad); quad.frustumCulled = false;
  const V = "varying vec2 vUv; void main(){ vUv=uv; gl_Position=vec4(position.xy,0.,1.); }";
  const blurM = new T.ShaderMaterial({ depthTest: false, vertexShader: V, uniforms: { t: { value: null }, d: { value: new T.Vector2() }, cut: { value: 0 } }, fragmentShader: "uniform sampler2D t; uniform vec2 d; uniform float cut; varying vec2 vUv; void main(){ vec3 s=vec3(0.); float w=0.; for(int i=-8;i<=8;i++){ float f=exp(-float(i*i)/28.); vec3 c=texture2D(t,vUv+d*float(i)).rgb; if(cut>0.) c*=smoothstep(cut,1.15,max(c.r,max(c.g,c.b))); s+=c*f; w+=f; } gl_FragColor=vec4(s/w,1.); }" });
  const lensM = new T.ShaderMaterial({ depthTest: false, vertexShader: V, uniforms: { t: { value: null }, g: { value: null }, pre: { value: 0 }, time: { value: 0 }, fr: { value: 0.2 }, bl: { value: 0.34 }, vg: { value: 0.75 }, gr: { value: 0.007 } }, fragmentShader: `uniform sampler2D t,g; uniform float time,fr,bl,vg,gr,pre; varying vec2 vUv;
    // pre: the glow the page opens with (.hero::before in home.css, the same five lights), which goes as the windows come in
    vec3 lit(vec3 c, float x, float y, float w, float h, vec3 k, float a){ return c+k*a*pre*max(0.,1.-length((vec2(vUv.x,1.-vUv.y)-vec2(x,y))/vec2(w,h)))*min(1.,vUv.y/.28)*(1.-c); }
    float h(vec2 p){ return fract(sin(dot(p,vec2(12.98,78.2)))*43758.5); }
    void main(){ vec2 q=vUv-.5; float r2=dot(q,q); vec2 o=q*r2*.018*fr; vec3 c=vec3(texture2D(t,vUv-o).r,texture2D(t,vUv).g,texture2D(t,vUv+o).b); c+=texture2D(g,vUv).rgb*bl; c*=1.-r2*vg;
      if(pre>0.){ c=min(c,1.); c=lit(c,.5,.88,.56,.44,vec3(.463,.243,.659),.34); c=lit(c,.92,.94,.44,.5,vec3(.588,.329,.878),.32); c=lit(c,.08,.92,.42,.46,vec3(.769,.282,.549),.3); c=lit(c,.98,.4,.46,.62,vec3(.361,.675,.808),.34); c=lit(c,.04,.34,.44,.58,vec3(.18,.29,1.),.3); }
      c+=(h(gl_FragCoord.xy+fract(time)*61.)-.5)*gr; gl_FragColor=vec4(c,1.); }` });
  let dpr = Math.min(devicePixelRatio || 1, 2), asp = 1, real = 1; // real: the pixels drawn for one of the page's
  const size = () => {
    const w = innerWidth, h = innerHeight, d = real = Math.min(dpr, Math.sqrt(5.3e6 / (w * h))), pw = Math.floor(w * d), ph = Math.floor(h * d); // never more than about 5.3 million pixels
    r.setPixelRatio(d); r.setSize(w, h, false);
    A.samples = pw * ph > 3.2e6 ? 2 : 4; A.setSize(pw, ph); // the windows smooth their own edges, so many pixels need few samples
    B.setSize(w / 4, h / 4); C.setSize(w / 4, h / 4); asp = cam.aspect = w / h; cam.updateProjectionMatrix();
  };
  const halfH = Math.tan(cam.fov * Math.PI / 360) * 15;
  const pass = (m, to) => { quad.material = m; r.setRenderTarget(to); r.render(qs, qc); };
  const draw = (t) => {
    r.setRenderTarget(A); r.clear(); r.render(scene, cam);
    const u = blurM.uniforms, W = innerWidth / 4, H = innerHeight / 4;
    const go = (from, x, y, cut, to) => { u.t.value = from.texture; u.d.value.set(x / W, y / H); u.cut.value = cut; pass(blurM, to); };
    go(A, 1.6, 0, 0.62, B); go(B, 0, 1.6, 0, C); go(C, 3.5, 0, 0, B); go(B, 0, 3.5, 0, C);
    const f = lensM.uniforms; f.t.value = A.texture; f.g.value = C.texture; f.time.value = t; pass(lensM, null);
  };

  /* ---------------- the scene ---------------- */
  // around the ring in this order, so that neighbors differ: the first one is where the camera lands
  const RING = ["np-aeri", "home-dynamic-remix", "np-yozakura-vinyl", "np-carnaval", "np-glow-music", "home-catppuccin-mocha", "np-dynamic-background-blue-fanty-edit", "np-duet", "home-petal", "np-forest", "np-purple-power"];
  const SPIN = 0.55; // where the ring starts; the still version in index.html is laid out for the same angle
  let dead = false;
  // The nearest five windows are enough to start with, and the rest join as they come in. Further down the page the
  // line-up needs them all.
  const angle = (i) => i / RING.length * Math.PI * 2 + SPIN;
  const near = RING.map((_, i) => i).sort((a, b) => Math.cos(angle(b)) - Math.cos(angle(a)));
  const small = {}, come = []; // come: loaded, waiting for the graphics card
  const all = near.map(async (i) => { small[RING[i]] = await loadTex(`img/looks/${RING[i]}-800.webp`); come.push(i); });
  all.forEach((p) => p.catch(() => {})); // one of the later ones failing leaves a gap in the ring, nothing more
  const enough = Promise.all([document.fonts.load("800 80px Archivo"), ...(arrive() === "there" ? all : all.slice(0, 5))]);

  const W = 3.5, H = W * 9 / 16, geo = new T.PlaneGeometry(W, H), wide = new T.PlaneGeometry(W * 2.5, H * 3);
  const wins = RING.map((n, i) => {
    const m = new T.Mesh(geo, windowMat(null, W, H)), g = new T.Mesh(wide, glowMat(null));
    g.position.z = -0.12; g.renderOrder = -1; m.add(g); scene.add(m);
    return { m, g: g.material.uniforms, u: m.material.uniforms, i, born: Infinity }; // born: when it comes in, in seconds
  });
  const FLY = 1.1; // seconds a window takes from behind the word out to its orbit
  let way = "there", clock = 0;
  const join = (i, born) => {
    const w = wins[i], t = small[RING[i]]; r.initTexture(t);
    for (const u of [w.u, w.g]) u.map.value = u.map2.value = t;
    w.born = born; const l = looks.findIndex((x) => `np-${x.slug}` === RING[i]); if (l >= 0) { if (!tex[l]) tex[l] = t; dim[l] = t; }
  };
  // the page's word, measured: where the scene's goes, and how big it is
  const wordEl = document.querySelector(".word"), wordAt = new T.Vector3(0, 1.15, 1);
  const fit = () => {
    if (!lettering) return;
    const { w, h, s, at, up, wide } = lettering, range = document.createRange(); range.selectNodeContents(wordEl);
    const box = range.getBoundingClientRect(), k = parseFloat(getComputedStyle(wordEl).fontSize) / s, unit = halfH * 2 / innerHeight; // k: page pixels in one of the picture's
    ownWord = Math.abs(box.width / k / wide - 1) > 0.012; document.documentElement.classList.toggle("own-word", ownWord);
    wordAt.set((box.left + (w / 2 - at.x) * k - innerWidth / 2) * unit, (innerHeight / 2 - (box.top + scrollY + (up + h / 2 - at.y) * k)) * unit, w * k * unit / 9.6);
  };
  const word = new T.Mesh(new T.PlaneGeometry(9.6, 2.56), new T.MeshBasicMaterial({ transparent: true, alphaTest: 0.02, map: new T.Texture() })); scene.add(word);
  // while the windows fly in, none of them crosses the word: this copy stays in front until they are in place
  const front = new T.Mesh(word.geometry, word.material.clone()); front.material.depthTest = front.material.depthWrite = front.visible = false; front.renderOrder = 99; word.add(front);
  const dots = new Float32Array(420 * 3).map((_, i) => (i % 3 === 0 ? (Math.random() - 0.5) * 34 : i % 3 === 1 ? (Math.random() - 0.5) * 18 : -14 + Math.random() * 18)); // none close enough to the camera to show as a blot
  const dotGeo = new T.BufferGeometry(); dotGeo.setAttribute("position", new T.BufferAttribute(dots, 3));
  const dot = document.createElement("canvas"); dot.width = dot.height = 32; const pen = dot.getContext("2d"), soft = pen.createRadialGradient(16, 16, 0, 16, 16, 16);
  soft.addColorStop(0.35, "#fff"); soft.addColorStop(1, "rgba(255,255,255,0)"); pen.fillStyle = soft; pen.fillRect(0, 0, 32, 32);
  const dust = new T.Points(dotGeo, new T.PointsMaterial({ map: new T.CanvasTexture(dot), color: 0x8d919c, size: 0.035, transparent: true, opacity: 0.7, depthWrite: false })); scene.add(dust);
  aura.frustumCulled = false; aura.renderOrder = -100; scene.add(aura);
  const lights = looks.map((l) => { // evened out, so gold and green don't shine harder than red and blue
    const c = new T.Color(l.light.trim()), y = c.r * 0.3 + c.g * 0.59 + c.b * 0.11; return c.multiplyScalar(Math.sqrt(0.42 / y));
  });

  // Everything starts with the small pictures. A window that covers more pixels than its picture has gets a larger one: the
  // smallest file that is enough. They are fetched one by one while the browser has nothing to do, handed to the graphics
  // card one at a time, never while the line-up changes or the page moves, and fade in.
  const tex = looks.map(() => null), dim = looks.map(() => null), have = looks.map(() => 0), ready = [], asked = {}; // dim: the small ones, for the glow
  let swap = null, busy = false; // swap: the theme on show, getting its sharper picture
  const idle = () => new Promise((ok) => (window.requestIdleCallback ? requestIdleCallback(ok, { timeout: 3000 }) : setTimeout(ok, 200)));
  const sharpen = async () => {
    if (busy) return;
    busy = true;
    for (let l = 0; l < looks.length && !dead; l++) {
      await idle();
      const w = dock().h * 16 / 9 * real <= 1600 ? 1600 : 2560;
      if (have[l] >= w) continue;
      try { const t = await loadTex(`img/looks/np-${looks[l].slug}-${w}.webp`, true); have[l] = w; ready.push({ l, t }); } catch { /* the small one stays */ }
    }
    for (let i; !dead && (i = Object.keys(asked).find((n) => asked[n] === 1)) !== undefined;) {
      asked[i] = 2; await idle();
      try { ready.push({ w: wins[i], t: await loadTex(`img/looks/${RING[i]}-1600.webp`, true) }); } catch { /* the small one stays */ }
    }
    busy = false;
  };
  const upload = () => {
    const next = ready.shift(), { l, w, t } = next; r.initTexture(t); next.since = clock;
    if (w) { w.next = next; w.u.fine.value = t; }
    else if (l === look.from && l === look.to && eased.dive > 0.2) { swap = next; wins[0].u.fine.value = t; }
    else tex[l] = t;
  };
  const fades = () => { // the sharper picture comes in over a third of a second
    for (const w of wins) if (w.next) {
      const f = (clock - w.next.since) / 0.35; w.u.ff.value = part(f, 0, 1);
      if (f >= 1) { w.u.map.value = w.u.map2.value = w.next.t; w.u.ff.value = 0; w.next = null; }
    }
    if (swap) { const f = (clock - swap.since) / 0.35; wins[0].u.ff.value = part(f, 0, 1); if (f >= 1) { tex[swap.l] = swap.t; swap = null; wins[0].u.ff.value = 0; } }
  };
  // asked now and then: which windows of the ring cover more than 800 pixels
  const measure = () => {
    let more = false;
    if (eased.dive > 0.1) return; // on the way down they fly past, out of focus
    for (const { m, u, i } of wins) if (i && !asked[i] && m.visible && u.op.value > 0.5 && W * innerHeight * real * 7.5 / (halfH * (cam.position.z - m.position.z)) > 800) { asked[i] = 1; more = true; }
    if (more) sharpen();
  };

  const say = document.querySelector(".say"), copy = document.querySelector(".hero-copy");
  const eased = { y: scrollY, mx: 0, my: 0, dive: at(scrollY).dive }, mouse = { x: 0, y: 0 };
  addEventListener("pointermove", (e) => { mouse.x = e.clientX / innerWidth * 2 - 1; mouse.y = 1 - e.clientY / innerHeight * 2; }, { passive: true, signal });

  const frame = (t) => {
    const p = caption(eased.y, eased.dive), d = p.dive ** 1.5, up1 = way === "fly" ? part(t, 0, FLY + 0.2) : 1; // the lens comes up as the windows fly in
    const fx = clamp(asp / 1.6, 0.42, 1.15), spin = SPIN + t * 0.085 + d * 1.1;
    cam.position.x = eased.mx * 0.55 * (1 - d); cam.position.y = eased.my * 0.3 * (1 - d); cam.lookAt(0, 0, 0);
    const rest = dock(), full = rest.h / innerHeight * halfH * 2 / H, up = halfH * (1 - 2 * rest.y / innerHeight);
    let landed = 0;
    wins.forEach(({ m, g, u, i, born }) => {
      const b = clamp((t - born) / FLY), e = way === "fly" ? 1 - (1 - b) ** 3 : 1, shown = part(b, 0, way === "fly" ? 0.7 : 0.5); // e: how far out it has flown
      const a = i / wins.length * Math.PI * 2 + spin, out = (1 + d * 1.5) * mix(0.42, 1, e), near = (Math.cos(a) + 1) / 2;
      let x = Math.sin(a) * 6.2 * fx * out, y = (-Math.cos(a) * 2.75 - Math.sin(a) * 0.7) * mix(0.42, 1, e), z = Math.cos(a) * 6.3 + d * 3 - (1 - e) * 7;
      let rx = -Math.cos(a) * 0.1, ry = -Math.sin(a) * 0.34, rz = -Math.sin(a) * 0.05, s = 1;
      let blur = Math.max(0, 0.25 - near) * 1.4 + Math.max(0, near - 0.92), dim = mix(1, 1.14, near), op = 1 - part(d, 0.55, 0.92), land = 0;
      if (i === 0) {
        const k = land = landed = part(d, 0.26, 0.97);
        x = mix(x / out, 0, k); y = mix(y, up, k) + p.past * halfH * 2; z = mix(z - d * 3, 0, k); s = mix(1, full, k);
        ry *= 1 - k; rx *= 1 - k; rz *= 1 - k; blur *= 1 - k; dim = mix(dim, 1, k); op = 1;
      }
      op *= shown;
      m.position.set(x, y, z); m.rotation.set(rx, ry, rz); m.scale.setScalar(s); m.visible = op > 0.01; m.renderOrder = z;
      u.blur.value = blur; u.dim.value = dim; u.op.value = op; u.rad.value = mix(0.07, 0.042, land); u.gloss.value = 1 - land; u.sharp.value = mix(0.6, 1, part(land, 0.8, 1));
      g.op.value = op * mix(0.6, 0.2, land); g.lod.value = mix(8.5, 7.5, land);
    });
    word.position.set(wordAt.x, wordAt.y + p.hero * halfH * 2, 0); word.material.opacity = 1 - part(p.hero, 0.2, 0.6); word.visible = p.hero < 0.62 && !ownWord; if (ownWord) wordEl.style.opacity = 1 - part(p.hero, 0.2, 0.6); word.scale.setScalar(wordAt.z);
    front.visible = way === "fly" && t < FLY + 0.8; front.material.opacity = word.material.opacity * (1 - part(t, FLY + 0.1, FLY + 0.8));
    dust.rotation.y = t * 0.01 + d * 0.3; dust.position.z = d * 5;
    // one window, one song, four themes, cut in slices
    const h = wins[0].u, hg = wins[0].g;
    if (swap && (look.k > 0 || look.from !== swap.l)) { tex[swap.l] = swap.t; swap = null; h.ff.value = 0; }
    h.map.value = tex[look.from] || tex[0]; h.map2.value = tex[look.to] || tex[0]; hg.map.value = dim[look.from] || dim[0]; hg.map2.value = dim[look.to] || dim[0]; h.k.value = look.k; h.dir.value = look.dir; hg.k.value = part(look.k, 0, 1);
    // the lens is for the hero: over the theme on show it lets go of the picture
    const lens = lensM.uniforms, lit = aura.material.uniforms;
    lens.fr.value = mix(0.2, 0, landed) * up1; lens.bl.value = mix(0.34, 0.05, landed) * up1; lens.vg.value = mix(0.75, 0.2, landed) * up1; lens.gr.value = mix(0.007, 0.004, landed); lens.pre.value = way === "fly" ? 1 - part(t, 0.1, FLY + 0.2) : 0; dust.material.opacity = 0.7 * up1;
    lit.a.value.copy(lights[look.from]); lit.b.value.copy(lights[look.to]); lit.k.value = hg.k.value; lit.op.value = part(landed, 0.4, 1) * (1 - part(p.past, 0, 0.2)); lit.asp.value = asp;
    lit.box.value.set(0.5 - rest.y / innerHeight + p.past, rest.h * 8 / 9 / innerHeight, rest.h / 2 / innerHeight); aura.visible = landed > 0.4;
    dust.renderOrder = landed > 0.6 ? -50 : 0; // no specks in front of the theme on show
    say.style.opacity = 1 - part(p.dive, 0.58, 0.7);
    copy.style.opacity = 1 - part(p.hero, 0.12, 0.5); copy.style.filter = p.hero > 0.1 ? `blur(${(part(p.hero, 0.1, 0.5) * 14).toFixed(1)}px)` : "";
    draw(t);
  };

  /* ---------------- running: only while the scene is on screen and the tab is in front ---------------- */
  let settle = 0, raf = 0, begun = 0, last = 0, slow = 0, counted = 0, seen = scrollY, lag = 0, aim = eased.dive;
  const wanted = () => !dead && !document.hidden && at(scrollY).past < 1;
  const loop = (ms) => {
    raf = 0;
    if (!wanted()) { last = 0; document.documentElement.classList.toggle("gl-off", !document.hidden && !dead); return; }
    const dt = last ? ms - last : 16; last = ms;
    clock += Math.min(dt, 100) / 1000;
    const ease = 1 - Math.pow(0.87, Math.min(dt, 100) / 16.7);
    // home.js moves the page first. A wheel or a link is already smooth, so the scene follows it exactly; it only
    // smooths scrolling that the browser does by itself.
    const smooth = drive(ms), y = scrollY;
    lag = (smooth ? lag : lag + y - seen) * (1 - ease); seen = y; if (Math.abs(lag) < 0.3) lag = 0;
    eased.y = y - lag;
    // the flight onto the window takes its time: it keeps up with ordinary scrolling, and a hard flick can't make it jump
    const to = at(eased.y).dive, s = Math.min(dt, 50) / 1000, v = clamp((to - aim) / s + (aim - eased.dive) * 8, -2.1, 2.1);
    eased.dive = Math.abs(to - eased.dive) < 0.0005 ? to : clamp(eased.dive + v * s); aim = to;
    fades();
    if (come.length) join(come.shift(), clock);
    else if (ready.length && look.k === 0 && !swap && !smooth && !lag) upload();
    else if (begun % 45 === 44) measure();
    eased.mx = mix(eased.mx, mouse.x, ease / 2); eased.my = mix(eased.my, mouse.y, ease / 2);
    frame(clock);
    // too slow for this machine: first fewer pixels, then the still version (which only fits at the top of the page)
    if (++begun > 20 && clock > 1.6 && dt < 400) { slow += dt; if (++counted === 50) {
      const avg = slow / counted; slow = counted = 0;
      if (avg > 20 && real > 1.5) { dpr = 1.5; size(); }
      else if (avg > 30 && dpr > 0.8) { dpr = Math.max(0.8, dpr * 0.75); size(); }
      else if (avg > 70 && scrollY < innerHeight * 0.5) { stop(); onLost(); return; }
    } }
    raf = requestAnimationFrame(loop);
  };
  const wake = () => { if (!raf && wanted()) { document.documentElement.classList.remove("gl-off"); if (Math.abs(seen - scrollY) > innerHeight * 2) { seen = scrollY; lag = 0; aim = eased.dive = at(scrollY).dive; } raf = requestAnimationFrame(loop); } };
  // For good: the graphics card gets everything back. That waits until the shaders are built, because three.js keeps asking
  // about them until then. It is done once, also when the graphics card has dropped the page by itself.
  let built = false, freed = false;
  const free = () => {
    if (freed || !built) return;
    freed = true;
    const held = [...Object.values(small), ...tex, ...dim, ...ready.map((n) => n.t), swap && swap.t, word.material.map, front.material.map, dust.material.map, ...wins.flatMap((w) => [w.u.map.value, w.u.fine.value, w.next && w.next.t])];
    for (const t of new Set(held)) if (t) { t.dispose(); if (t.image && t.image.close) t.image.close(); }
    scene.traverse((o) => { if (o.geometry) { o.geometry.dispose(); o.material.dispose(); } });
    for (const x of [quad.geometry, blurM, lensM, A, B, C, r]) x.dispose();
    canvas.width = canvas.height = 1;
  };
  const stop = () => { dead = true; cancelAnimationFrame(raf); raf = 0; clearTimeout(settle); say.style.opacity = copy.style.opacity = copy.style.filter = wordEl.style.opacity = ""; free(); };
  signal.addEventListener("abort", stop, { once: true }); // and the listeners go by themselves
  addEventListener("scroll", wake, { passive: true, signal });
  document.addEventListener("visibilitychange", wake, { signal });
  addEventListener("resize", () => { if (!dead) { size(); fit(); wake(); clearTimeout(settle); settle = setTimeout(sharpen, 800); } }, { signal });
  canvas.addEventListener("webglcontextlost", () => { stop(); onLost(); }, { signal });

  size();
  // the shaders are built while the pictures load, away from the main thread where the browser can
  const build = (s, c) => (gl.getExtension("KHR_parallel_shader_compile") ? r.compileAsync(s, c) : r.compile(s, c));
  quad.material = blurM; const passes = [build(qs, qc)]; quad.material = lensM; passes.push(build(qs, qc), build(scene, cam));
  Promise.allSettled(passes).then(() => { built = true; if (dead) free(); });
  await Promise.all([enough, ...passes]);
  if (dead) return { running: () => false };
  word.material.map = front.material.map = wordTex("AERI"); fit();
  // One picture goes up per frame, so that starting never holds the page still. Flying in, they do so on the way.
  if (arrive() !== "fly") while (come.length && !dead) { join(come.shift(), -FLY); await new Promise((ok) => (document.hidden ? setTimeout(ok) : requestAnimationFrame(ok))); }
  way = arrive();
  if (dead) return { running: () => false };
  frame(0);
  wake();
  setTimeout(sharpen, way === "there" ? 0 : 1500);
  return { running: () => raf !== 0 };
};
