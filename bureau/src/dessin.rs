//! Ce que le bureau dessine lui-même : le fond, les icônes, les formes arrondies, les textes.
use std::sync::Arc;

use resvg::{tiny_skia, usvg};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            damage::OutputDamageTracker,
            element::{
                surface::WaylandSurfaceRenderElement,
                texture::{TextureBuffer, TextureRenderElement},
                utils::CropRenderElement,
                Element, Id, Kind, RenderElement, UnderlyingStorage,
            },
            utils::{CommitCounter, DamageSet, OpaqueRegions},
            gles::{element::PixelShaderElement, GlesError, GlesFrame, GlesPixelProgram, GlesRenderer, GlesTexture, Uniform, UniformName, UniformType},
            Bind, ExportMem, Offscreen,
        },
    },
    render_elements,
    utils::{Buffer, Logical, Physical, Point, Rectangle, Scale, Size, Transform},
};

render_elements! {
    pub Morceau<=GlesRenderer>;
    Fenetre=Posee,
    Image=TextureRenderElement<GlesTexture>,
    Coupee=CropRenderElement<TextureRenderElement<GlesTexture>>,
    Forme=PixelShaderElement,
}

/// Un morceau d'appli posé à sa place et à sa taille, en pixels.
pub struct Posee {
    e: WaylandSurfaceRenderElement<GlesRenderer>,
    coin: Point<i32, Physical>,
    zoom: Scale<f64>,
}

impl Element for Posee {
    fn id(&self) -> &Id {
        self.e.id()
    }
    fn current_commit(&self) -> CommitCounter {
        self.e.current_commit()
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        self.e.src()
    }
    fn transform(&self) -> Transform {
        self.e.transform()
    }
    fn geometry(&self, s: Scale<f64>) -> Rectangle<i32, Physical> {
        let g = self.e.geometry(s).to_f64().upscale(self.zoom).to_i32_round();
        Rectangle::new(g.loc + self.coin, g.size)
    }
    fn damage_since(&self, s: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        self.e.damage_since(s, commit).into_iter().map(|r| r.to_f64().upscale(self.zoom).to_i32_up()).collect()
    }
    // Seulement les pixels entièrement couverts : une demi-ligne dite opaque ferait un trait sombre au bord.
    fn opaque_regions(&self, s: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        let dedans = |r: Rectangle<i32, Physical>| r.to_f64().upscale(self.zoom).to_i32_down::<i32>();
        self.e.opaque_regions(s).into_iter().map(dedans).filter(|r| r.size.w > 0 && r.size.h > 0).collect()
    }
    fn alpha(&self) -> f32 {
        self.e.alpha()
    }
    fn kind(&self) -> Kind {
        self.e.kind()
    }
}

impl RenderElement<GlesRenderer> for Posee {
    fn draw(&self, cadre: &mut GlesFrame<'_, '_>, src: Rectangle<f64, Buffer>, dst: Rectangle<i32, Physical>, abime: &[Rectangle<i32, Physical>], opaque: &[Rectangle<i32, Physical>]) -> Result<(), GlesError> {
        RenderElement::<GlesRenderer>::draw(&self.e, cadre, src, dst, abime, opaque)
    }
    fn underlying_storage(&self, r: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        self.e.underlying_storage(r)
    }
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
        // Elle descend de 0.2 marge, et s'eteint avant le bord du dessin : sinon, on la verrait coupee net.
        float e = clamp(bord(p - vec2(0.0, marge * 0.2), b, rayon) / (marge * 0.8), 0.0, 1.0);
        o = ombre * (1.0 - e) * (1.0 - e) * (1.0 - dedans);
    }
    float a = c.a * dedans;
    gl_FragColor = (vec4(c.rgb * a, a) + vec4(vec3(0.02, 0.08, 0.23) * o, o) * (1.0 - a)) * alpha;
}
"#;

/// Un texte sans danger dans un SVG.
pub fn xml(mots: &str) -> String {
    mots.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// Les lettres de Teraoctet, et de quoi lire les images qu'un SVG cite.
pub fn options(polices: Arc<usvg::fontdb::Database>) -> usvg::Options<'static> {
    usvg::Options { fontdb: polices, font_family: "Figtree".into(), resources_dir: Some("/".into()), ..Default::default() }
}

/// Un dessin fini, pas encore sur la carte graphique : un autre fil peut le préparer.
pub struct Pixels {
    octets: Vec<u8>,
    taille: (u32, u32),
    e: f64,
}

