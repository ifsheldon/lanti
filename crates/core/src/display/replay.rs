//! A recorded page drawn into another being recorded: a book's page with the marks laid over it.

use super::{PageListBuilder, Sink};
use crate::hayro::render::canvas::Canvas;
use vello_cpu::kurbo::{Affine, BezPath, Rect, Stroke};
use vello_cpu::peniko::{BlendMode, Fill};
use vello_cpu::{PaintType, Tint};

/// `PageList::replay` into a list: both are recorded at one scale.
impl Sink for PageListBuilder {
    fn set_transform(&mut self, t: Affine) {
        self.recorder.set_transform(t);
    }
    fn set_fill_rule(&mut self, f: Fill) {
        self.recorder.set_fill_rule(f);
    }
    fn set_paint(&mut self, p: &PaintType) {
        self.recorder.set_paint_dyn(p.clone());
    }
    fn set_paint_transform(&mut self, t: Affine) {
        self.recorder.set_paint_transform(t);
    }
    fn set_stroke(&mut self, s: &Stroke) {
        self.recorder.set_stroke(s.clone());
    }
    fn set_blend_mode(&mut self, b: BlendMode) {
        self.recorder.set_blend_mode(b);
    }
    fn set_tint(&mut self, t: Option<Tint>) {
        self.recorder.set_tint(t);
    }
    fn set_aliasing_threshold(&mut self, a: Option<u8>) {
        self.recorder.set_aliasing_threshold(a);
    }
    fn reset_state(&mut self) {
        self.recorder.take_current_state();
    }
    fn fill_path(&mut self, p: &BezPath) {
        self.recorder.fill_path(p);
    }
    fn stroke_path(&mut self, p: &BezPath) {
        self.recorder.stroke_path(p);
    }
    fn fill_rect(&mut self, r: &Rect) {
        self.recorder.fill_rect(r);
    }
    fn push_clip_path(&mut self, p: &BezPath) {
        self.recorder.push_clip_path(p);
    }
    fn push_clip_rect(&mut self, r: &Rect) {
        self.recorder.push_clip_rect(r);
    }
    fn pop_clip(&mut self) {
        self.recorder.pop_clip();
    }
    fn push_layer(&mut self, clip: Option<&BezPath>, blend: Option<BlendMode>, opacity: Option<f32>) {
        self.recorder.push_layer(clip, blend, opacity, None, None);
    }
    fn pop_layer(&mut self) {
        self.recorder.pop_layer();
    }
}
