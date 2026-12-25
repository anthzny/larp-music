// Una lastra di vetro: piatta in mezzo, bombata al bordo. Il bordo piega la luce come una lente vera (indice 1,5).
uniform vec4 u_box;   // centro e metà dei lati, in pixel
uniform vec4 u_tinta; // colore e quanto copre
uniform float u_raggio, u_bordo, u_sfoca, u_ombra, u_opaco, u_lampo;
float bordo(vec2 p, vec2 b, float r, out vec2 n) {
  vec2 k = abs(p) - b + r, m = max(k, 0.);
  float l = length(m);
  n = (m.x > 0. && m.y > 0. ? m / l : k.x > k.y ? vec2(1., 0.) : vec2(0., 1.)) * vec2(p.x < 0. ? -1. : 1., p.y < 0. ? -1. : 1.);
  return l + min(max(k.x, k.y), 0.) - r;
}
void main() {
  vec2 p = qui() - u_box.xy, b = u_box.zw, n, via;
  float r = min(u_raggio, min(b.x, b.y)), d = bordo(p, b, r, n);
  float dentro = clamp(.5 - d, 0., 1.);
  float giu = max(bordo(p - vec2(0., 6. * u_scale), b, r, via), 0.) / (17. * u_scale);
  float ombra = u_ombra * exp(-giu * giu);
  if (dentro <= 0.) { o = vec4(0., 0., 0., ombra * u_opaco); return; }
  float x = clamp(-d / u_bordo, 0., 1.), y = 1. - x, y3 = y * y * y;
  // profilo a quarto di superellisse, poi la legge di Snell
  float sotto = max(1. - y3 * y, 0.), alto = pow(sotto, .25), t = atan(y3 / max(pow(sotto, .75), .02));
  float sposta = min(tan(t - asin(sin(t) / 1.5)) * (alto + .55) * u_bordo, u_bordo * 1.5);
  vec2 q = qui() - n * sposta;
  float sf = u_sfoca * mix(.30, 1., smoothstep(0., .9, x)); // il bordo è più limpido: lì si vede la lente
  vec3 c = velo(q, sf);
  if (sposta > .4) { // ai bordi i colori si separano
    c.r = velo(q + n * sposta * .18, sf).r;
    c.b = velo(q - n * sposta * .18, sf).b;
  }
  c = mix(vivo(c, 1.35), u_tinta.rgb, u_tinta.a);
  // riflesso: un filo di luce che segue il puntatore, più debole dalla parte opposta
  float v = dot(normalize(n + p / max(b.x, b.y) * .55), u_luce);
  float filo = smoothstep(2.1 * u_scale, .4 * u_scale, -d);
  c += filo * (.10 + .62 * pow(max(v, 0.), 2.2) + .30 * pow(max(-v, 0.), 3.)) * (1. + u_lampo);
  c += y3 * (.025 + .085 * max(v, 0.) + .05 * u_lampo);
  c += u_lampo * .05 * (1. - .5 * (p.y / b.y + 1.));
  o = vec4(c * dentro, dentro + ombra * (1. - dentro)) * u_opaco;
}