impl Pixels {
    /// Rouge, vert, bleu, opacité, la couleur déjà multipliée par l'opacité.
    pub fn prets(octets: Vec<u8>, taille: (u32, u32), e: f64) -> Self {
        Self { octets, taille, e }
    }

    /// La même forme, d'une seule couleur.
    pub fn teinte(&mut self, encre: u32) {
        for p in self.octets.chunks_exact_mut(4) {
            for (i, v) in [encre >> 16, encre >> 8, encre].into_iter().enumerate() {
                p[i] = ((v & 255) * p[3] as u32 / 255) as u8;
            }
        }
    }
}

/// Dessine un SVG à cette taille (en points). 1 point = `e` pixels.
pub fn dessine(svg: &[u8], taille: (u32, u32), e: f64, options: &usvg::Options) -> Option<Pixels> {
    let arbre = usvg::Tree::from_data(svg, options).map_err(|e| eprintln!("dessin illisible : {e}")).ok()?;
    let px = |v: u32| ((v as f64 * e).round() as u32).max(1);
    let taille = (px(taille.0), px(taille.1));
    let mut image = tiny_skia::Pixmap::new(taille.0, taille.1)?;
    let (l, h) = (arbre.size().width(), arbre.size().height());
    resvg::render(&arbre, tiny_skia::Transform::from_scale(taille.0 as f32 / l, taille.1 as f32 / h), &mut image.as_mut());
    Some(Pixels { octets: image.take(), taille, e })
}

/// La largeur d'un texte, sans rien dessiner.
pub fn largeur(options: &usvg::Options, mots: &str, corps: u32, graisse: u32) -> f64 {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><text font-size="{corps}" font-weight="{graisse}">{}</text></svg>"#, xml(mots));
    usvg::Tree::from_data(svg.as_bytes(), options).map_or(0.0, |a| a.root().abs_bounding_box().width() as f64)
}

/// Une image déjà sur la carte graphique.
pub struct Dessin {
    tampon: TextureBuffer<GlesTexture>,
    /// En pixels, puis en points : la place qu'elle prend une fois l'écran agrandi.
    pixels: Size<f64, Logical>,
    pub taille: Size<f64, Logical>,
}

/// Ces morceaux, dessinés dans une image : elle reste sur la carte graphique, et on en `lit` les pixels si on les veut.
pub fn photographie(r: &mut GlesRenderer, m: &[Morceau], taille: Size<i32, Physical>, e: f64, lit: bool) -> Result<(Dessin, Vec<u8>), Box<dyn std::error::Error>> {
    let t = Size::<i32, Buffer>::from((taille.w, taille.h));
    let mut texture: GlesTexture = r.create_buffer(Fourcc::Abgr8888, t)?;
    let octets = {
        let mut cible = r.bind(&mut texture)?;
        let mut degats = OutputDamageTracker::new(taille, 1.0, Transform::Normal);
        degats.render_output(r, &mut cible, 0, m, [0.05, 0.1, 0.25, 1.0])?;
        if lit {
            let lu = r.copy_framebuffer(&cible, Rectangle::from_size(t), Fourcc::Abgr8888)?;
            r.map_texture(&lu)?.to_vec()
        } else {
            Vec::new()
        }
    };
    let pixels = Size::from((t.w as f64, t.h as f64));
    Ok((Dessin { tampon: TextureBuffer::from_texture(r, texture, 1, Transform::Normal, None), pixels, taille: pixels.downscale(e) }, octets))
}

/// Tout se place en points. Le pinceau convertit en pixels : 1 point = `e` pixels.
pub struct Pinceau {
    pub e: f64,
    forme: GlesPixelProgram,
    pub options: usvg::Options<'static>,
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
    pub fn new(r: &mut GlesRenderer, e: f64) -> Result<Self, GlesError> {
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
        Ok(Self { e, forme, options: options(Arc::new(polices)) })
    }

    /// Les mêmes couleurs et les mêmes lettres, pour un écran d'une autre finesse.
    pub fn pour(&self, e: f64) -> Self {
        Self { e, forme: self.forme.clone(), options: options(self.options.fontdb.clone()) }
    }

