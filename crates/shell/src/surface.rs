//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::state::{Field, State, Tab, What};
use crate::ui::{draw_sprite, Ctx, Drawn, Out, Rows, Spot, Sprite, Ui, WheelZone, TRAY_ARROW};
use crate::views;
use smooth_compose::glass::{fade, go, scale, zoom};
use smooth_compose::orb::Turn;
use smooth_compose::parts::{glide, soft_edges, Blob, Caret, Frame, Glow, Lens, Marquee, Wave};
use smooth_compose::play;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Orb, Pane, Preview, Shape};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Edge, Island, MagnifyMode};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Spring};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

mod extras;

/// What painting needs to know.
#[derive(Clone, Copy)]
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub pal: &'a Palette,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
    pub win: isize,
}

impl Cx<'_> {
    fn other(self) -> Self {
        Cx { pal: self.st.other.as_ref().unwrap_or(self.pal), ..self }
    }
}

const TILE: f32 = 480.0;
const PICTURE_RADIUS: f32 = 9.0;
/// How much an icon grows right under the pointer.
const GROWTH: f32 = 1.4;
const ABOVE: f32 = 40.0;

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}

/// Match Direct2D fills exactly at fractional DPI. Only backing textures need integer bounds.
fn feedback_bounds(r: Rect, k: f32) -> Rect {
    rect(r.x * k, r.y * k, r.w * k, r.h * k)
}

fn turn(cx: &Cx) -> Duration {
    cx.motion.content_out() + cx.motion.content_in()
}

/// One of the clickable places of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
}

type Gone = (ContainerVisual, Visual, Instant);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    key: u64,
    y: f32,
    h: f32,
}
fn parts(rows: Option<&Rows>, total: f32, scale: f32) -> Vec<Part> {
    let tile = (TILE * scale).round() / scale;
    let sizes: Vec<_> = match rows {
        Some(r) => r.parts.clone(),
        None => (0..(total / tile).ceil().max(1.0) as u64).map(|i| (i, tile.min(total - i as f32 * tile).max(1.0))).collect(),
    };
    let mut y = 0.0;
    let mut put = |(key, h)| {
        y += h;
        Part { key, y: y - h, h }
    };
    sizes.into_iter().map(&mut put).collect()
}

/// The scrolled part. It is painted in parts, and only the ones near the view exist.
struct Body {
    clip: ContainerVisual,
    scroller: ContainerVisual,
    list: Option<Tab>,
    parts: Vec<Part>,
    painted: HashMap<u64, Layer>,
    hover: Frame,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    thumb: SpriteVisual,
    area: Rect,
    total: f32,
    scroll: f32,
    out: Out,
}

impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, area: Rect, total: f32, rows: Option<&Rows>) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        clip.SetClip(&c.CreateInsetClip()?)?;
        let scroller = c.CreateContainerVisual()?;
        scroller.SetSize(Vector2 { X: a.w, Y: total * k })?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let hover = Frame::new(cx.gfx, (a.w, total * k), 0.0, cx.pal.glow)?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.pal.faint))?)?;
        thumb.SetOpacity(0.0)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        let (list, parts) = (rows.map(|r| r.list), parts(rows, total, cx.scale));
        Ok(Body { clip, scroller, list, parts, painted: HashMap::new(), hover, ring: None, focus: None, caret: None, thumb, area, total, scroll: 0.0, out: Out::default() })
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool, was: Option<&HashMap<u64, f32>>) -> Result<()> {
        let k = cx.scale;
        let (top, bottom) = (self.scroll, self.scroll + self.area.h);
        let near = |p: &Part, by: f32| p.y < bottom + by && p.y + p.h > top - by;
        let far = if again { TILE * 0.5 } else { TILE * 1.5 };
        let keep: HashSet<u64> = self.parts.iter().filter(|p| near(p, far)).map(|p| p.key).collect();
        let kids = self.scroller.Children()?;
        self.painted.retain(|key, l| {
            let keep = keep.contains(key);
            if !keep {
                let _ = kids.Remove(&l.visual);
            }
            keep
        });
        let mut behind = 0;
        for p in self.parts.iter().filter(|p| near(p, TILE * 0.5)) {
            let fresh = !self.painted.contains_key(&p.key);
            if !fresh && !again {
                continue;
            }
            if fresh {
                self.painted.insert(p.key, cx.gfx.layer()?);
            }
            let l = &self.painted[&p.key];
            let out = &mut self.out;
            l.paint(self.area.w, p.h, k, |painter| {
                painter.inner(rect(0.0, -p.y, self.area.w, self.total), |p| {
                    let mut ui = Ui::new(p, cx.st, cx.pal, cx.ctx);
                    views::body(&mut ui, w);
                    *out = ui.out;
                })
            })?;
            let before = was.and_then(|w| w.get(&p.key));
            if fresh {
                glide(&l.visual, 0.0, (before.unwrap_or(&p.y) * k).round(), None)?;
                if self.limit() > 0.0 || self.list.is_some() {
                    soft_edges(cx.gfx, l, &self.scroller.cast()?, self.area.h * k, 26.0 * k)?;
                }
                kids.InsertAtBottom(&l.visual)?;
                if was.is_some() && before.is_none() {
                    fade(&l.visual, Some(0.0), 1.0, turn(cx), Duration::ZERO)?;
                }
            }
            if before.is_some_and(|y| *y != p.y) {
                go(&l.visual, h!("Offset.Y"), None, (p.y * k).round(), cx.motion.trail(behind), Duration::ZERO)?;
                behind += 1;
            }
        }
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, (self.area.w * k, self.total * k), (2.0 * k).round(), cx.pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(feedback_bounds(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    kids.Remove(&f.visual)?;
                }
            }
        }
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, cx.pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(())
    }
    fn dismiss(&mut self, cx: &Cx, stay: &HashSet<u64>) -> Result<Vec<Gone>> {
        let time = cx.motion.dismissed();
        let mut out = vec![];
        for p in self.parts.iter().filter(|p| !stay.contains(&p.key)) {
            let Some(l) = self.painted.remove(&p.key) else { continue };
            let after = cx.motion.after(out.len());
            go(&l.visual, h!("Offset.X"), None, (self.area.w * cx.scale).round(), cx.motion.retreat(), after)?;
            let seen = after + time / 4;
            fade(&l.visual, None, 0.0, time, seen)?;
            out.push((self.scroller.clone(), l.visual.cast()?, Instant::now() + time + seen));
        }
        Ok(out)
    }
    fn arrange(&mut self, cx: &Cx, w: &What, parts: Vec<Part>, total: f32) -> Result<Vec<Gone>> {
        let k = cx.scale;
        let gone = self.dismiss(cx, &parts.iter().map(|p| p.key).collect())?;
        let was = std::mem::replace(&mut self.parts, parts).iter().map(|p| (p.key, p.y)).collect();
        self.total = total;
        for f in [Some(&self.hover), self.ring.as_ref(), self.focus.as_ref()].into_iter().flatten() {
            f.visual.SetSize(Vector2 { X: self.area.w * k, Y: total * k })?;
        }
        go(&self.scroller, h!("Size.Y"), None, total * k, cx.motion.trail(0), Duration::ZERO)?;
        let to = self.scroll.min(self.limit());
        if to != self.scroll {
            self.scroll = to;
            glide(&self.scroller, 0.0, -(to * k).round(), cx.motion.trail(0))?;
        }
        self.mark(k, None)?;
        self.paint(cx, w, true, Some(&was))?;
        Ok(gone)
    }
    /// Scroll no further than it takes to see all of `r`.
    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        // Clear of the edges, where everything fades. At the top the heading above it comes along.
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            self.go(cx, w, 0.0, spring)
        } else if r.y - EDGE < self.scroll {
            self.go(cx, w, r.y - EDGE, spring)
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            self.go(cx, w, r.bottom() + EDGE - self.area.h, spring)
        } else {
            Ok(())
        }
    }
    fn limit(&self) -> f32 {
        (self.total - self.area.h).max(0.0)
    }
    /// Put the mark on the right edge where the scrolling has got to.
    fn mark(&self, k: f32, spring: Option<Spring>) -> Result<()> {
        let h = (self.area.h * self.area.h / self.total.max(1.0)).max(24.0);
        let y = (self.area.h - h) * self.scroll / self.limit().max(1.0);
        self.thumb.SetSize(Vector2 { X: (3.0 * k).round(), Y: h * k })?;
        glide(&self.thumb, ((self.area.w - 4.0) * k).round(), y * k, spring)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.scroll = to;
        self.paint(cx, w, false, None)?;
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        // Show for a moment where we are.
        self.mark(cx.scale, spring)?;
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(smooth_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
    /// Begin where the page before this one had got to.
    fn resume(&mut self, cx: &Cx, w: &What, at: f32) -> Result<()> {
        self.scroll = at.clamp(0.0, self.limit());
        self.paint(cx, w, false, None)?;
        glide(&self.scroller, 0.0, -(self.scroll * cx.scale).round(), None)?;
        self.mark(cx.scale, None)
    }
}

/// A sprite on screen. A picture has two parts: the outer one glides to its place and grows under
/// the pointer, the picture inside gives way and hops.
struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    dot: Option<Frame>,
}

/// What can happen to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    /// So many units high.
    Hop(f32),
    Dip,
}
/// How far a hop goes when something opens, and when it only comes to the front.
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

/// One content of the glass. Another panel is a new page fading in; another list under the
/// same chrome keeps this page and cross-fades only the list.
pub struct Page {
    pane: Pane,
    root: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    size: Rect,
    body: Option<Body>,
    hover: Option<Frame>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    marquee: Option<(Rect, String, Marquee)>,
    skies: Vec<(Rect, Color, Orb)>,
    glows: Vec<(Rect, Color, Glow)>,
    turns: Vec<Turn>,
    chosen: Option<(Color, Blob)>,
    sprites: HashMap<String, Live>,
    previews: Vec<Preview>,
    gone: Vec<Gone>,
    settings: bool,
    turned: bool,
    arrow_turned: bool,
    mixed: Option<Instant>,
    /// Follows the pointer, so it is not told where to be.
    pub held: Option<String>,
    /// The icon under the pointer, while only that one grows.
    grown: Option<String>,
    pub out: Out,
}

