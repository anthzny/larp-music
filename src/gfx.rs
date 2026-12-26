//! Disegno con la scheda video.
use crate::tema::Tema;
use eframe::glow::{self, HasContext as _};

/// Da dove si guarda la galassia, in pixel veri.
#[derive(Clone, Copy)]
pub struct Cielo {
    pub centro: [f32; 3],
    pub vista: [f32; 3],
    pub schermo: [f32; 3],
    pub nasce: f32,
    pub basso: f32, // da qui in giù le stelle svaniscono
}

#[derive(Clone, Copy)]
pub struct Params {
    pub tema: Tema,
    pub cielo: Option<Cielo>,
    pub pioggia: f32,
    pub faville: f32,
    pub giro: f32,
    pub mouse: [f32; 2],
    pub click: [f32; 2],
    pub cov: [f32; 3],
    pub time: f32,
    pub change: f32,
    pub prog: f32,
    pub real: f32,
    pub wide: f32,
    pub scale: f32,
    pub wave: f32,
    pub has: f32,
    pub list: f32,
    pub mode: f32,
    pub boost: f32,
    pub boot: f32,
    pub ritratto: f32, // 1 sulla pagina di un artista
    pub barra: f32,    // quanto si scurisce sotto alla barra in alto
    pub vetro: f32, // sfondo del tema di vetro: i colori dell'album che scorrono
}

/// Ogni punto della nuvola è un glifo 5x5.
const PUNTO: &str = "in vec3 v_col; flat in int v_id; out vec4 o; void main(){
 vec2 i=floor(gl_PointCoord*6.-.5); if(i.x<0.||i.x>4.||i.y<0.||i.y>4.) discard;
 if(((v_id>>int(i.x+5.*i.y))&1)==0) discard; o=vec4(v_col,1.);}";

/// Le stelle sono macchie di luce: nucleo e alone, più una croce sottile su quelle grandi.
const LUCE: &str = "in vec3 v_col; flat in float v_tipo; out vec4 o; void main(){
 vec2 p=gl_PointCoord*2.-1.; float d=length(p); if(d>1.) discard; float a;
 if(v_tipo<.5) a=1.-d; else if(v_tipo<1.5){ vec2 q=abs(p); a=exp(-d*d*26.)*1.5+exp(-d*5.)*.42*(1.-d)+exp(-min(q.x,q.y)*46.)*exp(-d*4.6)*.5*(1.-d); }
 else a=(1.-d)*(1.-d); o=vec4(v_col*a,1.);}";

/// Un triangolo che copre tutta la finestra.
pub const PIENO: &str = "void main(){vec2 p=vec2(float((gl_VertexID&1)*4-1),float((gl_VertexID>>1)*4-1));gl_Position=vec4(p,0.,1.);}";

/// Compila e collega un programma, per OpenGL normale o per quello dei telefoni.
pub fn programma(gl: &glow::Context, vs: &str, fs: &str) -> Result<glow::Program, String> {
    let head = if gl.version().is_embedded {
        "#version 300 es\nprecision highp float;\nprecision highp int;\n"
    } else {
        "#version 330 core\n"
    };
    // SAFETY: contesto GL corrente, passato da eframe all'avvio.
    unsafe {
        let prog = gl.create_program()?;
        for (ty, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
            let s = gl.create_shader(ty)?;
            gl.shader_source(s, &format!("{head}{src}"));
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                return Err(gl.get_shader_info_log(s));
            }
            gl.attach_shader(prog, s);
            gl.delete_shader(s);
        }
        gl.link_program(prog);
        if gl.get_program_link_status(prog) { Ok(prog) } else { Err(gl.get_program_info_log(prog)) }
    }
}

#[derive(Clone, Copy)]
pub struct Gfx {
    prog: glow::Program,
    cloud: glow::Program,
    cielo: glow::Program,
    cielo_vao: glow::VertexArray,
    cielo_buf: glow::Buffer,
    punti: i32,
    vao: glow::VertexArray,
    art: glow::Texture,
    prev: glow::Texture,
}

impl Gfx {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let (prog, cloud) = (programma(gl, PIENO, include_str!("scena.glsl"))?, programma(gl, include_str!("nuvola.glsl"), PUNTO)?);
        let cielo = programma(gl, include_str!("stelle.glsl"), LUCE)?;
        // SAFETY: come sopra.
        unsafe {
            let (cielo_vao, cielo_buf) = (gl.create_vertex_array()?, gl.create_buffer()?);
            gl.bind_vertex_array(Some(cielo_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(cielo_buf));
            for (i, n, da) in [(0, 3, 0), (1, 4, 12)] {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, n, glow::FLOAT, false, 28, da);
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            let me = Self { prog, cloud, cielo, cielo_vao, cielo_buf, punti: 0, vao: gl.create_vertex_array()?, art: gl.create_texture()?, prev: gl.create_texture()? };
            for t in [me.art, me.prev] {
                me.upload(gl, t, 1, &[12, 10, 18, 255]);
            }
            Ok(me)
        }
    }

