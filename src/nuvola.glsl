// Copertina in glifi 3D: ologramma (3), globo (4), elica (5), città (6).
uniform vec2 u_res, u_mouse, u_click;
uniform vec3 u_cov;
uniform float u_time, u_change, u_real, u_wide, u_boost, u_wave, u_scale, u_mode;
uniform sampler2D u_art, u_prev;
uniform vec3 u_tinte[6];
out vec3 v_col;
flat out int v_id;
const int N = 200;
float hash(vec2 p) { vec3 q = fract(vec3(p.xyx) * .1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
vec3 brace(float l) { // dal buio alla luce lungo le cinque tinte del tema
  vec3 a = mix(u_tinte[0], u_tinte[1], smoothstep(0., .32, l));
  a = mix(a, u_tinte[2], smoothstep(.28, .58, l));
  a = mix(a, u_tinte[3], smoothstep(.55, .80, l));
  return mix(a, u_tinte[4], smoothstep(.78, 1., l));
}
void main() {
  vec2 cell = vec2(float(gl_VertexID % N), float(gl_VertexID / N)), uv = (cell + .5) / float(N);
  bool globe = u_mode > 3.5 && u_mode < 4.5;
  bool helix = u_mode >= 4.5 && u_mode < 5.5;
  bool city = u_mode >= 5.5;
  bool scene = globe || helix || city;
  int id = gl_VertexID;
  float t = 0., angle = 0., light = 1.;
  vec2 block = vec2(0.);
  if (globe) {
    if (id < 32000) {
      uv = (vec2(float(id % 200), float(id / 200)) + .5) / vec2(200., 160.);
      uv.y = acos(1. - 2. * uv.y) / 3.14159265;
    } else {
      uv = vec2(fract(float(id - 32000) / 4000.), .5);
    }
  } else if (helix) {
    t = id < 28000 ? (float((id % 14000) / 20) + .5) / 700.
                      : (float((id - 28000) / 400) + .5) / 30.;
    t = fract(t - u_time * .025);
    uv = vec2(id < 28000 ? float(id / 14000) * .6 + .2
                                         : float((id - 28000) % 80) / 79., t);
  } else if (city) {
    int b = min(id / 250, 143);
    block = vec2(float(b % 12), float(b / 12));
    uv = (block + .5) / 12.;
    if (id >= 36000) uv = (vec2(float((id - 36000) / 334), float(id % 334) * (12. / 334.)) + .5) / 12.;
  }
  float r = hash(cell), dist = length(uv - .5) * 1.25 + r * .22, front = u_change * 1.35;
  vec3 c = mix(textureLod(u_prev, uv, 1.5).rgb, textureLod(u_art, uv, 1.5).rgb, step(dist, front));
  float l = dot(c, vec3(.3, .59, .11)), k = smoothstep(.03, .86, l);
  if (helix) k = max(k, .42);
  if (globe) { // meridiani e paralleli: il pianeta si legge anche con le copertine scure
    bool grid = id >= 32000 || (id % 200) % 20 == 0 || (id / 200) % 16 == 8;
    k = max(k, grid ? .62 : .26);
  }
  if (city) k = max(k, .22);
  vec3 p = vec3(uv - .5, 0.);
  p.z = k * (.20 + .16 * u_boost) + .012 * sin(u_time * 1.3 + cell.x * .11 + cell.y * .07);
  if (globe) {
    if (id < 32000) {
      float latitude = uv.y * 3.14159265;
      angle = uv.x * 6.2831853 + u_time * .15;
      p = vec3(sin(latitude) * sin(angle), -cos(latitude), sin(latitude) * cos(angle));
      // La faccia lontana resta tenue: il rendering dei glifi è additivo.
      light = mix(.03, .72, smoothstep(-.15, .35, p.z));
      p *= .54 + k * .075;
    } else {
      float orbit = float((id - 32000) / 4000);
      angle = uv.x * 6.2831853 + u_time * (.11 + orbit * .035);
      float radius = .76 + orbit * .09 + (hash(cell + 7.) - .5) * .035;
      p = vec3(cos(angle) * radius, sin(angle) * radius * .28, sin(angle) * radius * .96);
      p.xy = mat2(.94, .342, -.342, .94) * p.xy;
      light = .10 + .16 * smoothstep(-.5, .5, p.z);
    }
  } else if (helix) {
    angle = t * 12.5663706 - u_time * .45;
    vec3 radial = vec3(cos(angle), 0., sin(angle));
    p = vec3(0., (t - .5) * 1.48, 0.);
    if (id < 28000) {
      float strand = id < 14000 ? 1. : -1.;
      float tube = float(id % 20) * .31415927;
      p += radial * (strand * .29 + cos(tube) * .024);
      p.y += sin(tube) * .024;
      light = .16 + .34 * smoothstep(-.25, .3, p.z);
    } else {
      float along = float((id - 28000) % 80) / 79.;
      float tube = float(((id - 28000) % 400) / 80) * 1.2566371;
      p += radial * ((along - .5) * .58);
      p += vec3(-sin(angle) * cos(tube), sin(tube), cos(angle) * cos(tube)) * .009;
      light = .20 + .35 * smoothstep(-.25, .3, p.z);
    }
    float giro = mix(.35, 1.38, u_wide); // a tutta finestra l'elica si sdraia
    p.xy = mat2(cos(giro), sin(giro), -sin(giro), cos(giro)) * p.xy;
    light *= smoothstep(0., .06, t) * (1. - smoothstep(.94, 1., t));
  } else if (city) {
    if (id < 36000) {
      int local = id % 250;
      float height = .12 + k * k * (.5 + .75 * hash(block + 9.));
      // Dodici piani di finestre e una griglia sul tetto rendono leggibile il volume.
      float edge = float(local % 16) * .25;
      vec2 rim = edge < 1. ? vec2(-1. + edge * 2., -1.)
               : edge < 2. ? vec2(1., -1. + (edge - 1.) * 2.)
               : edge < 3. ? vec2(1. - (edge - 2.) * 2., 1.)
                           : vec2(-1., 1. - (edge - 3.) * 2.);
      float level = float(local / 16) / 11.;
      if (local >= 192) {
        rim = vec2(float((local - 192) % 8) / 3.5 - 1., float((local - 192) / 8) / 3.5 - 1.);
        level = 1.;
      }
      p = vec3((block.x - 5.5) * .32 + rim.x * .11, 1.4 - height * level,
               .9 - mod(block.y * .38 - u_time * .16, 4.56) + rim.y * .10);
      light = mix(.7, 1.3, level) * (.75 + .25 * step(.35, r));
      // Le file si dissolvono ai bordi del percorso prima del riciclo.
      light *= smoothstep(-3.66, -3.1, p.z) * (1. - smoothstep(.5, .9, p.z));
    } else {
      bool crossStreet = id >= 38004;
      int local = id - (crossStreet ? 38004 : 36000);
      int road = local / 167;
      t = (float(local % 167) + .5) / 167.;
      float lane = float(road) - 6.;
      p = vec3(lane * .32, 1.405, .9 - mod(t * 4.56 - u_time * (.26 + .12 * mod(float(road), 2.)), 4.56));
      if (crossStreet) {
        p.x = -1.92 + mod(t * 3.84 + u_time * .18, 3.84);
        p.z = .9 - mod((float(road) + .5) * .38 - u_time * .16, 4.56);
      }
      light = (.25 + .75 * pow(.5 + .5 * sin(t * 125.6637), 8.))
              * smoothstep(-3.66, -3.1, p.z) * (1. - smoothstep(.5, .9, p.z));
      k = max(k, .65);
    }
  }
  // clic: onda che attraversa il rilievo
  p.z += .16 * exp(-pow((length(uv - u_click) - u_wave * 1.5) * 9., 2.)) * (1. - u_wave);
  // cambio brano: la nuvola esplode e si ricompone
  float shock = pow(1. - u_change, 2.) * smoothstep(0., .06, u_change + .02);
  vec3 dir = vec3(hash(cell + 1.), hash(cell + 2.), hash(cell + 3.)) - .5;
  p += dir * shock * 1.6;
  float sw = u_boost * (scene ? .12 : (r - .3) * 1.4), ca = cos(sw), sa = sin(sw);
  p.xy = mat2(ca, sa, -sa, ca) * p.xy * (1. + u_boost * .12);
  float ay = sin(u_time * .33) * .75 + u_mouse.x * .7, ax = -.50 + sin(u_time * .21) * .16 + u_mouse.y * .5;
  if (scene) {
    ay = u_mouse.x * .28;
    ax = (city ? -.55 : -.10) + u_mouse.y * .18;
  }
  p.xz = mat2(cos(ay), sin(ay), -sin(ay), cos(ay)) * p.xz;
  p.yz = mat2(cos(ax), sin(ax), -sin(ax), cos(ax)) * p.yz;
  float w = 1.9 - p.z, side = u_cov.z * mix(1.60, 1.38, u_wide);
  if (w <= .05) {
    gl_Position = vec4(2., 2., 2., 1.);
    gl_PointSize = 1.;
    v_col = vec3(0.);
    v_id = 4096;
    return;
  }
  vec2 centro = u_cov.xy + u_cov.z * vec2(.5, mix(.5, .42, u_wide));
  if (scene) { // a tutta finestra si misura sull'altezza: il terzo in basso è dei comandi
    side = mix(u_cov.z * (globe ? 1.15 : 1.35), u_res.y * (globe ? .86 : helix ? 1.75 : 1.55), u_wide);
    centro = mix(u_cov.xy + u_cov.z * .5, u_res * vec2(.5, city ? .27 : .325), u_wide);
  }
  vec2 px = centro + p.xy / w * side;
  gl_Position = vec4(px.x / u_res.x * 2. - 1., 1. - px.y / u_res.y * 2., 0., 1.);
  gl_PointSize = clamp(side / float(N) / w * (1.05 + k * .9), 1.5, 40.);
  if (scene) gl_PointSize = clamp(side / float(N) / w * (city ? 2.6 + k * 1.6 : helix ? 1.2 + k * .6 : 1.7 + k * .9), city ? 2.6 : 1.8, 24.);
  // le parti vicine scaldano di più: la profondità si legge anche dal colore
  vec3 a = brace(clamp(k + (scene ? .30 * smoothstep(city ? 3.4 : 2.3, city ? 1.2 : 1.35, w) : .10 * p.z), 0., 1.));
  float scan = exp(-pow((uv.y - fract(u_time * .16) * 1.3 + .15) * 22., 2.));
  v_col = mix(a, c * 1.3, max(u_real, .15)) * (.30 + .70 * k) * clamp(1.5 - .55 * w, .35, 1.) + mix(u_tinte[2], u_tinte[3], .6) * scan * .55;
  if (scene) {
    float depth = city ? clamp(pow(3.0 / w, 1.5), .15, 1.5) : clamp(pow(1.5 / w, 1.6), .08, 1.3);
    v_col = mix(a, c * 1.3, max(u_real, .15)) * (.65 + .35 * k) * depth * light * (1. + u_boost * .4);
    vec2 frame = abs((px - u_cov.xy) / u_cov.z - .5);
    v_col *= 1. - (1. - u_wide) * smoothstep(.46, .50, max(frame.x, frame.y));
  }
  float y = px.y / u_res.y;
  v_col *= 1. - u_wide * (city ? .97 : .90) * (city ? smoothstep(.42, .66, y) : smoothstep(.50, .84, y));
  int g = int(clamp(k, 0., .999) * 8.);
  v_id = g == 0 ? 4096 : g == 1 ? 65600 : g == 2 ? 332772 : g == 3 ? 15255086 : g == 4 ? 23385164 : g == 5 ? 15252014 : g == 6 ? 13199452 : 11512810;
}