impl Page {
    fn new(cx: &Cx, pane: &Pane) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        pane.content.Children()?.InsertAtTop(&root)?;
        pane.above.Children()?.InsertAtTop(&above)?;
        Ok(Page {
            pane: pane.clone(),
            root,
            above,
            chrome,
            size: Rect::default(),
            body: None,
            hover: None,
            ring: None,
            focus: None,
            caret: None,
            wave: None,
            marquee: None,
            glows: vec![],
            skies: vec![],
            turns: vec![],
            chosen: None,
            sprites: HashMap::new(),
            previews: vec![],
            gone: vec![],
            settings: false,
            turned: false,
            arrow_turned: false,
            mixed: None,
            held: None,
            grown: None,
            out: Out::default(),
        })
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    /// The list that was there fades out under the new one, then goes.
    fn retire(&mut self, cx: &Cx, old: Body) -> Result<()> {
        let out = turn(cx);
        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
        Ok(())
    }

    /// `at`: the glass' target in units of the interface. `swap`: another list under the same
    /// chrome, so the list cross-fades and starts at its top, however alike the two lists are.
    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: bool) -> Result<()> {
        let k = cx.scale;
        self.settings = matches!(w, What::Settings(_));
        let p = px(at, k);
        if (p.w, p.h) != (self.size.w, self.size.h) {
            self.size = p;
            glass.pin(&self.root, p.w, p.h)?;
            glass.pin(&self.above, p.w, p.h)?;
            // These are as large as the page.
            for f in [self.hover.take(), self.ring.take(), self.focus.take()].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
        }
        let mut out = Out::default();
        self.chrome.paint(at.w, at.h, k, |p| {
            let mut ui = Ui::new(p, cx.st, cx.pal, cx.ctx);
            views::draw(&mut ui, w);
            out = ui.out;
        })?;
        self.out = out;
        self.parts(cx)?;
        self.previews(cx)?;
        self.sprites(cx)?;
        match self.out.body {
            Some((area, total)) => {
                let rows = self.out.rows.as_ref();
                let same = !swap && rows.is_some();
                if let Some(b) = self.body.as_mut().filter(|b| same && b.area == area && b.list == self.out.list()) {
                    let parts = parts(rows, total, cx.scale);
                    if b.parts == parts {
                        return b.paint(cx, w, true, None);
                    }
                    self.gone.extend(b.arrange(cx, w, parts, total)?);
                    return Ok(());
                }
                if swap || self.body.as_ref().is_none_or(|b| b.area != area || b.total != total) {
                    let was = self.body.take();
                    let mut b = Body::new(cx, &self.root, area, total, rows)?;
                    if swap {
                        b.scroll = 0.0;
                        fade(&b.clip, Some(0.0), 1.0, turn(cx), Duration::ZERO)?;
                        if let Some(old) = was {
                            self.retire(cx, old)?;
                        }
                    } else if let Some(old) = was {
                        self.drop_part(&old.clip);
                        b.scroll = old.scroll.clamp(0.0, b.limit());
                        glide(&b.scroller, 0.0, -(b.scroll * k).round(), None)?;
                    }
                    // It must be in its place before it is seen for the first time.
                    b.mark(k, None)?;
                    self.body = Some(b);
                }
                self.body.as_mut().unwrap().paint(cx, w, true, None)?;
            }
            None => {
                if let Some(mut b) = self.body.take() {
                    if swap && b.list.is_some() && b.list == self.out.list() {
                        b.hover.hide(cx.motion.content_out())?;
                        self.gone.extend(b.dismiss(cx, &HashSet::new())?);
                        let last = self.gone.iter().map(|g| g.2).max().unwrap_or_else(Instant::now);
                        self.gone.push((self.root.clone(), b.clip.cast()?, last));
                    } else if swap {
                        self.retire(cx, b)?;
                    } else {
                        self.drop_part(&b.clip);
                    }
                }
            }
        }
        if swap {
            // Places have new numbers: no frame may stay on the place it had.
            self.hover(cx, None)?;
            self.focus(cx, w, None)?;
        }
        Ok(())
    }

    fn blend(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: bool) -> Result<()> {
        let (time, size) = (turn(cx), self.size);
        let old = self.chrome.hold()?.filter(|_| !time.is_zero());
        let list = self.body.as_ref().and_then(|b| b.list);
        self.paint(cx, glass, w, at, swap)?;
        let emptied = self.body.is_none() && list.is_some() && list == self.out.list();
        let after = if emptied { cx.motion.dismissed() * 2 / 3 } else { Duration::ZERO };
        self.mixed = None;
        self.chrome.settle()?;
        if let Some(old) = old {
            if self.chrome.mix(old, time, after).is_ok() {
                self.mixed = Some(Instant::now() + after + time);
            } else {
                self.chrome.settle()?;
            }
        }
        if self.size != size {
            glass.top(&self.root, self.size.w, self.size.h)?;
            glass.top(&self.above, self.size.w, self.size.h)?;
        }
        Ok(())
    }

    fn parts(&mut self, cx: &Cx) -> Result<()> {
        let (k, pal, kids) = (cx.scale, cx.pal, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, area, (2.0 * k).round(), pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(feedback_bounds(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.wave {
            Some((r, c)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, w)) if *at == r => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                    }
                    _ => {
                        if let Some(w) = self.wave.take() {
                            self.drop_part(&w.2.visual);
                        }
                        let w = Wave::new(cx.gfx, r, c)?;
                        kids.InsertAtTop(&w.visual)?;
                        self.wave = Some((r, c, w));
                    }
                }
            }
            None => {
                if let Some(w) = self.wave.take() {
                    self.drop_part(&w.2.visual);
                }
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.drop_part(&m.2.visual);
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s)?;
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    self.drop_part(&m.2.visual);
                }
            }
        }
        self.glows(cx)?;
        self.skies(cx)?;
        match self.out.chosen {
            Some((r, q, col)) => {
                let at = px(r, k);
                match &mut self.chosen {
                    Some((was, b)) => {
                        if *was != col {
                            *was = col;
                            b.color(cx.gfx, col)?;
                        }
                        b.go(at, cx.motion.slide())?;
                    }
                    None => {
                        let b = Blob::new(cx.gfx, area, at, q * k, col)?;
                        kids.InsertAtBottom(&b.visual)?;
                        self.chosen = Some((col, b));
                    }
                }
            }
            None => {
                if let Some((_, b)) = self.chosen.take() {
                    self.drop_part(&b.visual);
                }
            }
        }
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    /// Match the sprites on screen with the ones the view declared: move, change, add, remove.
    fn sprites(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let kids = self.above.Children()?;
        let list = std::mem::take(&mut self.out.sprites);
        let first = self.sprites.is_empty();
        let mut old = std::mem::take(&mut self.sprites);
        for s in &list {
            let r = px(s.r, k);
            let was = old.remove(&s.key);
            let fresh = was.is_none();
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, dot: None });
            let q = r.h / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    if live.dot.is_none() {
                        let f = Frame::new(cx.gfx, (self.size.w * 4.0, self.size.h * 2.0), 0.0, *col)?;
                        kids.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    d.go(r, q, cx.motion.follow(), cx.motion.content_in())?;
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        kids.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if fresh || changed || l.stale() {
                        // Twice the pixels where the picture may grow.
                        let more = if s.magnify { 2.0 } else { 1.0 };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, cx.pal, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    }
                    if fresh {
                        // It stands on the edge of the screen; the mark and the tray chevron turn around their middle.
                        let ground = if matches!(s.draw, Drawn::Mark | Drawn::Glyph(..)) { r.h / 2.0 } else { self.ground(cx, r.h) };
                        l.visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: ground, Z: 0.0 })?;
                    }
                    if fresh && s.magnify {
                        holder.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: self.ground(cx, r.h), Z: 0.0 })?;
                        if cx.st.cfg.bar.magnify {
                            match cx.st.cfg.bar.magnify_mode {
                                MagnifyMode::Nearby => cx.lens.attach(&holder.cast()?, 92.0 * k, GROWTH)?,
                                MagnifyMode::Single if self.grown.as_deref() == Some(s.key.as_str()) => scale(holder, None, GROWTH, None, Duration::ZERO)?,
                                MagnifyMode::Single => {}
                            }
                        }
                    }
                    if self.held.as_deref() != Some(&s.key) {
                        glide(holder, r.x, r.y, cx.motion.follow().filter(|_| !fresh))?;
                    }
                    if fresh && !first {
                        fade(holder, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        scale(&l.visual, Some(0.35), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                    }
                }
            }
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let gone = self.grown.as_deref().is_some_and(|k| !self.sprites.contains_key(k));
        if gone {
            self.grown = None;
        }
        let out = cx.motion.popover();
        for (_, l) in old {
            let v: Visual = match (&l.pic, &l.dot) {
                (Some((holder, l)), _) => {
                    zoom(&l.visual, None, 0.4, out)?;
                    holder.cast()?
                }
                (_, Some(d)) => d.visual.cast()?,
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((self.above.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        Ok(())
    }
    /// Put a held sprite under the pointer.
    pub fn carry(&self, key: &str, x: f32, k: f32) -> Result<()> {
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            glide(&l.0, ((x - s.r.w / 2.0) * k).round(), (s.r.y * k).round(), None)?;
        }
        Ok(())
    }

    /// The side of a picture that is towards the edge of the screen.
    fn ground(&self, cx: &Cx, h: f32) -> f32 {
        if cx.st.cfg.bar.edge == Edge::Bottom {
            h
        } else {
            0.0
        }
    }
    /// Let a picture feel what happened to it.
    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        let Some((_, l)) = self.sprites.get(key).and_then(|l| l.pic.as_ref()) else { return Ok(()) };
        let up = if cx.st.cfg.bar.edge == Edge::Bottom { cx.scale } else { -cx.scale };
        let v: Visual = l.visual.cast()?;
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, 0.8, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            // A smaller hop takes less time.
            Poke::Hop(high) => play::hop(&v, high * up, cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, 7.0 * up, cx.motion.bounce()),
        }
    }
    /// The pictures come out one after another, starting at the pointer. `x` is where that is on the page.
    pub fn emerge(&self, cx: &Cx, x: f32, after: Duration) -> Result<()> {
        let down = if cx.st.cfg.bar.edge == Edge::Bottom { 30.0 } else { -30.0 } * cx.scale;
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let Some((_, p)) = &l.pic else { continue };
            let far = (l.sprite.r.cx() - x).abs();
            let after = after + cx.motion.wave(far * 2.2);
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            go(&p.visual, h!("Offset.Y"), on.map(|_| down), 0.0, on, after)?;
            scale(&p.visual, on.map(|_| 0.3), 1.0, on, after)?;
        }
        Ok(())
    }
    /// The mark lies on its side while Start is open.
    pub fn turn(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.turned, on) == on {
            return Ok(());
        }
        match self.sprites.values().find(|l| l.sprite.draw == Drawn::Mark).and_then(|l| l.pic.as_ref()) {
            Some((_, l)) => go(&l.visual, h!("RotationAngleInDegrees"), None, if on { 90.0 } else { 0.0 }, cx.motion.panel(), Duration::ZERO),
            None => Ok(()),
        }
    }
    /// The tray chevron points the other way while its panel is open.
    pub fn turn_arrow(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.arrow_turned, on) == on {
            return Ok(());
        }
        match self.sprites.get(TRAY_ARROW).and_then(|l| l.pic.as_ref()) {
            Some((_, l)) => go(&l.visual, h!("RotationAngleInDegrees"), None, if on { 180.0 } else { 0.0 }, cx.motion.panel(), Duration::ZERO),
            None => Ok(()),
        }
    }

    /// A place gives way under the finger and lights up from there; `None` when it is let go.
    pub fn press(&mut self, cx: &Cx, p: Place, at: Option<(f32, f32)>) -> Result<()> {
        let k = cx.scale;
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            Place::Body(_) => self.body.as_ref().map(|b| &b.hover),
        };
        if let Some(f) = frame.filter(|_| !self.settings) {
            let (by, on) = if at.is_some() { (2.0 * k, cx.motion.feedback()) } else { (0.0, cx.motion.bounce()) };
            f.squeeze(by, on)?;
        }
        let time = cx.motion.bloom();
        let Some(((x, y), (r, q))) = at.zip(self.spot(p).and_then(|s| Some((s.highlight.unwrap_or(s.r), s.glow?)))).filter(|_| !time.is_zero()) else { return Ok(()) };
        let c = cx.pal.glow;
        let light = c.alpha((c.a * 3.2).min(0.5));
        // Above what is painted, below what moves.
        let (host, above, x, y): (_, Visual, _, _) = match (p, &self.body) {
            (Place::Body(_), Some(b)) => (b.scroller.clone(), b.hover.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            _ => (self.root.clone(), self.chrome.visual.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, feedback_bounds(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push((host, v.cast()?, Instant::now() + time));
        Ok(())
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.2.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    /// What is at a point of the page. Later spots lie on top of earlier ones.
    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        if let Some(b) = self.body.as_ref().filter(|b| b.area.contains(x, y)) {
            let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
            return b.out.spots.iter().rposition(|s| s.r.contains(bx, by)).map(Place::Body);
        }
        self.out.spots.iter().rposition(|s| s.r.contains(x, y)).map(Place::Chrome)
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) => self.body.as_ref()?.out.spots.get(i),
        }
    }
    /// Where a spot is on the page, scrolling included.
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(match (p, &self.body) {
            (Place::Body(_), Some(b)) => r.offset(b.area.x, b.area.y - b.scroll),
            _ => r,
        })
    }
    /// Whether something in the scrolled part can be seen.
    pub fn in_view(&self, r: Rect) -> bool {
        self.body.as_ref().is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    /// All places in reading order: what is above the scrolled part, the part itself, the rest.
    pub fn body_origin(&self) -> Option<(f32, f32, Rect)> {
        let b = self.body.as_ref()?;
        Some((b.area.x, b.area.y - b.scroll, b.area))
    }
    pub fn order(&self) -> Vec<Place> {
        let chrome = (0..self.out.spots.len()).map(Place::Chrome);
        let Some(b) = &self.body else { return chrome.collect() };
        let (top, bottom): (Vec<_>, Vec<_>) = chrome.partition(|p| matches!(p, Place::Chrome(i) if self.out.spots[*i].r.y < b.area.y));
        top.into_iter().chain((0..b.out.spots.len()).map(Place::Body)).chain(bottom).collect()
    }
    /// The place of a field's text on the page and the size of its letters.
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| {
            let b = self.body.as_ref()?;
            find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))
        })
    }
    /// The caret on the page, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| {
            let b = self.body.as_ref()?;
            b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))
        })
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        let glow = p.and_then(|p| self.spot(p).and_then(|s| Some((p, s.highlight.unwrap_or(s.r), s.glow?))));
        let (time, spring) = (cx.motion.content_in().mul_f32(0.6), cx.motion.feedback().filter(|_| !self.settings));
        // Within a list the highlight slides, across the page it does not.
        let near = |f: &Frame, r: Rect| {
            spring.filter(|_| {
                f.at().is_some_and(|a| (a.w - r.w).abs() < 1.0 && (a.cx() - r.cx()).abs().min((a.cy() - r.cy()).abs()) < 1.0 && (a.cx() - r.cx()).hypot(a.cy() - r.cy()) < r.w.max(r.h) * 1.6)
            })
        };
        let mut done = [false; 2];
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if self.hover.is_none() {
                    let f = Frame::new(cx.gfx, (self.size.w, self.size.h), 0.0, cx.pal.glow)?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.chrome.visual)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                let r = feedback_bounds(r, k);
                f.go(r, q * k, near(f, r), time)?;
                done[0] = true;
            }
            Some((Place::Body(_), r, q)) => {
                if let Some(b) = &self.body {
                    let r = feedback_bounds(r, k);
                    b.hover.go(r, q * k, near(&b.hover, r), time)?;
                    done[1] = true;
                }
            }
            None => {}
        }
        if let Some(f) = self.hover.as_ref().filter(|_| !done[0]) {
            f.hide(time)?;
        }
        if let Some(b) = self.body.as_ref().filter(|_| !done[1]) {
            b.hover.hide(time)?;
        }
        let grown = if cx.st.cfg.bar.magnify && cx.st.cfg.bar.magnify_mode == MagnifyMode::Single { p.and_then(|p| self.spot(p)).and_then(|s| s.pic.clone()) } else { None };
        self.grow(cx, grown.as_deref())
    }
    /// Let the pointed icon grow, and the one before it shrink back.
    fn grow(&mut self, cx: &Cx, key: Option<&str>) -> Result<()> {
        if self.grown.as_deref() == key {
            return Ok(());
        }
        let was = std::mem::replace(&mut self.grown, key.map(str::to_owned));
        for (k, to) in [(was.as_deref(), 1.0), (key, GROWTH)] {
            let Some((holder, _)) = k.and_then(|k| self.sprites.get(k)).and_then(|l| l.pic.as_ref()) else { continue };
            scale(holder, None, to, cx.motion.follow(), Duration::ZERO)?;
        }
        Ok(())
    }

    /// The frame that shows where the keyboard is.
    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        if let Some(f) = self.body.as_ref().and_then(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.highlight.unwrap_or(s.r), s.glow.unwrap_or(10.0)))) else { return Ok(()) };
        let k = cx.scale;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), cx.pal.text);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    self.root.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(feedback_bounds(r, k), q * k, None, Duration::ZERO)
            }
            Place::Body(_) => {
                let Some(b) = &mut self.body else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(feedback_bounds(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    /// Bring what is selected in the scrolled part into view.
    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        match self.body.as_mut().and_then(|b| Some((b.out.ring?.0, b))) {
            Some((r, b)) => b.show(cx, w, r),
            None => Ok(()),
        }
    }
    /// 根据指针位置处理滚轮，首页只在列表或日历区域内响应。
    pub fn wheel(&mut self, cx: &Cx, w: &What, at: (f32, f32), by: f32, gliding: bool) -> Result<Option<WheelZone>> {
        let zone = if self.out.wheel.is_empty() { Some(WheelZone::Scroll) } else { self.out.wheel_at(at.0, at.1) };
        match zone {
            Some(WheelZone::Calendar) => Ok(Some(WheelZone::Calendar)),
            Some(WheelZone::Scroll) => {
                let spring = cx.motion.follow().filter(|_| !gliding).map(|s| Spring::new(s.omega, 1.0));
                match self.body.as_mut().filter(|b| b.limit() > 0.0) {
                    Some(b) => b.go(cx, w, b.scroll + by, spring).map(|_| Some(WheelZone::Scroll)),
                    None => Ok(None),
                }
            }
            None => Ok(None),
        }
    }

    fn enter(&self, glass: &Glass, motion: Motion) -> Result<()> {
        let into = motion.content_in();
        if !into.is_zero() {
            let (ax, ay) = glass.anchor();
            for v in [&self.root, &self.above] {
                fade(v, Some(0.0), 1.0, into, motion.content_out().mul_f32(0.5))?;
                v.SetCenterPoint(Vector3 { X: self.size.w * ax, Y: self.size.h * ay, Z: 0.0 })?;
                zoom(v, Some(0.95), 1.0, into * 3)?;
            }
        }
        Ok(())
    }

    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self) {
        let _ = self.pane.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = self.pane.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        // Touching the compositor without need would wake this thread again, forever.
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        if self.mixed.is_some_and(|t| now >= t) {
            self.mixed = None;
            let _ = self.chrome.settle();
        }
        self.gone.iter().map(|g| g.2).chain(self.mixed).min()
    }
}

