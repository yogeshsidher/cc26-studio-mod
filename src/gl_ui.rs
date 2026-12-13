//! Pure-Rust Material Design 3 OpenGL 2D Renderer + Smooth GDI Texture Font Atlas.
//! Renders directly inside CricketCaptain.exe's OpenGL context with anti-aliased
//! Segoe UI typography, rounded Material surfaces, switches, sliders, chips, and shadows.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::SIZE;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    GetTextExtentPoint32W, GetTextMetricsW, SelectObject, SetBkMode, SetTextColor, TextOutW,
    ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DIB_RGB_COLORS, FF_DONTCARE, OUT_DEFAULT_PRECIS, TEXTMETRICW, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};

const GL_MODELVIEW: u32 = 0x1700;
const GL_PROJECTION: u32 = 0x1701;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_TEXTURE_ENV: u32 = 0x2300;
const GL_TEXTURE_ENV_MODE: u32 = 0x2200;
const GL_MODULATE: i32 = 0x2100;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_TEXTURE_WRAP_S: u32 = 0x2802;
const GL_TEXTURE_WRAP_T: u32 = 0x2803;
const GL_LINEAR: i32 = 0x2601;
const GL_CLAMP_TO_EDGE: i32 = 0x812F;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_UNPACK_ALIGNMENT: u32 = 0x0CF5;
const GL_UNPACK_ROW_LENGTH: u32 = 0x0CF2;
const GL_UNPACK_SKIP_PIXELS: u32 = 0x0CF4;
const GL_UNPACK_SKIP_ROWS: u32 = 0x0CF3;
const GL_BLEND: u32 = 0x0BE2;
const GL_DEPTH_TEST: u32 = 0x0B71;
const GL_CULL_FACE: u32 = 0x0B44;
const GL_SCISSOR_TEST: u32 = 0x0C11;
const GL_LIGHTING: u32 = 0x0B50;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_QUADS: u32 = 0x0007;
const GL_TRIANGLES: u32 = 0x0004;
const GL_TRIANGLE_FAN: u32 = 0x0006;
const GL_TRIANGLE_STRIP: u32 = 0x0005;
const GL_ALL_ATTRIB_BITS: u32 = 0x000F_FFFF;
const GL_ALL_CLIENT_ATTRIB_BITS: u32 = 0xFFFF_FFFF;
const GL_CURRENT_PROGRAM: u32 = 0x8B8D;
const GL_TEXTURE0: u32 = 0x84C0;

type GlPushAttribFn = unsafe extern "system" fn(u32);
type GlPopAttribFn = unsafe extern "system" fn();
type GlPushClientAttribFn = unsafe extern "system" fn(u32);
type GlPopClientAttribFn = unsafe extern "system" fn();
type GlMatrixModeFn = unsafe extern "system" fn(u32);
type GlPushMatrixFn = unsafe extern "system" fn();
type GlPopMatrixFn = unsafe extern "system" fn();
type GlLoadIdentityFn = unsafe extern "system" fn();
type GlOrthoFn = unsafe extern "system" fn(f64, f64, f64, f64, f64, f64);
type GlEnableFn = unsafe extern "system" fn(u32);
type GlDisableFn = unsafe extern "system" fn(u32);
type GlBlendFuncFn = unsafe extern "system" fn(u32, u32);
type GlBeginFn = unsafe extern "system" fn(u32);
type GlEndFn = unsafe extern "system" fn();
type GlVertex2fFn = unsafe extern "system" fn(f32, f32);
type GlTexCoord2fFn = unsafe extern "system" fn(f32, f32);
type GlColor4ubFn = unsafe extern "system" fn(u8, u8, u8, u8);
type GlGetIntegervFn = unsafe extern "system" fn(u32, *mut c_int);
type GlGenTexturesFn = unsafe extern "system" fn(c_int, *mut c_uint);
type GlBindTextureFn = unsafe extern "system" fn(u32, c_uint);
type GlTexParameteriFn = unsafe extern "system" fn(u32, u32, c_int);
type GlTexEnviFn = unsafe extern "system" fn(u32, u32, c_int);
type GlTexImage2DFn =
    unsafe extern "system" fn(u32, c_int, c_int, c_int, c_int, c_int, u32, u32, *const c_void);
type GlPixelStoreiFn = unsafe extern "system" fn(u32, c_int);
type GlUseProgramFn = unsafe extern "system" fn(c_uint);
type GlActiveTextureFn = unsafe extern "system" fn(u32);
type SdlGetProcAddrFn = unsafe extern "C" fn(*const c_char) -> *const c_void;

// --------------------------------------------------------------------------
// Obsidian Telemetry Pro Theme Tokens (Linear / FM24 / Arc Inspired)
// --------------------------------------------------------------------------
pub mod theme {
    pub const SCRIM: [u8; 4] = [4, 7, 11, 155];
    pub const SURFACE: [u8; 4] = [13, 17, 23, 250];          // #0D1117
    pub const SURFACE_RAIL: [u8; 4] = [10, 13, 18, 252];     // #0A0D12
    pub const SURFACE_HEADER: [u8; 4] = [17, 22, 29, 253];   // #11161D
    pub const SURFACE_CARD: [u8; 4] = [22, 27, 34, 248];     // #161B22
    pub const SURFACE_CONTAINER: [u8; 4] = [28, 34, 44, 248];// #1C222C
    pub const SURFACE_HIGH: [u8; 4] = [38, 46, 58, 250];     // #262E3A
    pub const SURFACE_PRESSED: [u8; 4] = [48, 58, 72, 252];  // #303A48

    pub const OUTLINE: [u8; 4] = [52, 62, 76, 200];          // #343E4C
    pub const OUTLINE_SUBTLE: [u8; 4] = [42, 50, 61, 165];   // #2A323D

    pub const PRIMARY: [u8; 4] = [16, 185, 129, 255];        // #10B981 Emerald
    pub const ON_PRIMARY: [u8; 4] = [6, 32, 23, 255];
    pub const PRIMARY_CONTAINER: [u8; 4] = [16, 58, 44, 245];
    pub const ON_PRIMARY_CONTAINER: [u8; 4] = [167, 243, 208, 255];

    pub const SECONDARY: [u8; 4] = [56, 189, 248, 255];      // #38BDF8 Sky
    pub const SECONDARY_CONTAINER: [u8; 4] = [18, 48, 70, 245];
    pub const ON_SECONDARY_CONTAINER: [u8; 4] = [186, 230, 253, 255];