    pub fn tuile(&self, zone: Rectangle<f64, Logical>, t: &Tuile, alpha: f64) -> Morceau {
        let m = t.marge as f64;
        let zone = Rectangle::new((zone.loc.x - m, zone.loc.y - m).into(), (zone.size.w + 2.0 * m, zone.size.h + 2.0 * m).into()).upscale(self.e);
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
                Uniform::new("rayon", t.rayon * self.e as f32),
                Uniform::new("marge", t.marge * self.e as f32),
                Uniform::new("ombre", t.ombre),
                Uniform::new("lisere", t.lisere),
            ],
            Kind::Unspecified,
        )
        .into()
    }

    /// Dessine un SVG à cette taille (en points), puis ne garde que la copie de la carte graphique.
    pub fn svg(&self, r: &mut GlesRenderer, svg: &[u8], taille: (u32, u32)) -> Option<Dessin> {
        self.monte(r, &dessine(svg, taille, self.e, &self.options)?)
    }

    /// Envoie un dessin fini à la carte graphique.
    pub fn monte(&self, r: &mut GlesRenderer, d: &Pixels) -> Option<Dessin> {
        let pixels = d.taille;
        TextureBuffer::from_memory(r, &d.octets, Fourcc::Abgr8888, (pixels.0 as i32, pixels.1 as i32), false, 1, Transform::Normal, None)
            .map_err(|e| eprintln!("image refusée par la carte graphique : {e}"))
            .ok()
            .map(|tampon| {
                let pixels = Size::from((pixels.0 as f64, pixels.1 as f64));
                Dessin { tampon, pixels, taille: pixels.downscale(d.e) }
            })
    }

    /// Le fond remplit l'écran sans être déformé.
    pub fn fond(&self, r: &mut GlesRenderer, chemin: &str, (l, h): (u32, u32)) -> Option<Dessin> {
        let svg = |chemin| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{h}"><image href="{}" width="{l}" height="{h}" preserveAspectRatio="xMidYMid slice"/></svg>"#, xml(chemin));
        let mut choisi = svg(chemin);
        // Une image qu'on ne sait pas lire : la nôtre.
        if !usvg::Tree::from_data(choisi.as_bytes(), &self.options).is_ok_and(|a| !a.root().children().is_empty()) {
            choisi = svg(crate::FOND);
        }
        self.svg(r, choisi.as_bytes(), (l, h))
    }

    pub fn texte(&self, r: &mut GlesRenderer, mots: &str, corps: u32, encre: u32) -> Option<Dessin> {
        let mots = xml(mots);
        let svg = |l: u32| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{}"><text x="{}" y="{corps}" text-anchor="middle" font-size="{corps}" font-weight="600" fill="#{encre:06x}">{mots}</text></svg>"##, corps * 3 / 2, l / 2);
        // Un premier passage, sans rien dessiner, pour connaître la largeur du texte.
        let l = usvg::Tree::from_data(svg(100).as_bytes(), &self.options).ok()?.root().abs_bounding_box().width().ceil() as u32 + 4;
        let svg = svg(l);
        self.svg(r, svg.as_bytes(), (l, corps * 3 / 2))
    }

    fn texture(&self, t: &Dessin, coin: Point<f64, Logical>, taille: Size<f64, Logical>, alpha: f64) -> TextureRenderElement<GlesTexture> {
        TextureRenderElement::from_texture_buffer(coin.to_physical(self.e), &t.tampon, Some(alpha as f32), Some(Rectangle::from_size(t.pixels)), Some(taille.upscale(self.e).to_i32_round()), Kind::Unspecified)
    }

    pub fn image(&self, t: &Dessin, coin: Point<f64, Logical>, taille: Size<f64, Logical>, alpha: f64) -> Morceau {
        self.texture(t, coin, taille, alpha).into()
    }

    /// Pareil, sans rien laisser dépasser du cadre `vue`. `None` : tout est dehors.
    pub fn image_dans(&self, vue: Rectangle<f64, Logical>, t: &Dessin, coin: Point<f64, Logical>, taille: Size<f64, Logical>, alpha: f64) -> Option<Morceau> {
        CropRenderElement::from_element(self.texture(t, coin, taille, alpha), 1.0, vue.to_physical(self.e).to_i32_round()).map(Morceau::from)
    }

    /// Le dessin d'une appli (en points, autour de 0) : étiré, puis posé à sa place.
    pub fn pose(&self, e: WaylandSurfaceRenderElement<GlesRenderer>, coin: Point<f64, Logical>, zoom: Scale<f64>) -> Morceau {
        let zoom = Scale::from((zoom.x * self.e, zoom.y * self.e));
        Posee { e, coin: coin.to_physical(self.e).to_i32_round(), zoom }.into()
    }
}
