//! The layout check: walks every visible control on the screen-space canvas layers and reports
//! text that would not read at 640x360. Used by the UI tour (`--ui-tour`, `game/ui_tour.rs`)
//! and the input scripts' `check` step, and wired into the `ui-audit` smoke stage.
//!
//! What counts as an issue (rules in `docs/UI.md`):
//!
//! - **offscreen**: text (a label, button, line edit or rich text) that reaches past the edge
//!   of the 640x360 view;
//! - **panel**: text that reaches past the frame of the panel it sits in;
//! - **clipped**: a label or button that cuts its own text (`clip_text`, or an overrun mode)
//!   because the text is wider than the control; rich text cut off at the bottom of a box that
//!   cannot scroll; text cut by a clipping ancestor that is not a scroll container;
//! - **overlap**: two pieces of text on top of each other. Pairs inside one screen are always
//!   checked; pairs from two screens only when neither is a modal (a modal screen dims or covers
//!   what is under it on purpose).
//!
//! - **unnamed**: a control that can have the focus and shows no words, so that nobody who
//!   listens to the menus knows what it is (`nodes/speech.rs`; `speech::name` gives it a name).
//!
//! Text faded out (alpha < 0.05) or hidden is ignored; world-space labels (nameplates, damage
//! numbers) are not checked.

use godot::classes::text_server::OverrunBehavior;
use godot::classes::{
    BaseButton, Button, CanvasLayer, ColorRect, Control, Label, LineEdit, Node, Panel,
    PanelContainer, RichTextLabel, ScrollContainer, TextureRect,
};
use godot::prelude::*;

/// Pixels of the 640x360 view under anything the UI layers draw (frames, strips, bars, pictures,
/// text; not full-view overlays), as a share of the view. The UI tour logs it for the HUD screens:
/// a restyle must not cover more of the play area.
pub fn coverage(root: Gd<Node>) -> f32 {
    fn walk(n: &Gd<Node>, on: bool, grid: &mut [bool]) {
        let mut on = on;
        if let Ok(l) = n.clone().try_cast::<CanvasLayer>() {
            // Layers under the UI show the world itself, those above are debug overlays.
            on = l.is_visible() && (0..100).contains(&l.get_layer()) && !l.is_following_viewport();
        }
        if let Ok(c) = n.clone().try_cast::<Control>() {
            if !c.is_visible() || c.get_modulate().a < 0.05 {
                return;
            }
            let frame = c.clone().try_cast::<PanelContainer>().is_ok()
                || c.clone().try_cast::<Panel>().is_ok()
                || c.clone().try_cast::<TextureRect>().is_ok()
                || c.clone().try_cast::<godot::classes::Range>().is_ok()
                || c.clone()
                    .try_cast::<ColorRect>()
                    .is_ok_and(|r| r.get_color().a > 0.05);
            let text = text_of(&c).map(|t| ink_rect(&c, &t));
            let strip = c.clone().try_cast::<Label>().is_ok()
                && c.get_theme_stylebox("normal")
                    .is_some_and(|s| s.get_class() != "StyleBoxEmpty");
            let r = match text {
                Some(_) if strip => Some(c.get_global_rect()),
                Some(t) => Some(t),
                None if frame => Some(c.get_global_rect()),
                None => None,
            };
            if on
                && let Some(r) = r.and_then(|r| intersect(r, VIEW))
                && r.size.x * r.size.y < VIEW.size.x * VIEW.size.y * 0.6
            {
                for y in r.position.y as usize..(r.end().y.ceil() as usize).min(360) {
                    for x in r.position.x as usize..(r.end().x.ceil() as usize).min(640) {
                        grid[y * 640 + x] = true;
                    }
                }
            }
        }
        for ch in n.get_children().iter_shared() {
            walk(&ch, on, grid);
        }
    }
    let mut grid = vec![false; 640 * 360];
    walk(&root, false, &mut grid);
    grid.iter().filter(|b| **b).count() as f32 / grid.len() as f32
}