    pub const TERTIARY: [u8; 4] = [245, 158, 11, 255];       // #F59E0B Amber
    pub const TERTIARY_CONTAINER: [u8; 4] = [68, 44, 14, 245];
    pub const ON_TERTIARY_CONTAINER: [u8; 4] = [253, 230, 138, 255];

    pub const ERROR: [u8; 4] = [244, 63, 94, 255];           // #F43F5E Rose
    pub const ERROR_CONTAINER: [u8; 4] = [72, 22, 32, 245];
    pub const ON_ERROR_CONTAINER: [u8; 4] = [254, 205, 211, 255];

    pub const TEXT_PRIMARY: [u8; 4] = [240, 246, 252, 255];  // #F0F6FC
    pub const TEXT_SECONDARY: [u8; 4] = [155, 168, 188, 255];// #9BA8BC
    pub const TEXT_MUTED: [u8; 4] = [104, 117, 136, 255];    // #687588
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub enum FontStyle {
    Hero,     // 24px Bold
    Title,    // 19px SemiBold
    Subtitle, // 15px SemiBold
    Body,     // 14px Regular
    Label,    // 13px SemiBold
    Caption,  // 12px Regular
}

impl FontStyle {
    const ALL: [FontStyle; 6] = [
        FontStyle::Hero,
        FontStyle::Title,
        FontStyle::Subtitle,
        FontStyle::Body,
        FontStyle::Label,
        FontStyle::Caption,
    ];

    fn spec(self) -> (i32, i32) {
        match self {
            FontStyle::Hero => (24, 700),
            FontStyle::Title => (19, 600),
            FontStyle::Subtitle => (15, 600),
            FontStyle::Body => (14, 400),
            FontStyle::Label => (13, 600),
            FontStyle::Caption => (12, 400),
        }
    }

