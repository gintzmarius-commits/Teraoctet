//! Ce que le bureau dessine lui-même : le fond, les icônes, les formes arrondies, les textes.
use std::path::Path;
use std::sync::Arc;

use resvg::{tiny_skia, usvg};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                surface::WaylandSurfaceRenderElement,
                texture::{TextureBuffer, TextureRenderElement},
                utils::{RelocateRenderElement, RescaleRenderElement},
                Kind,
            },
            gles::{element::PixelShaderElement, GlesError, GlesPixelProgram, GlesRenderer, GlesTexture, Uniform, UniformName, UniformType},
        },
    },
    render_elements,
    utils::{Logical, Point, Rectangle, Size, Transform},
};

render_elements! {
    pub Morceau<=GlesRenderer>;
    Fenetre=WaylandSurfaceRenderElement<GlesRenderer>,
    EnVol=RelocateRenderElement<RescaleRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>>,
    Image=TextureRenderElement<GlesTexture>,
    Forme=PixelShaderElement,
}

/// Un rectangle à coins ronds, dégradé de haut en bas, avec une ombre douce dans la marge.
const FORME: &str = r#"
precision highp float;
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
uniform vec2 size;
varying vec2 v_coords;
uniform vec4 haut;
uniform vec4 bas;
uniform float rayon;
uniform float marge;
uniform float ombre;
uniform float lisere;

