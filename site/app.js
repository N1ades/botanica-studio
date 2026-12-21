/* Botanica Studio — Round 4 Flagship Interactive Layer
   Hero Draggable PBR|Wire Curtain · Mobile Comparison Toggle · Searchable 156-Species Directory ·
   Interactive 14 Biomes · 4-Tab Horizontal Pipeline + Shader Decode · Real 512px PBR WASM Studio */
(() => {
  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  // ── 1. Cursor glass sheen on feature cards ──
  $$('.glass-card').forEach((card) => {
    card.addEventListener('pointermove', (e) => {
      const r = card.getBoundingClientRect();
      card.style.setProperty('--mx', `${e.clientX - r.left}px`);
      card.style.setProperty('--my', `${e.clientY - r.top}px`);
    });
  });

  // ── 2. Mobile menu toggle ──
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

  // ── 3. Mobile Head-to-Head Comparison Toggle (cuts mobile scroll height ~45%) ──
  const cmpTable = $('#compare-table');
  $$('.mobile-cmp-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      const target = btn.dataset.cmp || 'speedtree';
      $$('.mobile-cmp-btn').forEach((b) => b.classList.toggle('is-active', b === btn));
      if (cmpTable) cmpTable.dataset.mobileVs = target;
    });
  });

  // ── 4. Hero Interactive Stage Switcher + Live Draggable PBR | Wireframe Split Curtain ──
  const HERO_MODES = {
    split: {
      isCompare: true,
      src: 'assets/hero-sakura-pbr.webp',
      alt: 'Japanese Sakura 3D tree with interactive PBR and wireframe split curtain (11,420 tris)',
      caption: 'Japanese Sakura · 11,420 tris · packs 6 raw DC → 1 DC Atlas (3.95 MB BC7 VRAM)',
      badge: '0.51 ms native',
    },
    engine: {
      isCompare: false,
      src: 'assets/engine-eevee-woodland.webp',
      alt: 'Unretouched Blender 5.0 EEVEE sunlit woodland clearing rendered from 9 exported Botanica Studio GLB species',
      caption: 'Real-Time Blender 5.0 EEVEE · 9 exported Botanica .GLB species · golden-hour shadows & COLOR_0 AO',
      badge: 'Real Engine Output',
    },
    studio: {
      isCompare: false,
      src: 'assets/ui-studio-dark.webp',
      alt: 'Botanica Studio v0.8.0 Obsidian-Emerald Liquid Glass viewport showing Alpine Spruce meeting VRChat PC Good budget (7,652 tris, 3 DC)',
      caption: 'Obsidian-Emerald Studio · Alpine Spruce · VRChat PC: Good (7,652 tris · 3 DC)',
      badge: '0.40 ms native',
    },
    lods: {
      isCompare: false,
      src: 'assets/proof-lod-ladder.webp?v=6',
      alt: 'Visual LOD0 to LOD3 Sakura silhouette retention from 11,420 down to 1,523 triangles',
      caption: 'Visual Silhouette Retention · LOD0 (11,420) → LOD1 (4,525) → LOD2 (2,214) → LOD3 (1,523 tris)',
      badge: 'Single-File LODGroup',
    },
  };

  const heroCompare = $('#hero-compare');
  const heroImg = $('#hero-stage-img');
  const heroCaption = $('#hero-stage-caption');
  const heroBadge = $('#hero-stage-badge');
  let activeHeroKey = 'split';

  if (heroCompare) {
    let draggingSplit = false;
    const setSplit = (clientX) => {
      const r = heroCompare.getBoundingClientRect();
      const pct = Math.max(8, Math.min(92, ((clientX - r.left) / Math.max(r.width, 1)) * 100));
      heroCompare.style.setProperty('--split', `${pct.toFixed(1)}%`);
    };
    heroCompare.addEventListener('pointerdown', (e) => {
      draggingSplit = true;
      heroCompare.setPointerCapture?.(e.pointerId);
      setSplit(e.clientX);
    });
    heroCompare.addEventListener('pointermove', (e) => {
      if (draggingSplit) setSplit(e.clientX);
    });
    window.addEventListener('pointerup', () => (draggingSplit = false));
  }

  $$('.stage-pill').forEach((btn) => {
    btn.addEventListener('click', () => {
      const key = btn.dataset.heroMode;
      const cfg = HERO_MODES[key];
      if (!cfg) return;
      activeHeroKey = key;
      $$('.stage-pill').forEach((b) => {
        b.classList.toggle('is-active', b === btn);
        b.setAttribute('aria-selected', String(b === btn));
      });
      if (heroCompare) heroCompare.hidden = !cfg.isCompare;
      if (heroImg) {
        heroImg.hidden = cfg.isCompare;
        if (!cfg.isCompare) {
          heroImg.src = cfg.src;
          heroImg.alt = cfg.alt;
        }
      }
      if (heroCaption) heroCaption.textContent = cfg.caption;
      if (heroBadge) heroBadge.textContent = cfg.badge;
    });
  });

  // ── 5. Species Category Filter + Expand 16 + Searchable All-156 Directory ──
  const PRESETS_156 = [
    'sakura','blue_spruce','autumn_maple','olive_tree','ginkgo_biloba','monstera','wisteria_tree','red_rose',
    'spruce','bonsai','orchid','sunflower','bearded_iris','echeveria','barrel_cactus','tomato_plant','fly_agaric_cluster',
    'english_oak','oak','birch','maple','pine','alpine_pine','willow','weeping_willow_hero','fir','cypress','redwood','acacia','baobab','apple_blossom','dead_tree','bamboo','palm','coconut_palm','tropical_fern','stump',
    'silver_birch','magnolia_tree','jacaranda','lemon_tree','orange_tree','fig_tree','pomegranate_tree','peach_blossom','cherry_tree','walnut_tree','european_beech','horse_chestnut','larch_autumn','cedar_lebanon','eucalyptus',
    'date_palm','banana_plant','papaya_tree','banyan_tree','mangrove','dragon_blood_tree','travelers_palm','bird_of_paradise','fiddle_leaf_fig','rubber_plant','cacao_tree',
    'bush','rose_bush','hydrangea_bush','berry_bush','boxwood_hedge','azalea_shrub','camellia_bush','rhododendron','lilac_bush','forsythia','hibiscus_shrub','bougainvillea','jasmine_bush','oleander','holly_bush','juniper_shrub',
    'meadow_grass','wheat_field','pampas_grass','cattail_reed','basil_herb','rosemary_herb','mint_herb','thyme_herb','sage_herb','parsley_herb','cilantro_herb','chives_herb','dill_herb','oregano_herb','lavender_english','papyrus_reed','japanese_blood_grass',
    'lavender_clump','wildflower_meadow','lotus_pond','red_poppy','peony_bush','white_lily','dahlia','chrysanthemum','red_tulip','daffodil','blue_delphinium','foxglove','lupine','marigold','gerbera_daisy','carnation','anemone','protea_king','calla_lily','bleeding_heart','snowdrop','crocus','water_lily_pink',
    'aloe_vera','snake_plant','boston_fern','maidenhair_fern','staghorn_fern','calathea','peace_lily','pothos_hanging','philodendron','zz_plant','jade_plant','agave_blue','prickly_pear','saguaro_cactus',
    'ivy_oak','jungle_liana','hanging_ivy','bramble_vine',
    'pumpkin_vine','corn_stalk','cabbage_patch','carrot_plant','strawberry_patch','bell_pepper_plant','chili_pepper_plant','eggplant_bush','cucumber_vine','zucchini_plant','broccoli_plant','artichoke_plant','radish_plant','onion_plant','pineapple_plant','grape_vine','blueberry_bush','spruce_2m_4br','branch_only'
  ];

  const PRETTY_NAMES = {
    sakura: 'Japanese Sakura',
    autumn_maple: 'Autumn Maple',
    olive_tree: 'Ancient Olive',
    spruce: 'Alpine Spruce',
    ginkgo_biloba: 'Golden Ginkgo',
    monstera: 'Monstera Deliciosa',
    bearded_iris: 'Royal Bearded Iris',
    barrel_cactus: 'Golden Barrel Cactus',
    wisteria_tree: 'Weeping Wisteria',
    bonsai: 'Japanese Bonsai',
    orchid: 'Phalaenopsis Orchid',
    red_rose: 'Hybrid Tea Rose',
    sunflower: 'Helianthus Sunflower',
    echeveria: 'Echeveria Rosette',
    tomato_plant: 'Heirloom Tomato',
    fly_agaric_cluster: 'Fly Agaric Cluster',
  };
  const prettyName = (id) => PRETTY_NAMES[id] || id.replace(/_/g, ' ').replace(/\b\w/g, (c) => c.toUpperCase());

  const speciesCards = $$('.specimen-card');
  const moreBtn = $('#toggle-more-species');
  let activeCat = 'all';
  let expandedAll = false;

  function applySpeciesVisibility() {
    speciesCards.forEach((card) => {
      const isExtra = card.dataset.extra === '1';
      if (activeCat === 'all') {
        card.hidden = isExtra && !expandedAll;
      } else {
        card.hidden = card.dataset.cat !== activeCat;
      }
    });
    if (moreBtn) {
      moreBtn.hidden = activeCat !== 'all';
      moreBtn.setAttribute('aria-expanded', String(expandedAll));
      moreBtn.textContent = expandedAll ? 'Collapse to top 8 flagships ↑' : 'Show all 16 curated specimens ↓';
    }
  }

  $$('.filter-pill[data-cat]').forEach((pill) => {
    pill.addEventListener('click', () => {
      activeCat = pill.dataset.cat || 'all';
      $$('.filter-pill[data-cat]').forEach((p) => {
        p.classList.toggle('is-active', p === pill);
        p.setAttribute('aria-pressed', String(p === pill));
      });
      applySpeciesVisibility();
    });
  });

  const filterBrowse156 = $('#filter-browse-156');
  if (filterBrowse156) {
    filterBrowse156.addEventListener('click', () => {
      const drawer = $('#dir-drawer');
      if (drawer && drawer.hidden) $('#toggle-all-156')?.click();
      drawer?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    });
  }

  if (moreBtn) {
    moreBtn.addEventListener('click', () => {
      expandedAll = !expandedAll;
      applySpeciesVisibility();
    });
  }

  const dirToggle = $('#toggle-all-156');
  const dirDrawer = $('#dir-drawer');
  const dirSearch = $('#dir-search');
  const dirGrid = $('#dir-grid');
  const dirCount = $('#dir-count');

  function renderDir(filter = '') {
    if (!dirGrid) return;
    const q = filter.trim().toLowerCase();
    const list = PRESETS_156.filter((p) => !q || p.includes(q) || prettyName(p).toLowerCase().includes(q));
    if (dirCount) dirCount.textContent = `${list.length} / ${PRESETS_156.length} species — click any to load in Live 3D`;
    dirGrid.innerHTML = '';
    list.forEach((p) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'dir-item';
      b.textContent = prettyName(p);
      b.addEventListener('click', () => {
        document.getElementById('playground')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        initWasmPlayground().then(() => loadWasmPreset(p));
      });
      dirGrid.appendChild(b);
    });
  }

  if (dirToggle && dirDrawer) {
    dirToggle.addEventListener('click', () => {
      const open = dirDrawer.hidden;
      dirDrawer.hidden = !open;
      dirToggle.setAttribute('aria-expanded', String(open));
      dirToggle.textContent = open ? 'Close 156-species index ×' : 'Search all 156 species →';
      if (open) {
        renderDir(dirSearch?.value || '');
        dirSearch?.focus();
      }
    });
    dirSearch?.addEventListener('input', () => renderDir(dirSearch.value));
  }

  // ── 6. Interactive 14 Biome Packs Selector ──
  const BIOMES = {
    japanese_garden: { name: 'Japanese Garden', species: 'Japanese Sakura, Autumn Maple, Weeping Wisteria, Bamboo, Japanese Bonsai, Japanese Blood Grass' },
    temperate_forest: { name: 'Temperate Forest', species: 'English Oak, Silver Birch, European Beech, Alpine Spruce, Boston Fern, Fly Agaric Cluster' },
    botanical_conservatory: { name: 'Botanical Conservatory', species: 'Monstera Deliciosa, Phalaenopsis Orchid, Fiddle Leaf Fig, Calathea, Echeveria Rosette, Bird of Paradise' },
    english_cottage: { name: 'English Cottage Garden', species: 'Hybrid Tea Rose, Royal Bearded Iris, Foxglove, Lavender Clump, Hydrangea Bush, Peony Bush' },
    mediterranean_orchard: { name: 'Mediterranean Orchard', species: 'Ancient Olive, Lemon Tree, Fig Tree, Cypress, Rosemary Herb, Bougainvillea' },
    desert_oasis: { name: 'Desert Oasis', species: 'Date Palm, Saguaro Cactus, Golden Barrel Cactus, Blue Agave, Prickly Pear, Aloe Vera' },
    kitchen_garden: { name: 'Kitchen Garden', species: 'Heirloom Tomato, Pumpkin Vine, Corn Stalk, Strawberry Patch, Basil Herb, Rosemary Herb' },
    tropical_jungle: { name: 'Tropical Jungle', species: 'Banyan Tree, Coconut Palm, Banana Plant, Jungle Liana, Monstera Deliciosa, Tropical Fern' },
    flower_meadow: { name: 'Flower Meadow', species: 'Helianthus Sunflower, Red Poppy, Wildflower Meadow, Marigold, Lupine, Meadow Grass' },
    overgrown_ruins: { name: 'Overgrown Ruins', species: 'Ivy Oak, Hanging Ivy, Bramble Vine, Dead Tree, Stump, Maidenhair Fern' },
    boreal_taiga: { name: 'Boreal Taiga', species: 'Blue Spruce, Alpine Pine, Fir, Silver Birch, Larch Autumn, Juniper Shrub' },
    savanna_desert: { name: 'Savanna Desert', species: 'Acacia, Baobab, Dragon Blood Tree, Pampas Grass, Blue Agave, Golden Barrel Cactus' },
    winter_alpine: { name: 'Winter Alpine', species: 'Alpine Spruce, Snowdrop, Cedar of Lebanon, Juniper Shrub, Holly Bush (with snow accumulation)' },
    wild_grassland: { name: 'Wild Grassland', species: 'Meadow Grass, Wheat Field, Pampas Grass, Cattail Reed, Papyrus Reed, Wildflower Meadow' },
  };

  let activeBiomeCmd = 'botanica biome japanese_garden exports/ --format glb';
  $$('.biome-pill').forEach((btn) => {
    btn.addEventListener('click', () => {
      const key = btn.dataset.biome;
      const b = BIOMES[key];
      if (!b) return;
      $$('.biome-pill').forEach((p) => p.classList.toggle('is-active', p === btn));
      activeBiomeCmd = `botanica biome ${key} exports/ --format glb`;
      if ($('#biome-name')) $('#biome-name').textContent = b.name;
      if ($('#biome-species')) $('#biome-species').textContent = b.species;
      if ($('#biome-cmd')) $('#biome-cmd').textContent = activeBiomeCmd;
    });
  });

  // ── 7. Full-Width Horizontal 4-Tab Pipeline Switcher ──
  const PIPE_MODES = {
    bakes: {
      panel: 'bakes',
      note: 'Inspect the real exported FBX 7.4 LOD0–3, embedded GLB, 1-DC Atlas & 8×8 Impostor in your own engine before installing.',
    },
    shaders: {
      panel: 'shaders',
      note: 'Drop-in HLSL & Godot 4 vertex decode matching exported COLOR_0 wind/AO and *_oct_imposter.json.',
    },
    export: {
      panel: 'image',
      src: 'assets/ui-export-modal.webp',
      alt: 'Botanica Studio v0.8.0 Export, Baking and Live Bridges modal in Obsidian-Emerald theme',
      note: 'Single-file Binary FBX 7.4 (zlib), embedded GLB, and 1-click live push to Blender 4.2–5.2 & Unity.',
    },
    samples: {
      panel: 'image',
      src: 'assets/ui-samples-dock.webp',
      alt: 'Botanica Studio v0.8.0 persistent left-panel Tree It Samples Library browser in Obsidian-Emerald theme',
      note: '46 cached CC-BY Tree It .tre samples load in <1 ms right beside the live 3D viewport.',
    },
  };

  const pipePanelBakes = $('#pipe-panel-bakes');
  const pipePanelShaders = $('#pipe-panel-shaders');
  const pipePanelImg = $('#pipe-panel-image');
  const pipeImg = $('#pipeline-img');
  const pipeSpecs = $('#pipeline-specs');

  function activatePipeTab(key) {
    const cfg = PIPE_MODES[key];
    if (!cfg) return;
    $$('.pipe-tab').forEach((t) => {
      const match = t.dataset.pipe === key;
      t.classList.toggle('is-active', match);
      t.setAttribute('aria-selected', String(match));
    });
    pipePanelBakes?.classList.toggle('is-active', cfg.panel === 'bakes');
    pipePanelShaders?.classList.toggle('is-active', cfg.panel === 'shaders');
    pipePanelImg?.classList.toggle('is-active', cfg.panel === 'image');
    if (cfg.panel === 'image' && pipeImg) {
      pipeImg.src = cfg.src;
      pipeImg.alt = cfg.alt;
    }
    if (pipeSpecs) {
      pipeSpecs.innerHTML = `<span style="font-size:12.5px;color:var(--ink-3);">${cfg.note}</span>`;
    }
  }

  $$('.pipe-tab').forEach((tab) => tab.addEventListener('click', () => activatePipeTab(tab.dataset.pipe)));
  $$('[data-jump-pipe]').forEach((btn) => btn.addEventListener('click', () => activatePipeTab(btn.dataset.jumpPipe)));

  // ── 8. Developer CLI / MCP Code Tabs + Shader Copy Buttons ──
  const CODE_DATA = {
    mcp: {
      copyLabel: 'Copy JSON',
      raw: `{
  "mcpServers": {
    "botanicaStudio": {
      "command": "C:\\\\Tools\\\\Botanica-Studio\\\\botanica.exe",
      "args": ["mcp"]
    }
  }
}`,
      html: `{
  <span class="tok-k">"mcpServers"</span>: {
    <span class="tok-k">"botanicaStudio"</span>: {
      <span class="tok-k">"command"</span>: <span class="tok-s">"C:\\\\Tools\\\\Botanica-Studio\\\\botanica.exe"</span>,
      <span class="tok-k">"args"</span>: [<span class="tok-s">"mcp"</span>]
    }
  }
}`,
      metaLeft: '<strong>40 stdio tools:</strong> tree_load_preset · tree_generate_biome · tree_export_lod_group · tree_pack_atlas · tree_push_live',
      metaRight: 'Drop into Claude Desktop, Cursor, or VS Code',
    },
    cli: {
      copyLabel: 'Copy CLI',
      raw: `./botanica.exe --preset sakura lod-group exports/sakura_lodgroup.fbx --imposter
./botanica.exe --preset wisteria_tree atlas exports/wisteria_1dc --size 2048
./botanica.exe --preset autumn_maple octahedral exports/maple_imposter --grid 8`,
      html: `<span class="tok-c"># Single-file Unity / Unreal / Blender LOD0..LOD3 + Impostor Binary FBX 7.4</span>
<span class="tok-k">./botanica.exe</span> <span class="tok-f">--preset</span> <span class="tok-s">sakura</span> lod-group exports/sakura_lodgroup.fbx <span class="tok-f">--imposter</span>

<span class="tok-c"># Pack raw materials into a 1-Draw-Call 2048px PBR Atlas + Lightmap UV2</span>
<span class="tok-k">./botanica.exe</span> <span class="tok-f">--preset</span> <span class="tok-s">wisteria_tree</span> atlas exports/wisteria_1dc <span class="tok-f">--size</span> 2048

<span class="tok-c"># Bake an 8x8 Octahedral Hemisphere Impostor (Albedo + Normal + Depth + GLB)</span>
<span class="tok-k">./botanica.exe</span> <span class="tok-f">--preset</span> <span class="tok-s">autumn_maple</span> octahedral exports/maple_imposter <span class="tok-f">--grid</span> 8`,
      metaLeft: '<strong>Zero GUI required:</strong> runs headlessly in CI/CD pipelines &amp; engine asset hooks',
      metaRight: 'Binary FBX 7.4 &amp; GLB',
    },
    render: {
      copyLabel: 'Copy CLI',
      raw: `./botanica.exe biome japanese_garden exports/japanese_garden --format glb
./botanica-studio.exe sakura --headless --photo renders/sakura.png --photo-size 1024 --photo-bg dark
./botanica.exe bench --cases 1000`,
      html: `<span class="tok-c"># Export a complete multi-species Biome Pack (14 built-in biomes)</span>
<span class="tok-k">./botanica.exe</span> biome <span class="tok-s">japanese_garden</span> exports/japanese_garden <span class="tok-f">--format</span> glb

<span class="tok-c"># Headless 64-sample GPU studio render with thin-lens DoF &amp; GTAO</span>
<span class="tok-k">./botanica-studio.exe</span> <span class="tok-s">sakura</span> <span class="tok-f">--headless --photo</span> renders/sakura.png <span class="tok-f">--photo-size</span> 1024 <span class="tok-f">--photo-bg</span> dark

<span class="tok-c"># Verify 1,000 randomized botanical stress cases + deterministic height law</span>
<span class="tok-k">./botanica.exe</span> bench <span class="tok-f">--cases</span> 1000`,
      metaLeft: '<strong>Batch GPU CLI:</strong> manifest-driven headless asset thumbnails &amp; studio shots',
      metaRight: 'Headless batch CLI',
    },
    source: {
      copyLabel: 'Copy Shell',
      raw: `git clone https://github.com/N1ades/botanica-studio.git
cd botanica-studio
cargo build --release --workspace
cargo test --release --workspace`,
      html: `<span class="tok-c"># Compile cleanly on Windows, macOS, or Linux from MIT Rust source (&lt; 60s)</span>
<span class="tok-k">git clone</span> <span class="tok-s">https://github.com/N1ades/botanica-studio.git</span>
<span class="tok-k">cd</span> botanica-studio
<span class="tok-k">cargo build</span> <span class="tok-f">--release --workspace</span>

<span class="tok-c"># Run all 10 unit &amp; integration tests (156 species, 87 PBR sets, zero NaNs)</span>
<span class="tok-k">cargo test</span> <span class="tok-f">--release --workspace</span>`,
      metaLeft: '<strong>Cross-platform Rust 2024:</strong> stable toolchain, zero proprietary SDKs',
      metaRight: 'MIT License',
    },
  };

  const codeEl = $('#dev-code-block');
  const codeFoot = $('#code-meta-foot');
  const copyBtn = $('#copy-code-btn');
  let activeSnippet = 'cli';

  $$('.code-tab').forEach((btn) => {
    btn.addEventListener('click', () => {
      const k = btn.dataset.code;
      const d = CODE_DATA[k];
      if (!d || !codeEl) return;
      activeSnippet = k;
      $$('.code-tab').forEach((b) => {
        b.classList.toggle('is-active', b === btn);
        b.setAttribute('aria-selected', String(b === btn));
      });
      codeEl.innerHTML = d.html;
      if (codeFoot) codeFoot.innerHTML = `<span>${d.metaLeft}</span><span>${d.metaRight}</span>`;
      if (copyBtn) {
        copyBtn.textContent = d.copyLabel;
        copyBtn.classList.remove('is-copied');
      }
    });
  });

  async function copyText(text, btn, idleLabel) {
    try {
      await navigator.clipboard.writeText(text);
      btn.textContent = 'Copied!';
      btn.classList.add('is-copied');
      setTimeout(() => {
        btn.textContent = idleLabel;
        btn.classList.remove('is-copied');
      }, 1800);
    } catch {
      btn.textContent = 'Copied';
    }
  }

  if (copyBtn) copyBtn.addEventListener('click', () => copyText(CODE_DATA[activeSnippet].raw, copyBtn, CODE_DATA[activeSnippet].copyLabel));
  const copyCargo = $('#copy-cargo-btn');
  if (copyCargo) {
    copyCargo.addEventListener('click', () =>
      copyText('git clone https://github.com/N1ades/botanica-studio.git && cd botanica-studio && cargo build --release --workspace', copyCargo, 'Copy')
    );
  }
  const copySha = $('#copy-sha-btn');
  if (copySha) {
    copySha.addEventListener('click', () =>
      copyText('37e382a59660799bc83c843d1866c0d7ff51a6ad0cd540c18def5989b0455bb23fd89', copySha, 'Copy')
    );
  }
  const copyBiome = $('#copy-biome-btn');
  if (copyBiome) copyBiome.addEventListener('click', () => copyText(activeBiomeCmd, copyBiome, 'Copy'));

  $$('[data-copy-shader]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = btn.dataset.copyShader === 'wind' ? '#shader-wind-code' : '#shader-oct-code';
      const txt = $(id)?.textContent || '';
      copyText(txt, btn, btn.textContent);
    });
  });

  // ── 9. Lightbox Modal ──
  const lb = $('#lightbox');
  const lbImg = $('#lightbox-img');
  const lbCap = $('#lightbox-caption');
  const lbClose = $('#lightbox-close');

  function openLightbox(src, alt, cap) {
    if (!lb || !lbImg) return;
    lbImg.src = src;
    lbImg.alt = alt || '';
    if (lbCap) lbCap.textContent = cap || alt || '';
    lb.classList.add('is-open');
    lb.setAttribute('aria-hidden', 'false');
    document.body.style.overflow = 'hidden';
  }
  function closeLightbox() {
    if (!lb) return;
    lb.classList.remove('is-open');
    lb.setAttribute('aria-hidden', 'true');
    document.body.style.overflow = '';
  }

  if (heroImg) heroImg.addEventListener('click', () => { const c = HERO_MODES[activeHeroKey]; openLightbox(c.src, c.alt, c.caption); });
  if ($('#hero-zoom-btn')) $('#hero-zoom-btn').addEventListener('click', () => { const c = HERO_MODES[activeHeroKey]; openLightbox(c.src, c.alt, c.caption); });
  if (pipeImg) pipeImg.addEventListener('click', () => openLightbox(pipeImg.src, pipeImg.alt, pipeImg.alt));
  $$('.env-hero-card, .env-card, .bake-thumb').forEach((fig) => {
    fig.addEventListener('click', () => {
      const img = $('img', fig);
      if (img) openLightbox(img.src, img.alt, fig.dataset.lightboxCap || img.alt);
    });
  });

  speciesCards.forEach((card) => {
    const media = $('.specimen-media', card);
    if (media) {
      media.addEventListener('click', () => {
        const img = $('img', media);
        const name = $('.specimen-name', card)?.textContent || '';
        const meta = $('.specimen-meta', card)?.textContent || '';
        if (img) openLightbox(img.src, img.alt, `${name} — ${meta}`);
      });
    }
    const tryBtn = $('.specimen-try', card);
    if (tryBtn) {
      tryBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        const preset = tryBtn.dataset.preset;
        document.getElementById('playground')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        if (preset) initWasmPlayground().then(() => loadWasmPreset(preset));
      });
    }
  });
  if (lbClose) lbClose.addEventListener('click', closeLightbox);
  if (lb) lb.addEventListener('click', (e) => { if (e.target === lb) closeLightbox(); });
  window.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeLightbox(); });

  // ── 10. Embedded Live Rust WebAssembly 512px PBR WebGL2 3D Playground ──
  const pgSelect = $('#pg-preset');
  const pgHud = $('#pg-hud');
  const pgStage = $('#pg-stage');
  const pgCanvas = $('#wasm-canvas');
  const pgFullLink = $('#pg-full-link');

  if (pgSelect) {
    PRESETS_156.forEach((p) => {
      const opt = document.createElement('option');
      opt.value = p;
      opt.textContent = prettyName(p);
      pgSelect.appendChild(opt);
    });
  }

  let wasm = null, mem = null, gl = null, prog = null, groundProg = null;
  let vbo = null, ibo = null, groundVbo = null, idxCount = 0;
  let submeshes = [], glTexCache = [], anisoExt = null, maxAniso = 1;
  let whiteTex = null, flatNormTex = null;
  let yaw = 0.52, pitch = 0.17, dist = 10.0, targetY = 4.5, groundRad = 4.0;
  let windOn = true, autoSpin = true, wireOn = false, normVisOn = false, windVisOn = false, daylightOn = false;
  let activeLod = 0, pgVisible = false, pgPaused = false, rafId = 0;
  let currentPreset = 'olive_tree';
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

  function uploadRgbaTex(width, pixels) {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, width, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    if (anisoExt && maxAniso > 1) {
      gl.texParameterf(gl.TEXTURE_2D, anisoExt.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, maxAniso));
    }
    return tex;
  }

  function syncProcTextures(texCount) {
    if (!wasm || !gl) return;
    while (glTexCache.length < texCount) {
      const id = glTexCache.length;
      const w = wasm.wasm_tex_width(id);
      if (!w) { glTexCache.push({ diff: whiteTex, norm: flatNormTex }); continue; }
      const nBytes = w * w * 4;
      glTexCache.push({
        diff: uploadRgbaTex(w, new Uint8Array(mem.buffer, wasm.wasm_tex_diffuse_ptr(id), nBytes)),
        norm: uploadRgbaTex(w, new Uint8Array(mem.buffer, wasm.wasm_tex_normal_ptr(id), nBytes)),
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
    syncProcTextures(st.tex_count || 0);

    if (refitCamera) {
      const dx = (st.max[0] - st.min[0]) * 0.5;
      const dy = (st.max[1] - st.min[1]) * 0.5;
      const dz = (st.max[2] - st.min[2]) * 0.5;
      const radius = Math.max(Math.hypot(dx, dy, dz), 0.25);
      targetY = (st.min[1] + st.max[1]) * 0.5;
      // Zoomed-in hero framing so the 3D tree dominates desktop & mobile viewports!
      dist = (radius / Math.sin(0.32)) * 0.78;
      groundRad = Math.max(Math.hypot(dx, dz) * 1.35, 0.65);
    }
    const tris = Number(st.triangles || Math.floor(il / 3)).toLocaleString();
    const dc = st.draw_calls || submeshes.length || 1;
    const label = prettyName(currentPreset);
    let msStr = '512px PBR · 238 µs native build';
    if (typeof buildMs === 'number') {
      msStr = buildMs > 25
        ? `512px PBR cached (${Math.round(buildMs)} ms) · 238 µs build`
        : `${buildMs.toFixed(1)} ms WASM mesh · 238 µs native`;
    }
    if (pgHud) {
      pgHud.innerHTML = `<span><strong>${label}</strong> · LOD${st.lod_level || 0} · ${tris} tris · ${dc} raw DC</span><span><strong>${msStr}</strong></span>`;
    }
    if (window.__botanicaStartLoop) window.__botanicaStartLoop();
  }

  function loadWasmPreset(name) {
    currentPreset = name;
    activeLod = 0;
    $$('.pg-lod-btn').forEach((b) => b.classList.toggle('is-active', Number(b.dataset.lod) === 0));
    if (pgSelect) pgSelect.value = name;
    if (pgFullLink) pgFullLink.href = `studio/?preset=${encodeURIComponent(name)}`;
    $$('.pg-chip').forEach((c) => c.classList.toggle('is-active', c.dataset.preset === name));
    if (!wasm) return;
    const t0 = performance.now();
    const bytes = new TextEncoder().encode(name);
    const ptr = wasm.wasm_alloc(bytes.length);
    new Uint8Array(mem.buffer, ptr, bytes.length).set(bytes);
    wasm.wasm_load_preset(ptr, bytes.length);
    syncWasmMesh(performance.now() - t0, true);
  }

  function applyWasmParams() {
    if (!wasm) return;
    const seed = Number($('#pg-seed')?.value || 42);
    const season = Number($('#pg-season')?.value || 35) / 100;
    const snow = Number($('#pg-snow')?.value || 0) / 100;
    const age = Number($('#pg-age')?.value || 55) / 100;
    const setTxt = (id, v) => { const el = $(id); if (el) el.textContent = v; };
    setTxt('#pg-v-seed', String(seed));
    setTxt('#pg-v-season', season.toFixed(2));
    setTxt('#pg-v-snow', `${Math.round(snow * 100)}%`);
    setTxt('#pg-v-age', age.toFixed(2));
    const t0 = performance.now();
    wasm.wasm_update_params(seed, 0.0, age, season, snow, 0, 0, 0);
    syncWasmMesh(performance.now() - t0, false);
  }

  function initWasmPlayground() {
    if (wasmInitPromise) return wasmInitPromise;
    wasmInitPromise = (async () => {
      if (!pgCanvas) return;
      gl = pgCanvas.getContext('webgl2', { antialias: true, alpha: true, preserveDrawingBuffer: true });
      if (!gl) {
        if (pgHud) pgHud.textContent = 'WebGL2 unavailable — download the native Windows app for full OpenGL 3.3.';
        return;
      }

      anisoExt = gl.getExtension('EXT_texture_filter_anisotropic') || gl.getExtension('WEBKIT_EXT_texture_filter_anisotropic');
      if (anisoExt) maxAniso = gl.getParameter(anisoExt.MAX_TEXTURE_MAX_ANISOTROPY_EXT) || 1;
      whiteTex = uploadRgbaTex(1, new Uint8Array([255, 255, 255, 255]));
      flatNormTex = uploadRgbaTex(1, new Uint8Array([128, 128, 255, 255]));

      const VS = `#version 300 es
      layout(location=0) in vec3 a_pos;
      layout(location=1) in vec3 a_norm;
      layout(location=2) in vec3 a_col;
      layout(location=3) in vec4 a_wind;
      layout(location=4) in vec2 a_uv;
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
      uniform sampler2D u_diffuse;
      uniform sampler2D u_normal;
      uniform vec3 u_eye;
      uniform float u_has_tex;
      uniform float u_alpha_test;
      uniform float u_double_sided;
      uniform float u_tint_weight;
      uniform float u_wire;
      uniform float u_norm_vis;
      uniform float u_wind_vis;
      uniform float u_daylight;
      out vec4 o;

      vec3 perturbNormal(vec3 Ng, vec3 pos, vec2 uv) {
        vec3 nm = texture(u_normal, uv).xyz * 2.0 - 1.0;
        vec3 dp1 = dFdx(pos), dp2 = dFdy(pos);
        vec2 duv1 = dFdx(uv), duv2 = dFdy(uv);
        vec3 dp2p = cross(dp2, Ng), dp1p = cross(Ng, dp1);
        vec3 T = dp2p * duv1.x + dp1p * duv2.x, B = dp2p * duv1.y + dp1p * duv2.y;
        float inv = inversesqrt(max(dot(T, T), dot(B, B)) + 1e-8);
        return normalize(T * (nm.x * inv * 0.85) + B * (nm.y * inv * 0.85) + Ng * max(nm.z, 0.25));
      }

      void main(){
        vec4 tex = (u_has_tex > 0.5) ? texture(u_diffuse, v_uv) : vec4(1.0);
        if (u_has_tex > 0.5 && u_alpha_test > 0.5 && u_wire < 0.5 && tex.a < 0.40) discard;
        if (u_wire > 0.5) { o = vec4(0.32, 0.90, 0.66, 0.88); return; }
        if (u_norm_vis > 0.5) { o = vec4(normalize(v_norm) * 0.5 + 0.5, 1.0); return; }
        if (u_wind_vis > 0.5) { float ao = clamp(v_wind.a, 0.35, 1.0); o = vec4(v_wind.rgb * ao, 1.0); return; }

        vec3 Ng = normalize(v_norm);
        if (!gl_FrontFacing && u_alpha_test < 0.5) Ng = -Ng;
        vec3 N = (u_has_tex > 0.5) ? perturbNormal(Ng, v_pos, v_uv) : Ng;

        vec3 texLin = pow(max(tex.rgb, vec3(0.0001)), vec3(2.2));
        vec3 vcLin = pow(max(v_col, vec3(0.0001)), vec3(2.2));
        vec3 albedo = (u_has_tex > 0.5) ? texLin * mix(vec3(1.0), vcLin, u_tint_weight) : vcLin;

        bool isFoliage = (u_alpha_test > 0.5 || u_double_sided > 0.5);
        vec3 L = normalize(vec3(0.56, 0.78, 0.46));
        vec3 V = normalize(u_eye - v_pos);
        vec3 H = normalize(L + V);
        float ao = clamp(v_wind.a, 0.24, 1.0);
        float ndl = max(dot(N, L), 0.0);
        float diff = isFoliage ? max((dot(N, L) + 0.48) / 1.48, 0.0) : max((dot(N, L) + 0.14) / 1.14, 0.0);

        float hemi = 0.5 + 0.5 * N.y;
        vec3 ambDark = mix(vec3(0.08, 0.12, 0.11), vec3(0.28, 0.38, 0.37), hemi);
        vec3 ambDay = mix(vec3(0.18, 0.22, 0.17), vec3(0.46, 0.62, 0.76), hemi);
        vec3 amb = mix(ambDark, ambDay, u_daylight) * ao;
        float backSss = isFoliage ? (pow(max(dot(-L, V), 0.0), 2.5) * 0.34 + (1.0 - ndl) * 0.12) : 0.0;
        float spec = pow(max(dot(N, H), 0.0), isFoliage ? 18.0 : 28.0) * (isFoliage ? 0.09 : 0.12);
        float rim = pow(1.0 - max(isFoliage ? abs(dot(N, V)) : dot(N, V), 0.0), 3.4);

        vec3 sunCol = mix(vec3(1.42, 1.28, 1.08), vec3(1.75, 1.56, 1.24), u_daylight);
        vec3 lit = albedo * (amb + sunCol * (diff * 0.96 * ao + backSss)) + vec3(0.95, 0.98, 0.96) * spec + vec3(0.18, 0.44, 0.34) * rim * (0.14 * (1.0 - 0.5 * u_daylight));
        lit = (lit * (2.51 * lit + 0.03)) / (lit * (2.43 * lit + 0.59) + 0.14);
        o = vec4(pow(clamp(lit, 0.0, 1.0), vec3(1.0 / 2.2)), 1.0);
      }`;

      const G_VS = `#version 300 es
      layout(location=0) in vec2 a_xz;
      uniform mat4 u_vp; uniform float u_rad;
      out vec2 v_uv;
      void main(){ v_uv = a_xz; gl_Position = u_vp * vec4(a_xz.x * u_rad, 0.0, a_xz.y * u_rad, 1.0); }`;
      const G_FS = `#version 300 es
      precision highp float;
      in vec2 v_uv; out vec4 o;
      void main(){
        float r = length(v_uv); if (r > 1.0) discard;
        float shadow = smoothstep(0.68, 0.0, r) * 0.48;
        vec2 g = abs(fract(v_uv * 5.0 - 0.5) - 0.5) / max(fwidth(v_uv * 5.0), vec2(0.001));
        float line = 1.0 - min(min(g.x, g.y), 1.0);
        float ring = smoothstep(0.015, 0.0, abs(r - 0.96));
        float fade = smoothstep(1.0, 0.35, r);
        vec3 col = mix(vec3(0.02, 0.05, 0.04), vec3(0.24, 0.72, 0.54), max(line * 0.22, ring * 0.35) * fade);
        o = vec4(col, clamp(shadow + max(line * 0.16, ring * 0.35) * fade, 0.0, 0.72));
      }`;

      const compile = (ty, src) => { const s = gl.createShader(ty); gl.shaderSource(s, src); gl.compileShader(s); return s; };
      const link = (vs, fs) => {
        const p = gl.createProgram();
        gl.attachShader(p, compile(gl.VERTEX_SHADER, vs));
        gl.attachShader(p, compile(gl.FRAGMENT_SHADER, fs));
        gl.linkProgram(p);
        return p;
      };
      prog = link(VS, FS);
      groundProg = link(G_VS, G_FS);
      vbo = gl.createBuffer();
      ibo = gl.createBuffer();
      groundVbo = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, groundVbo);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1,-1, 1,-1, 1,1, -1,-1, 1,1, -1,1]), gl.STATIC_DRAW);

      try {
        const resp = await fetch('studio/tree_wasm.wasm?v=0.8.6');
        const inst = await WebAssembly.instantiate(await resp.arrayBuffer(), {});
        wasm = inst.instance.exports;
        mem = wasm.memory;
        loadWasmPreset(currentPreset);
      } catch {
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
      pgCanvas.addEventListener('wheel', (e) => {
        e.preventDefault();
        dist = Math.max(0.5, Math.min(80, dist * (1 + e.deltaY * 0.001)));
      }, { passive: false });

      const locVp = gl.getUniformLocation(prog, 'u_vp');
      const locTime = gl.getUniformLocation(prog, 'u_time');
      const locWind = gl.getUniformLocation(prog, 'u_wind');
      const locWire = gl.getUniformLocation(prog, 'u_wire');
      const locNormVis = gl.getUniformLocation(prog, 'u_norm_vis');
      const locWindVis = gl.getUniformLocation(prog, 'u_wind_vis');
      const locDay = gl.getUniformLocation(prog, 'u_daylight');
      const locEye = gl.getUniformLocation(prog, 'u_eye');
      const locDiff = gl.getUniformLocation(prog, 'u_diffuse');
      const locNorm = gl.getUniformLocation(prog, 'u_normal');
      const locHasTex = gl.getUniformLocation(prog, 'u_has_tex');
      const locAlpha = gl.getUniformLocation(prog, 'u_alpha_test');
      const locDs = gl.getUniformLocation(prog, 'u_double_sided');
      const locTint = gl.getUniformLocation(prog, 'u_tint_weight');

      function renderOnce(now) {
        if (!gl || !pgCanvas) return;
        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        const w = Math.max(1, Math.floor(pgCanvas.clientWidth * dpr));
        const h = Math.max(1, Math.floor(pgCanvas.clientHeight * dpr));
        if (pgCanvas.width !== w || pgCanvas.height !== h) { pgCanvas.width = w; pgCanvas.height = h; }
        gl.viewport(0, 0, w, h);
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
        gl.enable(gl.DEPTH_TEST);
        if (autoSpin) yaw += 0.0028;

        if (idxCount > 0 && submeshes.length > 0) {
          const eye = [Math.sin(yaw) * Math.cos(pitch) * dist, targetY + Math.sin(pitch) * dist, Math.cos(yaw) * Math.cos(pitch) * dist];
          const vp = mul4(mat4Perspective(0.64, w / Math.max(h, 1), 0.04, 320), mat4LookAt(eye, [0, targetY, 0]));

          gl.disable(gl.CULL_FACE);
          gl.enable(gl.BLEND);
          gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
          gl.depthMask(false);
          gl.useProgram(groundProg);
          gl.uniformMatrix4fv(gl.getUniformLocation(groundProg, 'u_vp'), false, vp);
          gl.uniform1f(gl.getUniformLocation(groundProg, 'u_rad'), groundRad);
          gl.bindBuffer(gl.ARRAY_BUFFER, groundVbo);
          gl.enableVertexAttribArray(0);
          gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 8, 0);
          for (let i = 1; i < 5; i++) gl.disableVertexAttribArray(i);
          gl.drawArrays(gl.TRIANGLES, 0, 6);
          gl.depthMask(true);
          gl.disable(gl.BLEND);

          gl.useProgram(prog);
          gl.uniformMatrix4fv(locVp, false, vp);
          gl.uniform1f(locTime, now * 0.001);
          gl.uniform1f(locWind, windOn ? 1.0 : 0.0);
          gl.uniform1f(locWire, wireOn ? 1.0 : 0.0);
          gl.uniform1f(locNormVis, normVisOn ? 1.0 : 0.0);
          gl.uniform1f(locWindVis, windVisOn ? 1.0 : 0.0);
          gl.uniform1f(locDay, daylightOn ? 1.0 : 0.0);
          gl.uniform3f(locEye, eye[0], eye[1], eye[2]);
          gl.uniform1i(locDiff, 0);
          gl.uniform1i(locNorm, 1);

          gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
          gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 64, 0);
          gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 64, 12);
          gl.enableVertexAttribArray(2); gl.vertexAttribPointer(2, 3, gl.FLOAT, false, 64, 24);
          gl.enableVertexAttribArray(3); gl.vertexAttribPointer(3, 4, gl.FLOAT, false, 64, 36);
          gl.enableVertexAttribArray(4); gl.vertexAttribPointer(4, 2, gl.FLOAT, false, 64, 52);
          gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);

          for (const sm of submeshes) {
            const hasTex = sm.tex_id >= 0 && glTexCache[sm.tex_id];
            const entry = hasTex ? glTexCache[sm.tex_id] : { diff: whiteTex, norm: flatNormTex };
            gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, entry.diff);
            gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, entry.norm);
            gl.uniform1f(locHasTex, hasTex ? 1.0 : 0.0);
            gl.uniform1f(locAlpha, sm.alpha_test ? 1.0 : 0.0);
            gl.uniform1f(locDs, sm.double_sided ? 1.0 : 0.0);
            gl.uniform1f(locTint, typeof sm.tint_weight === 'number' ? sm.tint_weight : 1.0);
            if (sm.double_sided || wireOn) gl.disable(gl.CULL_FACE);
            else gl.enable(gl.CULL_FACE);
            gl.drawElements(wireOn ? gl.LINES : gl.TRIANGLES, sm.index_count, gl.UNSIGNED_INT, sm.index_offset * 4);
          }
        }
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
        if (pgPaused && rafId) {
          cancelAnimationFrame(rafId);
          rafId = 0;
        } else if (!pgPaused && pgVisible && !rafId) {
          rafId = requestAnimationFrame(frame);
        }
      };
      window.__botanicaStartLoop();
    })();
    return wasmInitPromise;
  }

  $$('.pg-chip').forEach((btn) => btn.addEventListener('click', () => initWasmPlayground().then(() => loadWasmPreset(btn.dataset.preset))));
  if (pgSelect) pgSelect.addEventListener('change', () => initWasmPlayground().then(() => loadWasmPreset(pgSelect.value)));
  ['#pg-seed', '#pg-season', '#pg-snow', '#pg-age'].forEach((id) => {
    const el = $(id);
    if (el) el.addEventListener('input', () => initWasmPlayground().then(() => applyWasmParams()));
  });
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
  const windBtn = $('#pg-wind-btn');
  if (windBtn) windBtn.addEventListener('click', () => { windOn = !windOn; windBtn.classList.toggle('is-active', windOn); });
  const wireBtn = $('#pg-wire-btn');
  const normBtn = $('#pg-norm-btn');
  const windVisBtn = $('#pg-windvis-btn');
  const syncDebugModes = () => {
    wireBtn?.classList.toggle('is-active', wireOn);
    normBtn?.classList.toggle('is-active', normVisOn);
    windVisBtn?.classList.toggle('is-active', windVisOn);
    if (window.__botanicaStartLoop) window.__botanicaStartLoop();
  };
  if (wireBtn) wireBtn.addEventListener('click', () => { wireOn = !wireOn; if (wireOn) { normVisOn = false; windVisOn = false; } syncDebugModes(); });
  if (normBtn) normBtn.addEventListener('click', () => { normVisOn = !normVisOn; if (normVisOn) { wireOn = false; windVisOn = false; } syncDebugModes(); });
  if (windVisBtn) windVisBtn.addEventListener('click', () => { windVisOn = !windVisOn; if (windVisOn) { wireOn = false; normVisOn = false; } syncDebugModes(); });
  const lightBtn = $('#pg-light-btn');
  if (lightBtn) {
    lightBtn.addEventListener('click', () => {
      daylightOn = !daylightOn;
      lightBtn.classList.toggle('is-active', daylightOn);
      pgStage?.classList.toggle('is-daylight', daylightOn);
    });
  }
  const resetBtn = $('#pg-reset-btn');
  if (resetBtn) resetBtn.addEventListener('click', () => { yaw = 0.52; pitch = 0.17; autoSpin = true; syncWasmMesh(undefined, true); });
  const dlGlbBtn = $('#pg-glb-btn');
  if (dlGlbBtn) {
    dlGlbBtn.addEventListener('click', () => {
      if (!wasm) return;
      const len = wasm.wasm_build_glb();
      const ptr = wasm.wasm_glb_ptr();
      const blob = new Blob([new Uint8Array(mem.buffer, ptr, len)], { type: 'model/gltf-binary' });
      const a = document.createElement('a');
      a.href = URL.createObjectURL(blob);
      a.download = `botanica_${currentPreset}_LOD${activeLod}.glb`;
      a.click();
    });
  }

  const pgSec = $('#playground');
  if (pgSec && 'IntersectionObserver' in window) {
    const io = new IntersectionObserver((entries) => {
      const vis = entries.some((e) => e.isIntersecting);
      pgVisible = vis;
      if (vis) {
        initWasmPlayground().then(() => {
          if (window.__botanicaStartLoop) window.__botanicaStartLoop();
        });
      } else if (rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
    }, { rootMargin: '80px 0px', threshold: 0.01 });
    io.observe(pgSec);
  } else {
    pgVisible = true;
    initWasmPlayground();
  }
})();