    pub fn line_height(self) -> f32 {
        self.spec().0 as f32
    }
}

#[derive(Copy, Clone)]
struct GlyphInfo {
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    w: f32,
    h: f32,
    x_off: f32,
    advance: f32,
}

struct FontAtlas {
    tex_id: c_uint,
    styles: HashMap<FontStyle, (f32, HashMap<char, GlyphInfo>)>,
}

struct GlApi {
    push_attrib: GlPushAttribFn,
    pop_attrib: GlPopAttribFn,
    push_client_attrib: GlPushClientAttribFn,
    pop_client_attrib: GlPopClientAttribFn,
    matrix_mode: GlMatrixModeFn,
    push_matrix: GlPushMatrixFn,
    pop_matrix: GlPopMatrixFn,
    load_identity: GlLoadIdentityFn,
    ortho: GlOrthoFn,
    enable: GlEnableFn,
    disable: GlDisableFn,
    blend_func: GlBlendFuncFn,
    begin: GlBeginFn,
    end: GlEndFn,
    vertex2f: GlVertex2fFn,
    tex_coord2f: GlTexCoord2fFn,
    color4ub: GlColor4ubFn,
    get_integerv: GlGetIntegervFn,
    bind_texture: GlBindTextureFn,
    tex_env_i: GlTexEnviFn,
    use_program: Option<GlUseProgramFn>,
    active_texture: Option<GlActiveTextureFn>,
    atlas: Option<FontAtlas>,
}

unsafe impl Send for GlApi {}
unsafe impl Sync for GlApi {}

static GL: OnceLock<Option<GlApi>> = OnceLock::new();

unsafe fn gl_sym(h_gl: *mut c_void, get_proc: Option<SdlGetProcAddrFn>, name: &CStr) -> *const c_void {
    let p = GetProcAddress(h_gl, name.as_ptr() as *const u8);
    if let Some(f) = p {
        return f as *const c_void;
    }
    if let Some(gp) = get_proc {
        return gp(name.as_ptr());
    }
    std::ptr::null()
}

unsafe fn build_gdi_font_atlas(
    gen_textures: GlGenTexturesFn,
    bind_texture: GlBindTextureFn,
    tex_param_i: GlTexParameteriFn,
    tex_image_2d: GlTexImage2DFn,
    pixel_store_i: GlPixelStoreiFn,
) -> Option<FontAtlas> {
    const ATLAS_W: usize = 2048;
    const ATLAS_H: usize = 1024;

    let hdc = CreateCompatibleDC(std::ptr::null_mut());
    if hdc.is_null() {
        return None;
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ATLAS_W as i32,
            biHeight: -(ATLAS_H as i32), // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [windows_sys::Win32::Graphics::Gdi::RGBQUAD {
            rgbBlue: 0,
            rgbGreen: 0,
            rgbRed: 0,
            rgbReserved: 0,
        }],
    };

    let mut bits_ptr: *mut c_void = std::ptr::null_mut();
    let hbm = CreateDIBSection(
        hdc,
        &bmi,
        DIB_RGB_COLORS,
        &mut bits_ptr,
        std::ptr::null_mut(),
        0,
    );
    if hbm.is_null() || bits_ptr.is_null() {
        if !hbm.is_null() {
            DeleteObject(hbm);
        }
        DeleteDC(hdc);
        return None;
    }

    let old_bm = SelectObject(hdc, hbm);
    let dib_slice = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, ATLAS_W * ATLAS_H * 4);
    dib_slice.fill(0);

    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, 0x00FF_FFFF);

    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let mut glyph_chars: Vec<char> = (32u8..=126u8).map(|b| b as char).collect();
    for extra in ['•', '·', '—', '–', '→', '←', '↑', '↓', 'Δ', '∞', '×', '±', '°', '✓'] {
        glyph_chars.push(extra);
    }

    let mut cur_x: usize = 2;
    let mut cur_y: usize = 2;
    let mut row_max_h: usize = 0;
    let mut styles_map = HashMap::new();

    for &style in &FontStyle::ALL {
        let (px_h, weight) = style.spec();
        let hfont = CreateFontW(
            -px_h,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            FF_DONTCARE as u32,
            face.as_ptr(),
        );
        if hfont.is_null() {
            continue;
        }
        let old_font = SelectObject(hdc, hfont);
        let mut tm: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(hdc, &mut tm);
        let font_h = (tm.tmHeight.max(px_h)) as usize;
        let mut glyphs: HashMap<char, GlyphInfo> = HashMap::with_capacity(glyph_chars.len());

        for &ch_val in &glyph_chars {
            let ch = [ch_val as u16];
            let mut sz = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(hdc, ch.as_ptr(), 1, &mut sz);
            let adv = sz.cx.max(1) as usize;
            let draw_w = adv + 4;
            let draw_h = font_h + 2;

            if cur_x + draw_w + 2 > ATLAS_W {
                cur_x = 2;
                cur_y += row_max_h + 3;
                row_max_h = 0;
            }
            if cur_y + draw_h + 2 > ATLAS_H {
                break;
            }
            row_max_h = row_max_h.max(draw_h);

            let gx = cur_x + 2;
            let gy = cur_y + 1;
            TextOutW(hdc, gx as i32, gy as i32, ch.as_ptr(), 1);

            glyphs.insert(ch_val, GlyphInfo {
                u0: (cur_x as f32) / (ATLAS_W as f32),
                v0: (cur_y as f32) / (ATLAS_H as f32),
                u1: ((cur_x + draw_w) as f32) / (ATLAS_W as f32),
                v1: ((cur_y + draw_h) as f32) / (ATLAS_H as f32),
                w: draw_w as f32,
                h: draw_h as f32,
                x_off: -2.0,
                advance: adv as f32,
            });

            cur_x += draw_w + 3;
        }

        SelectObject(hdc, old_font);
        DeleteObject(hfont);
        styles_map.insert(style, (font_h as f32, glyphs));
    }

    // Convert grayscale BGRX DIB into white+coverage RGBA texture buffer
    let mut rgba = vec![255u8; ATLAS_W * ATLAS_H * 4];
    for p in 0..(ATLAS_W * ATLAS_H) {
        let cov = dib_slice[p * 4 + 1]; // green luminance channel
        let alpha = if cov == 0 {
            0
        } else {
            let n = (cov as f32 / 255.0).powf(0.86);
            (n * 255.0).clamp(0.0, 255.0) as u8
        };
        rgba[p * 4 + 3] = alpha;
    }

    SelectObject(hdc, old_bm);
    DeleteObject(hbm);
    DeleteDC(hdc);

    let mut tex_id: c_uint = 0;
    gen_textures(1, &mut tex_id);
    if tex_id == 0 {
        return None;
    }

    pixel_store_i(GL_UNPACK_ALIGNMENT, 1);
    pixel_store_i(GL_UNPACK_ROW_LENGTH, 0);
    pixel_store_i(GL_UNPACK_SKIP_PIXELS, 0);
    pixel_store_i(GL_UNPACK_SKIP_ROWS, 0);

    bind_texture(GL_TEXTURE_2D, tex_id);
    tex_param_i(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    tex_param_i(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    tex_param_i(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    tex_param_i(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    tex_image_2d(
        GL_TEXTURE_2D,
        0,
        GL_RGBA as i32,
        ATLAS_W as i32,
        ATLAS_H as i32,
        0,
        GL_RGBA,
        GL_UNSIGNED_BYTE,
        rgba.as_ptr() as *const c_void,
    );
    bind_texture(GL_TEXTURE_2D, 0);

    Some(FontAtlas {
        tex_id,
        styles: styles_map,
    })
}

pub unsafe fn ensure_gl(get_proc: Option<SdlGetProcAddrFn>) -> bool {
    let api = GL.get_or_init(|| {
        let h_gl = GetModuleHandleA(b"OPENGL32.dll\0".as_ptr());
        if h_gl.is_null() {
            return None;
        }
        macro_rules! load {
            ($name:expr, $ty:ty) => {{
                let p = gl_sym(h_gl, get_proc, $name);
                if p.is_null() {
                    return None;
                }
                std::mem::transmute::<*const c_void, $ty>(p)
            }};
        }
        let use_program = {
            let p = gl_sym(h_gl, get_proc, c"glUseProgram");
            if p.is_null() { None } else { Some(std::mem::transmute(p)) }
        };
        let active_texture = {
            let p = gl_sym(h_gl, get_proc, c"glActiveTexture");
            if p.is_null() { None } else { Some(std::mem::transmute(p)) }
        };

        let gen_textures: GlGenTexturesFn = load!(c"glGenTextures", GlGenTexturesFn);
        let bind_texture: GlBindTextureFn = load!(c"glBindTexture", GlBindTextureFn);
        let tex_param_i: GlTexParameteriFn = load!(c"glTexParameteri", GlTexParameteriFn);
        let tex_image_2d: GlTexImage2DFn = load!(c"glTexImage2D", GlTexImage2DFn);
        let pixel_store_i: GlPixelStoreiFn = load!(c"glPixelStorei", GlPixelStoreiFn);

        let atlas = build_gdi_font_atlas(
            gen_textures,
            bind_texture,
            tex_param_i,
            tex_image_2d,
            pixel_store_i,
        );

        Some(GlApi {
            push_attrib: load!(c"glPushAttrib", GlPushAttribFn),
            pop_attrib: load!(c"glPopAttrib", GlPopAttribFn),
            push_client_attrib: load!(c"glPushClientAttrib", GlPushClientAttribFn),
            pop_client_attrib: load!(c"glPopClientAttrib", GlPopClientAttribFn),
            matrix_mode: load!(c"glMatrixMode", GlMatrixModeFn),
            push_matrix: load!(c"glPushMatrix", GlPushMatrixFn),
            pop_matrix: load!(c"glPopMatrix", GlPopMatrixFn),
            load_identity: load!(c"glLoadIdentity", GlLoadIdentityFn),
            ortho: load!(c"glOrtho", GlOrthoFn),
            enable: load!(c"glEnable", GlEnableFn),
            disable: load!(c"glDisable", GlDisableFn),
            blend_func: load!(c"glBlendFunc", GlBlendFuncFn),
            begin: load!(c"glBegin", GlBeginFn),
            end: load!(c"glEnd", GlEndFn),
            vertex2f: load!(c"glVertex2f", GlVertex2fFn),
            tex_coord2f: load!(c"glTexCoord2f", GlTexCoord2fFn),
            color4ub: load!(c"glColor4ub", GlColor4ubFn),
            get_integerv: load!(c"glGetIntegerv", GlGetIntegervFn),
            bind_texture,
            tex_env_i: load!(c"glTexEnvi", GlTexEnviFn),
            use_program,
            active_texture,
            atlas,
        })
    });
    api.is_some()
}

pub struct GlCanvas<'a> {
    gl: &'a GlApi,
    prev_prog: c_int,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub mouse_clicked: bool,
    pub mouse_down: bool,
}

impl<'a> GlCanvas<'a> {
    pub unsafe fn begin(
        w: f32,
        h: f32,
        mouse_x: f32,
        mouse_y: f32,
        mouse_clicked: bool,
        mouse_down: bool,
    ) -> Option<Self> {
        let gl = GL.get()?.as_ref()?;
        let mut prev_prog: c_int = 0;
        (gl.get_integerv)(GL_CURRENT_PROGRAM, &mut prev_prog);
        if let Some(use_prog) = gl.use_program {
            use_prog(0);
        }

        (gl.push_client_attrib)(GL_ALL_CLIENT_ATTRIB_BITS);
        (gl.push_attrib)(GL_ALL_ATTRIB_BITS);
        if let Some(active_tex) = gl.active_texture {
            active_tex(GL_TEXTURE0 + 1);
            (gl.disable)(GL_TEXTURE_2D);
            active_tex(GL_TEXTURE0);
        }
        (gl.disable)(GL_DEPTH_TEST);
        (gl.disable)(GL_CULL_FACE);
        (gl.disable)(GL_SCISSOR_TEST);
        (gl.disable)(GL_TEXTURE_2D);
        (gl.disable)(GL_LIGHTING);
        (gl.enable)(GL_BLEND);
        (gl.blend_func)(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);

        (gl.matrix_mode)(GL_PROJECTION);
        (gl.push_matrix)();
        (gl.load_identity)();
        (gl.ortho)(0.0, w as f64, h as f64, 0.0, -1.0, 1.0);

        (gl.matrix_mode)(GL_MODELVIEW);
        (gl.push_matrix)();
        (gl.load_identity)();

        Some(Self {
            gl,
            prev_prog,
            mouse_x,
            mouse_y,
            mouse_clicked,
            mouse_down,
        })
    }

    pub fn hovered(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.mouse_x >= x && self.mouse_x <= x + w && self.mouse_y >= y && self.mouse_y <= y + h
    }

    pub unsafe fn rect(&self, x: f32, y: f32, w: f32, h: f32, rgba: [u8; 4]) {
        (self.gl.color4ub)(rgba[0], rgba[1], rgba[2], rgba[3]);
        (self.gl.begin)(GL_QUADS);
        (self.gl.vertex2f)(x, y);
        (self.gl.vertex2f)(x + w, y);
        (self.gl.vertex2f)(x + w, y + h);
        (self.gl.vertex2f)(x, y + h);
        (self.gl.end)();
    }

    pub unsafe fn rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, rgba: [u8; 4]) {
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        if r <= 0.6 {
            self.rect(x, y, w, h, rgba);
            return;
        }
        const SEGS: usize = 7;
        (self.gl.color4ub)(rgba[0], rgba[1], rgba[2], rgba[3]);
        (self.gl.begin)(GL_TRIANGLE_FAN);
        (self.gl.vertex2f)(x + w * 0.5, y + h * 0.5);

        let corners = [
            (x + w - r, y + r, -FRAC_PI_2),     // top-right
            (x + w - r, y + h - r, 0.0),         // bottom-right
            (x + r, y + h - r, FRAC_PI_2),       // bottom-left
            (x + r, y + r, std::f32::consts::PI), // top-left
        ];
        for (cx, cy, start_a) in corners {
            for s in 0..=SEGS {
                let a = start_a + (s as f32 / SEGS as f32) * FRAC_PI_2;
                (self.gl.vertex2f)(cx + a.cos() * r, cy + a.sin() * r);
            }
        }
        // Close back to first vertex
        (self.gl.vertex2f)(x + w - r, y);
        (self.gl.end)();
    }

    pub unsafe fn rounded_outline(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        thickness: f32,
        rgba: [u8; 4],
    ) {
        let r_out = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let r_in = (r_out - thickness).max(0.0);
        const SEGS: usize = 7;

        (self.gl.color4ub)(rgba[0], rgba[1], rgba[2], rgba[3]);
        (self.gl.begin)(GL_TRIANGLE_STRIP);

        let corners = [
            (x + w - r_out, y + r_out, -FRAC_PI_2),
            (x + w - r_out, y + h - r_out, 0.0),
            (x + r_out, y + h - r_out, FRAC_PI_2),
            (x + r_out, y + r_out, std::f32::consts::PI),
        ];
        for (cx, cy, start_a) in corners {
            for s in 0..=SEGS {
                let a = start_a + (s as f32 / SEGS as f32) * FRAC_PI_2;
                let ca = a.cos();
                let sa = a.sin();
                (self.gl.vertex2f)(cx + ca * r_out, cy + sa * r_out);
                (self.gl.vertex2f)(cx + ca * r_in, cy + sa * r_in);
            }
        }
        (self.gl.vertex2f)(x + w - r_out, y);
        (self.gl.vertex2f)(x + w - r_out, y + thickness);
        (self.gl.end)();
    }

    pub unsafe fn circle(&self, cx: f32, cy: f32, r: f32, rgba: [u8; 4]) {
        const SEGS: usize = 22;
        (self.gl.color4ub)(rgba[0], rgba[1], rgba[2], rgba[3]);
        (self.gl.begin)(GL_TRIANGLE_FAN);
        (self.gl.vertex2f)(cx, cy);
        for s in 0..=SEGS {
            let a = (s as f32 / SEGS as f32) * std::f32::consts::TAU;
            (self.gl.vertex2f)(cx + a.cos() * r, cy + a.sin() * r);
        }
        (self.gl.end)();
    }

    pub unsafe fn elevation_shadow(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        for (spread, dy, alpha) in [(12.0, 6.0, 12), (8.0, 4.0, 18), (4.0, 2.0, 26), (2.0, 1.0, 34)] {
            self.rounded_rect(
                x - spread * 0.5,
                y + dy - spread * 0.25,
                w + spread,
                h + spread * 0.75,
                r + spread * 0.4,
                [0, 0, 0, alpha],
            );
        }
    }

    // ----------------------------------------------------------------------
    // Font Measurement & Drawing
    // ----------------------------------------------------------------------
    pub fn text_width(&self, style: FontStyle, s: &str) -> f32 {
        if let Some(atlas) = &self.gl.atlas {
            if let Some((_, glyphs)) = atlas.styles.get(&style) {
                let fallback = glyphs.get(&'?').copied();
                let mut w = 0.0;
                for ch in s.chars() {
                    if let Some(g) = glyphs.get(&ch).or(fallback.as_ref()) {
                        w += g.advance;
                    }
                }
                return w;
            }
        }
        (s.len() as f32) * 8.0
    }

    pub fn ellipsize(&self, style: FontStyle, s: &str, max_w: f32) -> String {
        if self.text_width(style, s) <= max_w {
            return s.to_string();
        }
        let ell = "...";
        let ell_w = self.text_width(style, ell);
        if max_w <= ell_w {
            return ell.to_string();
        }
        let mut out = String::new();
        let mut acc = 0.0;
        for ch in s.chars() {
            let mut tmp = [0u8; 4];
            let cw = self.text_width(style, ch.encode_utf8(&mut tmp));
            if acc + cw + ell_w > max_w {
                break;
            }
            out.push(ch);
            acc += cw;
        }
        out.push_str(ell);
        out
    }

    pub unsafe fn text(&self, x: f32, y: f32, style: FontStyle, s: &str, rgba: [u8; 4]) {
        if s.is_empty() {
            return;
        }
        if let Some(atlas) = &self.gl.atlas {
            if let Some((_, glyphs)) = atlas.styles.get(&style) {
                (self.gl.enable)(GL_TEXTURE_2D);
                (self.gl.bind_texture)(GL_TEXTURE_2D, atlas.tex_id);
                (self.gl.tex_env_i)(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE);
                (self.gl.color4ub)(rgba[0], rgba[1], rgba[2], rgba[3]);
                (self.gl.begin)(GL_QUADS);
                let mut pen_x = x.round();
                let pen_y = y.round();
                let fallback = glyphs.get(&'?').copied();
                for ch in s.chars() {
                    let Some(g) = glyphs.get(&ch).or(fallback.as_ref()) else {
                        continue;
                    };
                    if ch != ' ' {
                        let gx = (pen_x + g.x_off).round();
                        let gy = pen_y;
                        (self.gl.tex_coord2f)(g.u0, g.v0);
                        (self.gl.vertex2f)(gx, gy);
                        (self.gl.tex_coord2f)(g.u1, g.v0);
                        (self.gl.vertex2f)(gx + g.w, gy);
                        (self.gl.tex_coord2f)(g.u1, g.v1);
                        (self.gl.vertex2f)(gx + g.w, gy + g.h);
                        (self.gl.tex_coord2f)(g.u0, g.v1);
                        (self.gl.vertex2f)(gx, gy + g.h);
                    }
                    pen_x += g.advance;
                }
                (self.gl.end)();
                (self.gl.bind_texture)(GL_TEXTURE_2D, 0);
                (self.gl.disable)(GL_TEXTURE_2D);
                return;
            }
        }
        self.fallback_text(x, y, 1.8, s, rgba);
    }

    pub unsafe fn text_centered(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        style: FontStyle,
        s: &str,
        rgba: [u8; 4],
    ) {
        let tw = self.text_width(style, s);
        let lh = style.line_height();
        let tx = x + (w - tw) * 0.5;
        let ty = y + (h - lh) * 0.5 - 1.0;
        self.text(tx, ty, style, s, rgba);
    }

    unsafe fn fallback_text(&self, mut x: f32, y: f32, scale: f32, s: &str, rgba: [u8; 4]) {
        (self.gl.color4ub)(rgba[0], rgba[1], rgba[2], rgba[3]);
        (self.gl.begin)(GL_QUADS);
        for ch in s.bytes() {
            let glyph = glyph_5x7(ch);
            for (col, &bits) in glyph.iter().enumerate() {
                for row in 0..7 {
                    if (bits >> row) & 1 != 0 {
                        let px = x + (col as f32) * scale;
                        let py = y + (row as f32) * scale;
                        (self.gl.vertex2f)(px, py);
                        (self.gl.vertex2f)(px + scale, py);
                        (self.gl.vertex2f)(px + scale, py + scale);
                        (self.gl.vertex2f)(px, py + scale);
                    }
                }
            }
            x += 6.0 * scale;
        }
        (self.gl.end)();
    }

    // ----------------------------------------------------------------------
    // Material Design 3 Widgets
    // ----------------------------------------------------------------------
    pub unsafe fn md_card(&self, x: f32, y: f32, w: f32, h: f32) {
        self.rounded_rect(x, y, w, h, 12.0, theme::SURFACE_CARD);
        self.rounded_outline(x, y, w, h, 12.0, 1.0, theme::OUTLINE_SUBTLE);
    }

    pub unsafe fn md_button(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        active: bool,
        style: FontStyle,
    ) -> bool {
        let hov = self.hovered(x, y, w, h);
        let bg = if active {
            if hov && self.mouse_down {
                [56, 170, 128, 255]
            } else if hov {
                [38, 108, 82, 250]
            } else {
                theme::PRIMARY_CONTAINER
            }
        } else if hov && self.mouse_down {
            theme::SURFACE_PRESSED
        } else if hov {
            theme::SURFACE_HIGH
        } else {
            theme::SURFACE_CONTAINER
        };
        let border = if active {
            theme::PRIMARY
        } else if hov {
            [92, 110, 145, 220]
        } else {
            theme::OUTLINE_SUBTLE
        };
        let fg = if active {
            theme::ON_PRIMARY_CONTAINER
        } else {
            theme::TEXT_PRIMARY
        };

        let r = (h * 0.28).clamp(6.0, 12.0);
        self.rounded_rect(x, y, w, h, r, bg);
        self.rounded_outline(x, y, w, h, r, 1.0, border);
        self.text_centered(x, y, w, h, style, label, fg);
        hov && self.mouse_clicked
    }

    pub unsafe fn md_pill(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        active: bool,
        accent_bg: [u8; 4],
        accent_fg: [u8; 4],
    ) -> bool {
        let hov = self.hovered(x, y, w, h);
        let r = h * 0.5;
        let bg = if active {
            accent_bg
        } else if hov && self.mouse_down {
            theme::SURFACE_PRESSED
        } else if hov {
            theme::SURFACE_HIGH
        } else {
            theme::SURFACE_CONTAINER
        };
        let fg = if active { accent_fg } else { theme::TEXT_SECONDARY };
        self.rounded_rect(x, y, w, h, r, bg);
        if active {
            self.rounded_outline(x, y, w, h, r, 1.0, [accent_fg[0], accent_fg[1], accent_fg[2], 140]);
        } else if hov {
            self.rounded_outline(x, y, w, h, r, 1.0, theme::OUTLINE);
        } else {
            self.rounded_outline(x, y, w, h, r, 1.0, theme::OUTLINE_SUBTLE);
        }
        self.text_centered(x, y, w, h, FontStyle::Label, label, fg);
        hov && self.mouse_clicked
    }

    pub unsafe fn md_switch(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        checked: bool,
        title: &str,
        subtitle: &str,
    ) -> bool {
        let hov = self.hovered(x, y, w, h);
        let card_bg = if hov && self.mouse_down {
            theme::SURFACE_PRESSED
        } else if hov {
            theme::SURFACE_HIGH
        } else if checked {
            [24, 42, 42, 235]
        } else {
            theme::SURFACE_CONTAINER
        };
        self.rounded_rect(x, y, w, h, 10.0, card_bg);
        self.rounded_outline(
            x,
            y,
            w,
            h,
            10.0,
            1.0,
            if checked {
                [theme::PRIMARY[0], theme::PRIMARY[1], theme::PRIMARY[2], 150]
            } else if hov {
                theme::OUTLINE
            } else {
                theme::OUTLINE_SUBTLE
            },
        );

        let text_top = if subtitle.is_empty() {
            y + (h - FontStyle::Subtitle.line_height()) * 0.5 - 1.0
        } else {
            y + 8.0
        };
        self.text(
            x + 14.0,
            text_top,
            FontStyle::Subtitle,
            title,
            if checked { theme::ON_PRIMARY_CONTAINER } else { theme::TEXT_PRIMARY },
        );
        if !subtitle.is_empty() {
            self.text(
                x + 14.0,
                text_top + 20.0,
                FontStyle::Caption,
                subtitle,
                theme::TEXT_SECONDARY,
            );
        }

        // Material 3 Switch track + circular thumb on right
        let sw_w = 46.0;
        let sw_h = 26.0;
        let sx = x + w - sw_w - 14.0;
        let sy = y + (h - sw_h) * 0.5;
        let track_bg = if checked { theme::PRIMARY } else { [54, 63, 82, 255] };
        self.rounded_rect(sx, sy, sw_w, sw_h, sw_h * 0.5, track_bg);
        if !checked {
            self.rounded_outline(sx, sy, sw_w, sw_h, sw_h * 0.5, 1.5, [132, 146, 174, 220]);
        }
        let thumb_r = if checked { 9.5 } else { 7.5 };
        let thumb_cx = if checked { sx + sw_w - 13.0 } else { sx + 13.0 };
        let thumb_cy = sy + sw_h * 0.5;
        if hov {
            self.circle(thumb_cx, thumb_cy, 15.0, [255, 255, 255, 26]);
        }
        self.circle(
            thumb_cx,
            thumb_cy,
            thumb_r,
            if checked { theme::ON_PRIMARY } else { [175, 186, 208, 255] },
        );

        hov && self.mouse_clicked
    }

    pub unsafe fn md_slider(
        &self,
        id: u32,
        active_slider: &mut u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        min_v: i32,
        max_v: i32,
        current: Option<i32>,
        accent: [u8; 4],
    ) -> Option<i32> {
        let hov = self.hovered(x, y, w, h);
        if hov && self.mouse_clicked {
            *active_slider = id;
        }
        if !self.mouse_down && *active_slider == id {
            *active_slider = 0;
        }
        let dragging = *active_slider == id && self.mouse_down;

        let track_x = x + 10.0;
        let track_w = (w - 20.0).max(20.0);
        let track_h = 6.0;
        let track_y = y + (h - track_h) * 0.5;

        // Track background
        self.rounded_rect(track_x, track_y, track_w, track_h, 3.0, [48, 57, 76, 255]);

        let span = (max_v - min_v).max(1) as f32;
        if let Some(val) = current {
            let frac = ((val - min_v) as f32 / span).clamp(0.0, 1.0);
            let fw = (track_w * frac).max(6.0);
            self.rounded_rect(track_x, track_y, fw, track_h, 3.0, accent);

            let kx = track_x + track_w * frac;
            let ky = y + h * 0.5;
            if dragging || hov {
                self.circle(kx, ky, 15.0, [accent[0], accent[1], accent[2], 52]);
            }
            self.circle(kx, ky, if dragging { 9.5 } else { 8.0 }, [242, 246, 255, 255]);
            self.circle(kx, ky, 4.0, accent);
        } else {
            // Subtle centered dot indicator when OFF
            if hov {
                self.rounded_outline(track_x, track_y, track_w, track_h, 3.0, 1.0, theme::OUTLINE);
            }
        }

        if dragging || (hov && self.mouse_clicked) {
            let t = ((self.mouse_x - track_x) / track_w).clamp(0.0, 1.0);
            let val = min_v + (t * span).round() as i32;
            Some(val.clamp(min_v, max_v))
        } else {
            None
        }
    }

    pub unsafe fn md_nav_item(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        sub: &str,
        active: bool,
        icon_idx: usize,
    ) -> bool {
        let hov = self.hovered(x, y, w, h);
        if active {
            self.rounded_rect(x, y, w, h, 12.0, theme::PRIMARY_CONTAINER);
            self.rounded_outline(
                x,
                y,
                w,
                h,
                12.0,
                1.0,
                [theme::PRIMARY[0], theme::PRIMARY[1], theme::PRIMARY[2], 110],
            );
            // Active pill indicator strip on left
            self.rounded_rect(x + 4.0, y + 11.0, 4.0, h - 22.0, 2.0, theme::PRIMARY);
        } else if hov && self.mouse_down {
            self.rounded_rect(x, y, w, h, 12.0, theme::SURFACE_PRESSED);
        } else if hov {
            self.rounded_rect(x, y, w, h, 12.0, theme::SURFACE_CONTAINER);
        }

        let ic_col = if active { theme::PRIMARY } else { theme::TEXT_SECONDARY };
        self.draw_nav_icon(x + 22.0, y + h * 0.5, icon_idx, ic_col);

        self.text(
            x + 40.0,
            y + 8.0,
            FontStyle::Subtitle,
            label,
            if active { theme::ON_PRIMARY_CONTAINER } else { theme::TEXT_PRIMARY },
        );
        self.text(
            x + 40.0,
            y + 27.0,
            FontStyle::Caption,
            sub,
            if active { [145, 215, 185, 235] } else { theme::TEXT_MUTED },
        );
        hov && self.mouse_clicked
    }

    unsafe fn draw_nav_icon(&self, cx: f32, cy: f32, idx: usize, col: [u8; 4]) {
        match idx {
            0 => {
                // Bar chart (Stats)
                self.rounded_rect(cx - 7.0, cy - 1.0, 3.5, 8.0, 1.0, col);
                self.rounded_rect(cx - 1.75, cy - 7.0, 3.5, 14.0, 1.0, col);
                self.rounded_rect(cx + 3.5, cy - 4.0, 3.5, 11.0, 1.0, col);
            }
            1 => {
                // Person silhouette (Age & Roles)
                self.circle(cx, cy - 4.0, 3.8, col);
                self.rounded_rect(cx - 6.5, cy + 1.5, 13.0, 6.0, 3.0, col);
            }
            2 => {
                // Target / Sliders (Match Chances)
                self.rounded_rect(cx - 7.5, cy - 4.0, 15.0, 2.2, 1.0, col);
                self.circle(cx - 2.0, cy - 2.9, 2.8, col);
                self.rounded_rect(cx - 7.5, cy + 2.5, 15.0, 2.2, 1.0, col);
                self.circle(cx + 3.0, cy + 3.6, 2.8, col);
            }
            3 => {
                // Shield / Club (Club & Rules)
                self.rounded_rect(cx - 6.5, cy - 6.5, 13.0, 13.0, 3.5, col);
                self.circle(cx, cy, 2.6, theme::SURFACE_RAIL);
            }
            4 => {
                // Sun / Pitch (Match & Pitch)
                self.circle(cx, cy - 1.0, 4.2, col);
                self.rounded_rect(cx - 7.5, cy + 5.0, 15.0, 2.5, 1.2, col);
            }
            5 => {
                // Lightning / Bulk Grid
                self.rounded_rect(cx - 6.5, cy - 6.5, 5.5, 5.5, 1.5, col);
                self.rounded_rect(cx + 1.0, cy - 6.5, 5.5, 5.5, 1.5, col);
                self.rounded_rect(cx - 6.5, cy + 1.0, 5.5, 5.5, 1.5, col);
                self.rounded_rect(cx + 1.0, cy + 1.0, 5.5, 5.5, 1.5, col);
            }
            6 => {
                // Scout Radar / Gem Lens (Scout & Invest)
                self.rounded_outline(cx - 6.5, cy - 6.5, 13.0, 13.0, 6.5, 1.6, col);
                self.circle(cx, cy, 2.6, col);
                self.rounded_rect(cx + 4.2, cy + 4.2, 3.6, 1.8, 0.9, col);
            }
            7 => {
                // Training Dumbbell / Progression Bars
                self.rounded_rect(cx - 7.5, cy - 1.2, 15.0, 2.4, 1.0, col);
                self.rounded_rect(cx - 7.0, cy - 5.5, 3.0, 11.0, 1.2, col);
                self.rounded_rect(cx + 4.0, cy - 5.5, 3.0, 11.0, 1.2, col);
            }
            _ => {
                // Career Logger Document / Graph Icon
                self.rounded_outline(cx - 6.0, cy - 7.0, 12.0, 14.0, 2.2, 1.4, col);
                self.rounded_rect(cx - 3.5, cy - 3.0, 7.0, 1.8, 0.8, col);
                self.rounded_rect(cx - 3.5, cy + 0.5, 5.0, 1.8, 0.8, col);
                self.rounded_rect(cx - 3.5, cy + 4.0, 7.0, 1.8, 0.8, col);
            }
        }
    }

    pub unsafe fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, rgba: [u8; 4]) {
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let nx = -dy / len * (thickness * 0.5);
        let ny = dx / len * (thickness * 0.5);
        (self.gl.color4ub)(rgba[0], rgba[1], rgba[2], rgba[3]);
        (self.gl.begin)(GL_TRIANGLES);
        (self.gl.vertex2f)(x1 + nx, y1 + ny);
        (self.gl.vertex2f)(x2 + nx, y2 + ny);
        (self.gl.vertex2f)(x2 - nx, y2 - ny);
        (self.gl.vertex2f)(x1 + nx, y1 + ny);
        (self.gl.vertex2f)(x2 - nx, y2 - ny);
        (self.gl.vertex2f)(x1 - nx, y1 - ny);
        (self.gl.end)();
    }

    pub unsafe fn draw_section_header(&self, x: f32, y: f32, w: f32, label: &str) {
        self.text(x, y, FontStyle::Caption, label, theme::TEXT_MUTED);
        let lw = self.text_width(FontStyle::Caption, label);
        let lx = x + lw + 10.0;
        if x + w > lx + 8.0 {
            self.rect(lx, y + 7.5, (x + w) - lx, 1.0, theme::OUTLINE_SUBTLE);
        }
    }

    pub unsafe fn draw_benchmark_bar(
        &self,
        x: f32,
        y: f32,
        w: f32,
        label: &str,
        cur: i32,
        peak: i32,
        max_bench: i32,
        col: [u8; 4],
    ) {
        let mb = max_bench.max(1) as f32;
        self.text(x, y, FontStyle::Caption, label, theme::TEXT_SECONDARY);
        let val_s = if peak > cur {
            format!("{} → {} / {}%", cur, peak, max_bench)
        } else {
            format!("{} / {}%", cur, max_bench)
        };
        let vw = self.text_width(FontStyle::Caption, &val_s);
        self.text(x + w - vw, y, FontStyle::Caption, &val_s, col);
        let ty = y + 18.0;
        self.rounded_rect(x, ty, w, 7.0, 3.5, theme::SURFACE_HIGH);
        let pw = ((peak.clamp(0, max_bench) as f32) / mb) * w;
        self.rounded_rect(x, ty, pw, 7.0, 3.5, [col[0], col[1], col[2], 90]);
        let cw = ((cur.clamp(0, max_bench) as f32) / mb) * w;
        self.rounded_rect(x, ty, cw, 7.0, 3.5, col);
    }

    pub unsafe fn draw_kpi_card(&self, x: f32, y: f32, w: f32, h: f32, label: &str, val: &str, col: [u8; 4]) {
        self.rounded_rect(x, y, w, h, 10.0, theme::SURFACE_CARD);
        self.rounded_outline(x, y, w, h, 10.0, 1.0, theme::OUTLINE_SUBTLE);
        self.rounded_rect(x + 12.0, y + 12.0, 3.0, h - 24.0, 1.5, col);
        self.text(x + 22.0, y + 10.0, FontStyle::Caption, label, theme::TEXT_MUTED);
        self.text(x + 22.0, y + 26.0, FontStyle::Hero, val, col);
    }

    pub unsafe fn draw_radar_hex(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        labels: &[&str; 6],
        cur_vals: &[f32; 6],
        peak_vals: &[f32; 6],
        col_cur: [u8; 4],
        col_peak: [u8; 4],
    ) {
        let ang = |i: usize| -> f32 { -FRAC_PI_2 + (i as f32) * (std::f32::consts::TAU / 6.0) };
        // Concentric grid rings
        for ring in [0.33f32, 0.66, 1.0] {
            let r = radius * ring;
            for i in 0..6 {
                let a0 = ang(i);
                let a1 = ang((i + 1) % 6);
                self.draw_line(
                    cx + a0.cos() * r, cy + a0.sin() * r,
                    cx + a1.cos() * r, cy + a1.sin() * r,
                    1.0, theme::OUTLINE_SUBTLE,
                );
            }
        }
        // Spokes & labels
        for i in 0..6 {
            let a = ang(i);
            self.draw_line(cx, cy, cx + a.cos() * radius, cy + a.sin() * radius, 1.0, theme::OUTLINE_SUBTLE);
            let lx = cx + a.cos() * (radius + 20.0);
            let ly = cy + a.sin() * (radius + 16.0);
            let tw = self.text_width(FontStyle::Caption, labels[i]);
            self.text(lx - tw * 0.5, ly - 6.0, FontStyle::Caption, labels[i], theme::TEXT_SECONDARY);
        }
        // Peak polygon (translucent fill + outline)
        (self.gl.color4ub)(col_peak[0], col_peak[1], col_peak[2], 42);
        (self.gl.begin)(GL_TRIANGLE_FAN);
        (self.gl.vertex2f)(cx, cy);
        for i in 0..=6 {
            let idx = i % 6;
            let a = ang(idx);
            let r = radius * peak_vals[idx].clamp(0.05, 1.0);
            (self.gl.vertex2f)(cx + a.cos() * r, cy + a.sin() * r);
        }
        (self.gl.end)();
        // Current polygon
        (self.gl.color4ub)(col_cur[0], col_cur[1], col_cur[2], 78);
        (self.gl.begin)(GL_TRIANGLE_FAN);
        (self.gl.vertex2f)(cx, cy);
        for i in 0..=6 {
            let idx = i % 6;
            let a = ang(idx);
            let r = radius * cur_vals[idx].clamp(0.05, 1.0);
            (self.gl.vertex2f)(cx + a.cos() * r, cy + a.sin() * r);
        }
        (self.gl.end)();
        for i in 0..6 {
            let a0 = ang(i);
            let a1 = ang((i + 1) % 6);
            let r0 = radius * cur_vals[i].clamp(0.05, 1.0);
            let r1 = radius * cur_vals[(i + 1) % 6].clamp(0.05, 1.0);
            self.draw_line(
                cx + a0.cos() * r0, cy + a0.sin() * r0,
                cx + a1.cos() * r1, cy + a1.sin() * r1,
                1.8, col_cur,
            );
            self.circle(cx + a0.cos() * r0, cy + a0.sin() * r0, 2.8, col_cur);
        }
    }
}

