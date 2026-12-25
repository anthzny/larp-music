//! Vetro liquido. La finestra già disegnata si copia in una texture, poi pannelli e lettere la ridisegnano
//! piegata dai loro bordi. Niente trucchi di trasparenza: quello che si vede dentro è davvero quello che c'è dietro.
use crate::gfx;
use eframe::glow::{self, HasContext as _};
use eframe::{egui, egui_glow};

const INCHIOSTRO: &str = "layout(location=0) in vec4 a_p; layout(location=1) in vec2 a_k; uniform vec2 u_res; uniform sampler2D u_font; out vec2 v_uv; out vec2 v_k;
 void main(){ v_uv=a_p.zw/vec2(textureSize(u_font,0)); v_k=a_k; gl_Position=vec4(a_p.x/u_res.x*2.-1.,1.-a_p.y/u_res.y*2.,0.,1.); }";
const CALCO: &str = "in vec2 v_uv; in vec2 v_k; uniform sampler2D u_font; out vec4 o;
 void main(){ float c=texture(u_font,v_uv).a; o=vec4(c,c*clamp(v_k.x,0.,1.),0.,c*clamp(v_k.y,0.,1.)); }";

/// Un vertice delle lettere: posizione in pixel, posto nell'atlante dei caratteri, luce e bagliore.
pub type Punto = [f32; 6];

/// Una lastra, in pixel veri.
#[derive(Clone, Copy)]
pub struct Lastra {
    pub r: egui::Rect,
    pub raggio: f32,
    pub bordo: f32,  // quanto è larga la parte bombata
    pub sfoca: f32,
    pub tinta: [f32; 4],
    pub ombra: f32,
    pub opaco: f32,
    pub lampo: f32,  // quanto brilla: puntatore sopra, pulsante premuto
}

/// Una riga di testo già nella maschera.
#[derive(Clone, Copy)]
pub struct Riga {
    pub r: egui::Rect,
    pub opaco: f32,
    pub sfoca: f32,
}

#[derive(Clone, Copy)]
pub struct Vetro {
    lastra: glow::Program,
    calco: glow::Program,
    lettere: glow::Program,
    vuoto: glow::VertexArray,
    vao: glow::VertexArray,
    buf: glow::Buffer,
    dietro: glow::Texture,
    maschera: glow::Texture,
    tela: glow::Framebuffer,
    lato: [i32; 2],
}

/// Quello che vale per tutta la finestra in questo fotogramma.
#[derive(Clone, Copy)]
pub struct Aria {
    pub luce: [f32; 2], // da dove arriva
    pub scala: f32,
    pub tinta: [f32; 3],
}

