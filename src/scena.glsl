// Sfondo e copertina in ASCII, tutto in una passata.
uniform vec2 u_org, u_res, u_mouse, u_click;
uniform vec3 u_cov;                 // angolo in alto a sinistra e lato, in pixel
uniform float u_time, u_change, u_prog, u_real, u_wide, u_scale, u_wave, u_has, u_list;
uniform float u_mode, u_boost, u_boot, u_pioggia, u_faville, u_giro, u_vetro;
uniform float u_ritratto, u_barra; // volto dell'artista; buio sotto alla barra in alto
uniform vec3 u_tinte[6];
#define OMBRA u_tinte[0]
#define BASE u_tinte[1]
#define MEDIO u_tinte[2]
#define CALDO u_tinte[3]
#define LUCE u_tinte[4]
#define FONDO u_tinte[5]
uniform sampler2D u_art, u_prev;
out vec4 o;

float hash(vec2 p) { vec3 q = fract(vec3(p.xyx) * .1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
float lum(vec3 c) { return dot(c, vec3(.3, .59, .11)); }
float glyph(int n, vec2 f) {
  vec2 i = floor((f * 2. - 1.) * 3.1 + 2.5);
  if (i.x < 0. || i.x > 4. || i.y < 0. || i.y > 4.) return 0.;
  return float((n >> int(i.x + 5. * i.y)) & 1);
}
int ramp(float l) {
  int k = int(clamp(l, 0., .999) * 9.);
  return k == 0 ? 0 : k == 1 ? 4096 : k == 2 ? 65600 : k == 3 ? 332772 : k == 4 ? 15255086 : k == 5 ? 23385164 : k == 6 ? 15252014 : k == 7 ? 13199452 : 11512810;
}
int rune(vec2 cell, float rate) { // segno a caso, simmetrico: sembra un alfabeto
  float t = floor(u_time * rate + hash(cell + 7.) * 9.);
  int a = int(hash(cell + t * 1.7) * 32767.), r = 0;
  for (int y = 0; y < 5; y++) { int b = (a >> (y * 3)) & 7; r |= (b | ((b & 2) << 2) | ((b & 1) << 4)) << (y * 5); }
  return r;
}
vec3 brace(float l) { // dal buio alla luce lungo le cinque tinte del tema
  vec3 a = mix(OMBRA, BASE, smoothstep(0., .32, l));
  a = mix(a, MEDIO, smoothstep(.28, .58, l));
  a = mix(a, CALDO, smoothstep(.55, .80, l));
  return mix(a, LUCE, smoothstep(.78, 1., l));
}
float scintille(vec2 p) { // tre strati di faville che salgono ondeggiando
  float v = 0.;
  for (float n = 0.; n < 3.; n++) {
    float s = (70. + 55. * n) * u_scale;
    vec2 g = p / s + vec2(n * 7.3, u_time * (.20 + .09 * n));
    vec2 cell = floor(g);
    float h = hash(cell + n * 31.);
    if (h < .62) continue; // cella senza favilla
    float life = .5 + .5 * sin(u_time * (.8 + 2. * h) + h * 40.);
    vec2 at = vec2(.5 + .28 * sin(u_time * .7 + h * 30.), .25 + .5 * hash(cell + 5.));
    float d = length(fract(g) - at) * s / u_scale;
    v += life * (exp(-d * d / (2.4 + 2.2 * n)) + .26 * exp(-d / (6. + 3. * n)));
  }
  return v;
}

mat2 spin(float a) { return mat2(cos(a), -sin(a), sin(a), cos(a)); }

// Tema di vetro: tre copie dell'album, sfocate fino a restare solo colore, che girano piano una sull'altra.
vec3 flusso(vec2 v) {
  float t = u_time * .055;
  vec3 c = vec3(0.);
  for (float i = 0.; i < 3.; i++) {
    vec2 w = v + .16 * vec2(sin(v.y * 3.1 + t * 2.3 + i * 2.), cos(v.x * 2.7 - t * 1.9 + i * 4.));
    w = spin(t * (1. - .8 * i) + i * 2.1) * w * (.42 + .20 * i) + .5 + .10 * vec2(sin(t * 1.7 + i * 3.), cos(t * 1.3 + i * 5.));
    vec3 k;
    if (u_has > 0.) {
      k = vec3(0.);
      for (int j = 0; j < 4; j++) {
        vec2 z = 1. - abs(1. - mod(w + .055 * vec2(float(j & 1) * 2. - 1., float(j >> 1) * 2. - 1.), 2.)); // a specchio: niente bordi
        vec3 ora = textureLod(u_art, z, 6.).rgb;
        k += (u_change < 1. ? mix(textureLod(u_prev, z, 6.).rgb, ora, u_change) : ora) * .25;
      }
    } else {
      float l = .5 + .5 * sin(w.x * 5. + w.y * 3. + i * 2.);
      k = mix(mix(OMBRA, BASE, l), MEDIO, smoothstep(.55, 1., .5 + .5 * sin(w.y * 6. - w.x * 2. + i))) * .9;
    }
    c = i < .5 ? k : mix(c, k, smoothstep(.25, .85, .5 + .5 * sin(v.x * 2.2 + v.y * 1.6 + t * 3. + i * 2.4)));
  }
  float l = lum(c);
  c = max(mix(vec3(l), c, 1.45), 0.);
  return c * .36 / (l + .13) * smoothstep(0., .05, l) + BASE * .07; // chiari e scuri si avvicinano: gli album neri prendono luce, sui bianchi il testo si legge
}

vec3 sfondo(vec2 p, vec2 q) {
  float s = 15. * u_scale;
  vec2 g = p / s, cell = floor(g), f = fract(g);
  float h = hash(vec2(cell.x, 3.)), sp = 2. + 5. * h;
  float y = fract((cell.y - u_time * sp) / (26. + 30. * h) + h * 9.);
  float trail = pow(y, 7.) * step(.45, hash(vec2(cell.x, 11.)));
  float destra = smoothstep(u_list, u_list + 90. * u_scale, p.x) * step(1., u_list);
  // niente pioggia dietro all'elenco: le righe si leggono
  float piove = trail * .55 * u_pioggia * (u_mode > 3.5 ? 1. - .8 * u_wide : u_mode < 2.5 ? 1. - u_wide : 1.) * (1. - destra * (1. - u_vetro));
  vec3 c = vec3(0.);
  if (piove > .001) c = brace(trail * .85) * glyph(rune(cell, 3.), f) * piove;
  // alone della copertina, molto sfocata
  // attorno a un volto l'alone parte da dove il volto si scioglie, e resta più basso
  float d = length(max(abs(q - mix(vec2(.5), vec2(.36, .34), u_ritratto)) - mix(vec2(.5), vec2(.30, .22), u_ritratto), 0.));
  vec3 a = textureLod(u_art, clamp(q, .08, .92), 6.).rgb;
  float al = lum(a);
  vec3 alone = mix(mix(BASE, MEDIO, .62) * .74, BASE * .84, smoothstep(0., .40, d)); // caldo vicino, freddo lontano
  c += mix(alone * (al * 1.2 + .15), a * alone * 1.6, .25) * exp(-d * 4.2) * mix(.44, .30, u_ritratto) * u_has * (1. - .7 * u_vetro);
  // orizzonte di brace dietro al titolo, a tutta finestra
  vec2 h2 = p / u_res - vec2(.5, .60);
  if (u_wide > 0. && u_vetro < 1.) c += mix(mix(MEDIO, CALDO, .40) * vec3(1., .85, .60), MEDIO * .82, smoothstep(0., .5, abs(h2.x))) * exp(-h2.y * h2.y * 60. - h2.x * h2.x * 5.) * .50 * u_wide * u_has * (1. - u_vetro);
  float su = smoothstep(.05, 1., p.y / u_res.y);
  if (u_faville > 0.) c += mix(mix(MEDIO, CALDO, .25), CALDO, su) * scintille(p) * (.55 + .45 * su) * 1.9 * u_faville;
  float comandi = (1. - destra) * smoothstep(0., .06, q.y - 1.);
  c *= mix((1. - .78 * destra) * (1. - .60 * comandi), .85, u_vetro);
  if (u_vetro > 0.) c += flusso((p - .5 * u_res) / u_res.y) * u_vetro;
  return c;
}

vec3 copertina(vec2 q) {
  float n = mix(mix(76., 132., u_wide), u_cov.z / (6.2 * u_scale), u_ritratto);
  vec2 cell = floor(q * n), f = fract(q * n), uv = (cell + .5) / n;
  float lod = max(0., log2(float(textureSize(u_art, 0).x) / n));
  float dep = lum(textureLod(u_art, uv, lod + 1.).rgb);
  uv = clamp(uv - u_mouse * (dep - .4) * .05, .002, .998);
  float r = hash(cell), dist = length(uv - .5) * 1.25 + r * .22, front = u_change * 1.35;
  vec3 col = textureLod(u_art, uv, lod).rgb;
  if (u_change < 1.) col = mix(textureLod(u_prev, uv, lod).rgb, col, step(dist, front));
  float edge = (1. - smoothstep(0., .16, abs(dist - front))) * step(u_change, .999);
  float l = pow(smoothstep(.03, .86, lum(col)), .72);
  float largo = lum(textureLod(u_art, uv, lod + 3.5).rgb);
  vec3 bagliore = mix(mix(BASE, MEDIO, .5) * .75, mix(MEDIO, CALDO, .7), largo) * largo * largo * .34; // la luce sborda intorno
  float ring = exp(-pow((length(q - u_click) - u_wave * 1.5) * 16., 2.)) * (1. - u_wave);
  float known = step(hash(cell + 41.), .80 + .20 * u_prog) * step(edge, .35) * step(ring, .5);
  vec3 tint = mix(brace(l), col * 1.35 + .05, .28);
  vec3 out_ = known > .5
    ? tint * glyph(ramp(l + ring * .3), f) + tint * l * .16 + bagliore
    : mix(BASE, CALDO, clamp(edge + ring, 0., 1.)) * glyph(rune(cell, 9.), f) * (.30 + edge * 1.2 + ring);
  if (u_real <= 0.) return out_;
  // versione vera, con gli stessi bordi in movimento
  vec2 e = q - u_mouse * (dep - .4) * .015;
  vec3 real = mix(texture(u_prev, e).rgb, texture(u_art, e).rgb, step(dist, front));
  return mix(out_, real, u_real);
}

// Geometrie decorative: il tempo arriva dalla regia, mai dal segnale audio.
vec3 scena(vec2 q) {
  vec2 c = q - .5;
  float radius = length(c), angle = atan(c.y, c.x);
  if (u_mode < .5) return copertina(q);
  if (u_mode < 1.5) {
    // Cilindro infinito: anelli in prospettiva e alfabeto sulle pareti.
    float z = -log(max(radius, .012)) * 3. + u_time * (.65 + u_boost);
    vec2 grid = vec2((angle / 6.283185 + .5) * 64., z * 7.);
    vec2 cell = floor(grid);
    float wall = glyph(rune(cell, 1.), fract(grid));
    float rail = pow(.5 + .5 * cos(angle * 16.), 28.);
    float hoop = pow(.5 + .5 * cos(z * 6.283185), 22.);
    vec3 tunnel = brace(.55 + .3 * hash(cell)) * (wall * .65 + hoop * .3 + rail * .2);
    tunnel *= smoothstep(.015, .14, radius) * (1. - smoothstep(.45, .71, radius));
    vec2 cover = c / .34 + .5;
    if (max(abs(c.x), abs(c.y)) < .16) tunnel = copertina(cover) * .85;
    return tunnel;
  }
  if (u_mode < 2.5) {
    // Il disco gira con il nastro vero: rallenta, frena e segue la mano.
    if (radius > .47) return vec3(0.);
    vec2 uv = spin(u_giro) * c / .94 + .5;
    vec3 disc = copertina(uv) * .85;
    float grooves = pow(.5 + .5 * cos(radius * 1250.), 10.);
    float reflection = pow(abs(cos(angle + .7)), 18.);
    disc += MEDIO * grooves * (.12 + reflection * .6);
    disc += CALDO * exp(-abs(radius - .465) * 800.);
    if (radius < .075) disc = brace(.5) * (.35 + glyph(rune(floor(uv * 80.), 0.), fract(uv * 80.)) * .4);
    if (radius < .018) disc = FONDO;
    // Braccio fisso sopra il disco.
    vec2 arm = c - vec2(.32, -.3);
    float needle = abs(arm.x + arm.y * .28);
    if (arm.y > 0. && arm.y < .38) disc += CALDO * (1. - smoothstep(.004, .009, needle));
    return disc;
  }
  return vec3(0.); // ologramma: lo disegna nuvola.glsl
}

void main() {
  vec2 p = vec2(gl_FragCoord.x - u_org.x, u_res.y - (gl_FragCoord.y - u_org.y));
  vec2 q = (p - u_cov.xy) / u_cov.z, c = q - .5;
  c /= 1. + dot(c, u_mouse) * .22;    // si inclina verso il puntatore
  c -= u_mouse * .012;
  vec2 t = c + .5;
  vec3 col = FONDO + sfondo(p, q);
  vec2 b = step(vec2(0.), t) * step(t, vec2(1.));
  // col vetro la copertina ha gli angoli tondi
  float giro = 22. * u_scale / u_cov.z;
  vec2 ang = abs(t - .5) - .5 + giro;
  float tondo = mix(1., clamp(.5 - (length(max(ang, 0.)) + min(max(ang.x, ang.y), 0.) - giro) * u_cov.z, 0., 1.), u_vetro * (1. - u_wide));
  // il volto dell'artista si scioglie nel buio prima delle canzoni e del nome
  float resta = mix(1., (1. - smoothstep(.62, .90, q.x)) * (1. - smoothstep(.42, .66, q.y)) * smoothstep(.02, .20, q.y), u_ritratto);
  tondo *= resta;
  vec3 fuori = col;
  if (resta > .002 && b.x * b.y > 0. && u_has > 0. && u_mode < 2.5) {
    // Strappi per fascia: un solo impulso in dissolvenza, limitato alla copertina.
    float shock = pow(1. - u_change, 2.);
    vec2 shard = floor(t * vec2(9., 18.));
    vec2 offset = vec2(hash(shard) - .5, hash(shard + 8.) - .5) * shock * .35;
    t += offset;
    t = spin(u_boost * .35 * sin(u_time * .5)) * (t - .5) / (1. + u_boost * .28) + .5;
    // Overdrive: la scena si piega in un caleidoscopio a sei specchi.
    vec2 k = t - .5;
    float ka = abs(mod(atan(k.y, k.x) + u_time * .25, 1.0471976) - .5235988) + u_time * .12;
    vec2 kale = .5 + vec2(cos(ka), sin(ka)) * length(k) * (.95 + .15 * sin(u_time * .8));
    t = mix(t, kale, smoothstep(.25, .75, u_boost));
    vec3 art = scena(t);
    if (shock > .001) art += mix(MEDIO, CALDO, .3) * scena(t + vec2(shock * .035, 0.)) * shock * .65;
    if (u_boost > 0.) {
      float radius = length(t - .5), angle = atan(t.y - .5, t.x - .5);
      float rings = pow(.5 + .5 * cos(radius * 65. - u_time * 2.), 24.);
      float segments = smoothstep(-.4, .4, sin(angle * 6. + u_time));
      art += CALDO * rings * segments * smoothstep(.22, .40, radius) * u_boost;
    }
    vec3 dietro = max(col - FONDO, 0.) * u_wide * (1. - u_real);
    col = mix(fuori, FONDO + art + dietro * mix(.8, .55, u_vetro), tondo);
  }
  col *= mix(.95 + .05 * sin(p.y * 3.14159 / (1.5 * u_scale)), 1., u_vetro);
  vec2 v = p / u_res - .5;
  col *= 1. - dot(v, v) * .55;
  col *= 1. - u_wide * .90 * (1. - .75 * u_vetro) * smoothstep(.46, .80, p.y / u_res.y);
  col *= 1. - .82 * u_barra * (1. - u_vetro) * (1. - smoothstep(18. * u_scale, 96. * u_scale, p.y));
  col += (hash(gl_FragCoord.xy) - .5) / 255.;
  // Accensione catodica solo sullo sfondo: i controlli egui restano disponibili.
  float aperture = smoothstep(0., .85, u_boot);
  float tube = 1. - smoothstep(aperture * .55, aperture * .55 + .006, abs(v.y));
  col = mix(FONDO, col, tube);
  col += mix(MEDIO, CALDO, .6) * exp(-abs(v.y) * 500.) * (1. - aperture) * .45;
  o = vec4(col, 1.);
}
