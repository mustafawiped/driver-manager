// GLSL for the die (components/dieRenderer.ts). Every block is a procedural floorplan: it is
// split into sub-blocks, each filled with what a real die shows under a microscope (memory
// arrays, rows of standard cells, datapath stripes, RF coils, capacitor plates). Coordinates
// are the die's own units, so a close-up shows finer structure instead of larger pixels.

export const VERTEX = `#version 300 es
// A unit box without its bottom, and which face the vertex is on: 0 top, 1 front, 2 back, 3 right, 4 left.
in vec4 corner;
in vec4 rect;
in vec2 rise;
in vec3 film;
in vec4 misc;
// Camera: point looked at and distance of the eye; sin and cos of yaw and pitch.
uniform vec4 uLook;
uniform vec4 uTurn;
// Window in pixels, then the centre of the free area; pixels per die unit.
uniform vec4 uView;
uniform float uScale;
out vec3 vP;
out vec2 vL;
flat out vec2 vS;
flat out vec2 vRise;
flat out vec3 vFilm;
flat out vec4 vMisc;
flat out float vFace;
void main() {
  vP = vec3(rect.xy + corner.xy * rect.zw, mix(rise.x, rise.y, corner.z));
  vL = corner.xy * rect.zw;
  vS = rect.zw;
  vRise = rise;
  vFilm = film;
  vMisc = misc;
  vFace = corner.w;
  vec3 d = vP - uLook.xyz;
  vec2 t = vec2(uTurn.y * d.x - uTurn.x * d.y, uTurn.x * d.x + uTurn.y * d.y);
  float w = (uLook.w - (t.y * uTurn.z + d.z * uTurn.w)) / uLook.w;
  vec2 s = uView.zw * w + vec2(t.x, t.y * uTurn.w - d.z * uTurn.z) * uScale;
  gl_Position = vec4(s.x / uView.x * 2.0 - w, w - s.y / uView.y * 2.0, 1.10526 * w - 0.42105, w);
}`;

