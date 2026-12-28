//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::desktop::Scene;
use crate::effect::Effect;
use crate::gfx::Gfx;
use crate::ink::Ink;
use crate::lens::{self, Refraction};
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

mod liquid;
use liquid::*;

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Desktop(Scene),
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Amount {
    pub blur: f32,
    pub bend: f32,
    pub fringe: f32,
    pub flex: f32,
}
impl Default for Amount {
    fn default() -> Self {
        Self { blur: 1.0, bend: 1.0, fringe: 1.0, flex: 1.0 }
    }
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    pub shadow: CompositionNineGridBrush,
    pub shadow_reach: f32,
    pub liquid: Option<f32>,
    pub amount: Amount,
    pub fade: Duration,
}

pub(crate) const LIGHT: [(f32, f32); 5] = [(0.0, 1.0), (0.24, 0.42), (0.5, 0.20), (0.76, 0.34), (1.0, 0.80)];

fn rounded(c: &Compositor, expr: impl Fn(&HSTRING) -> Result<ExpressionAnimation>, (x, y): (&str, &str), inset: f32) -> Result<RectangleClip> {
    let clip = c.CreateRectangleClip()?;
    let run = |name: String, e: String| clip.StartAnimation(&HSTRING::from(name), &expr(&HSTRING::from(e))?);
    run("Left".into(), format!("{x} + {inset}"))?;
    run("Top".into(), format!("{y} + {inset}"))?;
    run("Right".into(), format!("{x} + Max(g.w - {inset}, {inset})"))?;
    run("Bottom".into(), format!("{y} + Max(g.h - {inset}, {inset})"))?;
    for corner in ["TopLeft", "TopRight", "BottomLeft", "BottomRight"] {
        for axis in ["X", "Y"] {
            run(format!("{corner}Radius{axis}"), format!("Max(Min(g.r, g.h / 2) - {inset}, 0)"))?;
        }
    }
    Ok(clip)
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32) -> Result<GlassStyle> {
        let (reach, corner) = ((34.0 * scale).round(), (22.0 * scale).round());
        let inset = reach + corner;
        let n = (inset * 2.0) as u32 + 2;
        let px = shadow_pixels(n, reach, corner, strength);
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        Ok(GlassStyle { backdrop, shadow: nine, shadow_reach: reach, liquid: None, amount: Amount::default(), fade: Duration::ZERO })
    }
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

#[derive(Clone)]
pub struct Pane {
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
}

impl Pane {
    fn new(c: &Compositor) -> Result<Pane> {
        Ok(Pane { content: c.CreateContainerVisual()?, above: c.CreateContainerVisual()? })
    }
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    shadow: SpriteVisual,
    shadow_tuning: Cell<Option<(f32, f32, f32)>>,
    rim: ShapeVisual,
    pub own: Pane,
    pub other: Pane,
    inks: RefCell<Vec<Ink>>,
    tall: Cell<f32>,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    bent: RefCell<Option<Refraction>>,
    before: RefCell<Option<(Refraction, Instant)>>,
    unit: Cell<f32>,
    thick: RefCell<Animated>,
    flex: RefCell<Animated>,
    limber: Cell<f32>,
    tinted: Cell<Option<(Color, Color)>>,
    /// Dock style: only an outline and a light tint, without backdrop or shadow.
    outline: Cell<bool>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];