pub struct Surface {
    pub what: What,
    key: views::Key,
    /// The list under the chrome changed since anyone asked: places have new numbers.
    pub swapped: bool,
    pub glass: Glass,
    pub page: Page,
    twin: Option<Page>,
    old: Vec<(Page, Instant)>,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
}

enum Step {
    Swap,
    Turn,
    Blend,
    Paint,
    Stay,
}

fn step(cx: &Cx, glass: &Glass, page: &mut Page, old: &mut Vec<(Page, Instant)>, step: &Step, what: &What, r: Rect) -> Result<()> {
    match step {
        // The chrome is painted again where it stands and blends into what it becomes; the list cross-fades.
        Step::Swap => page.blend(cx, glass, what, r, true),
        Step::Blend => page.blend(cx, glass, what, r, false),
        Step::Paint => page.paint(cx, glass, what, r, false),
        Step::Stay => Ok(()),
        Step::Turn => {
            let ring = page.ring.as_ref().and_then(|f| f.at());
            let mut next = Page::new(cx, &page.pane)?;
            // The selection frame crosses over from the old page.
            if let Some(at) = ring {
                let f = Frame::new(cx.gfx, (px(r, cx.scale).w, px(r, cx.scale).h), (2.0 * cx.scale).round(), cx.pal.accent)?;
                f.go(at, 12.0 * cx.scale, None, Duration::ZERO)?;
                next.root.Children()?.InsertAtTop(&f.visual)?;
                next.size = px(r, cx.scale);
                glass.pin(&next.root, next.size.w, next.size.h)?;
                glass.pin(&next.above, next.size.w, next.size.h)?;
                next.ring = Some(f);
            }
            next.paint(cx, glass, what, r, false)?;
            let (out, into) = (cx.motion.content_out(), cx.motion.content_in());
            if !into.is_zero() {
                let (ax, ay) = glass.anchor();
                for v in [&next.root, &next.above] {
                    fade(v, Some(0.0), 1.0, into, out.mul_f32(0.5))?;
                    // It opens up together with the glass.
                    v.SetCenterPoint(Vector3 { X: next.size.w * ax, Y: next.size.h * ay, Z: 0.0 })?;
                    zoom(v, Some(0.95), 1.0, into * 3)?;
                }
            }
            let was = std::mem::replace(page, next);
            was.leave(out)?;
            old.push((was, Instant::now() + out));
            Ok(())
        }
    }
}

