// Galassia: ogni stella è una canzone; polvere e nebbia riempiono i bracci.
layout(location = 0) in vec3 a_p;
layout(location = 1) in vec4 a_d;   // tinta, luce, tipo (0 polvere, 1 stella, 2 nebbia), seme
uniform vec2 u_res;
uniform vec3 u_centro, u_vista, u_schermo; // vista: giro, alzata, distanza; schermo: centro e lato in pixel
uniform float u_time, u_scale, u_nasce, u_basso;
uniform vec3 u_tinte[6];
out vec3 v_col;
flat out float v_tipo;
vec3 brace(float l) {
  vec3 a = mix(u_tinte[0], u_tinte[1], smoothstep(0., .32, l));
  a = mix(a, u_tinte[2], smoothstep(.28, .58, l));
  a = mix(a, u_tinte[3], smoothstep(.55, .80, l));
  return mix(a, u_tinte[4], smoothstep(.78, 1., l));
}
void main() {
  // nascita: il disco si srotola dal centro
  float n = 1. - pow(1. - u_nasce, 3.), g = (1. - n) * (2.6 - 1.6 * length(a_p));
  vec3 p = a_p * mix(.08, 1., n);
  p.xz = mat2(cos(g), sin(g), -sin(g), cos(g)) * p.xz;
  // stessa proiezione di Vista::proietta in galassia.rs
  vec3 q = p - u_centro;
  float cg = cos(u_vista.x), sg = sin(u_vista.x), ca = cos(u_vista.y), sa = sin(u_vista.y);
  float x1 = cg * q.x + sg * q.z, z1 = -sg * q.x + cg * q.z;
  float y2 = ca * q.y - sa * z1, z2 = sa * q.y + ca * z1, w = u_vista.z - z2;
  v_tipo = a_d.z;
  if (w <= .05) { gl_Position = vec4(2., 2., 2., 1.); gl_PointSize = 1.; v_col = vec3(0.); return; }
  vec2 px = u_schermo.xy + vec2(x1, -y2) / w * u_schermo.z;
  gl_Position = vec4(px.x / u_res.x * 2. - 1., 1. - px.y / u_res.y * 2., 0., 1.);
  float vicino = clamp(pow(2. / w, 1.1), .30, 2.2);
  float brilla = .84 + .16 * sin(u_time * (.8 + 2. * a_d.w) + a_d.w * 50.);
  vec3 c = brace(a_d.x);
  if (a_d.z < .5) {          // polvere
    gl_PointSize = clamp(1.9 * u_scale * vicino, 1., 4. * u_scale);
    c *= .52 * a_d.y * min(vicino, 1.3);
  } else if (a_d.z < 1.5) {  // canzoni
    gl_PointSize = clamp((15. + 13. * a_d.y) * u_scale * vicino, 7. * u_scale, 54. * u_scale);
    c = mix(c, u_tinte[4], .22) * (.62 + .55 * a_d.y) * brilla * min(vicino, 1.5);
  } else {                   // nebbia
    gl_PointSize = min(a_d.y * u_schermo.z / w, 420. * u_scale);
    c *= .052 * smoothstep(.15, .8, w);
  }
  v_col = c * smoothstep(0., .25, u_nasce) * (1. - .94 * smoothstep(u_basso - 60. * u_scale, u_basso + 16. * u_scale, px.y)); // sotto ci sono i comandi
}