    unsafe fn upload(&self, gl: &glow::Context, t: glow::Texture, side: i32, px: &[u8]) {
        // SAFETY: il chiamante garantisce il contesto corrente; px è side*side*4 byte.
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(
                glow::TEXTURE_2D, 0, glow::RGBA8 as i32, side, side, 0, glow::RGBA, glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(px)),
            );
            gl.generate_mipmap(glow::TEXTURE_2D);
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
    }

    /// La copertina di adesso diventa la precedente, e arriva quella nuova.
    pub fn cover(&mut self, gl: &glow::Context, side: u32, px: &[u8]) {
        std::mem::swap(&mut self.art, &mut self.prev);
        // SAFETY: chiamata dal thread dell'interfaccia, contesto corrente.
        unsafe { self.upload(gl, self.art, side as i32, px) }
    }

    /// Punti della galassia: posizione, tinta, luce, tipo, seme.
    pub fn stelle(&mut self, gl: &glow::Context, v: &[[f32; 7]]) {
        let b: Vec<u8> = v.iter().flatten().flat_map(|f| f.to_ne_bytes()).collect();
        self.punti = v.len() as i32;
        // SAFETY: thread dell'interfaccia, contesto corrente.
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.cielo_buf));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &b, glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
    }

    pub fn paint(&self, gl: &glow::Context, org: [f32; 2], res: [f32; 2], p: &Params) {
        // SAFETY: dentro la callback di egui il contesto è corrente.
        unsafe {
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(self.vao));
            let t = p.tema;
            let tinte: Vec<f32> = t.tinte.iter().chain([&t.fondo]).flatten().copied().collect();
            let cloud = p.mode > 2.5 && p.has > 0.;
            for prog in [Some(self.prog), cloud.then_some(self.cloud)].into_iter().flatten() {
            gl.use_program(Some(prog));
            let u = |n: &str| gl.get_uniform_location(prog, n);
            for (n, v) in [("u_org", org), ("u_res", res), ("u_mouse", p.mouse), ("u_click", p.click)] {
                gl.uniform_2_f32(u(n).as_ref(), v[0], v[1]);
            }
            gl.uniform_3_f32_slice(u("u_tinte").as_ref(), &tinte);
            gl.uniform_3_f32(u("u_cov").as_ref(), p.cov[0], p.cov[1], p.cov[2]);
            for (n, v) in [
                ("u_time", p.time), ("u_change", p.change), ("u_prog", p.prog), ("u_real", p.real), ("u_wide", p.wide),
                ("u_pioggia", p.pioggia), ("u_faville", p.faville), ("u_giro", p.giro), ("u_mode", p.mode), ("u_boost", p.boost), ("u_boot", p.boot),
                ("u_scale", p.scale), ("u_wave", p.wave), ("u_has", p.has), ("u_list", p.list), ("u_vetro", p.vetro), ("u_ritratto", p.ritratto), ("u_barra", p.barra),
            ] {
                gl.uniform_1_f32(u(n).as_ref(), v);
            }
            for (i, (n, t)) in [("u_art", self.art), ("u_prev", self.prev)].into_iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + i as u32);
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.uniform_1_i32(u(n).as_ref(), i as i32);
            }
            if prog == self.prog {
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            } else {
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE);
                if !gl.version().is_embedded {
                    gl.enable(glow::PROGRAM_POINT_SIZE);
                }
                gl.draw_arrays(glow::POINTS, 0, 200 * 200);
            }
            }
            if let Some(c) = p.cielo {
                gl.use_program(Some(self.cielo));
                gl.bind_vertex_array(Some(self.cielo_vao));
                let u = |n: &str| gl.get_uniform_location(self.cielo, n);
                gl.uniform_2_f32(u("u_res").as_ref(), res[0], res[1]);
                gl.uniform_3_f32_slice(u("u_tinte").as_ref(), &tinte);
                for (n, v) in [("u_centro", c.centro), ("u_vista", c.vista), ("u_schermo", c.schermo)] {
                    gl.uniform_3_f32(u(n).as_ref(), v[0], v[1], v[2]);
                }
                for (n, v) in [("u_time", p.time), ("u_scale", p.scale), ("u_nasce", c.nasce), ("u_basso", c.basso)] {
                    gl.uniform_1_f32(u(n).as_ref(), v);
                }
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE);
                if !gl.version().is_embedded {
                    gl.enable(glow::PROGRAM_POINT_SIZE);
                }
                gl.draw_arrays(glow::POINTS, 0, self.punti);
            }
            gl.bind_vertex_array(None);
            gl.active_texture(glow::TEXTURE0);
            gl.enable(glow::BLEND);
        }
    }
}