/// One finding.
#[derive(Debug, Clone)]
pub struct Issue {
    pub kind: &'static str,
    /// Node path (shortened) and the text.
    pub what: String,
    pub detail: String,
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} ({})", self.kind, self.what, self.detail)
    }
}

/// A piece of text found on screen.
struct TextItem {
    node: Gd<Control>,
    rect: Rect2,
    /// Index of its screen (top-level control under a canvas layer).
    screen: usize,
    /// Draw order key: (canvas layer, tree order).
    layer: i32,
    /// Tree order (later draws on top within a layer).
    order: usize,
    text: String,
}

/// A framed panel on screen (it hides what is under it).
struct PanelItem {
    node: Gd<Control>,
    rect: Rect2,
    screen: usize,
    layer: i32,
    order: usize,
}

struct Screen {
    modal: bool,
}

#[derive(Clone)]
struct Ctx {
    layer: i32,
    screen: Option<usize>,
    /// Nearest framed panel's rect.
    panel: Option<Rect2>,
    /// Nearest clipping ancestor: (rect, is a scroll container, scrolls horizontally).
    clip: Option<(Rect2, bool, bool)>,
}

const VIEW: Rect2 = Rect2 {
    position: Vector2::ZERO,
    size: Vector2::new(640.0, 360.0),
};
/// Rounding slack (pixels).
const EPS: f32 = 0.6;

fn short_path(n: &Gd<Node>) -> String {
    let p = n.get_path().to_string();
    let parts: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
    let keep = parts.len().saturating_sub(4);
    let tail = parts[keep..].join("/");
    // Generated names (@Label@123) carry no meaning; keep the class + index.
    tail.replace('@', "")
}

fn inside(inner: Rect2, outer: Rect2) -> bool {
    inner.position.x >= outer.position.x - EPS
        && inner.position.y >= outer.position.y - EPS
        && inner.end().x <= outer.end().x + EPS
        && inner.end().y <= outer.end().y + EPS
}

fn intersect(a: Rect2, b: Rect2) -> Option<Rect2> {
    let x0 = a.position.x.max(b.position.x);
    let y0 = a.position.y.max(b.position.y);
    let x1 = a.end().x.min(b.end().x);
    let y1 = a.end().y.min(b.end().y);
    (x1 > x0 && y1 > y0).then(|| Rect2::new(Vector2::new(x0, y0), Vector2::new(x1 - x0, y1 - y0)))
}

/// Width of one line of `text` in the control's font.
fn text_width(c: &Gd<Control>, text: &str, theme_type: &str) -> f32 {
    let font = c.get_theme_font_ex("font").theme_type(theme_type).done();
    let size = c
        .get_theme_font_size_ex("font_size")
        .theme_type(theme_type)
        .done();
    font.map_or(0.0, |f| {
        text.lines()
            .map(|l| f.get_string_size_ex(l).font_size(size).done().x)
            .fold(0.0, f32::max)
    })
}