export const FRAGMENT = `#version 300 es
precision highp float;
in vec3 vP;
in vec2 vL;
flat in vec2 vS;
flat in vec2 vRise;
flat in float vFace;
flat in vec3 vFilm;
// kind, seed, exposure, mark (0 none, 1 update, 2 fault, plus 4 when hovered)
flat in vec4 vMisc;
uniform vec2 uWorld;
uniform vec2 uLight;
// Device pixels per CSS pixel; how far a search got (0 to 1).
uniform float uDpr;
uniform float uProgress;
out vec4 color;

// Die units per device pixel here, set first thing in main().
float uPx;

float hash(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}

// How much of a pattern with this period survives at the current zoom.
float seen(float period) { return 1.0 - smoothstep(0.22, 0.5, uPx / period); }

float stripe(float x, float period, float fill) {
  float t = abs(fract(x / period) - 0.5) * period;
  float half_ = fill * period * 0.5;
  float aa = uPx * 0.75;
  float s = 1.0 - smoothstep(half_ - aa, half_ + aa, t);
  return mix(fill, s, seen(period));
}

// Rows of standard cells: runs of random length along each row.
float cells(vec2 l, float row, float seed) {
  float r = floor(l.y / row);
  float unit = row * (0.5 + 0.6 * hash(vec2(r, seed * 91.0)));
  float c = floor(l.x / unit + hash(vec2(r, seed)) * 9.0);
  float v = hash(vec2(c + seed * 57.0, r));
  float gap = stripe(l.y, row, 0.78);
  return mix(0.45, (0.12 + 0.88 * v) * gap, seen(row * 0.8));
}

float sram(vec2 l, vec2 s, float pitch) {
  float bits = stripe(l.x, pitch, 0.6) * (0.55 + 0.45 * stripe(l.y, pitch * 0.72, 0.6));
  float banks = stripe(l.x + pitch * 4.0, pitch * 8.0, 0.9) * stripe(l.y, pitch * 11.0, 0.94);
  float spine = smoothstep(0.0, uPx * 1.5, abs(l.x - s.x * 0.5) - min(s.x * 0.03, 1.6));
  return (0.3 + 0.75 * bits) * banks * mix(0.25, 1.0, spine);
}

float coil(vec2 l, vec2 s) {
  vec2 q = abs(l - s * 0.5);
  float d = max(max(q.x, q.y), (q.x + q.y) * 0.7071);
  float r = min(s.x, s.y) * 0.46;
  float period = max(r / 6.0, 1.6);
  float ring = stripe(d, period, 0.55);
  float inside = smoothstep(r * 0.28, r * 0.30, d) * (1.0 - smoothstep(r - uPx, r + uPx, d));
  return mix(0.16, 0.25 + 0.8 * ring, inside);
}

float plates(vec2 l, float seed) {
  float p = 5.0 + 3.0 * seed;
  return 0.5 + 0.45 * stripe(l.x, p, 0.86) * stripe(l.y, p, 0.86) - 0.18 * stripe(l.x + l.y, 1.3, 0.4);
}

// The floorplan: x is the height of the top layer (0 to 1), y the sub-block's own number.
vec2 floorplan(vec2 l, vec2 s, float kind, float seed) {
  vec2 o = vec2(0.0);
  vec2 b = s;
  float id = seed;
  float edge = 1e4;
  // Repeated units first: shader clusters on a display adapter.
  if (kind < 0.5) {
    vec2 n = max(floor(s / 26.0), vec2(1.0));
    b = s / n;
    vec2 k = floor(l / b);
    o = k * b;
    id = hash(vec2(seed * 13.0, mod(k.x, 2.0)));
    vec2 e = min(l - o, b - (l - o));
    edge = min(e.x, e.y);
    // Neighbours mirror each other, as repeated units do.
    if (mod(k.x, 2.0) > 0.5) l.x = 2.0 * o.x + b.x - l.x;
  }
  for (int i = 0; i < 5; i++) {
    float big = max(b.x, b.y);
    if (big < 11.0 || (i > 2 && hash(vec2(id, 7.7)) < 0.35)) break;
    float t = 0.28 + 0.44 * hash(vec2(id * 31.0, float(i)));
    vec2 q = l - o;
    if (b.x > b.y) {
      float at = b.x * t;
      edge = min(edge, abs(q.x - at));
      if (q.x < at) { b.x = at; id = hash(vec2(id, 1.3)); }
      else { o.x += at; b.x -= at; id = hash(vec2(id, 2.9)); }
    } else {
      float at = b.y * t;
      edge = min(edge, abs(q.y - at));
      if (q.y < at) { b.y = at; id = hash(vec2(id, 3.1)); }
      else { o.y += at; b.y -= at; id = hash(vec2(id, 4.7)); }
    }
  }
  vec2 q = l - o;
  float pick = hash(vec2(id, 9.1));
  // Radios carry coils, memory is mostly arrays, audio has capacitor plates.
  float coilShare = kind > 1.5 && kind < 2.5 ? 0.5 : 0.0;
  float plateShare = kind > 2.5 && kind < 3.5 ? 0.4 : 0.08;
  float sramShare = kind > 3.5 && kind < 4.5 ? 0.75 : 0.34;
  float v;
  if (pick < coilShare && min(b.x, b.y) > 9.0) v = coil(q, b);
  else if (pick < coilShare + plateShare) v = plates(q, id);
  else if (pick < coilShare + plateShare + sramShare) {
    // Arrays run along the longer side.
    v = b.x > b.y ? sram(q, b, 1.9 + 1.5 * fract(id * 7.0)) : sram(q.yx, b.yx, 1.9 + 1.5 * fract(id * 7.0));
  } else if (fract(id * 17.0) < 0.3) {
    v = 0.25 + 0.75 * stripe(q.x, 2.8, 0.55) * (0.6 + 0.4 * stripe(q.y, 9.0, 0.8));
  } else v = 0.6 * cells(q, 3.4, id) + 0.5 * cells(q.yx + 3.0, 1.1, id + 0.3);
  // Wiring that only a close-up resolves.
  v *= 0.82 + 0.36 * cells(q.yx * vec2(1.0, 1.3), 0.42, id + 0.6);
  // Streets between sub-blocks.
  v *= smoothstep(0.25, 0.25 + max(uPx, 0.3), edge);
  return vec2(v, id);
}

// Interference colour of an oxide film, by optical path (micrometres).
vec3 film(float path) { return 0.5 - 0.5 * cos(6.28318 * path / vec3(0.63, 0.53, 0.45)); }

// The wafer around the die: its neighbours, unlit, under a diffraction rainbow.
vec3 wafer(vec2 p) {
  vec2 pitch = uWorld + 46.0;
  vec2 q = p + 23.0;
  vec2 die = floor(q / pitch);
  vec2 l = q - die * pitch - 23.0;
  float inside = step(0.0, min(min(l.x, l.y), min(uWorld.x - l.x, uWorld.y - l.y)));
  float v = floorplan(clamp(l, vec2(0.0), uWorld) * 0.5, uWorld * 0.5, 1.0, 0.37).x;
  vec2 away = (p - uWorld * 0.5) / uWorld;
  float path = 0.75 + 0.85 * length(away - (uLight - 0.5) * 0.8) + 0.16 * away.x;
  // Mostly bare silicon grey; the rainbow is a tint in it, as on a wafer held to a lamp.
  vec3 sheen = mix(vec3(0.42, 0.43, 0.46), film(path), 0.42);
  vec3 c = sheen * (0.07 + 0.26 * v) * inside + vec3(0.016) * (1.0 - inside);
  return c * exp(-0.55 * dot(away, away)) * 0.72;
}

void main() {
  uPx = max(length(dFdx(vP.xy)), length(dFdy(vP.xy))) * 0.7 + 1e-4;
  vec2 p = vP.xy;
  vec2 uv = p / uWorld;
  float kind = vMisc.x;

  if (kind > 9.5) {
    color = vec4(wafer(p), 1.0);
    return;
  }

  // Walls: the metal layers, seen edge on.
  if (vFace > 0.5) {
    float z = vP.z - vRise.x;
    float tall = max(vRise.y - vRise.x, 0.01);
    float along = vFace < 2.5 ? vL.x : vL.y;
    uPx = max(length(vec2(dFdx(vP.z), dFdy(vP.z))), 1e-4);
    float layers = stripe(z, 4.0, 0.62);
    float vias = stripe(along, 5.0, 0.4) * stripe(z + 2.0, 8.0, 0.5);
    float face = vFace < 1.5 ? 1.0 : (vFace < 3.5 ? 0.55 : 0.75);
    vec3 c = kind > 8.5 ? vec3(0.10, 0.095, 0.10) : mix(vFilm * 0.42, vec3(0.62, 0.47, 0.25), 0.35 * vias);
    c *= (0.45 + 0.55 * layers) * face * (0.35 + 0.65 * z / tall);
    float mark = mod(vMisc.w, 4.0);
    if (mark > 1.5) c = mix(c, vec3(0.55, 0.12, 0.09) * face * (0.4 + 0.6 * layers), 0.75);
    if (kind < 8.5) c *= 0.35 + 0.9 * vMisc.z;
    color = vec4(c, 1.0);
    return;
  }

  // The substrate, with the ring of gold bond pads.
  if (kind > 8.5) {
    vec3 c = vec3(0.045, 0.043, 0.05);
    vec2 q = min(p, uWorld - p);
    float d = min(q.x, q.y);
    float along = q.y < q.x ? p.x : p.y;
    float len = q.y < q.x ? uWorld.x : uWorld.y;
    float n = floor((len - 32.0) / 15.0);
    float t = (along - 16.0) / ((len - 32.0) / n);
    float k = floor(t);
    vec2 e = vec2(abs(fract(t) - 0.5) * 15.0, abs(d - 6.5));
    float pad = (1.0 - smoothstep(4.0, 4.0 + uPx, e.x)) * (1.0 - smoothstep(3.0, 3.0 + uPx, e.y));
    pad *= step(0.0, t) * step(t, n);
    float probe = length(e - vec2(1.2, 0.6));
    float lit = 0.62 + 0.3 * hash(vec2(k, len)) + 0.5 * exp(-4.0 * dot(uv - uLight, uv - uLight));
    // Clockwise from the top left corner, the pads light up as a search gets further.
    float turn = q.y < q.x ? (p.y < uWorld.y * 0.5 ? p.x : 2.0 * uWorld.x + uWorld.y - p.x)
                           : (p.x > uWorld.x * 0.5 ? uWorld.x + p.y : 2.0 * (uWorld.x + uWorld.y) - p.y);
    lit *= turn / (2.0 * (uWorld.x + uWorld.y)) <= uProgress ? 1.25 : 0.14;
    vec3 gold = vec3(0.80, 0.61, 0.31) * lit * (1.0 - 0.35 * (1.0 - smoothstep(0.8, 1.6, probe)));
    float ring = 1.0 - smoothstep(0.4, 0.4 + uPx, abs(d - 12.0));
    color = vec4(mix(c + vec3(0.12, 0.10, 0.07) * ring, gold, pad), 1.0);
    return;
  }

  float seed = vMisc.y;
  float expo = vMisc.z;
  float mark = mod(vMisc.w, 4.0);
  float hover = step(3.5, vMisc.w);

  vec2 toward = normalize(uLight * uWorld - p + 0.001);
  float reach = max(uPx, 0.35);
  vec2 f = floorplan(vL, vS, kind, seed);
  float g = floorplan(clamp(vL - toward * reach, vec2(0.0), vS), vS, kind, seed).x;
  float relief = (f.x - g);

  // Film thickness differs by layer and sub-block, and shifts as the light moves.
  float tilt = dot(uv - uLight, vec2(0.16, 0.11));
  float path = 0.52 + 0.55 * f.y + 0.10 * f.x + tilt;
  vec3 sheen = film(path);
  vec3 c = mix(vFilm, vFilm * 0.55 + sheen * 0.62, 0.42);
  c = mix(c, c * c * 1.5, 0.35);
  c *= 0.30 + 0.92 * f.x;
  c += relief * vec3(0.42, 0.40, 0.36);

  // The microscope's lamp.
  vec2 away = (uv - uLight) * vec2(uWorld.x / uWorld.y, 1.0);
  c *= 0.82 + 0.55 * exp(-1.1 * dot(away, away));

  float grey = dot(c, vec3(0.3, 0.55, 0.15));
  if (mark > 1.5) c = mix(c, vec3(grey * 0.9, grey * 0.32, grey * 0.28), 0.8);
  else c = mix(vec3(grey), c, clamp(expo * 1.35, 0.0, 1.0));
  c *= expo + hover * 0.35;

  // A soft shoulder: bright metal goes pale before it goes neon.
  c = max(c, 0.0);
  float top = max(c.r, max(c.g, c.b));
  c = mix(c, vec3(top), smoothstep(0.7, 1.7, top) * 0.5);
  c = c * 1.32 / (0.52 + c);
  c = pow(c, vec3(1.18));

  // Outlines in CSS pixels: warm white for an update, red for a fault, white under the pointer.
  vec2 e = min(vL, vS - vL);
  float d = min(e.x, e.y) / (uPx * uDpr);
  float line = 1.0 - smoothstep(1.5, 2.0, d);
  if (mark > 0.5 && mark < 1.5) c = mix(c, vec3(1.0, 0.95, 0.80), line * smoothstep(0.7, 1.1, expo));
  if (mark > 1.5) c = mix(c, vec3(1.0, 0.36, 0.30), line);
  if (hover > 0.5) c = mix(c, vec3(1.0), 1.0 - smoothstep(2.0, 2.5, d));
  color = vec4(c, 1.0);
}`;