float bord(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

void main() {
    vec2 p = v_coords * size - size * 0.5;
    vec2 b = size * 0.5 - marge;
    float d = bord(p, b, min(rayon, min(b.x, b.y)));
    vec4 c = mix(haut, bas, clamp((p.y + b.y) / (2.0 * b.y), 0.0, 1.0));
    float dedans = clamp(0.5 - d, 0.0, 1.0);
    c = mix(c, vec4(1.0), lisere * clamp(1.5 - abs(d + 1.0), 0.0, 1.0));
    float o = 0.0;
    if (ombre > 0.0) {
        float e = clamp(bord(p - vec2(0.0, marge * 0.28), b, rayon) / marge, 0.0, 1.0);
        o = ombre * (1.0 - e) * (1.0 - e) * (1.0 - dedans);
    }
    float a = c.a * dedans;
    gl_FragColor = (vec4(c.rgb * a, a) + vec4(vec3(0.02, 0.08, 0.23) * o, o) * (1.0 - a)) * alpha;
}
"#;

/// Une image déjà sur la carte graphique.
pub struct Dessin {
    tampon: TextureBuffer<GlesTexture>,
    pub taille: Size<f64, Logical>,
}

pub struct Pinceau {
    forme: GlesPixelProgram,
    options: usvg::Options<'static>,
}

pub struct Tuile {
    pub haut: [f32; 4],
    pub bas: [f32; 4],
    pub rayon: f32,
    pub marge: f32,
    pub ombre: f32,
    /// Un trait clair tout autour, de 0 à 1.
    pub lisere: f32,
}

impl Tuile {
    pub fn unie(c: [f32; 4], rayon: f32) -> Self {
        Self { haut: c, bas: c, rayon, marge: 0.0, ombre: 0.0, lisere: 0.0 }
    }
}

impl Pinceau {
    pub fn new(r: &mut GlesRenderer) -> Result<Self, GlesError> {
        let forme = r.compile_custom_pixel_shader(
            FORME,
            &[
                UniformName::new("haut", UniformType::_4f),
                UniformName::new("bas", UniformType::_4f),
                UniformName::new("rayon", UniformType::_1f),
                UniformName::new("marge", UniformType::_1f),
                UniformName::new("ombre", UniformType::_1f),
                UniformName::new("lisere", UniformType::_1f),
            ],
        )?;
        let mut polices = usvg::fontdb::Database::new();
        for f in std::fs::read_dir("/usr/share/fonts/truetype/figtree").into_iter().flatten().flatten() {
            if f.path().extension().is_some_and(|e| e == "ttf") {
                polices.load_font_data(std::fs::read(f.path()).unwrap_or_default());
            }
        }
        let options = usvg::Options { fontdb: Arc::new(polices), font_family: "Figtree".into(), resources_dir: Some("/".into()), ..Default::default() };
        Ok(Self { forme, options })
    }

    pub fn tuile(&self, zone: Rectangle<f64, Logical>, t: &Tuile, alpha: f64) -> Morceau {
        let m = t.marge as f64;
        let zone = Rectangle::new((zone.loc.x - m, zone.loc.y - m).into(), (zone.size.w + 2.0 * m, zone.size.h + 2.0 * m).into());
        let [a, b, c, d] = t.haut;
        let [e, f, g, h] = t.bas;
        PixelShaderElement::new(
            self.forme.clone(),
            zone.to_i32_round(),
            None,
            alpha as f32,
            vec![
                Uniform::new("haut", (a, b, c, d)),
                Uniform::new("bas", (e, f, g, h)),
                Uniform::new("rayon", t.rayon),
                Uniform::new("marge", t.marge),
                Uniform::new("ombre", t.ombre),
                Uniform::new("lisere", t.lisere),
            ],
            Kind::Unspecified,
        )
        .into()
    }

    /// Dessine un SVG à cette taille, puis ne garde que la copie de la carte graphique.
    pub fn svg(&self, r: &mut GlesRenderer, svg: &[u8], taille: (u32, u32)) -> Option<Dessin> {
        let arbre = usvg::Tree::from_data(svg, &self.options).map_err(|e| eprintln!("dessin illisible : {e}")).ok()?;
        let mut image = tiny_skia::Pixmap::new(taille.0, taille.1)?;
        let (l, h) = (arbre.size().width(), arbre.size().height());
        resvg::render(&arbre, tiny_skia::Transform::from_scale(taille.0 as f32 / l, taille.1 as f32 / h), &mut image.as_mut());
        TextureBuffer::from_memory(r, image.data(), Fourcc::Abgr8888, (taille.0 as i32, taille.1 as i32), false, 1, Transform::Normal, None)
            .map_err(|e| eprintln!("image refusée par la carte graphique : {e}"))
            .ok()
            .map(|tampon| Dessin { tampon, taille: (taille.0 as f64, taille.1 as f64).into() })
    }

    pub fn icone(&self, r: &mut GlesRenderer, chemin: &Path, cote: u32) -> Option<Dessin> {
        let svg = std::fs::read(chemin).map_err(|e| eprintln!("{} : {e}", chemin.display())).ok()?;
        self.svg(r, &svg, (cote, cote))
    }

    /// Le fond remplit l'écran sans être déformé.
    pub fn fond(&self, r: &mut GlesRenderer, chemin: &str, (l, h): (u32, u32)) -> Option<Dessin> {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{h}"><image href="{chemin}" width="{l}" height="{h}" preserveAspectRatio="xMidYMid slice"/></svg>"#);
        self.svg(r, svg.as_bytes(), (l, h))
    }

    pub fn texte(&self, r: &mut GlesRenderer, mots: &str, corps: u32) -> Option<Dessin> {
        let mots = mots.replace('&', "&amp;").replace('<', "&lt;");
        let svg = |l: u32| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{}"><text x="{}" y="{corps}" text-anchor="middle" font-size="{corps}" font-weight="600" fill="#fff">{mots}</text></svg>"##, corps * 3 / 2, l / 2);
        // Un premier passage, sans rien dessiner, pour connaître la largeur du texte.
        let l = usvg::Tree::from_data(svg(100).as_bytes(), &self.options).ok()?.root().abs_bounding_box().width().ceil() as u32 + 4;
        let svg = svg(l);
        self.svg(r, svg.as_bytes(), (l, corps * 3 / 2))
    }
}

pub fn image(t: &Dessin, coin: Point<f64, Logical>, taille: Size<f64, Logical>, alpha: f64) -> Morceau {
    TextureRenderElement::from_texture_buffer(coin.to_physical(1.0), &t.tampon, Some(alpha as f32), Some(Rectangle::from_size(t.taille)), Some(taille.to_i32_round()), Kind::Unspecified).into()
}