impl Vetro {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let lastra = gfx::programma(gl, gfx::PIENO, concat!(include_str!("vetro.glsl"), include_str!("lastra.glsl")))?;
        let lettere = gfx::programma(gl, gfx::PIENO, concat!(include_str!("vetro.glsl"), include_str!("lettere.glsl")))?;
        let calco = gfx::programma(gl, INCHIOSTRO, CALCO)?;
        // SAFETY: contesto GL corrente, passato da eframe all'avvio.
        unsafe {
            let (vao, buf) = (gl.create_vertex_array()?, gl.create_buffer()?);
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
            for (i, n, da) in [(0, 4, 0), (1, 2, 16)] {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, n, glow::FLOAT, false, size_of::<Punto>() as i32, da);
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(Self { lastra, calco, lettere, vuoto: gl.create_vertex_array()?, vao, buf, dietro: gl.create_texture()?, maschera: gl.create_texture()?, tela: gl.create_framebuffer()?, lato: [0; 2] })
        }
    }

    /// Le due texture seguono la finestra. Va chiamata prima di disegnare, dal thread dell'interfaccia.
    pub fn misura(&mut self, gl: &glow::Context, lato: [i32; 2]) {
        if self.lato == lato || lato[0] < 1 || lato[1] < 1 { return; }
        self.lato = lato;
        // SAFETY: contesto corrente; le texture nascono vuote.
        unsafe {
            for (t, dentro, fuori) in [(self.dietro, glow::RGB8, glow::RGB), (self.maschera, glow::RGBA8, glow::RGBA)] {
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, dentro as i32, lato[0], lato[1], 0, fuori, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                gl.generate_mipmap(glow::TEXTURE_2D);
                for (k, v) in [
                    (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
    }

    /// Fotografa quello che c'è a schermo fin qui.
    pub fn copia(&self, gl: &glow::Context) {
        // SAFETY: dentro la callback di egui il contesto è corrente e il framebuffer è quello della finestra.
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.dietro));
            gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 0, 0, self.lato[0], self.lato[1]);
            gl.generate_mipmap(glow::TEXTURE_2D);
        }
    }

    /// Prepara un programma che riempie solo il rettangolo dato, dentro al ritaglio di egui.
    unsafe fn pronto(&self, gl: &glow::Context, prog: glow::Program, info: &egui::PaintCallbackInfo, r: egui::Rect, a: Aria) {
        let clip = info.clip_rect_in_pixels();
        let (x0, x1) = ((r.left().floor() as i32).max(clip.left_px), (r.right().ceil() as i32).min(clip.left_px + clip.width_px));
        let (y0, y1) = ((self.lato[1] - r.bottom().ceil() as i32).max(clip.from_bottom_px), (self.lato[1] - r.top().floor() as i32).min(clip.from_bottom_px + clip.height_px));
        // SAFETY: come sopra; le uniform che un programma non ha sono ignorate.
        unsafe {
            gl.viewport(0, 0, self.lato[0], self.lato[1]);
            gl.scissor(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0));
            gl.use_program(Some(prog));
            gl.bind_vertex_array(Some(self.vuoto));
            for (i, (n, t)) in [("u_dietro", self.dietro), ("u_lettere", self.maschera)].into_iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + i as u32);
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.uniform_1_i32(gl.get_uniform_location(prog, n).as_ref(), i as i32);
            }
            gl.uniform_2_f32(gl.get_uniform_location(prog, "u_res").as_ref(), self.lato[0] as f32, self.lato[1] as f32);
            gl.uniform_2_f32(gl.get_uniform_location(prog, "u_luce").as_ref(), a.luce[0], a.luce[1]);
            gl.uniform_1_f32(gl.get_uniform_location(prog, "u_scale").as_ref(), a.scala);
        }
    }

    unsafe fn fine(gl: &glow::Context) {
        // SAFETY: come sopra; egui si aspetta la texture 0 attiva.
        unsafe {
            gl.bind_vertex_array(None);
            gl.active_texture(glow::TEXTURE0);
        }
    }

    pub fn lastra(&self, gl: &glow::Context, info: &egui::PaintCallbackInfo, l: &Lastra, a: Aria) {
        let fuori = if l.ombra > 0. { 44. * a.scala } else { 1. };
        // SAFETY: dentro la callback di egui il contesto è corrente.
        unsafe {
            self.pronto(gl, self.lastra, info, l.r.expand(fuori), a);
            let u = |n: &str| gl.get_uniform_location(self.lastra, n);
            let (c, m) = (l.r.center(), l.r.size() / 2.);
            gl.uniform_4_f32(u("u_box").as_ref(), c.x, c.y, m.x, m.y);
            gl.uniform_4_f32(u("u_tinta").as_ref(), l.tinta[0], l.tinta[1], l.tinta[2], l.tinta[3]);
            for (n, v) in [("u_raggio", l.raggio), ("u_bordo", l.bordo.max(1.)), ("u_sfoca", l.sfoca), ("u_ombra", l.ombra), ("u_opaco", l.opaco), ("u_lampo", l.lampo)] {
                gl.uniform_1_f32(u(n).as_ref(), v);
            }
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            Self::fine(gl);
        }
    }

    /// Calca le lettere nella maschera, poi le stende riga per riga: ognuna ha la sua sfocatura.
    pub fn testo(&self, p: &egui_glow::Painter, info: &egui::PaintCallbackInfo, punti: &[Punto], righe: &[Riga], fascia: [f32; 2], a: Aria) {
        let gl = p.gl();
        let Some(font) = p.texture(egui::TextureId::default()) else { return };
        let b: Vec<u8> = punti.iter().flatten().flat_map(|f| f.to_ne_bytes()).collect();
        // SAFETY: dentro la callback di egui il contesto è corrente; alla fine si torna al framebuffer della finestra.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.tela));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.maschera), 0);
            gl.viewport(0, 0, self.lato[0], self.lato[1]);
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0., 0., 0., 0.);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.use_program(Some(self.calco));
            gl.uniform_2_f32(gl.get_uniform_location(self.calco, "u_res").as_ref(), self.lato[0] as f32, self.lato[1] as f32);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(font));
            gl.uniform_1_i32(gl.get_uniform_location(self.calco, "u_font").as_ref(), 0);
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buf));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &b, glow::STREAM_DRAW);
            gl.blend_equation(glow::MAX); // due lettere vicine si toccano senza sommarsi
            gl.draw_arrays(glow::TRIANGLES, 0, punti.len() as i32);
            gl.blend_equation(glow::FUNC_ADD);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.maschera));
            gl.bind_framebuffer(glow::FRAMEBUFFER, p.intermediate_fbo());
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.enable(glow::SCISSOR_TEST);
            for r in righe {
                self.pronto(gl, self.lettere, info, r.r, a);
                let u = |n: &str| gl.get_uniform_location(self.lettere, n);
                gl.uniform_3_f32(u("u_tinta").as_ref(), a.tinta[0], a.tinta[1], a.tinta[2]);
                gl.uniform_2_f32(u("u_fascia").as_ref(), fascia[0], fascia[1]);
                gl.uniform_1_f32(u("u_opaco").as_ref(), r.opaco);
                gl.uniform_1_f32(u("u_sfoca").as_ref(), r.sfoca);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            }
            Self::fine(gl);
        }
    }
}
