// Lettere di vetro: la maschera sfocata fa da rilievo, il rilievo piega quello che c'è dietro.
// maschera: r forma, g parte già cantata, a bagliore delle note lunghe
uniform sampler2D u_lettere;
uniform vec3 u_tinta;
uniform float u_opaco, u_sfoca;
uniform vec2 u_fascia; // sopra e sotto il testo sfuma
vec4 m(vec2 p, float l) { return textureLod(u_lettere, uv(p), l); }
vec4 morbida(vec2 p, float r) {
  if (r < .3) return m(p, 0.);
  vec4 c = vec4(0.);
  for (int i = 0; i < 9; i++) {
    float a = float(i) * 2.399963;
    c += m(p + vec2(cos(a), sin(a)) * r * sqrt((float(i) + .5) / 9.), max(0., log2(r)));
  }
  return c / 9.;
}
float rilievo(vec2 p) { return .45 * m(p, 1.).r + .55 * m(p, 2.2).r; }
void main() {
  vec2 p = qui();
  float s = u_scale;
  vec4 f = morbida(p, u_sfoca * s);
  float forma = f.r, luce = clamp(f.g / max(f.r, .001), 0., 1.);
  float buio = (morbida(p - vec2(0., 2.5 * s), 9. * s).r * .75 + morbida(p, 3. * s).r * .35) * (1. - .35 * luce);
  vec4 largo = morbida(p, 13. * s);
  vec3 alone = mix(u_tinta, vec3(1.), .35) * (largo.g * .30 + largo.a * .95);
  vec3 c = vec3(0.);
  if (forma > .003) {
    float e = 1.2 * s;
    vec2 g = vec2(rilievo(p + vec2(e, 0.)) - rilievo(p - vec2(e, 0.)), rilievo(p + vec2(0., e)) - rilievo(p - vec2(0., e)));
    vec2 n = -g / max(length(g), 1e-4), q = p + g * 40. * s;
    c = vec3(velo(q - g * 12. * s, 1.6 * s).r, velo(q, 1.6 * s).g, velo(q + g * 12. * s, 1.6 * s).b);
    // un filo di luce sul contorno, forte dove guarda la luce e debole dalla parte opposta
    float v = dot(n, u_luce), ciglio = clamp((1. - morbida(p, 1.5 * s).r) * 2.4, 0., 1.);
    float riflesso = ciglio * (.10 + .62 * pow(max(v, 0.), 1.6) + .30 * pow(max(-v, 0.), 2.));
    vec3 vetro = vivo(c, 1.6) * 1.35 + mix(u_tinta, vec3(1.), .72) * .27 + riflesso;
    vec3 acceso = vec3(1.) - (1. - mix(u_tinta, vec3(1.), .6)) * ciglio * max(-v, 0.) * .5;
    c = mix(vetro, acceso, luce * .97);
  }
  float k = u_opaco * smoothstep(u_fascia.x, u_fascia.x + 40. * s, p.y) * (1. - smoothstep(u_fascia.y - 84. * s, u_fascia.y - 6. * s, p.y));
  float a = forma * k;
  o = vec4(c * a + alone * (1. - forma) * k, a + (1. - a) * clamp(buio, 0., 1.) * .62 * k);
}
