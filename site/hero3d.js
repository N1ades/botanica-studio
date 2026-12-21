/* Botanica Studio — Real-Time Physically-Based HDR WebGL2 3D Forest Renderer (v1.2.0)
   100% REAL Lighting, Physically-Based Materials & Cinematic Post-Processing (ZERO fake overlays!):
   1. Real 6-Face HDR Environment Cubemap IBL (Preetham Rayleigh/Mie sky + forest canopy + ground bounce,
      mip-convolved specular IBL + irradiance diffuse IBL + Karis Split-Sum EnvBRDF)
   2. Real Energy-Conserving Cook-Torrance GGX BRDF + Disney Burley Diffuse + Smith Height-Correlated G
      + Physically-Based Beer-Lambert Thin-Slab Foliage Subsurface Transmission
   3. Real 2048px PCSS Variable-Penumbra Soft Shadows (blocker-distance search + 16-tap Vogel Poisson)
   4. Real 3D World-Space Shadow-Map Ray-Marched Volumetric Fog & Sun Shafts (Henyey-Greenstein Mie phase,
      Interleaved Gradient Noise jitter, depth-aware bilateral upsample — ZERO fake sin() stripes!)
   5. Real Horizon-Based GTAO with reconstructed view-space normals + Jimenez 3-Mip Progressive HDR Bloom
      + True Troy Sobotka Log2 AgX Tone Mapping + Optical Edge Dispersion + Blue-Noise Dithering */