/// Where the text of a label or button is actually drawn (its alignment inside the control),
/// so a wide label with short text does not count as overlapping its neighbours.
fn ink_rect(c: &Gd<Control>, text: &str) -> Rect2 {
    use godot::global::{HorizontalAlignment as H, VerticalAlignment as V};
    let rect = c.get_global_rect();
    // Measured in the control's own units; the rect is scaled (UI scale, `nodes/display.rs`).
    let sc = c.get_global_transform().scale();
    let (theme_type, h, v, wrapped_lines, style) = if let Ok(l) = c.clone().try_cast::<Label>() {
        let tt = l.get_theme_type_variation().to_string();
        let wraps = l.get_autowrap_mode() != godot::classes::text_server::AutowrapMode::OFF;
        let lines = if wraps { l.get_line_count().max(1) } else { 0 };
        (
            tt,
            l.get_horizontal_alignment(),
            l.get_vertical_alignment(),
            lines,
            "normal",
        )
    } else if let Ok(b) = c.clone().try_cast::<Button>() {
        (
            "Button".to_owned(),
            b.get_text_alignment(),
            V::CENTER,
            0,
            "normal",
        )
    } else {
        return rect;
    };
    let tt = if theme_type.is_empty() {
        String::new()
    } else {
        theme_type
    };
    let Some(font) = c.get_theme_font_ex("font").theme_type(tt.as_str()).done() else {
        return rect;
    };
    let size = c
        .get_theme_font_size_ex("font_size")
        .theme_type(tt.as_str())
        .done();
    let line_h = font.get_height_ex().font_size(size).done();
    let n_lines = if wrapped_lines > 0 {
        wrapped_lines
    } else {
        text.lines().count().max(1) as i32
    };
    let (w, hgt) = if wrapped_lines > 1 {
        (rect.size.x, line_h * n_lines as f32 * sc.y)
    } else {
        (
            text_width(c, text, &tt) * sc.x,
            line_h * n_lines as f32 * sc.y,
        )
    };
    let (ml, mt, mr, mb) = c
        .get_theme_stylebox_ex(style)
        .theme_type(tt.as_str())
        .done()
        .map_or((0.0, 0.0, 0.0, 0.0), |sb| {
            use godot::builtin::Side;
            (
                sb.get_content_margin(Side::LEFT).max(0.0) * sc.x,
                sb.get_content_margin(Side::TOP).max(0.0) * sc.y,
                sb.get_content_margin(Side::RIGHT).max(0.0) * sc.x,
                sb.get_content_margin(Side::BOTTOM).max(0.0) * sc.y,
            )
        });
    let inner_w = (rect.size.x - ml - mr).max(0.0);
    let inner_h = (rect.size.y - mt - mb).max(0.0);
    let x = rect.position.x
        + ml
        + match h {
            H::CENTER => ((inner_w - w) / 2.0).max(0.0),
            H::RIGHT => (inner_w - w).max(0.0),
            _ => 0.0,
        };
    let y = rect.position.y
        + mt
        + match v {
            V::CENTER => ((inner_h - hgt) / 2.0).max(0.0),
            V::BOTTOM => (inner_h - hgt).max(0.0),
            _ => 0.0,
        };
    Rect2::new(
        Vector2::new(x, y),
        Vector2::new(w.min(rect.size.x.max(w)), hgt.min(rect.size.y.max(hgt))),
    )
}

/// The visible text of a control (labels, buttons, line edits, rich text), if any.
fn text_of(c: &Gd<Control>) -> Option<String> {
    let t = if let Ok(l) = c.clone().try_cast::<Label>() {
        l.get_text().to_string()
    } else if let Ok(b) = c.clone().try_cast::<Button>() {
        b.get_text().to_string()
    } else if let Ok(e) = c.clone().try_cast::<LineEdit>() {
        let t = e.get_text().to_string();
        if t.is_empty() {
            e.get_placeholder().to_string()
        } else {
            t
        }
    } else if let Ok(r) = c.clone().try_cast::<RichTextLabel>() {
        r.get_parsed_text().to_string()
    } else {
        return None;
    };
    let t = t.trim().to_owned();
    (!t.is_empty()).then_some(t)
}

/// True when the control covers most of the view with something opaque (a dim backdrop, a
/// full-screen panel): a modal screen.
fn covers_view(c: &Gd<Control>) -> bool {
    let r = c.get_global_rect();
    let area = r.size.x * r.size.y;
    if area < VIEW.size.x * VIEW.size.y * 0.6 {
        return false;
    }
    if let Ok(cr) = c.clone().try_cast::<ColorRect>() {
        return cr.get_color().a >= 0.3 && cr.get_material().is_none();
    }
    c.clone().try_cast::<Panel>().is_ok()
        || c.clone().try_cast::<PanelContainer>().is_ok()
        || c.clone().try_cast::<TextureRect>().is_ok()
}