/// How much of the tint stays on a glass that is only an outline over the dock.
const OUTLINE_TINT: f32 = 0.45;

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        props.InsertScalar(h!("k"), 1.0)?;
        props.InsertScalar(h!("f"), 0.0)?;
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&rounded(c, expr, ("(g.px - g.w * g.ax)", "(g.py - g.h * g.ay)"), 0.0)?)?;
        let (backdrop, tint) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &tint] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let (own, other) = (Pane::new(c)?, Pane::new(c)?);
        body.Children()?.InsertAtTop(&own.content)?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Min(g.r, g.h / 2) - 0.5, Min(g.r, g.h / 2) - 0.5)"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&own.above)?;
        root.StartAnimation(
            h!("TransformMatrix"),
            &expr(h!("Matrix4x4.CreateFromTranslation(Vector3(-g.px, -g.py, 0)) * Matrix4x4.CreateFromScale(Vector3(1 + g.f, 1 - g.f, 1)) * Matrix4x4.CreateFromTranslation(Vector3(g.px, g.py, 0))"))?,
        )?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            shadow,
            shadow_tuning: Cell::new(None),
            rim,
            own,
            other,
            inks: RefCell::new(vec![]),
            tall: Cell::new(0.0),
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
            bent: RefCell::new(None),
            before: RefCell::new(None),
            unit: Cell::new(0.0),
            thick: RefCell::new(Animated::new(1.0)),
            flex: RefCell::new(Animated::new(0.0)),
            limber: Cell::new(1.0),
            tinted: Cell::new(None),
            outline: Cell::new(false),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// Dock style: the glass is only an outline and a light tint; no backdrop and no shadow.
    pub fn outline(&self, on: bool) -> Result<()> {
        if self.outline.replace(on) == on {
            return Ok(());
        }
        if let Some((_, _, opacity)) = self.shadow_tuning.get() {
            self.shadow.SetOpacity(if on { 0.0 } else { opacity.clamp(0.0, 1.0) })?;
        }
        Ok(())
    }
    pub fn outlined(&self) -> bool {
        self.outline.get()
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    /// Adjust the shadow without rebuilding the nine-grid brush or changing hit testing.
    pub fn set_shadow(&self, x: f32, y: f32, opacity: f32) -> Result<()> {
        let next = Some((x, y, opacity));
        if self.shadow_tuning.get() != next {
            self.props.InsertScalar(h!("shadowX"), x)?;
            self.props.InsertScalar(h!("shadowY"), y)?;
            self.shadow.SetOpacity(if self.outline.get() { 0.0 } else { opacity.clamp(0.0, 1.0) })?;
            self.shadow_tuning.set(next);
        }
        Ok(())
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        self.clear()?;
        let old = self.bent.take();
        let outline = self.outline.get();
        self.unit.set(if outline { 0.0 } else { s.liquid.unwrap_or(0.0) });
        self.limber.set(s.amount.flex);
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if outline {
            // Only the outline and a light tint over the dock: nothing behind the glass.
            self.backdrop.SetIsVisible(false)?;
            if let Some(old) = old {
                self.backdrop.Parent()?.Children()?.Remove(&old.visual)?;
            }
            self.part(None, p.dark)?;
        } else {
            if !matches!(s.backdrop, Backdrop::Desktop(_)) {
                self.backdrop.SetIsVisible(true)?;
            }
            match &s.backdrop {
                Backdrop::Live => {
                    if let Ok(behind) = c.CreateHostBackdropBrush() {
                        // Raw blur washes colours out; put some life back.
                        let saturated = || -> Result<()> {
                            let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                            let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                            let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                            brush.SetSourceParameter(h!("behind"), &behind)?;
                            self.backdrop.SetBrush(&brush)
                        };
                        // Older drivers may support host blur without supporting the colour effect.
                        saturated().or_else(|_| self.backdrop.SetBrush(&behind))?;
                    } else {
                        self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                    }
                }
                Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
                Backdrop::Desktop(d) => {
                    let unit = s.liquid.unwrap_or(1.0);
                    let patch = d.patch(c, lens::reach(unit, s.amount.bend), |e| self.expr(e))?;
                    let bent = Refraction::new(c, &self.props, patch, unit, s.amount)?;
                    let stack = self.backdrop.Parent()?.Children()?;
                    stack.InsertAbove(&bent.visual, &self.backdrop)?;
                    d.veil(&bent.visual, &self.backdrop)?;
                    self.bent.replace(Some(bent));
                }
                Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
            }
            self.part(if let Backdrop::Desktop(d) = &s.backdrop { Some(d) } else { None }, p.dark)?;
            if let Some(old) = old {
                if s.fade.is_zero() {
                    self.backdrop.Parent()?.Children()?.Remove(&old.visual)?;
                } else {
                    fade(&old.visual, Some(1.0), 0.0, s.fade, Duration::ZERO)?;
                    self.before.replace(Some((old, Instant::now() + s.fade)));
                }
            }
            if let Some(f) = &*self.frost.borrow() {
                let live = matches!(s.backdrop, Backdrop::Live);
                if live {
                    let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                    let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                    brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                    f.SetBrush(&brush)?;
                }
                f.SetIsVisible(live)?;
            }
            if let Backdrop::Wallpaper(_) = s.backdrop {
                self.backdrop.StopAnimation(h!("Offset"))?;
                self.backdrop.StopAnimation(h!("Size"))?;
                self.backdrop.SetOffset(Vector3::default())?;
                self.backdrop.SetSize(self.rim.Size()?)?;
            } else if !matches!(s.backdrop, Backdrop::Desktop(_)) {
                self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
                self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
            }
        }
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        let was = self.tinted.replace(Some(p.tint)).filter(|_| !s.fade.is_zero()).unwrap_or(p.tint);
        for (at, from, to) in [(0.0, was.0, p.tint.0), (1.0, was.1, p.tint.1)] {
            let stop = c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(to))?;
            if from != to {
                let a = c.CreateColorKeyFrameAnimation()?;
                a.InsertKeyFrame(0.0, ui_color(from))?;
                a.InsertKeyFrame(1.0, ui_color(to))?;
                a.SetDuration(span(s.fade))?;
                stop.StartAnimation(h!("Color"), &a)?;
            }
            tint.ColorStops()?.Append(&stop)?;
        }
        self.tint.SetBrush(&tint)?;
        self.tint.SetOpacity(if outline { OUTLINE_TINT } else { 1.0 })?;

        let rim = match s.liquid {
            Some(_) => self.light(p.rim, &LIGHT, 1.0)?,
            None => self.light(p.rim, &[(0.0, 1.0), (1.0, 0.3)], 0.0)?,
        };
        self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim)?;

        self.shadow.SetBrush(&s.shadow)?;
        let r = s.shadow_reach;
        if self.shadow_tuning.get().is_none() {
            self.set_shadow(0.0, (r * 0.18).round(), 1.0)?;
        }
        self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r} + g.shadowX, g.py - g.h * g.ay - {r} + g.shadowY, 0)")))?)?;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.backdrop.Parent()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    pub fn top(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let unit = self.unit.get();
        let mut vals = self.values.borrow_mut();
        let far = [2, 3].map(|i| target[i] - vals[i].target());
        let flows = unit > 0.0 && far.iter().any(|d| d.abs() > FAR * unit);
        let Some(on) = spring.filter(|_| flows) else {
            drop(vals);
            return self.glide_to(s, spring);
        };
        let grows = far.iter().sum::<f32>() > 0.0;
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && i != 4 {
                continue;
            }
            let pace = if grows { SPREADING[i] } else { GATHERING[i] };
            let s = Spring::new(on.omega * pace, on.zeta);
            let bulge = if i == 4 { s.kick((target[2].min(target[3]) * BULGE.0).min(BULGE.1 * unit)) } else { 0.0 };
            launch(&self.props, NAMES[i], a, target[i], s, bulge, now)?;
        }
        self.swell(POURED)?;
        self.bend(stretch(far, (target[2], target[3]), unit), on)
    }
    pub fn glide_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        self.glide_from(Instant::now(), s, spring)
    }
    fn glide_from(&self, now: Instant, s: Shape, spring: Option<Spring>) -> Result<()> {
        let target = self.numbers(s);
        for (i, a) in self.values.borrow_mut().iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn moving(&self, now: Instant) -> bool {
        (self.visible() || self.leaving()) && !(self.settled(now) && self.flex.borrow().settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        if let Some(s) = on.filter(|_| self.unit.get() > 0.0) {
            if down {
                self.swell(PRESSED)?;
            }
            self.bend(if down { SQUASH } else { -SQUASH }, s)?;
        }
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by `dy` pixels; 0 to lie down again.
    pub fn lift(&self, dy: f32, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(dy) == dy {
            return Ok(());
        }
        go(&self.root, h!("Offset.Y"), None, dy, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration, on: Option<Spring>) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        if self.unit.get() > 0.0 && on.is_some() {
            let full = self.target();
            self.move_to(self.drop_at(from), None)?;
            self.move_to(full, on)?;
            fade(&self.root, Some(0.0), 1.0, time.mul_f32(0.6), Duration::ZERO)?;
            return [&self.own, &self.other].into_iter().flat_map(|p| [&p.content, &p.above]).try_for_each(|v| fade(v, Some(0.0), 1.0, time * 2, time.mul_f32(0.4)));
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration, on: Option<Spring>) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        if self.unit.get() > 0.0 && on.is_some() {
            let (r, (ax, ay)) = (self.target().rect, self.anchor.get());
            return self.move_to(self.drop_at((r.x + r.w * ax, r.y + r.h * ay)), on);
        }
        zoom(&self.root, None, 0.96, time)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        let mixed = self.before.borrow().as_ref().map(|b| b.1);
        if mixed.is_some_and(|t| now >= t) {
            self.clear()?;
        }
        let mixed = mixed.filter(|t| now < *t);
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| mixed),
            other => Ok(other.into_iter().chain(mixed).min()),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => spin(c, props, name, s, (from, v, target)),
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}

#[cfg(test)]
mod tests;