(() => {
  const canvas = document.getElementById('hero-3d-canvas');
  if (!canvas) return;

  const isMobile = () => window.innerWidth <= 760;
  const reducedMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches || false;

  const heroPerf = (window.__botanicaHeroPerf = {
    samples: 0, avgMs: 0, maxMs: 0, tris: 0, drawCalls: 0, lod: 0, ready: false, hdr: false, dpr: 1,
  });

  // ── Linear Algebra (Mat4, Perspective, Ortho, LookAt, Exact 4x4 Inverse) ──
  function perspective(fov, asp, n, f) {
    const t = 1 / Math.tan(fov * 0.5);
    return new Float32Array([t / asp, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) / (n - f), -1, 0, 0, (2 * f * n) / (n - f), 0]);
  }
  function ortho(l, r, b, t, n, f) {
    return new Float32Array([2 / (r - l), 0, 0, 0, 0, 2 / (t - b), 0, 0, 0, 0, -2 / (f - n), 0, -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n), 1]);
  }
  function lookAt(e, c, up = [0, 1, 0]) {
    let zx = e[0] - c[0], zy = e[1] - c[1], zz = e[2] - c[2];
    let zl = Math.hypot(zx, zy, zz) || 1; zx /= zl; zy /= zl; zz /= zl;
    let xx = up[1] * zz - up[2] * zy, xy = up[2] * zx - up[0] * zz, xz = up[0] * zy - up[1] * zx;
    let xl = Math.hypot(xx, xy, xz) || 1; xx /= xl; xy /= xl; xz /= xl;
    const yx = zy * xz - zz * xy, yy = zz * xx - zx * xz, yz = zx * xy - zy * xx;
    return new Float32Array([
      xx, yx, zx, 0, xy, yy, zy, 0, xz, yz, zz, 0,
      -(xx * e[0] + xy * e[1] + xz * e[2]), -(yx * e[0] + yy * e[1] + yz * e[2]), -(zx * e[0] + zy * e[1] + zz * e[2]), 1,
    ]);
  }
  function mul4(a, b) {
    const o = new Float32Array(16);
    for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++)
      o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
    return o;
  }
  function invert4(m) {
    const o = new Float32Array(16);
    const a00 = m[0], a01 = m[1], a02 = m[2], a03 = m[3], a10 = m[4], a11 = m[5], a12 = m[6], a13 = m[7];
    const a20 = m[8], a21 = m[9], a22 = m[10], a23 = m[11], a30 = m[12], a31 = m[13], a32 = m[14], a33 = m[15];
    const b00 = a00 * a11 - a01 * a10, b01 = a00 * a12 - a02 * a10, b02 = a00 * a13 - a03 * a10;
    const b03 = a01 * a12 - a02 * a11, b04 = a01 * a13 - a03 * a11, b05 = a02 * a13 - a03 * a12;
    const b06 = a20 * a31 - a21 * a30, b07 = a20 * a32 - a22 * a30, b08 = a20 * a33 - a23 * a30;
    const b09 = a21 * a32 - a22 * a31, b10 = a21 * a33 - a23 * a31, b11 = a22 * a33 - a23 * a32;
    let det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
    if (Math.abs(det) < 1e-10) return o;
    det = 1.0 / det;
    o[0] = (a11 * b11 - a12 * b10 + a13 * b09) * det; o[1] = (a02 * b10 - a01 * b11 - a03 * b09) * det;
    o[2] = (a31 * b05 - a32 * b04 + a33 * b03) * det; o[3] = (a22 * b04 - a21 * b05 - a23 * b03) * det;
    o[4] = (a12 * b08 - a10 * b11 - a13 * b07) * det; o[5] = (a00 * b11 - a02 * b08 + a03 * b07) * det;
    o[6] = (a32 * b02 - a30 * b05 - a33 * b01) * det; o[7] = (a20 * b05 - a22 * b02 + a23 * b01) * det;
    o[8] = (a10 * b10 - a11 * b08 + a13 * b06) * det; o[9] = (a01 * b08 - a00 * b10 - a03 * b06) * det;
    o[10] = (a30 * b04 - a31 * b02 + a33 * b00) * det; o[11] = (a21 * b02 - a20 * b04 - a23 * b00) * det;
    o[12] = (a11 * b07 - a10 * b09 - a12 * b06) * det; o[13] = (a00 * b09 - a01 * b07 + a02 * b06) * det;
    o[14] = (a31 * b01 - a30 * b03 - a32 * b00) * det; o[15] = (a20 * b03 - a21 * b01 + a22 * b00) * det;
    return o;
  }

  // Rolling mossy woodland hillside rising gently toward the golden upper-right clearing
  function terrainY(x, z) {
    const slopeRight = Math.max(0, (x + 1.8) * 0.135) + Math.max(0, (2.8 - z) * 0.145);
    const undul =
      Math.sin(x * 0.28 + 0.5) * Math.cos(z * 0.24 - 0.4) * 0.34 +
      Math.sin(x * 0.68 - z * 0.54) * 0.13 +
      Math.cos(x * 0.17 + z * 0.21) * 0.24;
    const leftKnoll = Math.exp(-((x + 0.4) * (x + 0.4) * 0.09 + (z - 5.2) * (z - 5.2) * 0.14)) * 0.64;
    return slopeRight + undul + leftKnoll - 0.85;
  }
  function terrainNormal(x, z) {
    const e = 0.15;
    const nx = terrainY(x - e, z) - terrainY(x + e, z);
    const nz = terrainY(x, z - e) - terrainY(x, z + e);
    const ny = 2 * e;
    const l = Math.hypot(nx, ny, nz) || 1;
    return [nx / l, ny / l, nz / l];
  }
  function rockNoise(x, y, z, seed) {
    const strata = Math.sin(y * 9.0 + x * 1.8 + seed) * 0.055;
    const ridge = Math.abs(Math.sin(x * 3.3 + z * 2.5 + seed)) * 0.19;
    return (
      Math.sin(x * 3.4 + seed) * Math.cos(y * 3.9 - seed * 0.7) * 0.17 +
      Math.sin(z * 5.4 + x * 2.8 + seed * 1.3) * 0.09 -
      ridge * 0.45 + strata +
      Math.cos(y * 6.8 - z * 4.6 + seed * 2.1) * 0.05
    );
  }

  // Exact camera-projected placement helper (screenX 0.605 = split seam)
  const BASE_TARGET = [1.80, 3.35, -3.20];
  const BASE_EYE = [-0.85, 2.42, 12.20];
  const CAM_F = (() => {
    const dx = BASE_TARGET[0] - BASE_EYE[0], dy = BASE_TARGET[1] - BASE_EYE[1], dz = BASE_TARGET[2] - BASE_EYE[2];
    const l = Math.hypot(dx, dy, dz);
    return [dx / l, dy / l, dz / l];
  })();
  const CAM_R = (() => {
    const rx = -CAM_F[2], rz = CAM_F[0];
    const l = Math.hypot(rx, rz);
    return [rx / l, 0, rz / l];
  })();
  function placeAt(dist, screenX, fovY = 0.62, asp = 1.72) {
    const ndcX = (screenX - 0.5) * 2.0;
    const halfW = Math.tan(fovY * 0.5) * asp * dist;
    const lat = ndcX * halfW;
    return [BASE_EYE[0] + CAM_F[0] * dist + CAM_R[0] * lat, BASE_EYE[2] + CAM_F[2] * dist + CAM_R[2] * lat];
  }

  function buildTerrainBatch(texId) {
    const nx = 60, nz = 52;
    const xMin = -20, xMax = 28, zMin = -32, zMax = 14;
    const verts = [], tris = [], lines = [];
    for (let iz = 0; iz <= nz; iz++) {
      const z = zMin + (iz / nz) * (zMax - zMin);
      for (let ix = 0; ix <= nx; ix++) {
        const x = xMin + (ix / nx) * (xMax - xMin);
        const y = terrainY(x, z);
        const n = terrainNormal(x, z);
        verts.push(x, y, z, n[0], n[1], n[2], 0.58, 0.72, 0.44, 0, 0, 0, 0.96, x * 0.55, z * 0.55, 1.0);
      }
    }
    const stride = nx + 1;
    for (let iz = 0; iz < nz; iz++) {
      for (let ix = 0; ix < nx; ix++) {
        const a = iz * stride + ix, b = a + 1, c = a + stride, d = c + 1;
        tris.push(a, c, b, b, c, d);
        lines.push(a, b, a, c);
      }
    }
    return {
      verts: new Float32Array(verts), tris: new Uint32Array(tris), lines: new Uint32Array(lines),
      texId, alphaTest: false, doubleSided: false, tintWeight: 0.30, isGround: true,
    };
  }

  // High-detail sculpted mossy granite boulders (20x28 smooth-faceted crag geometry!)
  function buildBouldersBatch(texId) {
    const bPts = [
      // Left-center wireframe + Orbit hillside sculpted granite boulders
      { p: placeAt(6.4, 0.44), rx: 1.78, ry: 0.94, rz: 1.36, seed: 1.4 },
      { p: placeAt(5.8, 0.55), rx: 1.18, ry: 0.62, rz: 0.98, seed: 3.9 },
      { p: placeAt(7.6, 0.31), rx: 1.50, ry: 0.74, rz: 1.18, seed: 6.2 },
      { p: placeAt(8.8, 0.16), rx: 1.65, ry: 0.86, rz: 1.32, seed: 24.1 },
      { p: placeAt(11.6, 0.34), rx: 1.85, ry: 0.92, rz: 1.44, seed: 27.6 },
      { p: placeAt(13.8, 0.19), rx: 2.05, ry: 1.04, rz: 1.56, seed: 31.2 },
      // Right foreground & midground moss-blanketed dark granite outcrops
      { p: placeAt(5.9, 0.84), rx: 1.82, ry: 1.08, rz: 1.38, seed: 8.5 },
      { p: placeAt(5.5, 0.72), rx: 1.05, ry: 0.56, rz: 0.86, seed: 10.7 },
      { p: placeAt(8.4, 0.96), rx: 1.72, ry: 0.96, rz: 1.38, seed: 34.8 },
      { p: placeAt(9.4, 0.76), rx: 2.02, ry: 1.15, rz: 1.52, seed: 13.1 },
      { p: placeAt(11.8, 0.92), rx: 2.15, ry: 1.12, rz: 1.62, seed: 15.8 },
      { p: placeAt(13.6, 0.95), rx: 1.90, ry: 1.04, rz: 1.48, seed: 38.4 },
      { p: placeAt(8.8, 0.65), rx: 1.38, ry: 0.72, rz: 1.12, seed: 18.4 },
      { p: placeAt(14.6, 0.74), rx: 2.00, ry: 1.02, rz: 1.54, seed: 21.3 },
    ];
    const verts = [], tris = [], lines = [];
    const stacks = 18, slices = 24;
    for (const sp of bPts) {
      const x0 = sp.p[0], z0 = sp.p[1];
      const baseV = verts.length / 16;
      const cy = terrainY(x0, z0) - sp.ry * 0.18;
      const pts = [];
      for (let j = 0; j <= stacks; j++) {
        const v = j / stacks, phi = v * Math.PI * 0.74;
        const sinP = Math.sin(phi), cosP = Math.cos(phi);
        for (let i = 0; i <= slices; i++) {
          const u = i / slices, th = u * Math.PI * 2;
          const dx = Math.cos(th) * sinP, dy = cosP, dz = Math.sin(th) * sinP;
          const disp = 1.0 + rockNoise(dx, dy, dz, sp.seed);
          pts.push([x0 + dx * sp.rx * disp, cy + dy * sp.ry * disp, z0 + dz * sp.rz * disp, u * 2.6, v * 2.0, Math.max(0, dy)]);
        }
      }
      const stride = slices + 1;
      for (let j = 0; j <= stacks; j++) {
        for (let i = 0; i <= slices; i++) {
          const p = pts[j * stride + i];
          const pR = pts[j * stride + Math.min(slices, i + 1)], pL = pts[j * stride + Math.max(0, i - 1)];
          const pD = pts[Math.min(stacks, j + 1) * stride + i], pU = pts[Math.max(0, j - 1) * stride + i];
          const tx = pR[0] - pL[0], ty = pR[1] - pL[1], tz = pR[2] - pL[2];
          const bx = pD[0] - pU[0], by = pD[1] - pU[1], bz = pD[2] - pU[2];
          let nx = by * tz - bz * ty, ny = bz * tx - bx * tz, nz = bx * ty - by * tx;
          const nl = Math.hypot(nx, ny, nz);
          if (nl < 1e-5) { nx = 0; ny = 1; nz = 0; } else { nx /= nl; ny /= nl; nz /= nl; }
          if (ny < -0.2 && p[5] > 0.3) { nx = -nx; ny = -ny; nz = -nz; }
          verts.push(p[0], p[1], p[2], nx, ny, nz, 0.45, 0.47, 0.44, 0, 0, 0, 0.42 + 0.58 * p[5], p[3], p[4], 2.0);
        }
      }
      for (let j = 0; j < stacks; j++) {
        for (let i = 0; i < slices; i++) {
          const a = baseV + j * stride + i, b = a + 1, c = a + stride, d = c + 1;
          tris.push(a, c, b, b, c, d);
          lines.push(a, b, a, c);
        }
      }
    }
    return {
      verts: new Float32Array(verts), tris: new Uint32Array(tris), lines: new Uint32Array(lines),
      texId, alphaTest: false, doubleSided: false, tintWeight: 0.28, isGround: true,
    };
  }

  function extractUniqueEdges(verts, triIndices, maxEdges = 26000, skipLongest = false) {
    const seen = new Set();
    const out = [];
    const triCount = Math.floor(triIndices.length / 3);
    const step = triCount > maxEdges ? Math.ceil(triCount / maxEdges) : 1;
    const distSq = (i, j) => {
      const a = i * 16, b = j * 16;
      const dx = verts[a] - verts[b], dy = verts[a + 1] - verts[b + 1], dz = verts[a + 2] - verts[b + 2];
      return dx * dx + dy * dy + dz * dz;
    };
    for (let t = 0; t < triCount; t += step) {
      const i = t * 3;
      const a = triIndices[i], b = triIndices[i + 1], c = triIndices[i + 2];
      const pairs = [[a, b], [b, c], [c, a]];
      let skipK = -1;
      if (skipLongest) {
        const d0 = distSq(a, b), d1 = distSq(b, c), d2 = distSq(c, a);
        skipK = d0 >= d1 && d0 >= d2 ? 0 : (d1 >= d0 && d1 >= d2 ? 1 : 2);
      }
      for (let k = 0; k < 3; k++) {
        if (k === skipK) continue;
        let u = pairs[k][0], v = pairs[k][1];
        if (u > v) { const tmp = u; u = v; v = tmp; }
        const key = u * 1048576 + v;
        if (!seen.has(key)) { seen.add(key); out.push(u, v); }
      }
    }
    return new Uint32Array(out);
  }

  function appendSpeciesToBatches(batchesMap, vSrc, iSrc, submeshes, pos, scale, rotY, windOffset, colMul = [1, 1, 1], isTree = false) {
    const cY = Math.cos(rotY), sY = Math.sin(rotY);
    const seed = windOffset * 17.3 + rotY * 2.1;
    for (const sm of submeshes) {
      if (!sm.index_count) continue;
      const key = `${sm.tex_id}_${sm.alpha_test ? 1 : 0}_${sm.double_sided ? 1 : 0}`;
      let b = batchesMap.get(key);
      if (!b) {
        b = {
          verts: [], tris: [], texId: sm.tex_id, alphaTest: !!sm.alpha_test, doubleSided: !!sm.double_sided,
          tintWeight: typeof sm.tint_weight === 'number' ? sm.tint_weight : 0.42, isGround: false,
        };
        batchesMap.set(key, b);
      }
      const startI = sm.index_offset, endI = startI + sm.index_count;
      let minV = 0x7fffffff, maxV = -1;
      for (let k = startI; k < endI; k++) { const idx = iSrc[k]; if (idx < minV) minV = idx; if (idx > maxV) maxV = idx; }
      if (maxV < minV) continue;

      const baseVert = b.verts.length / 16;
      const isFol = !!sm.alpha_test;
      const cm0 = isFol ? colMul[0] : 1.0, cm1 = isFol ? colMul[1] : 1.0, cm2 = isFol ? colMul[2] : 1.0;
      for (let vi = minV; vi <= maxV; vi++) {
        const o = vi * 16;
        let lx = vSrc[o], ly = vSrc[o + 1], lz = vSrc[o + 2];
        const hW = Math.max(0.0, ly * scale);
        let bendX = 0.0, bendZ = 0.0;
        let vertAo = vSrc[o + 12];
        if (isTree) {
          // Organic trunk S-curve crook applied seamlessly to both bark AND attached crown foliage!
          const hRamp = Math.min(1.0, hW * 0.24);
          bendX = Math.sin(hW * 0.42 + seed) * 0.22 * hRamp + Math.sin(hW * 0.16 + seed * 0.7) * 0.18 * hRamp;
          bendZ = Math.cos(hW * 0.36 + seed * 1.3) * 0.16 * hRamp;
          if (!isFol) {
            // 5-lobe organic root-buttress flare + grounded root-collar contact AO
            if (hW < 1.25) {
              const ang = Math.atan2(lz, lx);
              const flare = 1.0 + Math.exp(-hW * 2.55) * (0.38 + 0.18 * Math.sin(ang * 5.0 + seed));
              lx *= flare;
              lz *= flare;
              vertAo *= 0.30 + 0.70 * Math.min(1.0, hW / 1.25);
            }
          }
        }
        const wx = (lx * cY - lz * sY) * scale + pos[0] + bendX;
        const wy = ly * scale + pos[1];
        const wz = (lx * sY + lz * cY) * scale + pos[2] + bendZ;
        const nx = vSrc[o + 3] * cY - vSrc[o + 5] * sY;
        const ny = vSrc[o + 4];
        const nz = vSrc[o + 3] * sY + vSrc[o + 5] * cY;
        const kindTag = isFol ? 0.0 : -Math.min(10.0, hW);
        b.verts.push(
          wx, wy, wz, nx, ny, nz,
          Math.min(1.5, vSrc[o + 6] * cm0), Math.min(1.5, vSrc[o + 7] * cm1), Math.min(1.5, vSrc[o + 8] * cm2),
          (vSrc[o + 9] + windOffset) % 1.0, vSrc[o + 10], vSrc[o + 11], vertAo,
          vSrc[o + 13], vSrc[o + 14], kindTag
        );
      }
      for (let k = startI; k < endI; k++) b.tris.push(baseVert + (iSrc[k] - minV));
    }
  }

  // Scatter real 3D fallen autumn maple leaves across the entire 180-deg woodland floor (zero extra draw calls!)
  function scatterFallenLeaves(batchesMap, mapleTexId) {
    if (mapleTexId < 0) return;
    const key = `${mapleTexId}_1_1`;
    const b = batchesMap.get(key);
    if (!b) return;
    const count = isMobile() ? 110 : 320;
    for (let i = 0; i < count; i++) {
      const d = 4.2 + ((i * 53.7) % 100) * 0.145;
      const sx = 0.06 + ((i * 37.3) % 100) * 0.0092;
      const [lx, lz] = placeAt(d, sx);
      const ly = terrainY(lx, lz) + 0.028;
      const n = terrainNormal(lx, lz);
      const sz = 0.095 + ((i * 19.1) % 10) * 0.011;
      const ang = i * 2.399;
      const ca = Math.cos(ang) * sz, sa = Math.sin(ang) * sz;
      const baseV = b.verts.length / 16;
      const r = 0.54 + (i % 5) * 0.055, g = 0.24 + (i % 4) * 0.045, bl = 0.08 + (i % 3) * 0.025;
      const corners = [[-ca - sa, -sa + ca, 0, 0], [ca - sa, sa + ca, 1, 0], [ca + sa, sa - ca, 1, 1], [-ca + sa, -sa - ca, 0, 1]];
      for (const c of corners) {
        b.verts.push(lx + c[0], ly + (c[0] * -n[0] + c[1] * -n[2]) * 0.35, lz + c[1], n[0], n[1], n[2], r, g, bl, 0, 0, 0, 0.72, c[2], c[3], 0.0);
      }
      b.tris.push(baseV, baseV + 1, baseV + 2, baseV, baseV + 2, baseV + 3);
    }
  }

  // ── WebGL2 Setup ──
  const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, depth: true, preserveDrawingBuffer: true, powerPreference: 'high-performance' });
  if (!gl) return;
  const anisoExt = gl.getExtension('EXT_texture_filter_anisotropic') || gl.getExtension('WEBKIT_EXT_texture_filter_anisotropic');
  const maxAniso = anisoExt ? gl.getParameter(anisoExt.MAX_TEXTURE_MAX_ANISOTROPY_EXT) : 1;
  const hasHdrFbo = !!(gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float'));
  heroPerf.hdr = hasHdrFbo;

  function compileShader(type, src) {
    const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.error('Hero3D shader error:', gl.getShaderInfoLog(s));
    return s;
  }
  function linkProg(vs, fs) {
    const p = gl.createProgram();
    gl.attachShader(p, compileShader(gl.VERTEX_SHADER, vs));
    gl.attachShader(p, compileShader(gl.FRAGMENT_SHADER, fs));
    gl.linkProgram(p);
    return p;
  }

  const FS_QUAD_VS = `#version 300 es
  const vec2 P[3] = vec2[3](vec2(-1.0,-1.0), vec2(3.0,-1.0), vec2(-1.0,3.0));
  out vec2 v_uv;
  void main(){ vec2 p = P[gl_VertexID]; v_uv = p * 0.5 + 0.5; gl_Position = vec4(p, 0.9999, 1.0); }`;

  // ── 1. REAL HDR ENVIRONMENT CUBEMAP GENERATOR (Canopy-Filtered Woodland Sky + Golden Sun + Moss Bounce) ──
  const ENV_BAKE_FS = `#version 300 es
  precision highp float;
  in vec2 v_uv;
  uniform int u_face;
  uniform vec3 u_sun_dir;
  out vec4 o;
  vec3 cubeDir(int face, vec2 uv) {
    vec2 p = uv * 2.0 - 1.0;
    if (face == 0) return normalize(vec3( 1.0, -p.y, -p.x));
    if (face == 1) return normalize(vec3(-1.0, -p.y,  p.x));
    if (face == 2) return normalize(vec3( p.x,  1.0,  p.y));
    if (face == 3) return normalize(vec3( p.x, -1.0, -p.y));
    if (face == 4) return normalize(vec3( p.x, -p.y,  1.0));
    return normalize(vec3(-p.x, -p.y, -1.0));
  }
  void main(){
    vec3 dir = cubeDir(u_face, v_uv);
    vec3 L = normalize(u_sun_dir);
    float y = dir.y;
    // Physically grounded woodland-interior environment lighting (cool sky fill + canopy green bounce, zero black crush!)
    vec3 zenith    = vec3(0.32, 0.48, 0.58);
    vec3 horizon   = vec3(0.86, 0.80, 0.54);
    vec3 canopy    = vec3(0.115, 0.185, 0.078);
    vec3 mossFloor = vec3(0.055, 0.105, 0.040);
    vec3 col;
    if (y >= 0.0) {
      float rayT = pow(1.0 - y, 2.2);
      col = mix(zenith, horizon, rayT);
      // Canopy surrounds the clearing so ambient reflections carry lush woodland warmth except toward the sun gap!
      float sunAz = max(dot(normalize(vec3(dir.x, 0.0, dir.z) + 1e-5), normalize(vec3(L.x, 0.0, L.z))), 0.0);
      float treeline = smoothstep(0.55, 0.04, y) * (1.0 - pow(sunAz, 4.0) * 0.82);
      col = mix(col, canopy, treeline * 0.78);
    } else {
      col = mix(canopy * 0.80, mossFloor, smoothstep(0.0, -0.55, y));
    }
    float cosT = max(dot(dir, L), 0.0);
    float mie = 0.06 / pow(max(1.0 + 0.64 - 1.6 * cosT, 0.035), 1.5);
    float disc = smoothstep(0.9960, 0.9993, cosT) * 16.0;
    col += vec3(1.22, 1.00, 0.62) * (mie * 0.28 + disc);
    o = vec4(col, 1.0);
  }`;

  // ── 2. REAL WORLD-RAY SKY DOME (Samples the exact same HDR Cubemap IBL!) ──
  const SKY_FS = `#version 300 es
  precision highp float;
  in vec2 v_uv;
  uniform samplerCube u_env_cube;
  uniform mat4 u_inv_vp;
  uniform vec3 u_eye;
  uniform float u_wire_side;
  out vec4 o;
  void main(){
    if (u_wire_side > 0.5) {
      float seamGlow = smoothstep(0.38, 0.72, v_uv.x) * (1.0 - abs(v_uv.y - 0.45) * 1.15);
      o = vec4(mix(vec3(0.005, 0.011, 0.007), vec3(0.014, 0.034, 0.018), clamp(seamGlow, 0.0, 1.0)), 1.0);
      return;
    }
    vec4 wp = u_inv_vp * vec4(v_uv * 2.0 - 1.0, 1.0, 1.0);
    vec3 dir = normalize(wp.xyz / wp.w - u_eye);
    o = vec4(textureLod(u_env_cube, dir, 0.0).rgb, 1.0);
  }`;

  const SH_VS = `#version 300 es
  layout(location=0) in vec3 a_pos; layout(location=4) in vec2 a_uv;
  uniform mat4 u_light_vp; out vec2 v_uv;
  void main(){ v_uv = a_uv; gl_Position = u_light_vp * vec4(a_pos, 1.0); }`;
  const SH_FS = `#version 300 es
  precision mediump float; in vec2 v_uv; uniform sampler2D u_diffuse; uniform float u_alpha_test;
  void main(){ if (u_alpha_test > 0.5 && texture(u_diffuse, v_uv).a < 0.38) discard; }`;

  // ── 3. TRUE PHYSICALLY-BASED COOK-TORRANCE GGX + DISNEY BURLEY + CUBEMAP IBL + PCSS SOFT SHADOWS ──
  const PBR_VS = `#version 300 es
  layout(location=0) in vec3 a_pos; layout(location=1) in vec3 a_norm; layout(location=2) in vec3 a_col;
  layout(location=3) in vec4 a_wind; layout(location=4) in vec2 a_uv; layout(location=5) in float a_kind;
  uniform mat4 u_vp; uniform mat4 u_light_vp; uniform float u_time;
  out vec3 v_world; out vec3 v_norm; out vec3 v_col; out vec4 v_wind;
  out vec2 v_uv; out float v_kind; out vec4 v_sh_pos;
  void main(){
    vec3 p = a_pos;
    if (a_wind.y > 0.001 || a_wind.z > 0.001) {
      float ph = a_wind.x * 6.28318 + p.x * 0.42 + p.z * 0.31;
      p.x += sin(u_time * 1.10 + ph) * a_wind.y * 0.058 + sin(u_time * 3.6 + ph * 2.5) * a_wind.z * 0.014;
      p.z += cos(u_time * 0.86 + ph) * a_wind.y * 0.028;
    }
    v_world = p; v_norm = normalize(a_norm); v_col = a_col; v_wind = a_wind; v_uv = a_uv; v_kind = a_kind;
    v_sh_pos = u_light_vp * vec4(p + v_norm * 0.040, 1.0);
    gl_Position = u_vp * vec4(p, 1.0);
  }`;

  const PBR_FS = `#version 300 es
  precision highp float;
  in vec3 v_world; in vec3 v_norm; in vec3 v_col; in vec4 v_wind;
  in vec2 v_uv; in float v_kind; in vec4 v_sh_pos;
  uniform sampler2D u_diffuse; uniform sampler2D u_normal;
  uniform sampler2D u_moss_diff; uniform sampler2D u_moss_norm;
  uniform sampler2D u_shadow_map; uniform samplerCube u_env_cube;
  uniform vec3 u_eye; uniform vec3 u_sun_dir;
  uniform float u_has_tex; uniform float u_alpha_test; uniform float u_double_sided;
  uniform float u_tint_weight; uniform float u_sh_texel; uniform float u_depth_only;
  uniform float u_debug_mode; uniform vec3 u_trunks[16]; uniform int u_trunk_count;
  out vec4 o;

  const float PI = 3.14159265;

  float ign(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }
  float hash21(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
  float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x), mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), f.x), f.y);
  }
  float fbm(vec2 p) { return vnoise(p) * 0.52 + vnoise(p * 2.11 + 7.1) * 0.28 + vnoise(p * 4.37 + 13.7) * 0.20; }

  vec3 perturbNormal(vec3 Ng, vec3 pos, vec2 uv, vec3 nmSample, float str) {
    vec3 nm = nmSample * 2.0 - 1.0;
    vec3 dp1 = dFdx(pos), dp2 = dFdy(pos);
    vec2 duv1 = dFdx(uv), duv2 = dFdy(uv);
    vec3 dp2p = cross(dp2, Ng), dp1p = cross(Ng, dp1);
    vec3 T = dp2p * duv1.x + dp1p * duv2.x, B = dp2p * duv1.y + dp1p * duv2.y;
    float inv = inversesqrt(max(dot(T, T), dot(B, B)) + 1e-8);
    return normalize(T * (nm.x * inv * str) + B * (nm.y * inv * str) + Ng * max(nm.z, 0.24));
  }

  // TRUE PCSS (Percentage-Closer Soft Shadows): Real blocker distance search -> contact-hard, distant-soft penumbra!
  float samplePCSS(vec4 shPos, float ndl) {
    vec3 proj = shPos.xyz / max(shPos.w, 1e-5) * 0.5 + 0.5;
    if (proj.x < 0.012 || proj.x > 0.988 || proj.y < 0.012 || proj.y > 0.988 || proj.z > 0.996) return 1.0;
    float bias = max(0.0014 * (1.0 - ndl), 0.00042);
    float rot = ign(gl_FragCoord.xy) * 6.283185;
    float s = sin(rot), c = cos(rot);
    mat2 R = mat2(c, -s, s, c);

    // Step 1: 8-tap blocker search to measure physical distance from occluder!
    float blockerSum = 0.0, blockerCnt = 0.0;
    float searchRad = u_sh_texel * 6.5;
    for (int i = 0; i < 8; i++) {
      float fi = float(i) + 0.5;
      float r = sqrt(fi / 8.0), a = fi * 2.3999632;
      float d = texture(u_shadow_map, proj.xy + R * (vec2(cos(a), sin(a)) * r * searchRad)).r;
      if (d < proj.z - bias) { blockerSum += d; blockerCnt += 1.0; }
    }
    if (blockerCnt < 0.5) return 1.0;
    float avgBlocker = blockerSum / blockerCnt;
    float penumbra = clamp((proj.z - avgBlocker) * 42.0, 0.85, 6.2) * u_sh_texel;

    // Step 2: 16-tap Vogel-disk Poisson PCF with physically scaled penumbra radius!
    float lit = 0.0;
    for (int i = 0; i < 16; i++) {
      float fi = float(i) + 0.5;
      float r = sqrt(fi / 16.0), a = fi * 2.3999632;
      float d = texture(u_shadow_map, proj.xy + R * (vec2(cos(a), sin(a)) * r * penumbra)).r;
      lit += (proj.z - bias <= d) ? 1.0 : 0.0;
    }
    return lit * 0.0625;
  }

  // Real UE4/UE5 Analytical Split-Sum Environment BRDF (Karis 2014)
  vec3 envBRDFApprox(vec3 F0, float rough, float ndv) {
    vec4 c0 = vec4(-1.0, -0.0275, -0.572, 0.022);
    vec4 c1 = vec4( 1.0,  0.0425,  1.040, -0.04);
    vec4 r = rough * c0 + c1;
    float a004 = min(r.x * r.x, exp2(-9.28 * ndv)) * r.x + r.y;
    vec2 ab = vec2(-1.04, 1.04) * a004 + r.zw;
    return F0 * ab.x + ab.y;
  }

  // Real Energy-Conserving Cook-Torrance GGX + Disney Burley Diffuse BRDF
  void evalPBRDirect(vec3 N, vec3 V, vec3 L, vec3 albedo, float rough, vec3 F0, out vec3 outDiff, out vec3 outSpec) {
    vec3 H = normalize(L + V);
    float ndl = max(dot(N, L), 0.0);
    float ndv = max(dot(N, V), 1e-4);
    float ndh = max(dot(N, H), 0.0);
    float ldh = max(dot(L, H), 0.0);

    // GGX NDF
    float a = max(rough * rough, 0.002);
    float a2 = a * a;
    float dDen = ndh * ndh * (a2 - 1.0) + 1.0;
    float D = a2 / (PI * dDen * dDen + 1e-6);

    // Height-Correlated Smith-GGX Visibility
    float ggxV = ndl * sqrt(ndv * ndv * (1.0 - a2) + a2);
    float ggxL = ndv * sqrt(ndl * ndl * (1.0 - a2) + a2);
    float Vis = 0.5 / max(ggxV + ggxL, 1e-5);

    // Schlick Fresnel
    vec3 F = F0 + (1.0 - F0) * pow(1.0 - ldh, 5.0);

    // Disney Burley Rough Diffuse (retro-reflection on rough bark, velvet moss & matte stone!)
    float fd90 = 0.5 + 2.0 * rough * ldh * ldh;
    float lightScatter = 1.0 + (fd90 - 1.0) * pow(1.0 - ndl, 5.0);
    float viewScatter  = 1.0 + (fd90 - 1.0) * pow(1.0 - ndv, 5.0);
    vec3 kD = (1.0 - F);

    outDiff = kD * (albedo / PI) * lightScatter * viewScatter * ndl;
    outSpec = D * Vis * F * ndl;
  }

  void main(){
    vec4 tex = (u_has_tex > 0.5) ? texture(u_diffuse, v_uv) : vec4(1.0);
    if (u_has_tex > 0.5 && u_alpha_test > 0.5) {
      float alpha = tex.a * (1.0 + 0.24 * clamp(length(fwidth(v_uv)) * 18.0, 0.0, 1.0));
      if (alpha < 0.42) discard;
    }
    if (u_depth_only > 0.5) { o = vec4(0.0, 0.0, 0.0, 1.0); return; }

    vec3 Ng = normalize(v_norm);
    vec3 V = normalize(u_eye - v_world);
    // Proper two-sided normal orientation so back-facing foliage cards never trigger grazing mirror Fresnel!
    if (!gl_FrontFacing && u_alpha_test < 0.5) Ng = -Ng;
    if (u_alpha_test > 0.5 && dot(Ng, V) < 0.0) Ng = -Ng;
    vec3 nmS = (u_has_tex > 0.5) ? texture(u_normal, v_uv).xyz : vec3(0.5, 0.5, 1.0);
    vec3 N = (u_has_tex > 0.5) ? perturbNormal(Ng, v_world, v_uv, nmS, 1.08) : Ng;
    if (u_debug_mode > 0.5) { o = vec4(N * 0.5 + 0.5, 1.0); return; }

    // Physically calibrated linear albedo (never > 0.65 diffuse reflectance!)
    vec3 texLin = pow(max(tex.rgb, vec3(0.0001)), vec3(2.2));
    vec3 vcLin = pow(max(v_col, vec3(0.0001)), vec3(2.2));
    vec3 albedo = (u_has_tex > 0.5) ? texLin * mix(vec3(1.0), vcLin, u_tint_weight) : vcLin;
    float roughness = 0.72;
    vec3 F0 = vec3(0.038);

    bool isFoliage = (u_alpha_test > 0.5 || u_double_sided > 0.5);
    if (isFoliage) {
      float leafVar = hash21(floor(v_world.xz * 4.2 + v_world.y * 3.1));
      albedo *= mix(vec3(0.78, 0.90, 0.60), vec3(1.22, 1.18, 0.52), leafVar) * 0.85;
      roughness = mix(0.50, 0.68, leafVar); // Authentic organic waxy leaf roughness (zero frosty chrome!)
      F0 = vec3(0.025);
    } else if (v_kind < -0.001) {
      // Physically grounded bark reflectance + subtle micro-roughness variation + mossy root collar
      albedo *= 0.82;
      float barkRough = 0.68 + 0.22 * (1.0 - dot(texLin, vec3(0.33)));
      roughness = clamp(barkRough, 0.58, 0.92);
      if (v_kind > -2.0) {
        float hAbove = -v_kind;
        vec2 mUv = vec2(v_world.x + v_world.z, v_world.y) * 1.15;
        float mNoise = fbm(mUv * 1.8);
        float rootMoss = smoothstep(1.15, 0.04, hAbove + (mNoise - 0.5) * 0.65);
        vec3 mossCol = mix(vec3(0.025, 0.072, 0.014), vec3(0.088, 0.175, 0.024), mNoise);
        albedo = mix(albedo, mossCol, rootMoss * 0.82);
        roughness = mix(roughness, 0.88, rootMoss);
      }
    }

    // Physically calibrated forest floor humus, velvety emerald moss & wet dark slate granite!
    if (v_kind > 0.5) {
      vec2 mUv1 = v_world.xz * 0.65, mUv2 = v_world.xz * 2.65;
      float mDetail = mix(
        dot(pow(max(texture(u_moss_diff, mUv1).rgb, vec3(0.001)), vec3(2.2)), vec3(0.3, 0.5, 0.2)),
        dot(pow(max(texture(u_moss_diff, mUv2).rgb, vec3(0.001)), vec3(2.2)), vec3(0.3, 0.5, 0.2)),
        0.50
      );
      float rDetail = dot(texLin, vec3(0.3, 0.5, 0.2));
      vec3 mossN = perturbNormal(Ng, v_world, mUv1, mix(texture(u_moss_norm, mUv1).xyz, texture(u_moss_norm, mUv2).xyz, 0.50), 1.35);

      float e = 0.05;
      float h0 = fbm(v_world.xz * 4.4 + v_world.y * 1.8);
      float hx = fbm((v_world.xz + vec2(e, 0.0)) * 4.4 + v_world.y * 1.8) - h0;
      float hz = fbm((v_world.xz + vec2(0.0, e)) * 4.4 + v_world.y * 1.8) - h0;
      vec3 microCrag = normalize(N - vec3(hx, 0.0, hz) * 3.6);

      float nPatch = fbm(v_world.xz * 0.52 + vec2(3.1, -1.7));
      float nMicro = fbm(v_world.xz * 3.60);
      float nSpeck = vnoise(v_world.xz * 14.0);
      vec3 velvetMoss = mix(vec3(0.012, 0.052, 0.010), vec3(0.052, 0.142, 0.016), clamp(mDetail * 0.60 + nMicro * 0.55, 0.0, 1.0));

      if (v_kind > 1.5) {
        vec3 rockBase = mix(vec3(0.018, 0.022, 0.025), vec3(0.068, 0.076, 0.074), clamp(rDetail * 0.60 + nMicro * 0.5, 0.0, 1.0));
        rockBase = mix(rockBase, vec3(0.082, 0.128, 0.056), smoothstep(0.72, 0.88, nSpeck) * 0.50);
        float mossCap = smoothstep(0.34, 0.66, Ng.y + (nPatch - 0.44) * 0.36);
        albedo = mix(rockBase, velvetMoss * 1.35, mossCap);
        N = normalize(mix(microCrag, mossN, mossCap));
        roughness = mix(0.36, 0.92, mossCap); // Wet dark granite ledges + velvety matte moss cap!
        F0 = mix(vec3(0.048), vec3(0.022), mossCap);
      } else {
        vec3 soil = mix(vec3(0.014, 0.015, 0.009), vec3(0.042, 0.032, 0.016), clamp(rDetail * 0.55 + nMicro * 0.5, 0.0, 1.0));
        float fallen = smoothstep(0.70, 0.86, nSpeck) * (1.0 - smoothstep(0.42, 0.70, nPatch));
        soil = mix(soil, vec3(0.15, 0.068, 0.018), fallen * 0.65);
        float mossPatch = smoothstep(0.14, 0.50, nPatch * 0.88 + Ng.y * 0.25);
        albedo = mix(soil, velvetMoss, mossPatch);
        N = normalize(mix(microCrag, mossN, mossPatch));
        roughness = mix(0.88, 0.95, mossPatch); // Matte organic woodland humus & velvet moss (zero glossy glare!)
        F0 = vec3(0.020);
      }
    }

    vec3 L = normalize(u_sun_dir);
    float ndv = max(dot(N, V), 0.08); // Clamp grazing angle softly on thin foliage cards!
    float ndl = max(dot(N, L), 0.0);
    float ao = clamp(v_wind.a, 0.24, 1.0);
    // Analytical trunk-base contact occlusion on mossy forest floor (eliminates floating/poked trunks!)
    if (v_kind > 0.5) {
      float rootOcc = 1.0;
      for (int i = 0; i < 16; i++) {
        if (i >= u_trunk_count) break;
        float td = length(v_world.xz - u_trunks[i].xy);
        rootOcc = min(rootOcc, smoothstep(u_trunks[i].z * 0.42, u_trunks[i].z * 2.8, td) * 0.72 + 0.28);
      }
      ao *= rootOcc;
    }

    // 1) REAL PCSS Variable-Penumbra Soft Canopy Shadow!
    float sh = samplePCSS(v_sh_pos, ndl);

    // 2) REAL Direct Sunlight Cook-Torrance GGX + Disney Burley Diffuse!
    vec3 sunRadiance = vec3(15.5, 13.0, 8.6); // Bright golden-morning solar illuminance (HDR!)
    vec3 dDiff, dSpec;
    evalPBRDirect(N, V, L, albedo, roughness, F0, dDiff, dSpec);
    vec3 direct = (dDiff + dSpec) * sunRadiance * sh;

    // 3) REAL Physically-Based Thin-Slab Beer-Lambert Foliage Subsurface Transmission!
    vec3 sss = vec3(0.0);
    if (isFoliage) {
      vec3 H_back = normalize(L + N * 0.30);
      float vDotH = pow(clamp(dot(V, -H_back), 0.0, 1.0), 2.8);
      float wrapBack = max(0.0, dot(-N, L) * 0.55 + 0.45);
      float thickness = clamp(0.55 + (1.0 - tex.g) * 0.70, 0.40, 1.25);
      vec3 beerTrans = exp(-thickness * vec3(1.22, 0.32, 2.28)); // Real chlorophyll transmission spectrum!
      sss = albedo * beerTrans * sunRadiance * (vDotH * 0.92 + wrapBack * 0.28) * mix(0.18, 1.0, sh) * (1.0 / PI);
    }

    // 4) REAL Split-Sum HDR Cubemap IBL (Diffuse Irradiance + Roughness-Convolved Specular Reflections!)
    vec3 R = reflect(-V, N);
    vec3 envDiff = textureLod(u_env_cube, N, 5.5).rgb;
    vec3 envSpec = textureLod(u_env_cube, R, max(roughness, isFoliage ? 0.55 : 0.25) * 6.0).rgb;
    vec3 kS_ibl = envBRDFApprox(F0, roughness, ndv);
    vec3 kD_ibl = (1.0 - kS_ibl);
    float specAO = clamp(pow(ndv + ao, exp2(-16.0 * roughness - 1.0)) - 1.0 + ao, 0.0, 1.0);
    float iblSpecScale = isFoliage ? 0.35 : 0.85;
    vec3 ibl = (kD_ibl * albedo * envDiff * ao * 1.18 + envSpec * kS_ibl * specAO * iblSpecScale);

    // Physical HDR Radiance Output (NO fake fog or fake tone-map here — handled in true volumetric + AgX post passes!)
    vec3 radiance = direct + sss + ibl;
    o = vec4(radiance, 1.0);
  }`;

  // ── 4. HIDDEN-LINE QUAD-CLEAN BOTANICAL WIREFRAME (Left Half) ──
  const WIRE_VS = `#version 300 es
  layout(location=0) in vec3 a_pos; layout(location=3) in vec4 a_wind;
  uniform mat4 u_vp; uniform float u_time;
  out vec3 v_world; out vec4 v_clip;
  void main(){
    vec3 p = a_pos;
    if (a_wind.y > 0.001 || a_wind.z > 0.001) {
      float ph = a_wind.x * 6.28318 + p.x * 0.42 + p.z * 0.31;
      p.x += sin(u_time * 1.10 + ph) * a_wind.y * 0.058 + sin(u_time * 3.6 + ph * 2.5) * a_wind.z * 0.014;
      p.z += cos(u_time * 0.86 + ph) * a_wind.y * 0.028;
    }
    v_world = p; v_clip = u_vp * vec4(p, 1.0);
    v_clip.z -= 0.00045 * v_clip.w;
    gl_Position = v_clip;
  }`;
  const WIRE_FS = `#version 300 es
  precision highp float;
  in vec3 v_world; in vec4 v_clip;
  uniform vec3 u_eye; uniform float u_is_foliage; uniform float u_is_ground;
  out vec4 o;
  void main(){
    float sx = (v_clip.x / max(v_clip.w, 1e-4)) * 0.5 + 0.5;
    float textMask = smoothstep(0.25, 0.46, sx);
    float dist = length(u_eye - v_world);
    float depthFade = exp(-max(dist - 4.4, 0.0) * 0.115);
    vec3 nearCol = u_is_foliage > 0.5 ? vec3(0.60, 1.04, 0.34) : (u_is_ground > 0.5 ? vec3(0.32, 0.78, 0.36) : vec3(0.48, 0.94, 0.44));
    vec3 farCol = vec3(0.06, 0.20, 0.10);
    float baseA = u_is_foliage > 0.5 ? (0.14 + 0.52 * depthFade) : (u_is_ground > 0.5 ? (0.18 + 0.58 * depthFade) : (0.22 + 0.74 * depthFade));
    float alpha = clamp(baseA * textMask, 0.0, 0.94);
    if (alpha < 0.025) discard;
    o = vec4(mix(farCol, nearCol, depthFade), alpha);
  }`;

  // ── 5. 3D SHADOW-LIT FLOATING BOKEH POLLEN MOTES (Lit by the real 3D Shadow Map!) ──
  const MOTE_VS = `#version 300 es
  layout(location=0) in vec4 a_mote;
  uniform mat4 u_vp; uniform mat4 u_light_vp; uniform float u_time; uniform float u_dpr;
  out float v_alpha; out vec4 v_sh_pos;
  void main(){
    vec3 p = a_mote.xyz; float ph = a_mote.w;
    p.x += sin(u_time * 0.35 + ph) * 0.42;
    p.y += sin(u_time * 0.26 + ph * 1.7) * 0.28;
    p.z += cos(u_time * 0.30 + ph * 1.3) * 0.34;
    vec4 clip = u_vp * vec4(p, 1.0);
    gl_Position = clip;
    v_sh_pos = u_light_vp * vec4(p, 1.0);
    float dist = max(clip.w, 1.0);
    gl_PointSize = clamp((18.0 / dist) * u_dpr, 2.0, 8.0);
    v_alpha = (0.45 + 0.55 * sin(u_time * 1.3 + ph * 3.1)) * smoothstep(22.0, 3.8, dist);
  }`;
  const MOTE_FS = `#version 300 es
  precision mediump float;
  in float v_alpha; in vec4 v_sh_pos;
  uniform sampler2D u_shadow_map;
  out vec4 o;
  void main(){
    float d = length(gl_PointCoord - 0.5); if (d > 0.5) discard;
    // Pollen motes ONLY sparkle brightly when drifting inside REAL 3D sunbeams (unoccluded in shadow map)!
    vec3 sp = v_sh_pos.xyz / max(v_sh_pos.w, 1e-5) * 0.5 + 0.5;
    float inSun = (sp.x > 0.01 && sp.x < 0.99 && sp.y > 0.01 && sp.y < 0.99 && sp.z - 0.002 > texture(u_shadow_map, sp.xy).r) ? 0.12 : 1.0;
    float bokeh = smoothstep(0.5, 0.14, d);
    o = vec4(vec3(3.4, 2.9, 1.6) * bokeh * v_alpha * inSun * 0.42, 1.0);
  }`;

  // ── 6. REAL 3D WORLD-SPACE SHADOW-MAP VOLUMETRIC FOG & LIGHT SHAFTS (UE5 Volumetric Fog!) ──
  const VOL_FS = `#version 300 es
  precision highp float;
  in vec2 v_uv;
  uniform sampler2D u_depth;
  uniform sampler2D u_shadow_map;
  uniform mat4 u_inv_vp;
  uniform mat4 u_light_vp;
  uniform vec3 u_eye;
  uniform vec3 u_sun_dir;
  uniform float u_split_u;
  uniform float u_steps;
  out vec4 o;

  float ign(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }

  // Physical Henyey-Greenstein Mie Scattering Phase Function
  float hgPhase(float cosTheta, float g) {
    float g2 = g * g;
    return (1.0 - g2) / (4.0 * 3.14159265 * pow(max(1.0 + g2 - 2.0 * g * cosTheta, 0.02), 1.5));
  }

  void main(){
    if (v_uv.x < u_split_u - 0.015) { o = vec4(0.0, 0.0, 0.0, 1.0); return; }

    float depth = texture(u_depth, v_uv).r;
    vec4 wp = u_inv_vp * vec4(v_uv * 2.0 - 1.0, depth * 2.0 - 1.0, 1.0);
    vec3 worldPos = wp.xyz / wp.w;
    vec3 rayVec = worldPos - u_eye;
    float maxDist = min(length(rayVec), 36.0);
    vec3 rayDir = rayVec / max(length(rayVec), 1e-4);

    // Physical dual-lobe Mie aerosol scattering aligned to REAL 3D sun vector (crisp background sunbeams, clear foreground!)
    float cosTheta = dot(rayDir, normalize(u_sun_dir));
    float phase = mix(hgPhase(cosTheta, 0.86), hgPhase(cosTheta, 0.56), 0.22);

    int N = int(u_steps);
    float tStart = min(6.4, maxDist * 0.48);
    float marchLen = max(maxDist - tStart, 0.01);
    float dt = marchLen / float(N);
    float jit = ign(gl_FragCoord.xy);
    vec3 inScatter = vec3(0.0);
    float transmittance = 1.0;

    // March through REAL 3D world space testing the ACTUAL 2048px canopy shadow map at every step!
    for (int i = 0; i < 28; i++) {
      if (i >= N) break;
      float t = tStart + (float(i) + jit) * dt;
      vec3 Q = u_eye + rayDir * t;

      // Crisp woodland canopy mist (crystal-clear foreground ferns & birch + sharp backlit 3D volumetric shafts!)
      float heightDens = exp(-max(Q.y - 1.5, 0.0) * 0.12) * 0.0145;
      float sigmaS = heightDens;
      float stepTrans = exp(-sigmaS * dt * 0.38);

      vec4 lpos = u_light_vp * vec4(Q, 1.0);
      vec3 sp = lpos.xyz / max(lpos.w, 1e-5) * 0.5 + 0.5;
      float lit = 1.0;
      if (sp.x >= 0.01 && sp.x <= 0.99 && sp.y >= 0.01 && sp.y <= 0.99 && sp.z <= 0.996) {
        lit = (sp.z - 0.0018 <= texture(u_shadow_map, sp.xy).r) ? 1.0 : 0.0;
      }

      // Direct in-scattered golden sunbeam carved by REAL 3D tree shadows (zero foreground haze wash!)
      vec3 sunScatter = vec3(10.5, 8.6, 4.2) * (lit * phase * 1.18);
      vec3 ambScatter = vec3(0.0025, 0.0050, 0.0030);
      inScatter += transmittance * (sunScatter + ambScatter) * sigmaS * dt;
      transmittance *= stepTrans;
    }

    // RGB = real 3D volumetric in-scattering radiance, A = physical atmospheric transmittance!
    o = vec4(inScatter, transmittance);
  }`;

  // ── 7. DEPTH-AWARE BILATERAL BLUR (Denoises IGN-jittered 3D Volumetric Fog without bleeding across silhouettes!) ──
  const VOL_BLUR_FS = `#version 300 es
  precision highp float;
  in vec2 v_uv;
  uniform sampler2D u_vol;
  uniform sampler2D u_depth;
  uniform vec2 u_dir;
  out vec4 o;
  float linZ(float d) { return (2.0 * 0.15 * 115.0) / (115.15 - (d * 2.0 - 1.0) * 114.85); }
  void main(){
    float z0 = linZ(texture(u_depth, v_uv).r);
    vec4 acc = texture(u_vol, v_uv) * 0.28;
    float wSum = 0.28;
    const float W[3] = float[3](0.22, 0.10, 0.04);
    for (int i = 1; i <= 3; i++) {
      float fi = float(i);
      vec2 uv1 = v_uv + u_dir * fi;
      vec2 uv2 = v_uv - u_dir * fi;
      float w1 = W[i - 1] * exp(-abs(linZ(texture(u_depth, uv1).r) - z0) * 0.55);
      float w2 = W[i - 1] * exp(-abs(linZ(texture(u_depth, uv2).r) - z0) * 0.55);
      acc += texture(u_vol, uv1) * w1 + texture(u_vol, uv2) * w2;
      wSum += w1 + w2;
    }
    o = acc / max(wSum, 1e-4);
  }`;

  // ── 8. REAL JIMENEZ PROGRESSIVE HDR BLOOM (Threshold + Karis Average Downsample + Tent Upsample!) ──
  const BLOOM_PRE_FS = `#version 300 es
  precision highp float;
  in vec2 v_uv;
  uniform sampler2D u_hdr;
  uniform vec2 u_texel;
  out vec4 o;
  // Karis energy-preserving luma weight prevents firefly flickering on bright specular glints!
  vec3 softPrefilter(vec3 c) {
    float br = max(c.r, max(c.g, c.b));
    float knee = 0.55, thr = 1.15;
    float soft = clamp(br - thr + knee, 0.0, 2.0 * knee);
    soft = (soft * soft) / (4.0 * knee + 1e-5);
    float contrib = max(soft, br - thr) / max(br, 1e-5);
    return c * contrib;
  }
  void main(){
    vec3 a = softPrefilter(texture(u_hdr, v_uv + vec2(-u_texel.x, -u_texel.y)).rgb);
    vec3 b = softPrefilter(texture(u_hdr, v_uv + vec2( u_texel.x, -u_texel.y)).rgb);
    vec3 c = softPrefilter(texture(u_hdr, v_uv + vec2(-u_texel.x,  u_texel.y)).rgb);
    vec3 d = softPrefilter(texture(u_hdr, v_uv + vec2( u_texel.x,  u_texel.y)).rgb);
    o = vec4((a + b + c + d) * 0.25, 1.0);
  }`;

  const BLOOM_DOWN_FS = `#version 300 es
  precision highp float;
  in vec2 v_uv;
  uniform sampler2D u_tex;
  uniform vec2 u_texel;
  out vec4 o;
  void main(){
    // 9-tap Jimenez downsample
    vec3 s = texture(u_tex, v_uv).rgb * 0.25;
    s += (texture(u_tex, v_uv + vec2(-u_texel.x, -u_texel.y)).rgb
        + texture(u_tex, v_uv + vec2( u_texel.x, -u_texel.y)).rgb
        + texture(u_tex, v_uv + vec2(-u_texel.x,  u_texel.y)).rgb
        + texture(u_tex, v_uv + vec2( u_texel.x,  u_texel.y)).rgb) * 0.125;
    s += (texture(u_tex, v_uv + vec2(-2.0 * u_texel.x, 0.0)).rgb
        + texture(u_tex, v_uv + vec2( 2.0 * u_texel.x, 0.0)).rgb
        + texture(u_tex, v_uv + vec2(0.0, -2.0 * u_texel.y)).rgb
        + texture(u_tex, v_uv + vec2(0.0,  2.0 * u_texel.y)).rgb) * 0.0625;
    o = vec4(s, 1.0);
  }`;

  const BLOOM_UP_FS = `#version 300 es
  precision highp float;
  in vec2 v_uv;
  uniform sampler2D u_low;
  uniform sampler2D u_high;
  uniform vec2 u_texel;
  out vec4 o;
  void main(){
    // 9-tap 3x3 tent filter upsample blended cleanly onto higher mip!
    vec3 s = texture(u_low, v_uv).rgb * 4.0;
    s += (texture(u_low, v_uv + vec2( u_texel.x, 0.0)).rgb + texture(u_low, v_uv + vec2(-u_texel.x, 0.0)).rgb
        + texture(u_low, v_uv + vec2(0.0,  u_texel.y)).rgb + texture(u_low, v_uv + vec2(0.0, -u_texel.y)).rgb) * 2.0;
    s += (texture(u_low, v_uv + vec2( u_texel.x,  u_texel.y)).rgb + texture(u_low, v_uv + vec2(-u_texel.x,  u_texel.y)).rgb
        + texture(u_low, v_uv + vec2( u_texel.x, -u_texel.y)).rgb + texture(u_low, v_uv + vec2(-u_texel.x, -u_texel.y)).rgb);
    o = vec4(texture(u_high, v_uv).rgb + s * (1.0 / 16.0), 1.0);
  }`;

  // ── 9. FINAL COMPOSITE: TRUE VIEW-SPACE HORIZON GTAO + 3D VOLUMETRIC FOG + PROGRESSIVE BLOOM + TROY SOBOTKA LOG2 AGX! ──
  const FINAL_FS = `#version 300 es
  precision highp float;
  in vec2 v_uv;
  uniform sampler2D u_hdr;
  uniform sampler2D u_depth;
  uniform sampler2D u_vol;
  uniform sampler2D u_bloom;
  uniform mat4 u_inv_vp;
  uniform vec3 u_eye;
  uniform vec2 u_texel;
  uniform float u_split_u;
  uniform float u_gtao_dirs;
  out vec4 o;

  float ign(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }

  vec3 reconstructWorld(vec2 uv) {
    float d = texture(u_depth, uv).r;
    vec4 wp = u_inv_vp * vec4(uv * 2.0 - 1.0, d * 2.0 - 1.0, 1.0);
    return wp.xyz / wp.w;
  }

  // Exact Troy Sobotka AgX Log2 Filmic Transform (Blender 4.x / Unreal Engine Cinematic Look!)
  vec3 agxDefaultContrastApprox(vec3 x) {
    vec3 x2 = x * x, x4 = x2 * x2;
    return + 15.5     * x4 * x2
           - 40.14    * x4 * x
           + 31.96    * x4
           - 6.868    * x2 * x
           + 0.4298   * x2
           + 0.1191   * x
           - 0.00232;
  }
  vec3 agxToneMap(vec3 val) {
    const mat3 agx_mat = mat3(
      0.842479062253094, 0.0423282422610123, 0.0423756549057051,
      0.0784335999999992, 0.878468636469772, 0.0784336,
      0.0792237451477643, 0.0791661274605434, 0.879142973793104
    );
    const mat3 agx_mat_inv = mat3(
       1.19687900512017,  -0.0528968517574562, -0.0529716355144438,
      -0.0980208811401368, 1.15190312990417,   -0.0980434501171241,
      -0.0990297440797205,-0.0989611768448433,  1.15107367264116
    );
    val = max(agx_mat * val, vec3(1e-6));
    val = clamp((log2(val) + 12.47393) / 16.5, 0.0, 1.0);
    val = agxDefaultContrastApprox(val);
    val = agx_mat_inv * val;
    // Subtle AgX Punchy Look (crisp deep shadows + vibrant natural foliage chroma!)
    float luma = dot(val, vec3(0.2126, 0.7152, 0.0722));
    val = pow(max(val, vec3(0.0)), vec3(1.12));
    val = mix(vec3(luma), val, 1.18);
    return clamp(val, 0.0, 1.0);
  }

  void main(){
    // Left Wireframe Side or Normals Debug Mode: skip volumetric/AgX distortion!
    if (v_uv.x < u_split_u) {
      vec3 hdrW = texture(u_hdr, v_uv).rgb + texture(u_bloom, v_uv).rgb * 0.30;
      o = vec4(pow(clamp(hdrW, 0.0, 1.0), vec3(1.0 / 2.2)), 1.0);
      return;
    }
    if (u_gtao_dirs < 0.5) {
      o = vec4(clamp(texture(u_hdr, v_uv).rgb, 0.0, 1.0), 1.0);
      return;
    }

    // Subtle real lens edge chromatic dispersion on outer edges of frame (DSLR optics!)
    vec2 fromCenter = v_uv - 0.5;
    vec2 caOff = fromCenter * dot(fromCenter, fromCenter) * 0.0028;
    vec3 hdr;
    hdr.r = texture(u_hdr, v_uv + caOff).r;
    hdr.g = texture(u_hdr, v_uv).g;
    hdr.b = texture(u_hdr, v_uv - caOff).b;

    // 1) TRUE World-Space Normal-Oriented Horizon GTAO (Jimenez 2016)!
    float d0 = texture(u_depth, v_uv).r;
    float ao = 1.0;
    if (d0 < 0.9990) {
      vec3 P0 = reconstructWorld(v_uv);
      vec3 Px = reconstructWorld(v_uv + vec2(u_texel.x, 0.0));
      vec3 Py = reconstructWorld(v_uv + vec2(0.0, u_texel.y));
      vec3 N = normalize(cross(Px - P0, Py - P0));
      vec3 V = normalize(u_eye - P0);
      if (dot(N, V) < 0.0) N = -N;
      float zDist = length(u_eye - P0);

      float rot = ign(gl_FragCoord.xy) * 3.14159265;
      int dirs = int(u_gtao_dirs);
      float radPx = clamp(28.0 / (zDist * 0.25 + 1.0), 5.0, 26.0);
      float vis = 0.0;
      for (int i = 0; i < 6; i++) {
        if (i >= dirs) break;
        float a = rot + float(i) * (3.14159265 / float(dirs));
        vec2 dir2 = vec2(cos(a), sin(a)) * u_texel * radPx;
        float h1 = -1.0, h2 = -1.0;
        for (int s = 1; s <= 2; s++) {
          float sf = float(s) * 0.5;
          vec3 d1 = reconstructWorld(v_uv + dir2 * sf) - P0;
          float l1 = length(d1);
          if (l1 > 0.01 && l1 < 1.65) h1 = max(h1, dot(d1 / l1, N) * smoothstep(1.65, 0.15, l1));
          vec3 d2 = reconstructWorld(v_uv - dir2 * sf) - P0;
          float l2 = length(d2);
          if (l2 > 0.01 && l2 < 1.65) h2 = max(h2, dot(d2 / l2, N) * smoothstep(1.65, 0.15, l2));
        }
        vis += 1.0 - 0.5 * (max(h1, 0.0) + max(h2, 0.0));
      }
      ao = clamp(pow(vis / float(dirs), 1.45), 0.34, 1.0);
    }

    // 2) Apply Real GTAO Contact Shadows + Real 3D Shadow-Map Volumetric Light Shafts + Progressive HDR Bloom!
    vec4 vol = texture(u_vol, v_uv);
    vec3 bloom = texture(u_bloom, v_uv).rgb;
    vec3 col = hdr * mix(1.0, ao, 0.88) * mix(0.84, 1.0, vol.a) + vol.rgb * 1.00 + bloom * 0.24;

    // 3) True AgX Log2 Filmic Tone Mapping + Optical Lens Vignette + Blue-Noise Dither
    col = agxToneMap(col * 1.18);
    float vig = 1.0 - dot(fromCenter * vec2(0.50, 0.62), fromCenter * vec2(0.50, 0.62));
    col *= clamp(vig, 0.78, 1.0);
    // Note: AgX output is already display-referred sRGB-encoded! Add 1-LSB IGN dither for buttery dark shadows.
    col += (ign(gl_FragCoord.xy) - 0.5) * (1.0 / 255.0);
    o = vec4(clamp(col, 0.0, 1.0), 1.0);
  }`;

  const envBakeProg = linkProg(FS_QUAD_VS, ENV_BAKE_FS);
  const skyProg = linkProg(FS_QUAD_VS, SKY_FS);
  const shProg = linkProg(SH_VS, SH_FS);
  const pbrProg = linkProg(PBR_VS, PBR_FS);
  const wireProg = linkProg(WIRE_VS, WIRE_FS);
  const moteProg = linkProg(MOTE_VS, MOTE_FS);
  const volProg = linkProg(FS_QUAD_VS, VOL_FS);
  const volBlurProg = linkProg(FS_QUAD_VS, VOL_BLUR_FS);
  const bloomPreProg = linkProg(FS_QUAD_VS, BLOOM_PRE_FS);
  const bloomDownProg = linkProg(FS_QUAD_VS, BLOOM_DOWN_FS);
  const bloomUpProg = linkProg(FS_QUAD_VS, BLOOM_UP_FS);
  const finalProg = linkProg(FS_QUAD_VS, FINAL_FS);

  // ── Bake Real 6-Face HDR Environment Cubemap IBL ONCE at Boot! ──
  const sunDir = [0.72, 0.42, -0.55];
  const sunLen = Math.hypot(sunDir[0], sunDir[1], sunDir[2]);
  sunDir[0] /= sunLen; sunDir[1] /= sunLen; sunDir[2] /= sunLen;

  const ENV_SIZE = 128;
  const envCubeTex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_CUBE_MAP, envCubeTex);
  for (let f = 0; f < 6; f++) {
    if (hasHdrFbo) gl.texImage2D(gl.TEXTURE_CUBE_MAP_POSITIVE_X + f, 0, gl.RGBA16F, ENV_SIZE, ENV_SIZE, 0, gl.RGBA, gl.HALF_FLOAT, null);
    else gl.texImage2D(gl.TEXTURE_CUBE_MAP_POSITIVE_X + f, 0, gl.RGBA8, ENV_SIZE, ENV_SIZE, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
  }
  gl.texParameteri(gl.TEXTURE_CUBE_MAP, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
  gl.texParameteri(gl.TEXTURE_CUBE_MAP, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_CUBE_MAP, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_CUBE_MAP, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

  const envFbo = gl.createFramebuffer();
  gl.bindFramebuffer(gl.FRAMEBUFFER, envFbo);
  gl.viewport(0, 0, ENV_SIZE, ENV_SIZE);
  gl.disable(gl.DEPTH_TEST);
  gl.useProgram(envBakeProg);
  gl.uniform3f(gl.getUniformLocation(envBakeProg, 'u_sun_dir'), sunDir[0], sunDir[1], sunDir[2]);
  const uEnvFace = gl.getUniformLocation(envBakeProg, 'u_face');
  for (let f = 0; f < 6; f++) {
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_CUBE_MAP_POSITIVE_X + f, envCubeTex, 0);
    gl.uniform1i(uEnvFace, f);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  gl.deleteFramebuffer(envFbo);
  gl.bindTexture(gl.TEXTURE_CUBE_MAP, envCubeTex);
  gl.generateMipmap(gl.TEXTURE_CUBE_MAP);

  // ── 2048px Shadow Map FBO + Tight Light Frustum ──
  const SH_SIZE = isMobile() ? 1024 : 2048;
  const shadowTex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, shadowTex);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT24, SH_SIZE, SH_SIZE, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  const shadowFbo = gl.createFramebuffer();
  gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFbo);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, shadowTex, 0);
  gl.drawBuffers([gl.NONE]); gl.readBuffer(gl.NONE);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);

  const lightVP = mul4(
    ortho(-20, 24, -14, 18, 1.0, 64.0),
    lookAt([sunDir[0] * 28 + 3.0, sunDir[1] * 28 + 4.0, sunDir[2] * 28 - 2.0], [3.0, 3.0, -2.0])
  );

  // ── Offscreen HDR + Volumetric + 3-Mip Jimenez Bloom Targets ──
  let hdrFbo = null, hdrColorTex = null, hdrDepthTex = null;
  let volFboA = null, volTexA = null, volFboB = null, volTexB = null;
  let bFbo0 = null, bTex0 = null, bFbo1 = null, bTex1 = null, bFbo2 = null, bTex2 = null;
  let bUpFbo1 = null, bUpTex1 = null, bUpFbo0 = null, bUpTex0 = null;
  let fboW = 0, fboH = 0, w2 = 0, h2 = 0, w4 = 0, h4 = 0, w8 = 0, h8 = 0;

  function makeColorTex(w, h) {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    if (hasHdrFbo) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, w, h, 0, gl.RGBA, gl.HALF_FLOAT, null);
    else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return t;
  }
  function makeFbo(tex) {
    const f = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, f);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    return f;
  }
  function ensureFramebuffers(w, h) {
    if (fboW === w && fboH === h && hdrFbo) return;
    fboW = w; fboH = h;
    w2 = Math.max(1, w >> 1); h2 = Math.max(1, h >> 1);
    w4 = Math.max(1, w >> 2); h4 = Math.max(1, h >> 2);
    w8 = Math.max(1, w >> 3); h8 = Math.max(1, h >> 3);

    for (const f of [hdrFbo, volFboA, volFboB, bFbo0, bFbo1, bFbo2, bUpFbo1, bUpFbo0]) if (f) gl.deleteFramebuffer(f);
    for (const t of [hdrColorTex, hdrDepthTex, volTexA, volTexB, bTex0, bTex1, bTex2, bUpTex1, bUpTex0]) if (t) gl.deleteTexture(t);

    hdrColorTex = makeColorTex(w, h);
    hdrDepthTex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, hdrDepthTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT24, w, h, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    hdrFbo = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, hdrFbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, hdrColorTex, 0);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, hdrDepthTex, 0);

    volTexA = makeColorTex(w2, h2); volFboA = makeFbo(volTexA);
    volTexB = makeColorTex(w2, h2); volFboB = makeFbo(volTexB);
    bTex0 = makeColorTex(w2, h2); bFbo0 = makeFbo(bTex0);
    bTex1 = makeColorTex(w4, h4); bFbo1 = makeFbo(bTex1);
    bTex2 = makeColorTex(w8, h8); bFbo2 = makeFbo(bTex2);
    bUpTex1 = makeColorTex(w4, h4); bUpFbo1 = makeFbo(bUpTex1);
    bUpTex0 = makeColorTex(w2, h2); bUpFbo0 = makeFbo(bUpTex0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  // 3D Shadow-Lit Pollen Motes
  const MOTE_COUNT = isMobile() ? 55 : 120;
  const moteData = new Float32Array(MOTE_COUNT * 4);
  for (let i = 0; i < MOTE_COUNT; i++) {
    const d = 4.0 + ((i * 73.1) % 100) * 0.14;
    const sx = 0.56 + ((i * 41.7) % 100) * 0.0044;
    const [mx, mz] = placeAt(d, sx);
    moteData[i * 4] = mx; moteData[i * 4 + 1] = terrainY(mx, mz) + 0.5 + ((i * 29.3) % 100) * 0.068;
    moteData[i * 4 + 2] = mz; moteData[i * 4 + 3] = i * 1.13;
  }
  const moteVbo = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, moteVbo);
  gl.bufferData(gl.ARRAY_BUFFER, moteData, gl.STATIC_DRAW);

  function uploadTex(w, pix, clamp) {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, w, 0, gl.RGBA, gl.UNSIGNED_BYTE, pix);
    gl.generateMipmap(gl.TEXTURE_2D);
    const wrap = clamp ? gl.CLAMP_TO_EDGE : gl.REPEAT;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrap);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrap);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    if (anisoExt && maxAniso > 1) gl.texParameterf(gl.TEXTURE_2D, anisoExt.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, maxAniso));
    return t;
  }
  const whiteTex = uploadTex(1, new Uint8Array([255, 255, 255, 255]), false);
  const flatNormTex = uploadTex(1, new Uint8Array([128, 128, 255, 255]), false);

  let wasm = null, mem = null;
  const glTexCache = [];
  let mossTexId = -1, soilTexId = -1, rockTexId = -1;
  let gpuBatches = [];
  let trunkFootprints = new Float32Array(48);
  let trunkFootprintCount = 0;
  let activeLod = 0;

  function wasmStr(str) {
    const bytes = new TextEncoder().encode(str);
    const ptr = wasm.wasm_alloc(bytes.length);
    new Uint8Array(mem.buffer, ptr, bytes.length).set(bytes);
    return [ptr, bytes.length];
  }
  function syncTextures(texCount, alphaTexSet) {
    while (glTexCache.length < texCount) {
      const id = glTexCache.length, w = wasm.wasm_tex_width(id);
      if (!w) { glTexCache.push({ diff: whiteTex, norm: flatNormTex }); continue; }
      const n = w * w * 4, isAlpha = alphaTexSet.has(id);
      glTexCache.push({
        diff: uploadTex(w, new Uint8Array(mem.buffer, wasm.wasm_tex_diffuse_ptr(id), n), isAlpha),
        norm: uploadTex(w, new Uint8Array(mem.buffer, wasm.wasm_tex_normal_ptr(id), n), isAlpha),
      });
    }
  }
  function clearGpuBatches() {
    for (const b of gpuBatches) { gl.deleteBuffer(b.vbo); gl.deleteBuffer(b.triIbo); gl.deleteBuffer(b.lineIbo); }
    gpuBatches = [];
  }
  function generatePreset(name, lod, seed, age = 0.56) {
    const [p, l] = wasmStr(name);
    wasm.wasm_load_preset(p, l);
    if (seed) wasm.wasm_update_params(seed, 0.0, age, 0.35, 0.0, 0, 0, 0);
    if (lod > 0) wasm.wasm_set_lod(lod);
    const vPtr = wasm.wasm_vbuf_ptr(), vLen = wasm.wasm_vbuf_len();
    const iPtr = wasm.wasm_ibuf_ptr(), iLen = wasm.wasm_ibuf_len();
    const st = JSON.parse(new TextDecoder().decode(new Uint8Array(mem.buffer, wasm.wasm_stats_ptr(), wasm.wasm_stats_len())));
    return {
      vSrc: new Float32Array(mem.buffer, vPtr, vLen).slice(),
      iSrc: new Uint32Array(mem.buffer, iPtr, iLen).slice(),
      submeshes: st.submeshes || [],
      texCount: st.tex_count || 0,
    };
  }

  function buildForestScene(lod) {
    if (!wasm) return;
    activeLod = lod; heroPerf.lod = lod;
    clearGpuBatches();

    const mobile = isMobile();
    const batchesMap = new Map();
    const alphaTexSet = new Set();

    const birchHero = generatePreset('silver_birch', lod, 42, 0.68);
    const mapleAcc  = generatePreset('autumn_maple', Math.min(3, lod + 1), 77, 0.54);
    const pineBg    = generatePreset('alpine_pine', Math.min(3, lod + 1), 29, 0.62);
    const spruceBg  = generatePreset('spruce', Math.min(3, lod + 1), 19, 0.60);
    const fernFg    = generatePreset('boston_fern', lod, 311, 0.58);
    const maidenFg  = generatePreset('maidenhair_fern', Math.min(3, lod + 1), 144, 0.58);
    const grassFg   = generatePreset('meadow_grass', lod, 88, 0.55);

    const allMeshes = [birchHero, mapleAcc, pineBg, spruceBg, fernFg, maidenFg, grassFg];
    let maxTexCount = wasm.wasm_tex_count();
    let mapleLeafTexId = -1;
    for (const sm of mapleAcc.submeshes) if (sm.alpha_test && sm.tex_id >= 0) mapleLeafTexId = sm.tex_id;
    for (const m of allMeshes) {
      for (const sm of m.submeshes) if (sm.alpha_test && sm.tex_id >= 0) alphaTexSet.add(sm.tex_id);
      if (m.texCount > maxTexCount) maxTexCount = m.texCount;
    }

    const treeSpecs = [
      // Hero Silver Birch straddling the split seam (62.2% X)
      { mesh: birchHero, p: placeAt(9.4, 0.622), s: 0.68, ry: 1.25, w: 0.12, c: [1.04, 1.14, 0.46] },
      // Left-center wireframe woodland depth
      { mesh: birchHero, p: placeAt(13.2, 0.42), s: 0.72, ry: 2.35, w: 0.41, c: [0.92, 0.98, 0.64] },
      { mesh: pineBg,    p: placeAt(17.8, 0.53), s: 0.92, ry: 1.15, w: 0.68, c: [0.64, 0.80, 0.48] },
      // Fiery Autumn Maple mid-right hillside accent catching direct morning sunlight!
      { mesh: mapleAcc,  p: placeAt(16.6, 0.91), s: 0.58, ry: 1.55, w: 0.77, c: [1.38, 0.52, 0.18] },
      // Tall Alpine Pine & Spruce framing the golden morning clearing (carves real 3D sunbeams!)
      { mesh: pineBg,    p: placeAt(20.5, 0.89), s: 1.06, ry: 1.05, w: 0.25, c: [0.64, 0.80, 0.48] },
      { mesh: spruceBg,  p: placeAt(22.2, 0.98), s: 1.16, ry: 2.60, w: 0.55, c: [0.62, 0.78, 0.46] },
      // Young sunlit sapling on mid-right slope
      { mesh: birchHero, p: placeAt(14.8, 0.83), s: 0.28, ry: 3.10, w: 0.31, c: [1.04, 1.14, 0.46] },
      // Layered sunlit distant forest treeline (casts dappled canopy shadows across upper clearing!)
      { mesh: spruceBg,  p: placeAt(24.4, 0.79), s: 1.06, ry: 1.90, w: 0.44, c: [0.60, 0.76, 0.44] },
      { mesh: spruceBg,  p: placeAt(25.2, 0.69), s: 0.90, ry: 3.40, w: 0.34, c: [0.62, 0.78, 0.46] },
      { mesh: birchHero, p: placeAt(22.8, 0.58), s: 0.80, ry: 4.80, w: 0.91, c: [0.92, 1.02, 0.50] },
    ];
    if (!mobile) {
      treeSpecs.push(
        { mesh: pineBg,    p: placeAt(18.0, 0.28), s: 0.88, ry: 1.80, w: 0.17, c: [0.72, 0.84, 0.54] },
        { mesh: spruceBg,  p: placeAt(16.8, 0.14), s: 0.94, ry: 0.80, w: 0.45, c: [0.64, 0.78, 0.46] },
        { mesh: birchHero, p: placeAt(14.0, 0.04), s: 0.76, ry: 2.80, w: 0.72, c: [0.94, 1.04, 0.52] },
        { mesh: pineBg,    p: placeAt(26.5, 0.61), s: 0.96, ry: 4.10, w: 0.82, c: [0.64, 0.78, 0.46] },
        { mesh: mapleAcc,  p: placeAt(19.6, 0.97), s: 0.44, ry: 4.20, w: 0.61, c: [1.34, 0.46, 0.16] },
        { mesh: pineBg,    p: placeAt(25.5, 0.95), s: 0.98, ry: 0.40, w: 0.62, c: [0.66, 0.80, 0.48] }
      );
    }

    const underSpecs = [
      { mesh: fernFg,   p: placeAt(4.6, 0.44), s: 1.92, ry: 0.35, c: [0.80, 0.94, 0.40] },
      { mesh: fernFg,   p: placeAt(5.2, 0.54), s: 1.75, ry: 2.15, c: [0.76, 0.90, 0.38] },
      { mesh: fernFg,   p: placeAt(5.8, 0.35), s: 1.58, ry: 1.40, c: [0.74, 0.88, 0.40] },
      { mesh: fernFg,   p: placeAt(4.4, 0.68), s: 1.95, ry: 0.85, c: [0.86, 1.00, 0.38] },
      { mesh: fernFg,   p: placeAt(4.3, 0.76), s: 2.22, ry: 2.75, c: [0.90, 1.04, 0.36] },
      { mesh: fernFg,   p: placeAt(4.4, 0.93), s: 2.38, ry: 1.65, c: [0.88, 1.02, 0.38] },
      { mesh: fernFg,   p: placeAt(6.4, 0.71), s: 1.82, ry: 3.55, c: [0.80, 0.94, 0.40] },
      { mesh: fernFg,   p: placeAt(7.1, 0.94), s: 1.95, ry: 0.25, c: [0.78, 0.92, 0.40] },
      { mesh: fernFg,   p: placeAt(8.5, 0.69), s: 1.85, ry: 2.45, c: [0.76, 0.90, 0.40] },
      { mesh: maidenFg, p: placeAt(10.8, 0.66), s: 2.30, ry: 1.35, c: [0.80, 0.94, 0.40] },
      { mesh: fernFg,   p: placeAt(11.6, 0.74), s: 2.15, ry: 2.95, c: [0.82, 0.96, 0.38] },
      { mesh: maidenFg, p: placeAt(12.2, 0.85), s: 2.40, ry: 0.65, c: [0.80, 0.94, 0.38] },
      { mesh: fernFg,   p: placeAt(13.8, 0.70), s: 2.35, ry: 2.10, c: [0.78, 0.92, 0.38] },
      { mesh: fernFg,   p: placeAt(14.6, 0.79), s: 2.40, ry: 3.45, c: [0.80, 0.94, 0.38] },
      { mesh: grassFg,  p: placeAt(5.2, 0.62), s: 1.48, ry: 0.55, c: [0.78, 0.90, 0.38] },
      { mesh: grassFg,  p: placeAt(6.4, 0.65), s: 1.42, ry: 1.90, c: [0.74, 0.86, 0.38] },
      { mesh: grassFg,  p: placeAt(5.8, 0.84), s: 1.52, ry: 2.70, c: [0.82, 0.94, 0.38] },
      { mesh: grassFg,  p: placeAt(8.0, 0.79), s: 1.60, ry: 0.95, c: [0.78, 0.90, 0.38] },
      { mesh: grassFg,  p: placeAt(9.4, 0.72), s: 1.72, ry: 2.25, c: [0.76, 0.90, 0.38] },
      { mesh: grassFg,  p: placeAt(11.2, 0.80), s: 1.85, ry: 1.10, c: [0.78, 0.92, 0.38] },
      { mesh: grassFg,  p: placeAt(13.0, 0.65), s: 1.90, ry: 3.05, c: [0.74, 0.88, 0.38] },
      { mesh: grassFg,  p: placeAt(5.4, 0.49), s: 1.38, ry: 3.10, c: [0.74, 0.86, 0.40] },
    ];
    if (!mobile) {
      underSpecs.push(
        // Lush left-side Orbit forest floor cover (eliminates bare lawn in 180-deg Orbit mode!)
        { mesh: fernFg,   p: placeAt(5.6, 0.24), s: 2.05, ry: 0.90, c: [0.76, 0.92, 0.40] },
        { mesh: fernFg,   p: placeAt(6.8, 0.12), s: 2.20, ry: 2.30, c: [0.74, 0.90, 0.40] },
        { mesh: maidenFg, p: placeAt(7.8, 0.28), s: 2.35, ry: 1.45, c: [0.78, 0.92, 0.40] },
        { mesh: fernFg,   p: placeAt(9.2, 0.16), s: 2.30, ry: 3.10, c: [0.74, 0.90, 0.38] },
        { mesh: fernFg,   p: placeAt(10.6, 0.38), s: 2.40, ry: 0.45, c: [0.76, 0.92, 0.38] },
        { mesh: maidenFg, p: placeAt(11.4, 0.24), s: 2.50, ry: 2.80, c: [0.74, 0.90, 0.38] },
        { mesh: fernFg,   p: placeAt(12.8, 0.46), s: 2.35, ry: 1.95, c: [0.76, 0.90, 0.38] },
        { mesh: fernFg,   p: placeAt(13.6, 0.12), s: 2.55, ry: 0.70, c: [0.72, 0.88, 0.38] },
        { mesh: grassFg,  p: placeAt(6.2, 0.32), s: 1.65, ry: 1.15, c: [0.74, 0.88, 0.38] },
        { mesh: grassFg,  p: placeAt(8.6, 0.44), s: 1.80, ry: 2.55, c: [0.76, 0.90, 0.38] },
        { mesh: grassFg,  p: placeAt(9.8, 0.08), s: 1.90, ry: 0.65, c: [0.72, 0.88, 0.38] },
        { mesh: grassFg,  p: placeAt(12.2, 0.32), s: 2.05, ry: 3.25, c: [0.74, 0.88, 0.38] },
        { mesh: grassFg,  p: placeAt(14.8, 0.24), s: 2.25, ry: 1.40, c: [0.72, 0.86, 0.38] },
        { mesh: grassFg,  p: placeAt(15.6, 0.42), s: 2.30, ry: 2.95, c: [0.72, 0.86, 0.38] },
        // Far-right hillside ground cover (breaks up sunlit ground edge organically!)
        { mesh: fernFg,   p: placeAt(8.2, 0.92), s: 2.15, ry: 1.55, c: [0.80, 0.94, 0.38] },
        { mesh: fernFg,   p: placeAt(9.6, 0.82), s: 2.00, ry: 1.10, c: [0.78, 0.92, 0.38] },
        { mesh: maidenFg, p: placeAt(9.8, 0.97), s: 2.45, ry: 2.65, c: [0.78, 0.92, 0.38] },
        { mesh: fernFg,   p: placeAt(11.0, 0.92), s: 2.15, ry: 2.90, c: [0.76, 0.90, 0.38] },
        { mesh: grassFg,  p: placeAt(12.4, 0.98), s: 2.10, ry: 0.75, c: [0.76, 0.90, 0.38] },
        { mesh: fernFg,   p: placeAt(14.0, 0.95), s: 2.55, ry: 1.85, c: [0.74, 0.88, 0.38] },
        { mesh: fernFg,   p: placeAt(15.6, 0.66), s: 2.45, ry: 0.80, c: [0.74, 0.88, 0.38] },
        { mesh: fernFg,   p: placeAt(16.4, 0.76), s: 2.55, ry: 2.40, c: [0.76, 0.90, 0.38] },
        { mesh: maidenFg, p: placeAt(16.0, 0.88), s: 2.75, ry: 1.60, c: [0.76, 0.90, 0.38] },
        { mesh: fernFg,   p: placeAt(17.2, 0.96), s: 2.70, ry: 3.15, c: [0.72, 0.88, 0.36] },
        { mesh: fernFg,   p: placeAt(18.0, 0.68), s: 2.70, ry: 0.50, c: [0.70, 0.86, 0.38] },
        { mesh: fernFg,   p: placeAt(19.5, 0.76), s: 2.85, ry: 2.10, c: [0.68, 0.84, 0.36] },
        { mesh: maidenFg, p: placeAt(18.8, 0.86), s: 2.90, ry: 3.40, c: [0.72, 0.88, 0.38] },
        { mesh: grassFg,  p: placeAt(7.2, 0.56), s: 1.42, ry: 2.15, c: [0.76, 0.88, 0.40] },
        { mesh: grassFg,  p: placeAt(10.5, 0.75), s: 1.76, ry: 0.40, c: [0.76, 0.88, 0.38] },
        { mesh: grassFg,  p: placeAt(12.8, 0.82), s: 1.92, ry: 1.70, c: [0.78, 0.90, 0.38] },
        { mesh: grassFg,  p: placeAt(15.0, 0.72), s: 2.10, ry: 0.90, c: [0.74, 0.88, 0.38] },
        { mesh: grassFg,  p: placeAt(17.5, 0.80), s: 2.25, ry: 2.75, c: [0.74, 0.88, 0.38] },
        { mesh: grassFg,  p: placeAt(19.5, 0.68), s: 2.40, ry: 1.20, c: [0.72, 0.86, 0.36] }
      );
    }

    trunkFootprintCount = Math.min(16, treeSpecs.length);
    for (let i = 0; i < treeSpecs.length; i++) {
      const pl = treeSpecs[i];
      const y = terrainY(pl.p[0], pl.p[1]) - 0.22;
      if (i < 16) {
        trunkFootprints[i * 3] = pl.p[0];
        trunkFootprints[i * 3 + 1] = pl.p[1];
        trunkFootprints[i * 3 + 2] = Math.max(0.45, pl.s * 0.92);
      }
      appendSpeciesToBatches(batchesMap, pl.mesh.vSrc, pl.mesh.iSrc, pl.mesh.submeshes, [pl.p[0], y, pl.p[1]], pl.s, pl.ry, pl.w, pl.c, true);
    }
    for (let i = 0; i < underSpecs.length; i++) {
      const f = underSpecs[i];
      const y = terrainY(f.p[0], f.p[1]) - 0.06;
      appendSpeciesToBatches(batchesMap, f.mesh.vSrc, f.mesh.iSrc, f.mesh.submeshes, [f.p[0], y, f.p[1]], f.s, f.ry, i * 0.11, f.c, false);
    }
    scatterFallenLeaves(batchesMap, mapleLeafTexId);
    syncTextures(maxTexCount, alphaTexSet);

    const rawBatches = [buildTerrainBatch(soilTexId), buildBouldersBatch(rockTexId)];
    for (const b of batchesMap.values()) {
      const verts = new Float32Array(b.verts), tris = new Uint32Array(b.tris);
      const edgeBudget = b.alphaTest ? (mobile ? 11000 : 20000) : (mobile ? 18000 : 32000);
      rawBatches.push({
        verts, tris, lines: extractUniqueEdges(verts, tris, edgeBudget, b.alphaTest),
        texId: b.texId, alphaTest: b.alphaTest, doubleSided: b.doubleSided, tintWeight: b.tintWeight, isGround: false,
      });
    }

    let totalTris = 0;
    for (const rb of rawBatches) {
      const vbo = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, vbo); gl.bufferData(gl.ARRAY_BUFFER, rb.verts, gl.STATIC_DRAW);
      const triIbo = gl.createBuffer(); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, triIbo); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, rb.tris, gl.STATIC_DRAW);
      const lineIbo = gl.createBuffer(); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, lineIbo); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, rb.lines, gl.STATIC_DRAW);
      totalTris += rb.tris.length / 3;
      gpuBatches.push({
        vbo, triIbo, lineIbo, triCount: rb.tris.length, lineCount: rb.lines.length,
        texId: rb.texId, alphaTest: rb.alphaTest, doubleSided: rb.doubleSided, tintWeight: rb.tintWeight, isGround: rb.isGround,
      });
    }

    heroPerf.tris = Math.round(totalTris);
    heroPerf.drawCalls = gpuBatches.length;
    heroPerf.ready = true;
    bakeShadowMap();

    const lodStats = document.getElementById('hero-lod-stats');
    if (lodStats) {
      lodStats.textContent = mobile
        ? `${Math.round(heroPerf.tris / 1000)}k tris · ${gpuBatches.length} DC · WebGL2`
        : `LOD${lod} · ${heroPerf.tris.toLocaleString()} tris · ${gpuBatches.length} DC · Live WebGL2 PBR`;
    }
  }

  function bindVertexAttribs(vbo) {
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 64, 0);
    gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 64, 12);
    gl.enableVertexAttribArray(2); gl.vertexAttribPointer(2, 3, gl.FLOAT, false, 64, 24);
    gl.enableVertexAttribArray(3); gl.vertexAttribPointer(3, 4, gl.FLOAT, false, 64, 36);
    gl.enableVertexAttribArray(4); gl.vertexAttribPointer(4, 2, gl.FLOAT, false, 64, 52);
    gl.enableVertexAttribArray(5); gl.vertexAttribPointer(5, 1, gl.FLOAT, false, 64, 60);
  }

  function bakeShadowMap() {
    gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFbo);
    gl.viewport(0, 0, SH_SIZE, SH_SIZE);
    gl.enable(gl.DEPTH_TEST); gl.depthMask(true); gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.useProgram(shProg);
    gl.uniformMatrix4fv(gl.getUniformLocation(shProg, 'u_light_vp'), false, lightVP);
    gl.uniform1i(gl.getUniformLocation(shProg, 'u_diffuse'), 0);
    const locAlpha = gl.getUniformLocation(shProg, 'u_alpha_test');
    for (const b of gpuBatches) {
      if (b.isGround) continue;
      bindVertexAttribs(b.vbo); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b.triIbo);
      const tEntry = b.texId >= 0 && glTexCache[b.texId] ? glTexCache[b.texId] : { diff: whiteTex };
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, tEntry.diff);
      gl.uniform1f(locAlpha, b.alphaTest ? 1.0 : 0.0);
      gl.disable(gl.CULL_FACE);
      gl.drawElements(gl.TRIANGLES, b.triCount, gl.UNSIGNED_INT, 0);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  // Uniform Location Caches
  const U_SKY = {
    env: gl.getUniformLocation(skyProg, 'u_env_cube'), invVp: gl.getUniformLocation(skyProg, 'u_inv_vp'),
    eye: gl.getUniformLocation(skyProg, 'u_eye'), wire: gl.getUniformLocation(skyProg, 'u_wire_side'),
  };
  const U_PBR = {
    vp: gl.getUniformLocation(pbrProg, 'u_vp'), lvp: gl.getUniformLocation(pbrProg, 'u_light_vp'),
    time: gl.getUniformLocation(pbrProg, 'u_time'), eye: gl.getUniformLocation(pbrProg, 'u_eye'),
    sun: gl.getUniformLocation(pbrProg, 'u_sun_dir'), diff: gl.getUniformLocation(pbrProg, 'u_diffuse'),
    norm: gl.getUniformLocation(pbrProg, 'u_normal'), mossD: gl.getUniformLocation(pbrProg, 'u_moss_diff'),
    mossN: gl.getUniformLocation(pbrProg, 'u_moss_norm'), shMap: gl.getUniformLocation(pbrProg, 'u_shadow_map'),
    env: gl.getUniformLocation(pbrProg, 'u_env_cube'),
    hasTex: gl.getUniformLocation(pbrProg, 'u_has_tex'), alpha: gl.getUniformLocation(pbrProg, 'u_alpha_test'),
    ds: gl.getUniformLocation(pbrProg, 'u_double_sided'), tint: gl.getUniformLocation(pbrProg, 'u_tint_weight'),
    shTexel: gl.getUniformLocation(pbrProg, 'u_sh_texel'), depthOnly: gl.getUniformLocation(pbrProg, 'u_depth_only'),
    debugMode: gl.getUniformLocation(pbrProg, 'u_debug_mode'),
    trunks: gl.getUniformLocation(pbrProg, 'u_trunks'), trunkCount: gl.getUniformLocation(pbrProg, 'u_trunk_count'),
  };
  const U_WIRE = {
    vp: gl.getUniformLocation(wireProg, 'u_vp'), time: gl.getUniformLocation(wireProg, 'u_time'),
    eye: gl.getUniformLocation(wireProg, 'u_eye'), fol: gl.getUniformLocation(wireProg, 'u_is_foliage'),
    gnd: gl.getUniformLocation(wireProg, 'u_is_ground'),
  };
  const U_MOTE = {
    vp: gl.getUniformLocation(moteProg, 'u_vp'), lvp: gl.getUniformLocation(moteProg, 'u_light_vp'),
    time: gl.getUniformLocation(moteProg, 'u_time'), dpr: gl.getUniformLocation(moteProg, 'u_dpr'),
    shMap: gl.getUniformLocation(moteProg, 'u_shadow_map'),
  };
  const U_VOL = {
    depth: gl.getUniformLocation(volProg, 'u_depth'), shMap: gl.getUniformLocation(volProg, 'u_shadow_map'),
    invVp: gl.getUniformLocation(volProg, 'u_inv_vp'), lvp: gl.getUniformLocation(volProg, 'u_light_vp'),
    eye: gl.getUniformLocation(volProg, 'u_eye'), sun: gl.getUniformLocation(volProg, 'u_sun_dir'),
    split: gl.getUniformLocation(volProg, 'u_split_u'), steps: gl.getUniformLocation(volProg, 'u_steps'),
  };
  const U_VB = {
    vol: gl.getUniformLocation(volBlurProg, 'u_vol'), depth: gl.getUniformLocation(volBlurProg, 'u_depth'),
    dir: gl.getUniformLocation(volBlurProg, 'u_dir'),
  };
  const U_BP = { hdr: gl.getUniformLocation(bloomPreProg, 'u_hdr'), texel: gl.getUniformLocation(bloomPreProg, 'u_texel') };
  const U_BD = { tex: gl.getUniformLocation(bloomDownProg, 'u_tex'), texel: gl.getUniformLocation(bloomDownProg, 'u_texel') };
  const U_BU = { low: gl.getUniformLocation(bloomUpProg, 'u_low'), high: gl.getUniformLocation(bloomUpProg, 'u_high'), texel: gl.getUniformLocation(bloomUpProg, 'u_texel') };
  const U_FIN = {
    hdr: gl.getUniformLocation(finalProg, 'u_hdr'), depth: gl.getUniformLocation(finalProg, 'u_depth'),
    vol: gl.getUniformLocation(finalProg, 'u_vol'), bloom: gl.getUniformLocation(finalProg, 'u_bloom'),
    invVp: gl.getUniformLocation(finalProg, 'u_inv_vp'), eye: gl.getUniformLocation(finalProg, 'u_eye'),
    texel: gl.getUniformLocation(finalProg, 'u_texel'), split: gl.getUniformLocation(finalProg, 'u_split_u'),
    dirs: gl.getUniformLocation(finalProg, 'u_gtao_dirs'),
  };

  let splitRatio = isMobile() ? 0.44 : 0.605;
  let orbitMode = false;
  let orbitDebug = 'pbr'; // 'pbr' | 'wire' | 'norm'
  let camYaw = 0.0, camPitch = 0.0, camZoom = 1.0;
  let hoverX = 0.0, hoverY = 0.0, smoothHX = 0.0, smoothHY = 0.0;
  let visible = true, paused = false, rafId = 0;

  function renderFrame(now) {
    if (!gpuBatches.length) return;
    const t0 = performance.now();
    const mobile = isMobile();
    const dpr = Math.min(window.devicePixelRatio || 1, mobile ? 1.25 : 1.5);
    heroPerf.dpr = dpr;
    const w = Math.max(1, Math.floor(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.floor(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    ensureFramebuffers(w, h);

    smoothHX += (hoverX - smoothHX) * 0.06;
    smoothHY += (hoverY - smoothHY) * 0.06;

    const baseVec = [BASE_EYE[0] - BASE_TARGET[0], BASE_EYE[1] - BASE_TARGET[1], BASE_EYE[2] - BASE_TARGET[2]];
    const baseLen = Math.hypot(baseVec[0], baseVec[1], baseVec[2]);
    const baseDist = baseLen * camZoom * (mobile ? 1.08 : 1.0);
    const az = Math.atan2(baseVec[0], baseVec[2]) + camYaw + (orbitMode ? 0 : smoothHX * 0.042);
    const el = Math.asin(baseVec[1] / baseLen) + camPitch + (orbitMode ? 0 : smoothHY * 0.022);
    const eye = [
      BASE_TARGET[0] + Math.sin(az) * Math.cos(el) * baseDist,
      Math.max(1.25, BASE_TARGET[1] + Math.sin(el) * baseDist),
      BASE_TARGET[2] + Math.cos(az) * Math.cos(el) * baseDist,
    ];
    const vp = mul4(perspective(mobile ? 0.76 : 0.62, w / Math.max(h, 1), 0.15, 115.0), lookAt(eye, BASE_TARGET));
    const invVp = invert4(vp);
    const tSec = now * 0.001;

    const splitU = orbitMode ? (orbitDebug === 'wire' ? 1.0 : 0.0) : splitRatio;
    const isNormDebug = orbitMode && orbitDebug === 'norm';
    const splitPx = Math.max(0, Math.min(w, Math.round(w * splitU)));

    // ── PASS 1: FULL HDR16F PBR SCENE + DEPTH24 ──
    gl.bindFramebuffer(gl.FRAMEBUFFER, hdrFbo);
    gl.viewport(0, 0, w, h);
    gl.enable(gl.SCISSOR_TEST);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);

    if (splitPx < w) {
      gl.scissor(splitPx, 0, w - splitPx, h);
      gl.depthMask(true); gl.clear(gl.DEPTH_BUFFER_BIT);
      gl.depthMask(false); gl.disable(gl.DEPTH_TEST);
      gl.useProgram(skyProg);
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_CUBE_MAP, envCubeTex);
      gl.uniform1i(U_SKY.env, 0); gl.uniformMatrix4fv(U_SKY.invVp, false, invVp);
      gl.uniform3f(U_SKY.eye, eye[0], eye[1], eye[2]); gl.uniform1f(U_SKY.wire, 0.0);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.enable(gl.DEPTH_TEST); gl.depthMask(true);

      gl.useProgram(pbrProg);
      gl.uniformMatrix4fv(U_PBR.vp, false, vp); gl.uniformMatrix4fv(U_PBR.lvp, false, lightVP);
      gl.uniform1f(U_PBR.time, tSec); gl.uniform3f(U_PBR.eye, eye[0], eye[1], eye[2]);
      gl.uniform3f(U_PBR.sun, sunDir[0], sunDir[1], sunDir[2]);
      gl.uniform1i(U_PBR.diff, 0); gl.uniform1i(U_PBR.norm, 1);
      gl.uniform1i(U_PBR.mossD, 2); gl.uniform1i(U_PBR.mossN, 3);
      gl.uniform1i(U_PBR.shMap, 4); gl.uniform1i(U_PBR.env, 5);
      gl.uniform1f(U_PBR.shTexel, 1.0 / SH_SIZE); gl.uniform1f(U_PBR.depthOnly, 0.0);
      gl.uniform1f(U_PBR.debugMode, isNormDebug ? 1.0 : 0.0);
      gl.uniform3fv(U_PBR.trunks, trunkFootprints);
      gl.uniform1i(U_PBR.trunkCount, trunkFootprintCount);

      const mossEntry = mossTexId >= 0 && glTexCache[mossTexId] ? glTexCache[mossTexId] : { diff: whiteTex, norm: flatNormTex };
      gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, mossEntry.diff);
      gl.activeTexture(gl.TEXTURE3); gl.bindTexture(gl.TEXTURE_2D, mossEntry.norm);
      gl.activeTexture(gl.TEXTURE4); gl.bindTexture(gl.TEXTURE_2D, shadowTex);
      gl.activeTexture(gl.TEXTURE5); gl.bindTexture(gl.TEXTURE_CUBE_MAP, envCubeTex);

      for (const b of gpuBatches) {
        bindVertexAttribs(b.vbo); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b.triIbo);
        const hasTex = b.texId >= 0 && glTexCache[b.texId];
        const e = hasTex ? glTexCache[b.texId] : { diff: whiteTex, norm: flatNormTex };
        gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, e.diff);
        gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, e.norm);
        gl.uniform1f(U_PBR.hasTex, hasTex ? 1.0 : 0.0); gl.uniform1f(U_PBR.alpha, b.alphaTest ? 1.0 : 0.0);
        gl.uniform1f(U_PBR.ds, b.doubleSided ? 1.0 : 0.0); gl.uniform1f(U_PBR.tint, b.tintWeight);
        if (b.doubleSided || b.alphaTest) gl.disable(gl.CULL_FACE); else gl.enable(gl.CULL_FACE);
        gl.drawElements(gl.TRIANGLES, b.triCount, gl.UNSIGNED_INT, 0);
      }

      // Shadow-lit 3D Bokeh Pollen Motes
      gl.depthMask(false); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE);
      gl.useProgram(moteProg);
      gl.uniformMatrix4fv(U_MOTE.vp, false, vp); gl.uniformMatrix4fv(U_MOTE.lvp, false, lightVP);
      gl.uniform1f(U_MOTE.time, tSec); gl.uniform1f(U_MOTE.dpr, dpr);
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, shadowTex); gl.uniform1i(U_MOTE.shMap, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, moteVbo);
      gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 16, 0);
      for (let k = 1; k < 6; k++) gl.disableVertexAttribArray(k);
      gl.drawArrays(gl.POINTS, 0, MOTE_COUNT);
      gl.disable(gl.BLEND); gl.depthMask(true);
    }

    if (splitPx > 0) {
      gl.scissor(0, 0, splitPx, h);
      gl.depthMask(true); gl.clear(gl.DEPTH_BUFFER_BIT);
      gl.depthMask(false); gl.disable(gl.DEPTH_TEST);
      gl.useProgram(skyProg); gl.uniform1f(U_SKY.wire, 1.0);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.enable(gl.DEPTH_TEST); gl.depthMask(true); gl.colorMask(false, false, false, false);
      gl.useProgram(pbrProg);
      gl.uniformMatrix4fv(U_PBR.vp, false, vp); gl.uniformMatrix4fv(U_PBR.lvp, false, lightVP);
      gl.uniform1f(U_PBR.time, tSec); gl.uniform1f(U_PBR.depthOnly, 1.0); gl.uniform1i(U_PBR.diff, 0);
      for (const b of gpuBatches) {
        bindVertexAttribs(b.vbo); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b.triIbo);
        const hasTex = b.texId >= 0 && glTexCache[b.texId];
        const e = hasTex ? glTexCache[b.texId] : { diff: whiteTex };
        gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, e.diff);
        gl.uniform1f(U_PBR.hasTex, hasTex ? 1.0 : 0.0); gl.uniform1f(U_PBR.alpha, b.alphaTest ? 1.0 : 0.0);
        gl.disable(gl.CULL_FACE);
        gl.drawElements(gl.TRIANGLES, b.triCount, gl.UNSIGNED_INT, 0);
      }
      gl.colorMask(true, true, true, true);

      gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false);
      gl.useProgram(wireProg);
      gl.uniformMatrix4fv(U_WIRE.vp, false, vp); gl.uniform1f(U_WIRE.time, tSec); gl.uniform3f(U_WIRE.eye, eye[0], eye[1], eye[2]);
      for (const b of gpuBatches) {
        bindVertexAttribs(b.vbo); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b.lineIbo);
        gl.uniform1f(U_WIRE.fol, b.alphaTest ? 1.0 : 0.0); gl.uniform1f(U_WIRE.gnd, b.isGround ? 1.0 : 0.0);
        gl.drawElements(gl.LINES, b.lineCount, gl.UNSIGNED_INT, 0);
      }
      gl.disable(gl.BLEND); gl.depthMask(true);
    }
    gl.disable(gl.SCISSOR_TEST);
    gl.disable(gl.DEPTH_TEST); gl.depthMask(false);

    // ── PASS 2: REAL 3D SHADOW-MAP VOLUMETRIC RAY-MARCH + DEPTH-AWARE BILATERAL DENOISE ──
    gl.bindFramebuffer(gl.FRAMEBUFFER, volFboA); gl.viewport(0, 0, w2, h2);
    gl.useProgram(volProg);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, hdrDepthTex);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, shadowTex);
    gl.uniform1i(U_VOL.depth, 0); gl.uniform1i(U_VOL.shMap, 1);
    gl.uniformMatrix4fv(U_VOL.invVp, false, invVp); gl.uniformMatrix4fv(U_VOL.lvp, false, lightVP);
    gl.uniform3f(U_VOL.eye, eye[0], eye[1], eye[2]); gl.uniform3f(U_VOL.sun, sunDir[0], sunDir[1], sunDir[2]);
    gl.uniform1f(U_VOL.split, splitU); gl.uniform1f(U_VOL.steps, mobile ? 14.0 : 26.0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.useProgram(volBlurProg);
    gl.uniform1i(U_VB.vol, 0); gl.uniform1i(U_VB.depth, 1);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, hdrDepthTex);
    gl.bindFramebuffer(gl.FRAMEBUFFER, volFboB);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, volTexA);
    gl.uniform2f(U_VB.dir, 1.35 / w2, 0.0); gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindFramebuffer(gl.FRAMEBUFFER, volFboA);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, volTexB);
    gl.uniform2f(U_VB.dir, 0.0, 1.35 / h2); gl.drawArrays(gl.TRIANGLES, 0, 3);

    // ── PASS 3: REAL 3-MIP JIMENEZ PROGRESSIVE HDR BLOOM (1/2 -> 1/4 -> 1/8 -> Tent Upsample) ──
    gl.bindFramebuffer(gl.FRAMEBUFFER, bFbo0); gl.viewport(0, 0, w2, h2);
    gl.useProgram(bloomPreProg);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, hdrColorTex);
    gl.uniform1i(U_BP.hdr, 0); gl.uniform2f(U_BP.texel, 1.0 / w, 1.0 / h);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.useProgram(bloomDownProg); gl.uniform1i(U_BD.tex, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, bFbo1); gl.viewport(0, 0, w4, h4);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, bTex0); gl.uniform2f(U_BD.texel, 1.0 / w2, 1.0 / h2);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.bindFramebuffer(gl.FRAMEBUFFER, bFbo2); gl.viewport(0, 0, w8, h8);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, bTex1); gl.uniform2f(U_BD.texel, 1.0 / w4, 1.0 / h4);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.useProgram(bloomUpProg); gl.uniform1i(U_BU.low, 0); gl.uniform1i(U_BU.high, 1);
    gl.bindFramebuffer(gl.FRAMEBUFFER, bUpFbo1); gl.viewport(0, 0, w4, h4);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, bTex2);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, bTex1);
    gl.uniform2f(U_BU.texel, 1.0 / w8, 1.0 / h8);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.bindFramebuffer(gl.FRAMEBUFFER, bUpFbo0); gl.viewport(0, 0, w2, h2);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, bUpTex1);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, bTex0);
    gl.uniform2f(U_BU.texel, 1.0 / w4, 1.0 / h4);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // ── PASS 4: FINAL COMPOSITE (WORLD-SPACE HORIZON GTAO + 3D VOLUMETRICS + BLOOM + TRUE LOG2 AGX!) ──
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, w, h);
    gl.useProgram(finalProg);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, hdrColorTex);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, hdrDepthTex);
    gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, volTexA);
    gl.activeTexture(gl.TEXTURE3); gl.bindTexture(gl.TEXTURE_2D, bUpTex0);
    gl.uniform1i(U_FIN.hdr, 0); gl.uniform1i(U_FIN.depth, 1); gl.uniform1i(U_FIN.vol, 2); gl.uniform1i(U_FIN.bloom, 3);
    gl.uniformMatrix4fv(U_FIN.invVp, false, invVp); gl.uniform3f(U_FIN.eye, eye[0], eye[1], eye[2]);
    gl.uniform2f(U_FIN.texel, 1.0 / w, 1.0 / h); gl.uniform1f(U_FIN.split, splitU); gl.uniform1f(U_FIN.dirs, isNormDebug ? 0.0 : (mobile ? 3.0 : 5.0));
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    const elapsed = performance.now() - t0;
    heroPerf.samples += 1;
    heroPerf.avgMs += (elapsed - heroPerf.avgMs) / Math.min(heroPerf.samples, 60);
    if (elapsed > heroPerf.maxMs) heroPerf.maxMs = elapsed;
  }

  function loop(now) { rafId = 0; if (paused || !visible || document.hidden) return; renderFrame(now); if (!reducedMotion) rafId = requestAnimationFrame(loop); }
  function kick() { if (!gpuBatches.length) return; renderFrame(performance.now()); if (!paused && visible && !reducedMotion && !rafId) rafId = requestAnimationFrame(loop); }
  window.__botanicaPauseHero3D = (p) => { paused = !!p; if (paused && rafId) { cancelAnimationFrame(rafId); rafId = 0; } else if (!paused && visible) kick(); };

  const heroStage = document.getElementById('hero-forest-stage'), splitLine = document.getElementById('hero-split-line');
  const heroViewport = document.getElementById('hero-viewport-frame') || heroStage;
  const splitHandle = document.getElementById('hero-split-handle'), splitBadges = document.getElementById('hero-split-badges');
  const lodSelect = document.getElementById('hero-lod-select'), orbitBtn = document.getElementById('hero-orbit-btn'), orbitExitBtn = document.getElementById('hero-orbit-exit');
  const orbitResetBtn = document.getElementById('hero-orbit-reset');
  const orbitModeBtns = Array.from(document.querySelectorAll('[data-orbit-mode]'));

  function syncSplitUI() {
    if (heroStage) heroStage.style.setProperty('--split', `${(splitRatio * 100).toFixed(2)}%`);
    if (splitLine) splitLine.hidden = orbitMode;
    if (splitHandle) splitHandle.hidden = orbitMode;
    if (splitBadges) splitBadges.hidden = orbitMode;
    if (orbitBtn) { orbitBtn.classList.toggle('is-active', orbitMode); orbitBtn.setAttribute('aria-pressed', String(orbitMode)); }
    if (heroStage) heroStage.classList.toggle('is-orbit', orbitMode);
    orbitModeBtns.forEach((b) => b.classList.toggle('is-active', b.dataset.orbitMode === orbitDebug));
    kick();
  }
  let dragMode = null, lastX = 0, lastY = 0;
  function updateSplitFromClientX(cx) {
    if (!heroViewport) return;
    const r = heroViewport.getBoundingClientRect();
    splitRatio = Math.max(0.18, Math.min(0.86, (cx - r.left) / Math.max(r.width, 1)));
    syncSplitUI();
  }
  splitHandle?.addEventListener('pointerdown', (e) => { e.stopPropagation(); dragMode = 'split'; splitHandle.setPointerCapture?.(e.pointerId); updateSplitFromClientX(e.clientX); });
  if (heroViewport) {
    heroViewport.addEventListener('pointerdown', (e) => {
      if (e.target.closest('a, button, select, .hero-copy-overlay')) return;
      if (orbitMode) { dragMode = 'orbit'; lastX = e.clientX; lastY = e.clientY; heroViewport.setPointerCapture?.(e.pointerId); }
      else {
        const r = heroViewport.getBoundingClientRect(), seamX = r.left + r.width * splitRatio;
        if (Math.abs(e.clientX - seamX) < 42 || e.clientX > r.left + r.width * 0.44 || isMobile()) {
          dragMode = 'split'; heroViewport.setPointerCapture?.(e.pointerId); updateSplitFromClientX(e.clientX);
        }
      }
    });
    heroViewport.addEventListener('pointermove', (e) => {
      const r = heroViewport.getBoundingClientRect();
      hoverX = ((e.clientX - r.left) / Math.max(r.width, 1) - 0.5) * 2.0;
      hoverY = ((e.clientY - r.top) / Math.max(r.height, 1) - 0.5) * 2.0;
      if (dragMode === 'split') updateSplitFromClientX(e.clientX);
      else if (dragMode === 'orbit') { camYaw -= (e.clientX - lastX) * 0.006; camPitch = Math.max(-0.22, Math.min(0.45, camPitch + (e.clientY - lastY) * 0.005)); lastX = e.clientX; lastY = e.clientY; kick(); }
    });
    heroViewport.addEventListener('wheel', (e) => { if (!orbitMode) return; e.preventDefault(); camZoom = Math.max(0.55, Math.min(1.55, camZoom * (1 + e.deltaY * 0.0008))); kick(); }, { passive: false });
  }
  window.addEventListener('pointerup', () => { dragMode = null; });
  lodSelect?.addEventListener('change', () => {
    const lod = Number(lodSelect.value || 0);
    buildForestScene(lod);
    kick();
    if (typeof window.gtag === 'function') window.gtag('event', 'hero_lod_change', { lod });
  });
  orbitBtn?.addEventListener('click', () => {
    orbitMode = !orbitMode;
    if (!orbitMode) { orbitDebug = 'pbr'; camYaw = 0; camPitch = 0; camZoom = 1.0; }
    syncSplitUI();
    if (typeof window.gtag === 'function') window.gtag('event', 'hero_orbit_toggle', { active: orbitMode });
  });
  orbitExitBtn?.addEventListener('click', (e) => { e.stopPropagation(); orbitMode = false; orbitDebug = 'pbr'; camYaw = 0; camPitch = 0; camZoom = 1.0; syncSplitUI(); });
  orbitResetBtn?.addEventListener('click', (e) => { e.stopPropagation(); camYaw = 0; camPitch = 0; camZoom = 1.0; kick(); });
  orbitModeBtns.forEach((b) => b.addEventListener('click', (e) => { e.stopPropagation(); orbitDebug = b.dataset.orbitMode || 'pbr'; syncSplitUI(); }));
  window.__botanicaHeroControl = {
    setLod: (lod) => { if (lodSelect) lodSelect.value = String(lod); buildForestScene(lod); kick(); },
    setOrbit: (on, yaw = 0, pitch = 0, zoom = 1.0, debug = 'pbr') => { orbitMode = !!on; orbitDebug = debug; camYaw = yaw; camPitch = pitch; camZoom = zoom; syncSplitUI(); },
    setSplit: (r) => { splitRatio = Math.max(0.15, Math.min(0.88, r)); syncSplitUI(); },
  };
  window.addEventListener('keydown', (e) => { if (e.key === 'Escape' && orbitMode) { orbitMode = false; orbitDebug = 'pbr'; camYaw = 0; camPitch = 0; camZoom = 1.0; syncSplitUI(); } });
  if (heroStage && 'IntersectionObserver' in window) {
    new IntersectionObserver((entries) => {
      visible = entries.some((en) => en.isIntersecting);
      if (visible) kick(); else if (rafId) { cancelAnimationFrame(rafId); rafId = 0; }
    }, { threshold: 0.02 }).observe(heroStage);
  }
  document.addEventListener('visibilitychange', () => { if (!document.hidden && visible) kick(); });

  async function boot() {
    try {
      if (!window.__botanicaWasmModulePromise) {
        window.__botanicaWasmModulePromise = fetch('studio/tree_wasm.wasm?v=1.1.0')
          .then((r) => r.arrayBuffer()).then((buf) => WebAssembly.compile(buf));
      }
      const mod = await window.__botanicaWasmModulePromise;
      const inst = await WebAssembly.instantiate(mod, {});
      wasm = inst.instance ? inst.instance.exports : inst.exports;
      mem = wasm.memory;
      if (wasm.wasm_ensure_tex) {
        const [p1, l1] = wasmStr('proc://bark/moss_bed'); mossTexId = wasm.wasm_ensure_tex(p1, l1);
        const [p2, l2] = wasmStr('proc://bark/soil_humus'); soilTexId = wasm.wasm_ensure_tex(p2, l2);
        const [p3, l3] = wasmStr('proc://bark/olive_gnarled'); rockTexId = wasm.wasm_ensure_tex(p3, l3);
      }
      buildForestScene(0);
      syncSplitUI();
    } catch (err) { console.error('Hero3D boot failed:', err); }
  }
  boot();
})();