struct Walker {
    items: Vec<TextItem>,
    panels: Vec<PanelItem>,
    order: usize,
    screens: Vec<Screen>,
    issues: Vec<Issue>,
}

impl Walker {
    fn walk(&mut self, node: Gd<Node>, ctx: &Ctx) {
        // (A picture of its own, a photo's say, is no screen.)
        if node
            .clone()
            .try_cast::<godot::classes::SubViewport>()
            .is_ok()
        {
            return;
        }
        let mut ctx = ctx.clone();
        if let Ok(layer) = node.clone().try_cast::<CanvasLayer>() {
            if !layer.is_visible() || layer.is_following_viewport() {
                return;
            }
            ctx = Ctx {
                layer: layer.get_layer(),
                screen: None,
                panel: None,
                clip: None,
            };
        } else if node.clone().try_cast::<godot::classes::Node2D>().is_ok() {
            // World space: only canvas layers below it are checked.
            ctx.layer = i32::MIN;
        } else if let Ok(c) = node.clone().try_cast::<Control>() {
            if !c.is_visible_in_tree() || c.get_modulate().a < 0.05 {
                return;
            }
            // Only screen-space controls (under a canvas layer or the root viewport).
            if ctx.layer == i32::MIN {
                return;
            }
            let screen = match ctx.screen {
                Some(s) => s,
                None => {
                    self.screens.push(Screen { modal: false });
                    let s = self.screens.len() - 1;
                    ctx.screen = Some(s);
                    s
                }
            };
            if covers_view(&c) {
                self.screens[screen].modal = true;
            }
            self.order += 1;
            self.check_control(&c, &ctx, screen);
            if c.get_focus_mode() == godot::classes::control::FocusMode::ALL
                && super::speech::describe_control(&c).is_none()
            {
                self.issue(
                    "unnamed",
                    &c,
                    "",
                    "a focusable control without a name: speech::name(&mut control, \"...\")"
                        .to_owned(),
                );
            }
            let rect = c.get_global_rect();
            let framed = c.clone().try_cast::<PanelContainer>().is_ok()
                || c.clone().try_cast::<Panel>().is_ok();
            if framed && rect.size.x * rect.size.y < VIEW.size.x * VIEW.size.y * 0.95 {
                ctx.panel = Some(rect);
                self.panels.push(PanelItem {
                    node: c.clone(),
                    rect,
                    screen,
                    layer: ctx.layer,
                    order: self.order,
                });
            }
            if let Ok(sc) = c.clone().try_cast::<ScrollContainer>() {
                let h = sc.get_horizontal_scroll_mode()
                    != godot::classes::scroll_container::ScrollMode::DISABLED;
                ctx.clip = Some((rect, true, h));
            } else if c.is_clipping_contents() && c.clone().try_cast::<RichTextLabel>().is_err() {
                ctx.clip = Some((rect, false, false));
            }
            // Buttons draw their own text; children of a text control are its internals.
            if text_of(&c).is_some() && c.clone().try_cast::<BaseButton>().is_err() {
                return;
            }
        }
        for child in node.get_children().iter_shared() {
            self.walk(child, &ctx);
        }
    }

    fn issue(&mut self, kind: &'static str, c: &Gd<Control>, text: &str, detail: String) {
        let text: String = text.chars().take(40).collect();
        self.issues.push(Issue {
            kind,
            what: format!("{} '{}'", short_path(&c.clone().upcast()), text),
            detail,
        });
    }

