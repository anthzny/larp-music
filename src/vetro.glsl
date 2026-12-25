// Comune a pannelli e lettere: quello che sta dietro è la finestra già disegnata, copiata con le sue mipmap.
uniform sampler2D u_dietro;
uniform vec2 u_res, u_luce;
uniform float u_scale;
out vec4 o;
vec2 qui() { return vec2(gl_FragCoord.x, u_res.y - gl_FragCoord.y); }
vec2 uv(vec2 p) { return clamp(vec2(p.x, u_res.y - p.y) / u_res, .001, .999); }
vec3 velo(vec2 p, float r) { // sfocatura di raggio r in pixel
  if (r < 1.) return textureLod(u_dietro, uv(p), 0.).rgb;
  float l = max(0., log2(r) - 1.);
  vec3 c = vec3(0.);
  for (int i = 0; i < 12; i++) {
    float a = float(i) * 2.399963;
    c += textureLod(u_dietro, uv(p + vec2(cos(a), sin(a)) * r * sqrt((float(i) + .5) / 12.)), l).rgb;
  }
  return c / 12.;
}
vec3 vivo(vec3 c, float k) { return max(mix(vec3(dot(c, vec3(.3, .59, .11))), c, k), 0.); }