impl Surface {
    /// `anchor`: the point that stays while the glass grows.
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32), dock: bool) -> Result<Surface> {
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_)) {
            glass.over()?;
        }
        if matches!(what, What::Island(Island::Apps) | What::Start) {
            glass.reach((ABOVE * cx.scale).round());
        }
        glass.outline(dock && matches!(what, What::Island(_)))?;
        glass.style(style, cx.pal)?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let twin = cx.st.other.map(|_| Page::new(cx, &glass.other)).transpose()?;
        let mut s = Surface { what: what.clone(), key: views::key(cx.st, what), swapped: false, page: Page::new(cx, &glass.own)?, twin, glass, old: vec![], rect: r };
        s.glass.move_to(s.shape(cx, r), None)?;
        s.step(cx, &Step::Paint)?;
        Ok(s)
    }
    /// Start borrows the shape of the apps island without replacing its page.
    pub fn expand_from(&self, cx: &Cx, origin: Shape) -> Result<()> {
        self.glass.show()?;
        self.glass.root.SetCenterPoint(Vector3 { X: origin.rect.cx(), Y: origin.rect.cy(), Z: 0.0 })?;
        if let Some(spring) = cx.motion.panel() {
            self.glass.move_to(origin, None)?;
            self.glass.move_to(self.shape(cx, self.rect), Some(spring))?;
            for p in self.pages() {
                p.enter(&self.glass, cx.motion)?;
            }
        }
        Ok(())
    }

    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: px(r, cx.scale), radius: views::radius(&self.what, r.h) * cx.scale }
    }
    fn step(&mut self, cx: &Cx, how: &Step) -> Result<()> {
        step(cx, &self.glass, &mut self.page, &mut self.old, how, &self.what, self.rect)?;
        match &mut self.twin {
            Some(t) => step(&cx.other(), &self.glass, t, &mut self.old, how, &self.what, self.rect),
            None => Ok(()),
        }
    }
    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        [Some(&self.page), self.twin.as_ref()].into_iter().flatten()
    }
    pub fn each<R>(&mut self, cx: &Cx, mut f: impl FnMut(&Cx, &mut Page, &What) -> Result<R>) -> Result<R> {
        if let Some(t) = &mut self.twin {
            f(&cx.other(), t, &self.what)?;
        }
        f(cx, &mut self.page, &self.what)
    }
    /// Show `what` at `r`. Paints only when `dirty` touches what is shown.
    pub fn update(&mut self, cx: &Cx, what: &What, r: Rect, dirty: u32, spring: Option<Spring>) -> Result<()> {
        let key = views::key(cx.st, what);
        let mut change = views::change(&self.key, &key);
        let other = self.what != *what;
        if change == views::Change::InPlace && other && !views::flows(&self.what, what) {
            change = views::Change::Page;
        }
        let glides = views::glides(&self.what, what);
        self.what = what.clone();
        self.rect = r;
        let sized = (px(r, cx.scale).w, px(r, cx.scale).h) != (self.page.size.w, self.page.size.h);
        let how = match change {
            views::Change::Content => Step::Swap,
            views::Change::Page => Step::Turn,
            _ if sized && *what == What::Home || dirty & views::topics(what) & views::topic::TURN != 0 => Step::Blend,
            _ if sized || other || dirty & views::topics(what) != 0 => Step::Paint,
            _ => Step::Stay,
        };
        if matches!(how, Step::Swap | Step::Turn) {
            self.key = key;
        }
        self.swapped |= matches!(how, Step::Swap);
        self.step(cx, &how)?;
        let shape = self.shape(cx, r);
        if glides {
            self.glass.glide_to(shape, spring)
        } else {
            self.glass.move_to(shape, spring)
        }
    }
    /// Follow the dock style: an island keeps only its outline over the dock; anything else is glass.
    pub fn outline(&mut self, cx: &Cx, style: &GlassStyle, dock: bool) -> Result<()> {
        let on = dock && matches!(self.what, What::Island(_));
        if self.glass.outlined() != on {
            self.glass.outline(on)?;
            self.glass.style(style, cx.pal)?;
        }
        Ok(())
    }
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle, dock: bool) -> Result<()> {
        self.glass.outline(dock && matches!(self.what, What::Island(_)))?;
        self.glass.style(style, cx.pal)?;
        for (p, _) in self.old.drain(..) {
            p.remove();
        }
        let again = |cx: &Cx, pane: &Pane, was: &Page| {
            let mut next = Page::new(cx, pane)?;
            next.turns = was.skies.iter().map(|s| s.2.turn()).collect();
            next.grown = was.grown.clone();
            next.paint(cx, &self.glass, &self.what, self.rect, false)?;
            if let (Some(b), Some(old)) = (&mut next.body, &was.body) {
                b.resume(cx, &self.what, old.scroll)?;
            }
            Ok::<_, Error>(next)
        };
        let page = again(cx, &self.glass.own, &self.page)?;
        let twin = cx.st.other.map(|_| again(&cx.other(), &self.glass.other, self.twin.as_ref().unwrap_or(&self.page))).transpose()?;
        let was = [Some(std::mem::replace(&mut self.page, page)), std::mem::replace(&mut self.twin, twin)];
        for was in was.into_iter().flatten() {
            if style.fade.is_zero() {
                was.remove();
                continue;
            }
            was.skies.iter().for_each(|s| was.drop_part(&s.2.visual));
            was.leave(style.fade)?;
            self.old.push((was, Instant::now() + style.fade));
        }
        if style.fade.is_zero() {
            return Ok(());
        }
        self.pages().try_for_each(|p| fade(&p.root, Some(0.0), 1.0, style.fade, Duration::ZERO))
    }
    /// A point of the overlay as a point of the page, if it is on this glass.
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then_some((x - self.rect.x, y - self.rect.y))
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        self.old.retain(|(p, t)| {
            if now >= *t {
                p.remove();
            }
            now < *t
        });
        let glass = self.glass.tick(now).ok().flatten();
        let pages = [Some(&mut self.page), self.twin.as_mut()].into_iter().flatten().filter_map(|p| p.tick(now)).min();
        self.old.iter().map(|o| o.1).chain(glass).chain(pages).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::gfx::whole;
    #[test]
    fn parts_fill_the_list_without_gaps() {
        let ends = |v: &[Part]| v.windows(2).all(|p| p[0].y + p[0].h == p[1].y);
        let strips = parts(None, TILE * 2.5, 1.0);
        assert_eq!((strips.len(), strips[2].h), (3, TILE * 0.5));
        assert_eq!(parts(None, 0.0, 1.0).len(), 1);
        let rows = Rows { list: Tab::Notes, parts: vec![(7, 62.0), (3, 62.0), (9, 34.0)] };
        let rows = parts(Some(&rows), 158.0, 1.0);
        assert_eq!(rows.iter().map(|p| p.key).collect::<Vec<_>>(), [7, 3, 9]);
        assert_eq!(rows[2].y + rows[2].h, 158.0);
        assert!(ends(&strips) && ends(&rows));
    }
    #[test]
    fn strips_never_share_a_row_of_pixels() {
        for size in [0.88, 1.0, 1.14, 1.3] {
            for screen in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
                let k: f32 = size * screen;
                let v = parts(None, TILE * 6.3, k);
                for p in v.windows(2) {
                    assert_eq!((p[0].y * k).round() as i32 + whole(p[0].h * k), (p[1].y * k).round() as i32, "{k}");
                }
            }
        }
    }
}