    fn check_control(&mut self, c: &Gd<Control>, ctx: &Ctx, screen: usize) {
        let Some(text) = text_of(c) else {
            return;
        };
        let rect = c.get_global_rect();
        // Compared in the control's own units (it may be scaled by the UI scale).
        let sc = c.get_global_transform().scale();
        let local = Rect2::new(
            rect.position,
            Vector2::new(rect.size.x / sc.x.max(1e-3), rect.size.y / sc.y.max(1e-3)),
        );
        // Self-clipping text.
        if let Ok(l) = c.clone().try_cast::<Label>() {
            let wraps = l.get_autowrap_mode() != godot::classes::text_server::AutowrapMode::OFF;
            let cuts = l.is_clipping_text()
                || l.get_text_overrun_behavior() != OverrunBehavior::NO_TRIMMING;
            if cuts && !wraps {
                // A clipping label does not grow to its text: too short cuts the glyphs'
                // bottoms (seen on the wardrobe rows).
                let tt = l.get_theme_type_variation().to_string();
                let font = c.get_theme_font_ex("font").theme_type(tt.as_str()).done();
                let size = c
                    .get_theme_font_size_ex("font_size")
                    .theme_type(tt.as_str())
                    .done();
                // Measured on captures: a clipping label exactly as tall as the bitmap
                // font's line cuts the tops of its glyphs; it needs the font size plus two
                // pixels (the dressing room footer, the wardrobe rows).
                let need = size.max(l.get_line_height()) as f32 + 2.0;
                if font.is_some() && need > local.size.y + EPS {
                    self.issue(
                        "clipped",
                        c,
                        &text,
                        format!("needs {need:.0}px, has {:.0}px", local.size.y),
                    );
                }
                let w = text_width(c, &text, &l.get_theme_type_variation().to_string());
                if w > local.size.x + EPS {
                    self.issue(
                        "clipped",
                        c,
                        &text,
                        format!("text {w:.0}px in {:.0}px", local.size.x),
                    );
                }
            }
            if wraps && l.get_max_lines_visible() < 0 {
                let lines = l.get_line_count();
                let visible = l.get_visible_line_count();
                if visible < lines {
                    self.issue(
                        "clipped",
                        c,
                        &text,
                        format!("{visible} of {lines} lines fit"),
                    );
                }
            }
        } else if let Ok(b) = c.clone().try_cast::<Button>() {
            if b.get_clip_text() || b.get_text_overrun_behavior() != OverrunBehavior::NO_TRIMMING {
                let w = text_width(c, &text, "Button") + 8.0;
                if w > local.size.x + EPS {
                    self.issue(
                        "clipped",
                        c,
                        &text,
                        format!("text {w:.0}px in {:.0}px", local.size.x),
                    );
                }
            }
        } else if let Ok(r) = c.clone().try_cast::<RichTextLabel>()
            && !r.is_scroll_active()
            && !r.is_fit_content_enabled()
        {
            let h = r.get_content_height() as f32;
            if h > local.size.y + 1.0 {
                self.issue(
                    "clipped",
                    c,
                    &text,
                    format!("rich text {h:.0}px tall in {:.0}px", local.size.y),
                );
            }
        }
        // Position checks on where the text is drawn. A clipping scroll container hides what
        // is scrolled away (fine vertically, and horizontally only when it scrolls that way).
        let rect = ink_rect(c, &text);
        let mut visible = rect;
        if let Some((clip, scroll, h_scroll)) = ctx.clip {
            match intersect(rect, clip) {
                None => return,
                Some(v) => visible = v,
            }
            let past_side =
                rect.position.x < clip.position.x - EPS || rect.end().x > clip.end().x + EPS;
            let past_bottom =
                rect.end().y > clip.end().y + EPS || rect.position.y < clip.position.y - EPS;
            if (!scroll && (past_side || past_bottom)) || (scroll && past_side && !h_scroll) {
                self.issue(
                    "clipped",
                    c,
                    &text,
                    format!("cut by its clipping parent at {clip:?}"),
                );
            }
        }
        if !inside(visible, VIEW) {
            self.issue("offscreen", c, &text, format!("at {rect:?}"));
        } else if let Some(p) = ctx.panel
            && !inside(visible, p)
        {
            self.issue("panel", c, &text, format!("{rect:?} past its panel {p:?}"));
        }
        self.items.push(TextItem {
            node: c.clone(),
            rect: visible,
            screen,
            layer: ctx.layer,
            order: self.order,
            text,
        });
    }

