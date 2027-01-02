//! Çekirdeğin çizim listesini OpenGL ES 3 ile ekrana basar.
use glow::HasContext;
use karo_core::{Canvas, Tex, TexOp, Vertex};
use std::collections::{HashMap, HashSet};

const VS: &str = "#version 300 es
layout(location=0) in vec3 p; layout(location=1) in vec2 uv; layout(location=2) in vec4 c; layout(location=3) in float m;
uniform vec2 size; out vec2 vuv; out vec4 vc; flat out float vm;
void main(){ gl_Position = vec4(2.0*p.x/size.x - p.z, p.z - 2.0*p.y/size.y, 0.0, p.z); vuv=uv; vc=c; vm=m; }";
const FS: &str = "#version 300 es
precision mediump float; uniform mediump sampler2D t; in highp vec2 vuv; in vec4 vc; flat in float vm; out vec4 o;
void main(){ vec4 x = texture(t, vuv); o = vc * mix(x, vec4(x.a), vm); }";

pub struct Renderer {
    gl: glow::Context,
    prog: glow::Program,
    size: Option<glow::UniformLocation>,
    vao: glow::VertexArray,
    vbo: [glow::Buffer; 3],
    turn: usize,
    tex: HashMap<Tex, (glow::Texture, bool, bool)>,
}

