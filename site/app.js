/* Botanica Studio — v1.0 Widescreen Studio Deck & Live 156-Species Rust WASM Playground
   Shared compiled WASM module with hero3d.js · CLAMP_TO_EDGE alpha foliage cards ·
   Full-fit camera framing · Instant click-to-load species deck */
(() => {
  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
  const track = (ev, params = {}) => { if (typeof window.gtag === 'function') window.gtag('event', ev, params); };

  // Track primary download & outbound conversion clicks cleanly
  document.addEventListener('click', (e) => {
    const a = e.target.closest('a[href]');
    if (!a) return;
    const href = a.getAttribute('href') || '';
    if (href.includes('Botanica-Studio-v0.8.0-windows-x64.zip')) {
      const loc = a.closest('header') ? 'navbar' : (a.closest('#top') ? 'hero' : (a.closest('#download') ? 'download_card' : 'footer'));
      track('download_click', { artifact: 'windows_zip', placement: loc });
    } else if (href.includes('Botanica-Sample-Pack')) {
      track('download_click', { artifact: 'sample_pack' });
    } else if (href.startsWith('studio/')) {
      track('open_web_studio', { href });
    }
  });

  const isMobileViewport = () => window.innerWidth <= 820;

  const perf = (window.__botanicaPerf = {
    glSamples: 0, glAvgMs: 0, glMaxMs: 0, glDpr: 1, isMobile: isMobileViewport(),
  });

  // ── 1. Mobile menu toggle ──
  const menuBtn = $('#mobile-menu-btn');
  const mobileNav = $('#mobile-nav');
  if (menuBtn && mobileNav) {
    menuBtn.addEventListener('click', () => {
      const open = mobileNav.classList.toggle('is-open');
      menuBtn.setAttribute('aria-expanded', String(open));
    });
    $$('a', mobileNav).forEach((a) =>
      a.addEventListener('click', () => {
        mobileNav.classList.remove('is-open');
        menuBtn.setAttribute('aria-expanded', 'false');
      })
    );
  }

  // ── 2. 156 Built-in Species Catalog + Deck Filter + Searchable Drawer ──
  const PRESETS_156 = [
    'sakura','silver_birch','autumn_maple','ginkgo_biloba','olive_tree','spruce','blue_spruce','wisteria_tree','red_rose',
    'sunflower','orchid','monstera','echeveria','tomato_plant','bonsai','bearded_iris','barrel_cactus','fly_agaric_cluster',
    'english_oak','oak','birch','maple','pine','alpine_pine','willow','weeping_willow_hero','fir','cypress','redwood','acacia','baobab','apple_blossom','dead_tree','bamboo','palm','coconut_palm','tropical_fern','stump',
    'magnolia_tree','jacaranda','lemon_tree','orange_tree','fig_tree','pomegranate_tree','peach_blossom','cherry_tree','walnut_tree','european_beech','horse_chestnut','larch_autumn','cedar_lebanon','eucalyptus',
    'date_palm','banana_plant','papaya_tree','banyan_tree','mangrove','dragon_blood_tree','travelers_palm','bird_of_paradise','fiddle_leaf_fig','rubber_plant','cacao_tree',
    'bush','rose_bush','hydrangea_bush','berry_bush','boxwood_hedge','azalea_shrub','camellia_bush','rhododendron','lilac_bush','forsythia','hibiscus_shrub','bougainvillea','jasmine_bush','oleander','holly_bush','juniper_shrub',
    'meadow_grass','wheat_field','pampas_grass','cattail_reed','basil_herb','rosemary_herb','mint_herb','thyme_herb','sage_herb','parsley_herb','cilantro_herb','chives_herb','dill_herb','oregano_herb','lavender_english','papyrus_reed','japanese_blood_grass',
    'lavender_clump','wildflower_meadow','lotus_pond','red_poppy','peony_bush','white_lily','dahlia','chrysanthemum','red_tulip','daffodil','blue_delphinium','foxglove','lupine','marigold','gerbera_daisy','carnation','anemone','protea_king','calla_lily','bleeding_heart','snowdrop','crocus','water_lily_pink',
    'aloe_vera','snake_plant','boston_fern','maidenhair_fern','staghorn_fern','calathea','peace_lily','pothos_hanging','philodendron','zz_plant','jade_plant','agave_blue','prickly_pear','saguaro_cactus',
    'ivy_oak','jungle_liana','hanging_ivy','bramble_vine',
    'pumpkin_vine','corn_stalk','cabbage_patch','carrot_plant','strawberry_patch','bell_pepper_plant','chili_pepper_plant','eggplant_bush','cucumber_vine','zucchini_plant','broccoli_plant','artichoke_plant','radish_plant','onion_plant','pineapple_plant','grape_vine','blueberry_bush','spruce_2m_4br','branch_only'
  ];

  const PRETTY_NAMES = {
    silver_birch: 'Silver Birch', sakura: 'Japanese Sakura', autumn_maple: 'Autumn Maple',
    olive_tree: 'Ancient Olive', spruce: 'Alpine Spruce', ginkgo_biloba: 'Golden Ginkgo',
    monstera: 'Monstera Deliciosa', bearded_iris: 'Royal Bearded Iris', barrel_cactus: 'Golden Barrel Cactus',
    wisteria_tree: 'Weeping Wisteria', bonsai: 'Japanese Bonsai', orchid: 'Phalaenopsis Orchid',
    red_rose: 'Hybrid Tea Rose', sunflower: 'Giant Sunflower', echeveria: 'Echeveria Rosette',
    tomato_plant: 'Heirloom Tomato', fly_agaric_cluster: 'Fly Agaric Cluster',
  };
  const prettyName = (id) => PRETTY_NAMES[id] || id.replace(/_/g, ' ').replace(/\b\w/g, (c) => c.toUpperCase());

  const deckCards = $$('.deck-card');

  $$('.filter-pill[data-cat]').forEach((pill) => {
    pill.addEventListener('click', () => {
      const cat = pill.dataset.cat || 'all';
      $$('.filter-pill[data-cat]').forEach((p) => p.classList.toggle('is-active', p === pill));
      deckCards.forEach((c) => { c.hidden = cat !== 'all' && c.dataset.cat !== cat; });
    });
  });

  const dirToggle = $('#toggle-all-156');
  const dirDrawer = $('#dir-drawer');
  const dirSearch = $('#dir-search');
  const dirGrid = $('#dir-grid');
  const dirCount = $('#dir-count');

  function renderDir(filter = '') {
    if (!dirGrid) return;
    const q = filter.trim().toLowerCase();
    const list = PRESETS_156.filter((p) => !q || p.includes(q) || prettyName(p).toLowerCase().includes(q));
    if (dirCount) dirCount.textContent = `${list.length} / ${PRESETS_156.length} species`;
    dirGrid.innerHTML = '';
    list.forEach((p) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'dir-item';
      b.textContent = prettyName(p);
      b.addEventListener('click', () => { track('select_species', { preset: p, source: 'index_156' }); initWasmPlayground().then(() => loadWasmPreset(p)); });
      dirGrid.appendChild(b);
    });
  }

  if (dirToggle && dirDrawer) {
    dirToggle.addEventListener('click', () => {
      const open = dirDrawer.hidden;
      dirDrawer.hidden = !open;
      dirToggle.setAttribute('aria-expanded', String(open));
      dirToggle.textContent = open ? 'Close 156 Index ×' : 'Index All 156 ▾';
      if (open) { renderDir(dirSearch?.value || ''); dirSearch?.focus(); }
    });
    dirSearch?.addEventListener('input', () => renderDir(dirSearch.value));
  }

  deckCards.forEach((card) => {
    card.addEventListener('click', () => {
      const preset = card.dataset.preset;
      if (preset) {
        track('select_species', { preset, source: 'flagship_deck' });
        initWasmPlayground().then(() => loadWasmPreset(preset));
        if (isMobileViewport()) pgStage?.scrollIntoView({ behavior: 'smooth', block: 'start' });
      }
    });
  });

  // ── 3. Interactive 14 Biome Packs ──
  const BIOMES = {
    japanese_garden: { name: 'Japanese Garden', species: 'Sakura, Autumn Maple, Wisteria, Bamboo, Bonsai, Blood Grass' },
    temperate_forest: { name: 'Temperate Forest', species: 'English Oak, Silver Birch, European Beech, Spruce, Boston Fern, Amanita' },
    botanical_conservatory: { name: 'Conservatory', species: 'Monstera, Phalaenopsis Orchid, Fiddle Leaf Fig, Calathea, Echeveria' },
    english_cottage: { name: 'Cottage Garden', species: 'Hybrid Tea Rose, Bearded Iris, Foxglove, Lavender, Hydrangea, Peony' },
    mediterranean_orchard: { name: 'Mediterranean', species: 'Ancient Olive, Lemon Tree, Fig Tree, Cypress, Rosemary, Bougainvillea' },
    desert_oasis: { name: 'Desert Oasis', species: 'Date Palm, Saguaro Cactus, Barrel Cactus, Blue Agave, Prickly Pear, Aloe' },
    kitchen_garden: { name: 'Kitchen Garden', species: 'Heirloom Tomato, Pumpkin Vine, Corn Stalk, Strawberry, Basil, Rosemary' },
    tropical_jungle: { name: 'Tropical Jungle', species: 'Banyan Tree, Coconut Palm, Banana Plant, Jungle Liana, Monstera, Fern' },
    flower_meadow: { name: 'Flower Meadow', species: 'Giant Sunflower, Red Poppy, Wildflower Meadow, Marigold, Lupine, Grass' },
    overgrown_ruins: { name: 'Overgrown Ruins', species: 'Ivy Oak, Hanging Ivy, Bramble Vine, Dead Tree, Stump, Maidenhair Fern' },
    boreal_taiga: { name: 'Boreal Taiga', species: 'Blue Spruce, Alpine Pine, Fir, Silver Birch, Autumn Larch, Juniper' },
    savanna_desert: { name: 'Savanna Desert', species: 'Acacia, Baobab, Dragon Blood Tree, Pampas Grass, Agave, Barrel Cactus' },
    winter_alpine: { name: 'Winter Alpine', species: 'Alpine Spruce, Snowdrop, Cedar of Lebanon, Juniper, Holly (with snow)' },
    wild_grassland: { name: 'Wild Grassland', species: 'Meadow Grass, Wheat Field, Pampas Grass, Cattail Reed, Papyrus' },
  };
  let activeBiomeCmd = 'botanica biome japanese_garden exports/ --format glb';
  $$('.biome-pill').forEach((btn) => {
    btn.addEventListener('click', () => {
      const k = btn.dataset.biome;
      const b = BIOMES[k];
      if (!b) return;
      $$('.biome-pill').forEach((p) => p.classList.toggle('is-active', p === btn));
      activeBiomeCmd = `botanica biome ${k} exports/ --format glb`;
      if ($('#biome-name')) $('#biome-name').textContent = b.name;
      if ($('#biome-species')) $('#biome-species').textContent = b.species;
      if ($('#biome-cmd')) $('#biome-cmd').textContent = activeBiomeCmd;
      track('select_biome', { biome: k });
    });
  });

  // ── 4. Pipeline Proof Switcher ──
  const PIPE_MODES = {
    eevee: { panel: 'eevee' },
    bakes: { panel: 'bakes' },
    shaders: { panel: 'shaders' },
    lods: { panel: 'image', src: 'assets/proof-lod-ladder.webp?v=2', alt: 'Sakura LOD0 to LOD3 silhouette retention (11,420 -> 622 tris)' },
    studio: { panel: 'image', src: 'assets/ui-studio-dark.webp', alt: 'Botanica Studio v0.8.0 Desktop Liquid Glass UI with live sculpt toolbar & curves' },
    samples: { panel: 'image', src: 'assets/ui-samples-dock.webp', alt: 'Persistent left-panel Tree It Samples Library browser beside live 3D viewport' },
  };
  const pipeImg = $('#pipeline-img');
  function switchPipeTab(key) {
    const cfg = PIPE_MODES[key];
    if (!cfg) return;
    $$('.pipe-tab').forEach((t) => {
      const on = t.dataset.pipe === key;
      t.classList.toggle('is-active', on);
      t.setAttribute('aria-selected', String(on));
    });
    $$('[data-pipe-jump]').forEach((b) => b.classList.toggle('is-active', b.dataset.pipeJump === key));
    $('#pipe-panel-eevee')?.classList.toggle('is-active', cfg.panel === 'eevee');
    $('#pipe-panel-bakes')?.classList.toggle('is-active', cfg.panel === 'bakes');
    $('#pipe-panel-shaders')?.classList.toggle('is-active', cfg.panel === 'shaders');
    $('#pipe-panel-image')?.classList.toggle('is-active', cfg.panel === 'image');
    if (cfg.panel === 'image' && pipeImg) { pipeImg.src = cfg.src; pipeImg.alt = cfg.alt; }
  }
  $$('.pipe-tab').forEach((tab) => tab.addEventListener('click', () => switchPipeTab(tab.dataset.pipe)));
  $$('[data-pipe-jump]').forEach((btn) => btn.addEventListener('click', () => switchPipeTab(btn.dataset.pipeJump)));

  // ── 5. Code Tabs & Clipboard ──
  const CODE_DATA = {
    cli: {
      copyLabel: 'Copy CLI',
      raw: `botanica --preset sakura lod-group sakura_lod.fbx --impostor\nbotanica --preset wisteria_tree atlas wisteria_1dc --size 4096\nbotanica --preset autumn_maple octahedral maple_imp --grid 8\nbotanica --preset olive_tree push blender`,
      html: `<span class="tok-c"># Single-file Unity / UE5 / Blender LOD0..LOD3 + Impostor FBX</span>\n<span class="tok-k">botanica</span> <span class="tok-f">--preset</span> <span class="tok-s">sakura</span> lod-group sakura_lod.fbx <span class="tok-f">--impostor</span>\n\n<span class="tok-c"># Pack 9 materials -> 1-Draw-Call 4K PBR Atlas + Lightmap UV2</span>\n<span class="tok-k">botanica</span> <span class="tok-f">--preset</span> <span class="tok-s">wisteria_tree</span> atlas wisteria_1dc <span class="tok-f">--size</span> 4096\n\n<span class="tok-c"># Bake 8x8 Octahedral Hemisphere Impostor (Albedo + Normal + GLB)</span>\n<span class="tok-k">botanica</span> <span class="tok-f">--preset</span> <span class="tok-s">autumn_maple</span> octahedral maple_imp <span class="tok-f">--grid</span> 8\n\n<span class="tok-c"># Live-push procedural plant into Blender (:9876) or Unity (:8080)</span>\n<span class="tok-k">botanica</span> <span class="tok-f">--preset</span> <span class="tok-s">olive_tree</span> push blender`,
    },
    mcp: {
      copyLabel: 'Copy JSON',
      raw: `{\n  "mcpServers": {\n    "botanicaStudio": {\n      "command": "C:\\\\Tools\\\\Botanica-Studio\\\\botanica.exe",\n      "args": ["mcp"]\n    }\n  }\n}`,
      html: `{\n  <span class="tok-k">"mcpServers"</span>: {\n    <span class="tok-k">"botanicaStudio"</span>: {\n      <span class="tok-k">"command"</span>: <span class="tok-s">"C:\\\\Tools\\\\Botanica-Studio\\\\botanica.exe"</span>,\n      <span class="tok-k">"args"</span>: [<span class="tok-s">"mcp"</span>]\n    }\n  }\n}`,
    },
    render: {
      copyLabel: 'Copy CLI',
      raw: `./botanica.exe biome japanese_garden exports/japanese_garden --format glb\n./botanica-studio.exe sakura --headless --photo renders/sakura.png --photo-size 1024\n./botanica.exe bench --cases 1000`,
      html: `<span class="tok-c"># Export a complete multi-species Biome Pack (14 built-in biomes)</span>\n<span class="tok-k">./botanica.exe</span> biome <span class="tok-s">japanese_garden</span> exports/japanese_garden <span class="tok-f">--format</span> glb\n\n<span class="tok-c"># Headless 64-sample GPU studio render with thin-lens DoF &amp; GTAO</span>\n<span class="tok-k">./botanica-studio.exe</span> <span class="tok-s">sakura</span> <span class="tok-f">--headless --photo</span> renders/sakura.png <span class="tok-f">--photo-size</span> 1024\n\n<span class="tok-c"># Verify 1,000 randomized botanical stress cases</span>\n<span class="tok-k">./botanica.exe</span> bench <span class="tok-f">--cases</span> 1000`,
    },
    source: {
      copyLabel: 'Copy Shell',
      raw: `git clone https://github.com/N1ades/botanica-studio.git\ncd botanica-studio\ncargo build --release --workspace\ncargo test --release --workspace`,
      html: `<span class="tok-c"># Cross-platform MIT Rust source (Windows, macOS, Linux)</span>\n<span class="tok-k">git clone</span> <span class="tok-s">https://github.com/N1ades/botanica-studio.git</span>\n<span class="tok-k">cd</span> botanica-studio\n<span class="tok-k">cargo build</span> <span class="tok-f">--release --workspace</span>\n<span class="tok-k">cargo test</span> <span class="tok-f">--release --workspace</span>`,
    },
  };
  const codeEl = $('#dev-code-block');
  const copyBtn = $('#copy-code-btn');
  let activeSnippet = 'cli';
  $$('.code-tab').forEach((btn) => {
    btn.addEventListener('click', () => {
      const k = btn.dataset.code, d = CODE_DATA[k];
      if (!d || !codeEl) return;
      activeSnippet = k;
      $$('.code-tab').forEach((b) => b.classList.toggle('is-active', b === btn));
      codeEl.innerHTML = d.html;
      if (copyBtn) { copyBtn.textContent = d.copyLabel; copyBtn.classList.remove('is-copied'); }
    });
  });

  async function copyText(text, btn, idle) {
    try {
      await navigator.clipboard.writeText(text);
      btn.textContent = 'Copied!'; btn.classList.add('is-copied');
      setTimeout(() => { btn.textContent = idle; btn.classList.remove('is-copied'); }, 1800);
    } catch { btn.textContent = 'Copied'; }
  }
  copyBtn?.addEventListener('click', () => { track('copy_command', { kind: activeSnippet }); copyText(CODE_DATA[activeSnippet].raw, copyBtn, CODE_DATA[activeSnippet].copyLabel); });
  $('#copy-cargo-btn')?.addEventListener('click', (e) => { track('copy_command', { kind: 'cargo_build' }); copyText('git clone https://github.com/N1ades/botanica-studio.git && cd botanica-studio && cargo build --release --workspace', e.currentTarget, 'Copy'); });
  $('#copy-sha-btn')?.addEventListener('click', (e) => { track('copy_command', { kind: 'sha256' }); copyText('37e382a59660799bc83c843d1866c0d7ff51a6ad0cd540c18def5989b0455bb23fd89', e.currentTarget, 'Copy'); });
  $('#copy-biome-btn')?.addEventListener('click', (e) => { track('copy_command', { kind: 'biome_cli' }); copyText(activeBiomeCmd, e.currentTarget, 'Copy'); });
  $$('[data-copy-shader]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = btn.dataset.copyShader === 'wind' ? '#shader-wind-code' : '#shader-oct-code';
      track('copy_command', { kind: `shader_${btn.dataset.copyShader}` });
      copyText($(id)?.textContent || '', btn, btn.textContent);
    });
  });

  // ── 6. Lightbox ──
  const lb = $('#lightbox'), lbImg = $('#lightbox-img'), lbCap = $('#lightbox-caption'), lbClose = $('#lightbox-close');
  function openLightbox(src, alt, cap) {
    if (!lb || !lbImg) return;
    lbImg.src = src; lbImg.alt = alt || '';
    if (lbCap) lbCap.textContent = cap || alt || '';
    lb.classList.add('is-open'); lb.setAttribute('aria-hidden', 'false');
    document.body.style.overflow = 'hidden';
  }
  function closeLightbox() {
    if (!lb) return;
    lb.classList.remove('is-open'); lb.setAttribute('aria-hidden', 'true');
    document.body.style.overflow = '';
  }
  $$('.proof-figure, .bake-thumb').forEach((fig) => {
    fig.addEventListener('click', () => {
      const img = $('img', fig);
      if (img) openLightbox(img.src, img.alt, fig.dataset.lightboxCap || img.alt);
    });
  });
  lbClose?.addEventListener('click', closeLightbox);
  lb?.addEventListener('click', (e) => { if (e.target === lb) closeLightbox(); });
  window.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeLightbox(); });

  // ── 7. Embedded Live Rust WebAssembly 156-Species 512px PBR Playground ──
  const pgSelect = $('#pg-preset'), pgHud = $('#pg-hud'), pgStage = $('#pg-stage'), pgCanvas = $('#wasm-canvas'), pgFullLink = $('#pg-full-link');
  if (pgSelect) {
    PRESETS_156.forEach((p) => {
      const opt = document.createElement('option');
      opt.value = p; opt.textContent = prettyName(p);
      pgSelect.appendChild(opt);
    });
  }

  let wasm = null, mem = null, gl = null, prog = null, groundProg = null;
  let vbo = null, ibo = null, groundVbo = null, idxCount = 0;
  let submeshes = [], glTexCache = [], anisoExt = null, maxAniso = 1;
  let whiteTex = null, flatNormTex = null;
  let yaw = 0.52, pitch = 0.17, dist = 10.0, targetY = 4.5, groundRad = 4.0;
  let windOn = true, autoSpin = true, wireOn = false, normVisOn = false, windVisOn = false;
  let daylightOn = false, activeLod = 0, pgVisible = false, pgPaused = false, rafId = 0;
  let currentPreset = 'autumn_maple';
  let wasmInitPromise = null;

  function mat4Perspective(fov, asp, n, f) {
    const t = 1 / Math.tan(fov / 2);
    return new Float32Array([t / asp, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) / (n - f), -1, 0, 0, (2 * f * n) / (n - f), 0]);
  }
  function mat4LookAt(e, c) {
    let zx = e[0] - c[0], zy = e[1] - c[1], zz = e[2] - c[2];
    let zl = Math.hypot(zx, zy, zz) || 1; zx /= zl; zy /= zl; zz /= zl;
    let xx = zz, xy = 0, xz = -zx;
    let xl = Math.hypot(xx, xy, xz) || 1; xx /= xl; xy /= xl; xz /= xl;
    const yx = zy * xz - zz * xy, yy = zz * xx - zx * xz, yz = zx * xy - zy * xx;
    return new Float32Array([
      xx, yx, zx, 0, xy, yy, zy, 0, xz, yz, zz, 0,
      -(xx * e[0] + xy * e[1] + xz * e[2]),
      -(yx * e[0] + yy * e[1] + yz * e[2]),
      -(zx * e[0] + zy * e[1] + zz * e[2]), 1,
    ]);
  }
  function mul4(a, b) {
    const o = new Float32Array(16);
    for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++)
      o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
    return o;
  }

  function uploadRgbaTex(width, pixels, clamp) {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, width, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    gl.generateMipmap(gl.TEXTURE_2D);
    const wrap = clamp ? gl.CLAMP_TO_EDGE : gl.REPEAT;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrap);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrap);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    if (anisoExt && maxAniso > 1) gl.texParameterf(gl.TEXTURE_2D, anisoExt.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, maxAniso));
    return tex;
  }

  function syncProcTextures(texCount, alphaTexSet) {
    if (!wasm || !gl) return;
    while (glTexCache.length < texCount) {
      const id = glTexCache.length;
      const w = wasm.wasm_tex_width(id);
      if (!w) { glTexCache.push({ diff: whiteTex, norm: flatNormTex, clamped: false }); continue; }
      const nBytes = w * w * 4, clamped = alphaTexSet.has(id);
      glTexCache.push({
        diff: uploadRgbaTex(w, new Uint8Array(mem.buffer, wasm.wasm_tex_diffuse_ptr(id), nBytes), clamped),
        norm: uploadRgbaTex(w, new Uint8Array(mem.buffer, wasm.wasm_tex_normal_ptr(id), nBytes), clamped),
        clamped,
      });
    }
  }

  function syncWasmMesh(buildMs, refitCamera = true) {
    if (!wasm || !gl) return;
    const vp = wasm.wasm_vbuf_ptr(), vl = wasm.wasm_vbuf_len();
    const ip = wasm.wasm_ibuf_ptr(), il = wasm.wasm_ibuf_len();
    idxCount = il;
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(mem.buffer, vp, vl), gl.DYNAMIC_DRAW);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(mem.buffer, ip, il), gl.DYNAMIC_DRAW);

    const st = JSON.parse(new TextDecoder().decode(new Uint8Array(mem.buffer, wasm.wasm_stats_ptr(), wasm.wasm_stats_len())));
    submeshes = Array.isArray(st.submeshes) ? st.submeshes : [];
    const alphaTexSet = new Set();
    for (const sm of submeshes) if (sm.alpha_test && sm.tex_id >= 0) alphaTexSet.add(sm.tex_id);
    syncProcTextures(st.tex_count || 0, alphaTexSet);

    if (refitCamera) {
      const dx = (st.max[0] - st.min[0]) * 0.5, dy = (st.max[1] - st.min[1]) * 0.5, dz = (st.max[2] - st.min[2]) * 0.5;
      const radius = Math.max(Math.hypot(dx, dy, dz), 0.25);
      targetY = (st.min[1] + st.max[1]) * 0.48;
      dist = (radius / Math.sin(0.32)) * 0.80;
      groundRad = Math.max(Math.hypot(dx, dz) * 1.35, 0.72);
    }
    const tris = Number(st.triangles || Math.floor(il / 3)).toLocaleString();
    const dc = st.draw_calls || submeshes.length || 1;
    const hMeters = Math.max(0.1, (st.max[1] - st.min[1])).toFixed(1);
    const label = prettyName(currentPreset);
    let msStr = '238 µs native · 512px Web PBR';
    if (typeof buildMs === 'number') {
      msStr = buildMs > 25 ? `Mesh <1 ms · 512px PBR cached (${Math.round(buildMs)} ms)` : `Mesh ${buildMs.toFixed(1)} ms WASM · 238 µs native`;
    }
    if (pgHud) pgHud.innerHTML = `<span><strong>${label}</strong> · LOD${st.lod_level || 0} · ${tris} tris · ${dc} raw DC · H ${hMeters}m</span><span><strong>${msStr}</strong></span>`;
    if (window.__botanicaStartLoop) window.__botanicaStartLoop();
  }

  function loadWasmPreset(name) {
    currentPreset = name;
    activeLod = 0;
    $$('.pg-lod-btn').forEach((b) => b.classList.toggle('is-active', Number(b.dataset.lod) === 0));
    if (pgSelect) pgSelect.value = name;
    if (pgFullLink) pgFullLink.href = `studio/?preset=${encodeURIComponent(name)}`;
    deckCards.forEach((c) => c.classList.toggle('is-active', c.dataset.preset === name));
    if (!wasm) return;
    const t0 = performance.now();
    const bytes = new TextEncoder().encode(name);
    const ptr = wasm.wasm_alloc(bytes.length);
    new Uint8Array(mem.buffer, ptr, bytes.length).set(bytes);
    wasm.wasm_load_preset(ptr, bytes.length);
    syncWasmMesh(performance.now() - t0, true);
  }
  window.__botanicaLoadPlaygroundPreset = (name) => initWasmPlayground().then(() => loadWasmPreset(name));

  function applyWasmParams() {
    if (!wasm) return;
    const seed = Number($('#pg-seed')?.value || 42);
    const season = Number($('#pg-season')?.value || 35) / 100;
    const snow = Number($('#pg-snow')?.value || 0) / 100;
    const age = Number($('#pg-age')?.value || 55) / 100;
    const setTxt = (id, v) => { const el = $(id); if (el) el.textContent = v; };
    setTxt('#pg-v-seed', String(seed)); setTxt('#pg-v-season', season.toFixed(2));
    setTxt('#pg-v-snow', `${Math.round(snow * 100)}%`); setTxt('#pg-v-age', age.toFixed(2));
    const t0 = performance.now();
    wasm.wasm_update_params(seed, 0.0, age, season, snow, 0, 0, 0);
    syncWasmMesh(performance.now() - t0, false);
  }

  function initWasmPlayground() {
    if (wasmInitPromise) return wasmInitPromise;
    wasmInitPromise = (async () => {
      if (!pgCanvas) return;
      gl = pgCanvas.getContext('webgl2', { antialias: true, alpha: true, preserveDrawingBuffer: true, powerPreference: 'high-performance' });
      if (!gl) { if (pgHud) pgHud.textContent = 'WebGL2 unavailable — download the native Windows app.'; return; }

      anisoExt = gl.getExtension('EXT_texture_filter_anisotropic') || gl.getExtension('WEBKIT_EXT_texture_filter_anisotropic');
      if (anisoExt) maxAniso = gl.getParameter(anisoExt.MAX_TEXTURE_MAX_ANISOTROPY_EXT) || 1;
      whiteTex = uploadRgbaTex(1, new Uint8Array([255, 255, 255, 255]), false);
      flatNormTex = uploadRgbaTex(1, new Uint8Array([128, 128, 255, 255]), false);

      const VS = `#version 300 es
      layout(location=0) in vec3 a_pos; layout(location=1) in vec3 a_norm; layout(location=2) in vec3 a_col;
      layout(location=3) in vec4 a_wind; layout(location=4) in vec2 a_uv;
      uniform mat4 u_vp; uniform float u_time; uniform float u_wind;
      out vec3 v_norm; out vec3 v_col; out vec4 v_wind; out vec2 v_uv; out vec3 v_pos;
      void main(){
        vec3 p = a_pos;
        if(u_wind > 0.5){
          float ph = a_wind.x * 6.283 + p.x * 0.65;
          p.x += sin(u_time * 1.45 + ph) * a_wind.y * 0.055 + sin(u_time * 4.5 + ph * 2.4) * a_wind.z * 0.014;
        }
        v_norm = normalize(a_norm); v_col = a_col; v_wind = a_wind; v_uv = a_uv; v_pos = p;
        gl_Position = u_vp * vec4(p, 1.0);
      }`;
      const FS = `#version 300 es
      precision highp float;
      in vec3 v_norm; in vec3 v_col; in vec4 v_wind; in vec2 v_uv; in vec3 v_pos;
      uniform sampler2D u_diffuse; uniform sampler2D u_normal; uniform vec3 u_eye;
      uniform float u_has_tex; uniform float u_alpha_test; uniform float u_double_sided;
      uniform float u_tint_weight; uniform float u_wire; uniform float u_norm_vis;
      uniform float u_wind_vis; uniform float u_daylight;
      out vec4 o;
      vec3 perturbNormal(vec3 Ng, vec3 pos, vec2 uv) {
        vec3 nm = texture(u_normal, uv).xyz * 2.0 - 1.0;
        vec3 dp1 = dFdx(pos), dp2 = dFdy(pos); vec2 duv1 = dFdx(uv), duv2 = dFdy(uv);
        vec3 dp2p = cross(dp2, Ng), dp1p = cross(Ng, dp1);
        vec3 T = dp2p * duv1.x + dp1p * duv2.x, B = dp2p * duv1.y + dp1p * duv2.y;
        float inv = inversesqrt(max(dot(T, T), dot(B, B)) + 1e-8);
        return normalize(T * (nm.x * inv * 0.85) + B * (nm.y * inv * 0.85) + Ng * max(nm.z, 0.25));
      }
      void main(){
        vec4 tex = (u_has_tex > 0.5) ? texture(u_diffuse, v_uv) : vec4(1.0);
        if (u_has_tex > 0.5 && u_alpha_test > 0.5 && u_wire < 0.5 && tex.a < 0.40) discard;
        if (u_wire > 0.5) { o = mix(vec4(0.66, 0.94, 0.16, 0.92), vec4(0.11, 0.27, 0.17, 0.92), u_daylight); return; }
        if (u_norm_vis > 0.5) { o = vec4(normalize(v_norm) * 0.5 + 0.5, 1.0); return; }
        if (u_wind_vis > 0.5) { o = vec4(v_wind.rgb * clamp(v_wind.a, 0.35, 1.0), 1.0); return; }
        vec3 Ng = normalize(v_norm);
        if (!gl_FrontFacing && u_alpha_test < 0.5) Ng = -Ng;
        vec3 N = (u_has_tex > 0.5) ? perturbNormal(Ng, v_pos, v_uv) : Ng;
        vec3 texLin = pow(max(tex.rgb, vec3(0.0001)), vec3(2.2));
        vec3 vcLin = pow(max(v_col, vec3(0.0001)), vec3(2.2));
        vec3 albedo = (u_has_tex > 0.5) ? texLin * mix(vec3(1.0), vcLin, u_tint_weight) : vcLin;
        bool isFoliage = (u_alpha_test > 0.5 || u_double_sided > 0.5);
        vec3 L = normalize(vec3(0.56, 0.78, 0.46)), V = normalize(u_eye - v_pos), H = normalize(L + V);
        float ao = clamp(v_wind.a, 0.28, 1.0), ndl = max(dot(N, L), 0.0);
        float diff = isFoliage ? max((dot(N, L) + 0.50) / 1.50, 0.0) : max((dot(N, L) + 0.16) / 1.16, 0.0);
        float hemi = 0.5 + 0.5 * N.y;
        vec3 amb = mix(mix(vec3(0.14,0.19,0.14), vec3(0.36,0.46,0.40), hemi), mix(vec3(0.24,0.28,0.20), vec3(0.56,0.66,0.62), hemi), u_daylight) * ao;
        float backSss = isFoliage ? (pow(max(dot(-L, V), 0.0), 2.4) * 0.42 + (1.0 - ndl) * 0.14) : 0.0;
        float spec = pow(max(dot(N, H), 0.0), isFoliage ? 20.0 : 28.0) * (isFoliage ? 0.08 : 0.10);
        vec3 sunCol = mix(vec3(1.66, 1.52, 1.22), vec3(1.80, 1.65, 1.36), u_daylight);
        vec3 lit = albedo * (amb + sunCol * (diff * 0.96 * ao + backSss)) + vec3(0.98, 0.96, 0.90) * spec;
        lit = (lit * (2.51 * lit + 0.03)) / (lit * (2.43 * lit + 0.59) + 0.14);
        o = vec4(pow(clamp(lit, 0.0, 1.0), vec3(1.0 / 2.2)), 1.0);
      }`;
      const G_VS = `#version 300 es
      layout(location=0) in vec2 a_xz; uniform mat4 u_vp; uniform float u_rad; out vec2 v_uv;
      void main(){ v_uv = a_xz; gl_Position = u_vp * vec4(a_xz.x * u_rad, 0.0, a_xz.y * u_rad, 1.0); }`;
      const G_FS = `#version 300 es
      precision highp float; in vec2 v_uv; uniform float u_daylight; out vec4 o;
      void main(){
        float r = length(v_uv); if (r > 1.0) discard;
        float shadow = smoothstep(0.76, 0.0, r) * mix(0.62, 0.34, u_daylight);
        float ringOuter = smoothstep(0.022, 0.0, abs(r - 0.94)) * 0.48;
        float ringInner = smoothstep(0.018, 0.0, abs(r - 0.54)) * 0.24;
        float ring = max(ringOuter, ringInner);
        float disc = smoothstep(1.0, 0.20, r) * mix(0.26, 0.14, u_daylight);
        vec3 baseCol = mix(vec3(0.08, 0.14, 0.10), vec3(0.24, 0.34, 0.23), u_daylight);
        vec3 shadowCol = mix(vec3(0.02, 0.04, 0.03), vec3(0.14, 0.20, 0.15), u_daylight);
        vec3 ringCol = mix(vec3(0.66, 0.94, 0.16), vec3(0.32, 0.48, 0.35), u_daylight);
        vec3 col = mix(baseCol, shadowCol, shadow);
        col = mix(col, ringCol, ring);
        o = vec4(col, clamp(disc + shadow * 0.55 + ring * 0.72, 0.0, 0.78));
      }`;

      const compile = (ty, src) => { const s = gl.createShader(ty); gl.shaderSource(s, src); gl.compileShader(s); return s; };
      const link = (vs, fs) => { const p = gl.createProgram(); gl.attachShader(p, compile(gl.VERTEX_SHADER, vs)); gl.attachShader(p, compile(gl.FRAGMENT_SHADER, fs)); gl.linkProgram(p); return p; };
      prog = link(VS, FS); groundProg = link(G_VS, G_FS);
      vbo = gl.createBuffer(); ibo = gl.createBuffer(); groundVbo = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, groundVbo);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1,-1, 1,-1, 1,1, -1,-1, 1,1, -1,1]), gl.STATIC_DRAW);

      try {
        if (!window.__botanicaWasmModulePromise) {
          window.__botanicaWasmModulePromise = fetch('studio/tree_wasm.wasm?v=1.0.0')
            .then((r) => r.arrayBuffer())
            .then((buf) => WebAssembly.compile(buf));
        }
        const mod = await window.__botanicaWasmModulePromise;
        const inst = await WebAssembly.instantiate(mod, {});
        wasm = inst.instance ? inst.instance.exports : inst.exports;
        mem = wasm.memory;
        loadWasmPreset(currentPreset);
      } catch (err) {
        console.error('Playground WASM failed:', err);
        if (pgHud) pgHud.textContent = 'Live WASM preview loads over HTTP — visit botanica.nyades.dev.';
        return;
      }

      let dragging = false, lx = 0, ly = 0;
      pgCanvas.addEventListener('pointerdown', (e) => { dragging = true; autoSpin = false; lx = e.clientX; ly = e.clientY; });
      window.addEventListener('pointerup', () => (dragging = false));
      window.addEventListener('pointermove', (e) => {
        if (!dragging) return;
        yaw -= (e.clientX - lx) * 0.009;
        pitch = Math.max(-1.15, Math.min(1.20, pitch + (e.clientY - ly) * 0.008));
        lx = e.clientX; ly = e.clientY;
      });
      pgCanvas.addEventListener('wheel', (e) => { e.preventDefault(); dist = Math.max(0.5, Math.min(80, dist * (1 + e.deltaY * 0.001))); }, { passive: false });

      const locVp = gl.getUniformLocation(prog, 'u_vp'), locTime = gl.getUniformLocation(prog, 'u_time');
      const locWind = gl.getUniformLocation(prog, 'u_wind'), locWire = gl.getUniformLocation(prog, 'u_wire');
      const locNormVis = gl.getUniformLocation(prog, 'u_norm_vis'), locWindVis = gl.getUniformLocation(prog, 'u_wind_vis');
      const locDay = gl.getUniformLocation(prog, 'u_daylight'), locEye = gl.getUniformLocation(prog, 'u_eye');
      const locDiff = gl.getUniformLocation(prog, 'u_diffuse'), locNorm = gl.getUniformLocation(prog, 'u_normal');
      const locHasTex = gl.getUniformLocation(prog, 'u_has_tex'), locAlpha = gl.getUniformLocation(prog, 'u_alpha_test');
      const locDs = gl.getUniformLocation(prog, 'u_double_sided'), locTint = gl.getUniformLocation(prog, 'u_tint_weight');
      const gLocVp = gl.getUniformLocation(groundProg, 'u_vp'), gLocRad = gl.getUniformLocation(groundProg, 'u_rad'), gLocDay = gl.getUniformLocation(groundProg, 'u_daylight');

      function renderOnce(now) {
        if (!gl || !pgCanvas) return;
        const t0 = performance.now();
        const mobile = isMobileViewport();
        const dpr = Math.min(window.devicePixelRatio || 1, mobile ? 1.35 : 1.75);
        perf.glDpr = dpr;
        const w = Math.max(1, Math.floor(pgCanvas.clientWidth * dpr));
        const h = Math.max(1, Math.floor(pgCanvas.clientHeight * dpr));
        if (pgCanvas.width !== w || pgCanvas.height !== h) { pgCanvas.width = w; pgCanvas.height = h; }
        gl.viewport(0, 0, w, h); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
        gl.enable(gl.DEPTH_TEST);
        if (autoSpin) yaw += 0.0024;

        if (idxCount > 0 && submeshes.length > 0) {
          const eye = [Math.sin(yaw) * Math.cos(pitch) * dist, targetY + Math.sin(pitch) * dist, Math.cos(yaw) * Math.cos(pitch) * dist];
          const vp = mul4(mat4Perspective(0.64, w / Math.max(h, 1), 0.04, 320), mat4LookAt(eye, [0, targetY, 0]));

          gl.disable(gl.CULL_FACE); gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false);
          gl.useProgram(groundProg);
          gl.uniformMatrix4fv(gLocVp, false, vp); gl.uniform1f(gLocRad, groundRad); gl.uniform1f(gLocDay, daylightOn ? 1.0 : 0.0);
          gl.bindBuffer(gl.ARRAY_BUFFER, groundVbo);
          gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 8, 0);
          for (let i = 1; i < 5; i++) gl.disableVertexAttribArray(i);
          gl.drawArrays(gl.TRIANGLES, 0, 6);
          gl.depthMask(true); gl.disable(gl.BLEND);

          gl.useProgram(prog);
          gl.uniformMatrix4fv(locVp, false, vp); gl.uniform1f(locTime, now * 0.001);
          gl.uniform1f(locWind, windOn ? 1.0 : 0.0); gl.uniform1f(locWire, wireOn ? 1.0 : 0.0);
          gl.uniform1f(locNormVis, normVisOn ? 1.0 : 0.0); gl.uniform1f(locWindVis, windVisOn ? 1.0 : 0.0);
          gl.uniform1f(locDay, daylightOn ? 1.0 : 0.0); gl.uniform3f(locEye, eye[0], eye[1], eye[2]);
          gl.uniform1i(locDiff, 0); gl.uniform1i(locNorm, 1);

          gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
          gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 64, 0);
          gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 64, 12);
          gl.enableVertexAttribArray(2); gl.vertexAttribPointer(2, 3, gl.FLOAT, false, 64, 24);
          gl.enableVertexAttribArray(3); gl.vertexAttribPointer(3, 4, gl.FLOAT, false, 64, 36);
          gl.enableVertexAttribArray(4); gl.vertexAttribPointer(4, 2, gl.FLOAT, false, 64, 52);
          gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);

          for (const sm of submeshes) {
            const hasTex = sm.tex_id >= 0 && glTexCache[sm.tex_id];
            const entry = hasTex ? glTexCache[sm.tex_id] : { diff: whiteTex, norm: flatNormTex, clamped: false };
            gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, entry.diff);
            if (hasTex && entry.clamped !== !!sm.alpha_test) {
              const wrap = sm.alpha_test ? gl.CLAMP_TO_EDGE : gl.REPEAT;
              gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrap);
              gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrap);
              gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, entry.norm);
              gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrap);
              gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrap);
              entry.clamped = !!sm.alpha_test;
            } else {
              gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, entry.norm);
            }
            gl.uniform1f(locHasTex, hasTex ? 1.0 : 0.0);
            gl.uniform1f(locAlpha, sm.alpha_test ? 1.0 : 0.0);
            gl.uniform1f(locDs, sm.double_sided ? 1.0 : 0.0);
            gl.uniform1f(locTint, typeof sm.tint_weight === 'number' ? sm.tint_weight : 1.0);
            if (sm.double_sided || wireOn) gl.disable(gl.CULL_FACE); else gl.enable(gl.CULL_FACE);
            gl.drawElements(wireOn ? gl.LINES : gl.TRIANGLES, sm.index_count, gl.UNSIGNED_INT, sm.index_offset * 4);
          }
        }
        const elapsed = performance.now() - t0;
        perf.glSamples += 1;
        perf.glAvgMs += (elapsed - perf.glAvgMs) / Math.min(perf.glSamples, 60);
        if (elapsed > perf.glMaxMs) perf.glMaxMs = elapsed;
      }

      function frame(now) {
        rafId = 0;
        if (pgPaused || !pgVisible || document.hidden) return;
        renderOnce(now);
        rafId = requestAnimationFrame(frame);
      }
      window.__botanicaStartLoop = () => {
        renderOnce(performance.now());
        if (!pgPaused && pgVisible && !rafId) rafId = requestAnimationFrame(frame);
      };
      window.__botanicaSetPaused = (paused) => {
        pgPaused = !!paused;
        window.__botanicaPauseHero3D?.(paused);
        if (pgPaused && rafId) { cancelAnimationFrame(rafId); rafId = 0; }
        else if (!pgPaused && pgVisible && !rafId) rafId = requestAnimationFrame(frame);
      };
      window.__botanicaStartLoop();
    })();
    return wasmInitPromise;
  }

  window.__botanicaSetPaused = (paused) => { pgPaused = !!paused; window.__botanicaPauseHero3D?.(paused); };

  pgSelect?.addEventListener('change', () => { track('select_species', { preset: pgSelect.value, source: 'dropdown_156' }); initWasmPlayground().then(() => loadWasmPreset(pgSelect.value)); });
  ['#pg-seed', '#pg-season', '#pg-snow', '#pg-age'].forEach((id) => $(id)?.addEventListener('input', () => initWasmPlayground().then(() => applyWasmParams())));
  $$('.pg-lod-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      activeLod = Number(btn.dataset.lod || 0);
      $$('.pg-lod-btn').forEach((b) => b.classList.toggle('is-active', b === btn));
      initWasmPlayground().then(() => {
        if (!wasm) return;
        const t0 = performance.now();
        wasm.wasm_set_lod(activeLod);
        syncWasmMesh(performance.now() - t0, false);
      });
    });
  });
  const windBtn = $('#pg-wind-btn'), wireBtn = $('#pg-wire-btn'), normBtn = $('#pg-norm-btn'), windVisBtn = $('#pg-windvis-btn');
  windBtn?.addEventListener('click', () => { windOn = !windOn; windBtn.classList.toggle('is-active', windOn); });
  const syncDebug = () => {
    wireBtn?.classList.toggle('is-active', wireOn); normBtn?.classList.toggle('is-active', normVisOn);
    windVisBtn?.classList.toggle('is-active', windVisOn); window.__botanicaStartLoop?.();
  };
  wireBtn?.addEventListener('click', () => { wireOn = !wireOn; if (wireOn) { normVisOn = false; windVisOn = false; } syncDebug(); });
  normBtn?.addEventListener('click', () => { normVisOn = !normVisOn; if (normVisOn) { wireOn = false; windVisOn = false; } syncDebug(); });
  windVisBtn?.addEventListener('click', () => { windVisOn = !windVisOn; if (windVisOn) { wireOn = false; normVisOn = false; } syncDebug(); });
  $('#pg-light-btn')?.addEventListener('click', (e) => {
    daylightOn = !daylightOn; e.currentTarget.classList.toggle('is-active', daylightOn);
    pgStage?.classList.toggle('is-day', daylightOn); window.__botanicaStartLoop?.();
  });
  $('#pg-reset-btn')?.addEventListener('click', () => { yaw = 0.52; pitch = 0.17; autoSpin = true; syncWasmMesh(undefined, true); });
  $('#pg-glb-btn')?.addEventListener('click', () => {
    if (!wasm) return;
    const len = wasm.wasm_build_glb(), ptr = wasm.wasm_glb_ptr();
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([new Uint8Array(mem.buffer, ptr, len)], { type: 'model/gltf-binary' }));
    a.download = `botanica_${currentPreset}_LOD${activeLod}.glb`; a.click();
    track('export_glb', { preset: currentPreset, lod: activeLod, source: 'landing_playground' });
  });

  const pgSec = $('#studio-deck');
  if (pgSec && 'IntersectionObserver' in window) {
    new IntersectionObserver((entries) => {
      const vis = entries.some((e) => e.isIntersecting);
      pgVisible = vis;
      if (vis) initWasmPlayground().then(() => window.__botanicaStartLoop?.());
      else if (rafId) { cancelAnimationFrame(rafId); rafId = 0; }
    }, { rootMargin: '120px 0px', threshold: 0.01 }).observe(pgSec);
  } else { pgVisible = true; initWasmPlayground(); }
})();