impl<'a> Drop for GlCanvas<'a> {
    fn drop(&mut self) {
        unsafe {
            (self.gl.matrix_mode)(GL_MODELVIEW);
            (self.gl.pop_matrix)();
            (self.gl.matrix_mode)(GL_PROJECTION);
            (self.gl.pop_matrix)();
            (self.gl.pop_attrib)();
            (self.gl.pop_client_attrib)();
            if let Some(use_prog) = self.gl.use_program {
                use_prog(self.prev_prog as c_uint);
            }
        }
    }
}

/// Fallback 5x7 ASCII bitmap font if GDI font atlas is ever unavailable.
fn glyph_5x7(ch: u8) -> [u8; 5] {
    match ch {
        b' ' => [0x00, 0x00, 0x00, 0x00, 0x00],
        b'!' => [0x00, 0x00, 0x5F, 0x00, 0x00],
        b'%' => [0x23, 0x13, 0x08, 0x64, 0x62],
        b'+' => [0x08, 0x08, 0x3E, 0x08, 0x08],
        b'-' => [0x08, 0x08, 0x08, 0x08, 0x08],
        b'.' => [0x00, 0x60, 0x60, 0x00, 0x00],
        b'/' => [0x20, 0x10, 0x08, 0x04, 0x02],
        b'0' => [0x3E, 0x51, 0x49, 0x45, 0x3E],
        b'1' => [0x00, 0x42, 0x7F, 0x40, 0x00],
        b'2' => [0x42, 0x61, 0x51, 0x49, 0x46],
        b'3' => [0x21, 0x41, 0x45, 0x4B, 0x31],
        b'4' => [0x18, 0x14, 0x12, 0x7F, 0x10],
        b'5' => [0x27, 0x45, 0x45, 0x45, 0x39],
        b'6' => [0x3C, 0x4A, 0x49, 0x49, 0x30],
        b'7' => [0x01, 0x71, 0x09, 0x05, 0x03],
        b'8' => [0x36, 0x49, 0x49, 0x49, 0x36],
        b'9' => [0x06, 0x49, 0x49, 0x29, 0x1E],
        b':' => [0x00, 0x36, 0x36, 0x00, 0x00],
        b'A'..=b'Z' => [0x7E, 0x11, 0x11, 0x11, 0x7E],
        b'a'..=b'z' => [0x38, 0x44, 0x44, 0x48, 0x7F],
        _ => [0x3E, 0x41, 0x41, 0x41, 0x3E],
    }
}