impl Renderer {
    /// # Safety
    /// Geçerli bir ES 3 bağlamı bu iş parçacığında etkin olmalıdır.
    pub unsafe fn new(gl: glow::Context) -> Result<Renderer, String> {
        let prog = gl.create_program()?;
        for (kind, src) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, FS)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, src);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                return Err(gl.get_shader_info_log(s));
            }
            gl.attach_shader(prog, s);
        }
        gl.link_program(prog);
        if !gl.get_program_link_status(prog) {
            return Err(gl.get_program_info_log(prog));
        }
        let vao = gl.create_vertex_array()?;
        let vbo = [gl.create_buffer()?, gl.create_buffer()?, gl.create_buffer()?];
        gl.use_program(Some(prog));
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        Ok(Renderer { size: gl.get_uniform_location(prog, "size"), gl, prog, vao, vbo, turn: 0, tex: HashMap::new() })
    }

    unsafe fn textures(&mut self, ops: Vec<TexOp>) {
        let gl = &self.gl;
        let mut mips = HashSet::new();
        for op in ops {
            match op {
                TexOp::Create { tex, w, h, alpha, mips } => {
                    if let Some((old, ..)) = self.tex.remove(&tex) {
                        gl.delete_texture(old);
                    }
                    let Ok(id) = gl.create_texture() else { continue };
                    gl.bind_texture(glow::TEXTURE_2D, Some(id));
                    let levels = if mips { 4 } else { 1 };
                    gl.tex_storage_2d(glow::TEXTURE_2D, levels, if alpha { glow::R8 } else { glow::RGBA8 }, w as i32, h as i32);
                    let min = if mips { glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR };
                    for (k, v) in [
                        (glow::TEXTURE_MIN_FILTER, min),
                        (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                        (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                        (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                    ] {
                        gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                    }
                    if alpha {
                        for k in [glow::TEXTURE_SWIZZLE_R, glow::TEXTURE_SWIZZLE_G, glow::TEXTURE_SWIZZLE_B, glow::TEXTURE_SWIZZLE_A] {
                            gl.tex_parameter_i32(glow::TEXTURE_2D, k, glow::RED as i32);
                        }
                    }
                    self.tex.insert(tex, (id, alpha, mips));
                }
                TexOp::Upload { tex, x, y, w, h, data } => {
                    let Some(&(id, alpha, m)) = self.tex.get(&tex) else { continue };
                    if data.len() < (w * h * if alpha { 1 } else { 4 }) as usize {
                        continue;
                    }
                    gl.bind_texture(glow::TEXTURE_2D, Some(id));
                    gl.tex_sub_image_2d(
                        glow::TEXTURE_2D, 0, x as i32, y as i32, w as i32, h as i32,
                        if alpha { glow::RED } else { glow::RGBA }, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&data)),
                    );
                    if m {
                        mips.insert(tex);
                    }
                }
            }
        }
        for t in mips {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex[&t].0));
            gl.generate_mipmap(glow::TEXTURE_2D);
        }
    }

    /// # Safety
    /// `new` ile aynı bağlam etkin olmalıdır.
    pub unsafe fn draw(&mut self, cv: &mut Canvas, w: i32, h: i32) {
        self.textures(std::mem::take(&mut cv.ops));
        let gl = &self.gl;
        gl.viewport(0, 0, w, h);
        gl.disable(glow::SCISSOR_TEST);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.uniform_2_f32(self.size.as_ref(), w as f32, h as f32);
        gl.bind_vertex_array(Some(self.vao));
        self.turn = (self.turn + 1) % self.vbo.len();
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo[self.turn]));
        let size = std::mem::size_of::<Vertex>();
        let bytes = std::slice::from_raw_parts(cv.verts.as_ptr() as *const u8, cv.verts.len() * size);
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
        let st = size as i32;
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, st, 0);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, st, 12);
        gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, st, 20);
        gl.vertex_attrib_pointer_f32(3, 1, glow::FLOAT, false, st, 24);
        for i in 0..4 {
            gl.enable_vertex_attrib_array(i);
        }
        let mut bound = None;
        let mut clip = None;
        for b in &cv.batches {
            let Some(t) = self.tex.get(&b.tex) else { continue };
            if bound != Some(b.tex) {
                gl.bind_texture(glow::TEXTURE_2D, Some(t.0));
                bound = Some(b.tex);
            }
            if clip != b.clip {
                clip = b.clip;
                match clip {
                    Some([x0, y0, x1, y1]) => {
                        gl.enable(glow::SCISSOR_TEST);
                        gl.scissor(x0, h - y1, (x1 - x0).max(0), (y1 - y0).max(0));
                    }
                    None => gl.disable(glow::SCISSOR_TEST),
                }
            }
            gl.draw_arrays(glow::TRIANGLES, b.start as i32, b.count as i32);
        }
    }

    /// Ekran dışında çizer; üst satırdan başlayan, önceden çarpılmış RGBA döndürür (başka uygulamaların üstündeki çubuklar).
    ///
    /// # Safety
    /// `new` ile aynı bağlam etkin olmalıdır.
    pub unsafe fn strip(&mut self, cv: &mut Canvas, w: i32, h: i32) -> Option<Vec<u8>> {
        let most = self.gl.get_parameter_i32(glow::MAX_SAMPLES);
        let make = |gl: &glow::Context, n: i32| {
            let (f, b) = (gl.create_framebuffer().ok()?, gl.create_renderbuffer().ok()?);
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(b));
            if n > 0 {
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, n, glow::RGBA8, w, h);
            } else {
                gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, w, h);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(f));
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(b));
            Some((f, b, gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE))
        };
        let (flat, flat_b, ok) = make(&self.gl, 0)?;
        let (soft, soft_b, ok2) = make(&self.gl, most.min(4))?;
        let mut v = vec![0; (w * h * 4) as usize];
        if ok && ok2 {
            self.draw(cv, w, h);
            let gl = &self.gl;
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(soft));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(flat));
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(flat));
            let up = self.read(w, h);
            let row = w as usize * 4;
            for (y, r) in up.chunks_exact(row).enumerate() {
                let at = (h as usize - 1 - y) * row;
                v[at..at + row].copy_from_slice(r);
            }
        }
        let gl = &self.gl;
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        for (f, b) in [(flat, flat_b), (soft, soft_b)] {
            gl.delete_framebuffer(f);
            gl.delete_renderbuffer(b);
        }
        (ok && ok2).then_some(v)
    }

    /// Alt satırdan başlayan RGBA pikseller (yalnız önizleme aracı için).
    ///
    /// # Safety
    /// `new` ile aynı bağlam etkin olmalıdır.
    pub unsafe fn read(&self, w: i32, h: i32) -> Vec<u8> {
        let mut v = vec![0; (w * h * 4) as usize];
        self.gl.read_pixels(0, 0, w, h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut v)));
        v
    }

    /// # Safety
    /// `new` ile aynı bağlam etkin olmalıdır.
    pub unsafe fn error(&self) -> u32 {
        self.gl.get_error()
    }
}