    fn overlaps(&mut self) {
        let n = self.items.len();
        let mut found = Vec::new();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&self.items[i], &self.items[j]);
                if a.screen != b.screen
                    && (self.screens[a.screen].modal || self.screens[b.screen].modal)
                {
                    continue;
                }
                let Some(r) = intersect(a.rect, b.rect) else {
                    continue;
                };
                // A pixel of touching outlines is fine.
                if r.size.x < 2.0 || r.size.y < 2.0 {
                    continue;
                }
                let an = a.node.clone().upcast::<Node>();
                let bn = b.node.clone().upcast::<Node>();
                if an.is_ancestor_of(&bn) || bn.is_ancestor_of(&an) {
                    continue;
                }
                found.push((i, j, r));
            }
        }
        // Text under another screen's panel (a HUD piece drawn over another one's words).
        let mut covered = Vec::new();
        for (ti, t) in self.items.iter().enumerate() {
            for (pi, p) in self.panels.iter().enumerate() {
                if p.screen == t.screen
                    || self.screens[p.screen].modal
                    || self.screens[t.screen].modal
                    || (p.layer, p.order) < (t.layer, t.order)
                {
                    continue;
                }
                let Some(r) = intersect(t.rect, p.rect) else {
                    continue;
                };
                if r.size.x < 2.0 || r.size.y < 2.0 {
                    continue;
                }
                let pn = p.node.clone().upcast::<Node>();
                if pn.is_ancestor_of(&t.node.clone().upcast::<Node>()) {
                    continue;
                }
                covered.push((ti, pi));
            }
        }
        for (ti, pi) in covered {
            let (t, p) = (&self.items[ti], &self.panels[pi]);
            self.issues.push(Issue {
                kind: "covered",
                what: format!(
                    "{} '{}' under {}",
                    short_path(&t.node.clone().upcast()),
                    t.text.chars().take(24).collect::<String>(),
                    short_path(&p.node.clone().upcast())
                ),
                detail: format!("layers {}/{}", t.layer, p.layer),
            });
        }
        for (i, j, r) in found {
            let (a, b) = (&self.items[i], &self.items[j]);
            let what = format!(
                "{} '{}' x {} '{}'",
                short_path(&a.node.clone().upcast()),
                a.text.chars().take(24).collect::<String>(),
                short_path(&b.node.clone().upcast()),
                b.text.chars().take(24).collect::<String>(),
            );
            let detail = format!(
                "layers {}/{}: {:.0},{:.0} {:.0}x{:.0} and {:.0},{:.0} {:.0}x{:.0}",
                a.layer,
                b.layer,
                a.rect.position.x,
                a.rect.position.y,
                a.rect.size.x,
                a.rect.size.y,
                b.rect.position.x,
                b.rect.position.y,
                b.rect.size.x,
                b.rect.size.y
            );
            let _ = r;
            self.issues.push(Issue {
                kind: "overlap",
                what,
                detail,
            });
        }
    }
}

/// Checks everything under `root` (normally the scene tree root).
pub fn check(root: Gd<Node>) -> Vec<Issue> {
    let mut w = Walker {
        items: Vec::new(),
        panels: Vec::new(),
        order: 0,
        screens: Vec::new(),
        issues: Vec::new(),
    };
    // Controls outside any canvas layer count as layer 0.
    let ctx = Ctx {
        layer: 0,
        screen: None,
        panel: None,
        clip: None,
    };
    w.walk(root, &ctx);
    w.overlaps();
    w.issues
}

/// Runs the check and logs `[ui-check] <screen>: ...` lines; returns the issue count.
pub fn check_and_log(root: Gd<Node>, screen: &str) -> usize {
    let issues = check(root);
    for i in &issues {
        godot_print!("[ui-check] {screen}: {i}");
    }
    godot_print!("[ui-check] {screen}: {} issue(s)", issues.len());
    issues.len()
}
