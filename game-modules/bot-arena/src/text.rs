//! Lettering in Barlow Condensed (SIL OFL; assets/BARLOW-OFL.txt): each
//! line is a group of glyph images (assets/g{b,m}XXXX.png, made by
//! tools/assetgen/src/bin/barlow_glyphs.rs), set in capitals with a little
//! tracking. The core's own font is round and toy-like; this is the
//! condensed industrial face the brief asks for.

use crate::glyphs::{GLYPHS_B, GLYPHS_M, PAD, SPACE_B, SPACE_M};
use dadtainment_sdk::{Color, Ctx, Node, Tf, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Bold,
    Medium,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// A line of text on the 2D layer.
pub struct Label {
    pub node: Node,
    glyphs: Vec<Node>,
    pub text: String,
    pub size: f32,
    pub weight: Weight,
    pub color: Color,
    pub align: Align,
    pub width: f32,
}

fn table(w: Weight) -> (&'static [(char, f32, f32, f32)], f32, &'static str) {
    match w {
        Weight::Bold => (GLYPHS_B, SPACE_B, "b"),
        Weight::Medium => (GLYPHS_M, SPACE_M, "m"),
    }
}

/// The width of a line at this size (field units).
pub fn measure(text: &str, size: f32, w: Weight) -> f32 {
    let (g, space, _) = table(w);
    let k = size / 100.0;
    let track = 0.03 * size;
    let mut x = 0.0;
    let mut n = 0;
    for ch in text.to_uppercase().chars() {
        let adv = g.iter().find(|e| e.0 == ch).map(|e| e.1).unwrap_or(space);
        x += adv * k + track;
        n += 1;
    }
    if n > 0 { x - track } else { 0.0 }
}

impl Label {
    pub fn spawn(
        ctx: &mut Ctx,
        text: &str,
        size: f32,
        weight: Weight,
        color: Color,
        align: Align,
        parent: Option<Node>,
        tf: Tf,
    ) -> Label {
        let node = ctx.spawn_empty(parent, tf);
        let mut l = Label {
            node,
            glyphs: Vec::new(),
            text: String::new(),
            size,
            weight,
            color,
            align,
            width: 0.0,
        };
        l.set(ctx, text);
        l
    }

    /// Changes the words (rebuilt only when they differ).
    pub fn set(&mut self, ctx: &mut Ctx, text: &str) {
        if text == self.text && !self.glyphs.is_empty() {
            return;
        }
        for g in self.glyphs.drain(..) {
            ctx.despawn(g);
        }
        self.text = text.to_string();
        let (g, space, tag) = table(self.weight);
        let k = self.size / 100.0;
        let track = 0.03 * self.size;
        self.width = measure(text, self.size, self.weight);
        let mut x = match self.align {
            Align::Left => 0.0,
            Align::Centre => -self.width * 0.5,
            Align::Right => -self.width,
        };
        for ch in text.to_uppercase().chars() {
            match g.iter().find(|e| e.0 == ch) {
                Some(&(c, adv, w, h)) => {
                    let size = Vec2::new(w * k, h * k);
                    let cx = x - PAD * k + size.x * 0.5;
                    let n = ctx.spawn_image_tinted(
                        &format!("g{tag}{:04x}.png", c as u32),
                        size,
                        0.0,
                        self.color,
                        Some(self.node),
                        Tf::at(cx, -0.08 * self.size, 0.0),
                    );
                    self.glyphs.push(n);
                    x += adv * k + track;
                }
                None => x += space * k + track,
            }
        }
    }

    pub fn recolor(&mut self, ctx: &mut Ctx, color: Color) {
        if color.0 != self.color.0 {
            self.color = color;
            let t = std::mem::take(&mut self.text);
            self.glyphs.iter().for_each(|_| {});
            for g in self.glyphs.drain(..) {
                ctx.despawn(g);
            }
            self.set(ctx, &t);
        }
    }

    pub fn place(&self, ctx: &mut Ctx, tf: Tf) {
        ctx.set_transform(self.node, tf);
    }

    pub fn show(&self, ctx: &mut Ctx, on: bool) {
        ctx.set_visible(self.node, on);
    }

    pub fn despawn(self, ctx: &mut Ctx) {
        for g in self.glyphs {
            ctx.despawn(g);
        }
        ctx.despawn(self.node);
    }
}
