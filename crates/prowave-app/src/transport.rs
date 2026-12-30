//! Control bar (Logic Pro: "Control Bar"): view buttons, transport, LCD, count-in/metronome,
//! master volume, and the editor/browser buttons on the right.
//!
//! Every icon is drawn with vector shapes here (no bitmap or font glyphs), so it renders the
//! same on Windows, Linux and macOS.
use crate::file_browser::Tab;
use crate::i18n::{tr, trf};
use crate::{
    audio_rec,
    model::{Project, SigPart, TrackKind, MIN_BPM, MAX_BPM},
    Bottom, UiState,
};
use egui::epaint::text::{LayoutJob, TextFormat};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Ui,
};

const BAR_BG: Color32 = Color32::from_rgb(0x16, 0x16, 0x18);
const SEG_BG: Color32 = Color32::from_rgb(0x22, 0x22, 0x26);
const SEG_BORDER: Color32 = Color32::from_rgb(0x2d, 0x2d, 0x33);
const SEG_ON: Color32 = Color32::from_rgb(0x14, 0x14, 0x16);
const ICON: Color32 = Color32::from_rgb(0xd8, 0xd8, 0xdc);
const ICON_ON: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
const ICON_DIM: Color32 = Color32::from_rgb(0x78, 0x78, 0x82);
const LCD_BG: Color32 = Color32::from_rgb(0x0d, 0x0d, 0x0f);
const LCD_TEXT: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf5);
const LCD_MID: Color32 = Color32::from_rgb(0xa0, 0xa0, 0xa8);
const LCD_DIM: Color32 = Color32::from_rgb(0x50, 0x50, 0x58);
const PLAY_GREEN: Color32 = Color32::from_rgb(0x00, 0xc3, 0x7d); // BandLab Mint Green
/// The LCD while recording turns red, as in Logic.
const LCD_REC_BG: Color32 = Color32::from_rgb(26, 12, 12);
const LCD_REC_TEXT: Color32 = Color32::from_rgb(255, 75, 60);
const LCD_REC_MID: Color32 = Color32::from_rgb(200, 50, 40);
const LCD_REC_DIM: Color32 = Color32::from_rgb(90, 26, 24);
/// The record button's background while recording.
const REC_BUTTON_ON: Color32 = Color32::from_rgb(0xf1, 0x2c, 0x18); // BandLab Red

/// The LCD's colours: normal or recording.
struct LcdColors {
    bg: Color32,
    text: Color32,
    mid: Color32,
    dim: Color32,
}

impl LcdColors {
    fn new(recording: bool) -> Self {
        if recording {
            Self {
                bg: LCD_REC_BG,
                text: LCD_REC_TEXT,
                mid: LCD_REC_MID,
                dim: LCD_REC_DIM,
            }
        } else {
            Self {
                bg: LCD_BG,
                text: LCD_TEXT,
                mid: LCD_MID,
                dim: LCD_DIM,
            }
        }
    }
}

const REC_RED: Color32 = Color32::from_rgb(0xf1, 0x2c, 0x18);
const CYCLE_YELLOW: Color32 = Color32::from_rgb(0xe8, 0xa6, 0x2a);
const PURPLE: Color32 = Color32::from_rgb(0x9b, 0x3f, 0xd6);

fn stroke(c: Color32) -> Stroke {
    Stroke::new(1.4, c)
}

fn clicked(ui: &Ui, rect: Rect, key: &str) -> bool {
    let resp = ui.interact(rect, egui::Id::unique(("control_bar", key)), Sense::click());
    tip(&resp, key);
    resp.clicked()
}

/// Shows what the button with `key` does when the pointer rests on it (issue #118).
fn tip(resp: &egui::Response, key: &str) {
    if let Some(text) = crate::tooltips::bar_tip(key) {
        resp.clone().on_hover_text(tr(text));
    }
}

// ---------------------------------------------------------------- icons

type IconFn = fn(&Painter, Rect, Color32);

fn icon_library(g: &Painter, r: Rect, c: Color32) {
    // Inbox tray.
    let b = Rect::from_center_size(r.center(), vec2(14.0, 11.0));
    g.rect_stroke(b, 2.0, stroke(c), StrokeKind::Middle);
    let y = b.top() + 6.0;
    g.add(Shape::line(
        vec![
            pos2(b.left(), y),
            pos2(b.left() + 4.0, y),
            pos2(b.left() + 5.0, y + 2.0),
            pos2(b.right() - 5.0, y + 2.0),
            pos2(b.right() - 4.0, y),
            pos2(b.right(), y),
        ],
        stroke(c),
    ));
}

fn icon_inspector(g: &Painter, r: Rect, c: Color32) {
    let ctr = r.center();
    g.circle_stroke(ctr, 7.0, stroke(c));
    g.circle_filled(ctr + vec2(0.0, -3.4), 1.1, c);
    g.line_segment(
        [ctr + vec2(0.0, -1.0), ctr + vec2(0.0, 4.0)],
        Stroke::new(1.6, c),
    );
}

fn icon_help(g: &Painter, r: Rect, c: Color32) {
    let ctr = r.center();
    g.circle_stroke(ctr, 7.0, stroke(c));
    g.text(
        ctr + vec2(0.0, 0.5),
        Align2::CENTER_CENTER,
        "?",
        FontId::proportional(10.5),
        c,
    );
}

fn icon_toolbar(g: &Painter, r: Rect, c: Color32) {
    let b = Rect::from_center_size(r.center(), vec2(15.0, 11.0));
    g.rect_stroke(b, 1.5, stroke(c), StrokeKind::Middle);
    g.line_segment(
        [
            pos2(b.left(), b.top() + 3.5),
            pos2(b.right(), b.top() + 3.5),
        ],
        stroke(c),
    );
    g.line_segment(
        [
            pos2(b.left() + 4.0, b.top() + 6.5),
            pos2(b.right() - 4.0, b.top() + 6.5),
        ],
        Stroke::new(1.0, c),
    );
}

fn icon_smart_controls(g: &Painter, r: Rect, c: Color32) {
    let ctr = r.center();
    g.circle_stroke(ctr, 3.6, stroke(c));
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let d = vec2(a.cos(), a.sin());
        g.line_segment([ctr + d * 5.6, ctr + d * 7.6], stroke(c));
    }
}

fn icon_mixer(g: &Painter, r: Rect, c: Color32) {
    let ctr = r.center();
    for (i, knob) in [2.5f32, -3.0, 1.0].iter().enumerate() {
        let x = ctr.x + (i as f32 - 1.0) * 4.5;
        g.line_segment(
            [pos2(x, ctr.y - 7.0), pos2(x, ctr.y + 7.0)],
            Stroke::new(1.2, c),
        );
        g.rect_filled(
            Rect::from_center_size(pos2(x, ctr.y + knob), vec2(4.0, 2.4)),
            0.5,
            c,
        );
    }
}

fn icon_editors(g: &Painter, r: Rect, c: Color32) {
    // Scissors.
    let ctr = r.center();
    g.circle_stroke(ctr + vec2(-3.5, 4.5), 2.2, stroke(c));
    g.circle_stroke(ctr + vec2(3.5, 4.5), 2.2, stroke(c));
    g.line_segment([ctr + vec2(-2.4, 2.6), ctr + vec2(3.0, -7.0)], stroke(c));
    g.line_segment([ctr + vec2(2.4, 2.6), ctr + vec2(-3.0, -7.0)], stroke(c));
}

fn tri(g: &Painter, pts: [Pos2; 3], c: Color32) {
    g.add(Shape::convex_polygon(pts.to_vec(), c, Stroke::NONE));
}

fn icon_rewind(g: &Painter, r: Rect, c: Color32) {
    let p = r.center();
    tri(
        g,
        [p + vec2(-8.0, 0.0), p + vec2(0.0, -6.0), p + vec2(0.0, 6.0)],
        c,
    );
    tri(
        g,
        [p + vec2(0.0, 0.0), p + vec2(8.0, -6.0), p + vec2(8.0, 6.0)],
        c,
    );
}

fn icon_forward(g: &Painter, r: Rect, c: Color32) {
    let p = r.center();
    tri(
        g,
        [
            p + vec2(-8.0, -6.0),
            p + vec2(0.0, 0.0),
            p + vec2(-8.0, 6.0),
        ],
        c,
    );
    tri(
        g,
        [p + vec2(0.0, -6.0), p + vec2(8.0, 0.0), p + vec2(0.0, 6.0)],
        c,
    );
}

fn icon_to_start(g: &Painter, r: Rect, c: Color32) {
    let p = r.center();
    g.rect_filled(
        Rect::from_center_size(p + vec2(-5.5, 0.0), vec2(2.4, 12.0)),
        0.5,
        c,
    );
    tri(
        g,
        [p + vec2(-4.0, 0.0), p + vec2(5.5, -6.0), p + vec2(5.5, 6.0)],
        c,
    );
}

fn icon_play(g: &Painter, r: Rect, c: Color32) {
    let p = r.center() + vec2(1.0, 0.0);
    tri(
        g,
        [
            p + vec2(-5.0, -7.0),
            p + vec2(7.0, 0.0),
            p + vec2(-5.0, 7.0),
        ],
        c,
    );
}

fn icon_cycle(g: &Painter, r: Rect, c: Color32) {
    // Two half-loops with arrow heads (loop/cycle symbol).
    let p = r.center();
    let (rx, ry) = (7.5f32, 4.5f32);
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        (0..=12)
            .map(|i| {
                let a = from + (to - from) * i as f32 / 12.0;
                p + vec2(a.cos() * rx, a.sin() * ry)
            })
            .collect()
    };
    use std::f32::consts::PI;
    g.add(Shape::line(arc(PI * 1.05, PI * 1.95), Stroke::new(1.6, c)));
    g.add(Shape::line(arc(PI * 0.05, PI * 0.95), Stroke::new(1.6, c)));
    // heads: top-right pointing right, bottom-left pointing left
    let tr = p + vec2(rx * 0.95, -ry * 0.3);
    tri(
        g,
        [
            tr + vec2(-3.5, -3.0),
            tr + vec2(1.8, -0.2),
            tr + vec2(-2.0, 2.5),
        ],
        c,
    );
    let bl = p + vec2(-rx * 0.95, ry * 0.3);
    tri(
        g,
        [
            bl + vec2(3.5, 3.0),
            bl + vec2(-1.8, 0.2),
            bl + vec2(2.0, -2.5),
        ],
        c,
    );
}

fn icon_low_latency(g: &Painter, r: Rect, c: Color32) {
    // Shield with a check mark.
    let p = r.center();
    let pts = vec![
        p + vec2(-6.0, -6.5),
        p + vec2(6.0, -6.5),
        p + vec2(6.0, 0.0),
        p + vec2(0.0, 7.0),
        p + vec2(-6.0, 0.0),
        p + vec2(-6.0, -6.5),
    ];
    g.add(Shape::line(pts, stroke(c)));
    g.add(Shape::line(
        vec![
            p + vec2(-3.0, -0.5),
            p + vec2(-0.5, 2.0),
            p + vec2(3.5, -3.0),
        ],
        stroke(c),
    ));
}

fn icon_tuner(g: &Painter, r: Rect, c: Color32) {
    // Tuning fork.
    let p = r.center();
    g.add(Shape::line(
        vec![
            p + vec2(-3.0, -7.0),
            p + vec2(-3.0, 0.0),
            p + vec2(0.0, 2.5),
            p + vec2(3.0, 0.0),
            p + vec2(3.0, -7.0),
        ],
        stroke(c),
    ));
    g.line_segment([p + vec2(0.0, 2.5), p + vec2(0.0, 7.5)], stroke(c));
}

fn icon_metronome(g: &Painter, r: Rect, c: Color32) {
    let p = r.center();
    let body = vec![
        p + vec2(-6.0, 7.0),
        p + vec2(-2.5, -7.0),
        p + vec2(2.5, -7.0),
        p + vec2(6.0, 7.0),
        p + vec2(-6.0, 7.0),
    ];
    g.add(Shape::line(body, stroke(c)));
    g.line_segment([p + vec2(-4.8, 3.0), p + vec2(4.8, 3.0)], stroke(c));
    g.line_segment([p + vec2(0.0, 3.0), p + vec2(4.5, -6.0)], stroke(c));
}

fn icon_undo(g: &Painter, r: Rect, c: Color32) {
    g.text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        "↶",
        egui::FontId::proportional(16.0),
        c,
    );
}

fn icon_redo(g: &Painter, r: Rect, c: Color32) {
    g.text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        "↷",
        egui::FontId::proportional(16.0),
        c,
    );
}

fn icon_list_editors(g: &Painter, r: Rect, c: Color32) {
    let p = r.center();
    for i in -1..=1 {
        let y = p.y + i as f32 * 4.5;
        g.circle_filled(pos2(p.x - 6.0, y), 1.1, c);
        g.line_segment([pos2(p.x - 3.0, y), pos2(p.x + 7.0, y)], stroke(c));
    }
}

fn icon_note_pad(g: &Painter, r: Rect, c: Color32) {
    let b = Rect::from_center_size(r.center(), vec2(13.0, 13.0));
    g.rect_stroke(b, 2.0, stroke(c), StrokeKind::Middle);
    g.line_segment(
        [
            b.left_top() + vec2(0.0, 4.0),
            b.right_top() + vec2(0.0, 4.0),
        ],
        stroke(c),
    );
    g.line_segment(
        [
            b.left_top() + vec2(3.0, 8.0),
            b.right_top() + vec2(-3.0, 8.0),
        ],
        Stroke::new(1.0, c),
    );
}

fn icon_loops(g: &Painter, r: Rect, c: Color32) {
    // Speech-bubble-like loop (Apple Loops browser).
    let p = r.center() + vec2(0.0, -1.0);
    g.circle_stroke(p, 6.5, stroke(c));
    g.add(Shape::line(
        vec![
            p + vec2(-4.0, 5.0),
            p + vec2(-6.5, 8.5),
            p + vec2(-1.0, 6.3),
        ],
        stroke(c),
    ));
}

fn icon_browsers(g: &Painter, r: Rect, c: Color32) {
    let p = r.center();
    let back = Rect::from_center_size(p + vec2(2.5, -2.0), vec2(11.0, 9.0));
    let front = Rect::from_center_size(p + vec2(-2.0, 2.5), vec2(11.0, 9.0));
    g.rect_stroke(back, 1.5, stroke(c), StrokeKind::Middle);
    g.rect_filled(front, 1.5, BAR_BG);
    g.rect_stroke(front, 1.5, stroke(c), StrokeKind::Middle);
}

// ---------------------------------------------------------------- widgets

/// A joined segmented control (Logic's grouped toolbar buttons). Returns the clicked index.
fn segmented(
    ui: &Ui,
    g: &Painter,
    left: f32,
    cy: f32,
    key: &str,
    items: &[(IconFn, bool)],
) -> Option<usize> {
    let seg = vec2(30.0, 24.0);
    let full = Rect::from_min_size(
        pos2(left, cy - seg.y / 2.0),
        vec2(seg.x * items.len() as f32, seg.y),
    );
    g.rect_filled(full, 5.0, SEG_BG);
    let mut hit = None;
    for (i, (draw, on)) in items.iter().enumerate() {
        let r = Rect::from_min_size(pos2(left + i as f32 * seg.x, full.top()), seg);
        if *on {
            let cr = CornerRadius {
                nw: if i == 0 { 5 } else { 0 },
                sw: if i == 0 { 5 } else { 0 },
                ne: if i + 1 == items.len() { 5 } else { 0 },
                se: if i + 1 == items.len() { 5 } else { 0 },
            };
            g.rect_filled(r, cr, SEG_ON);
        }
        if i > 0 {
            g.line_segment(
                [
                    pos2(r.left(), r.top() + 4.0),
                    pos2(r.left(), r.bottom() - 4.0),
                ],
                Stroke::new(1.0, SEG_BORDER),
            );
        }
        draw(g, r, if *on { ICON_ON } else { ICON });
        if clicked(ui, r, &format!("{key}{i}")) {
            hit = Some(i);
        }
    }
    g.rect_stroke(full, 5.0, Stroke::new(1.0, SEG_BORDER), StrokeKind::Inside);
    hit
}

/// Transport-style button: icon only, or icon on a coloured rounded square when active.
fn tbutton(
    ui: &Ui,
    g: &Painter,
    center: Pos2,
    key: &str,
    draw: IconFn,
    active_bg: Option<Color32>,
    icon: Color32,
) -> bool {
    let r = Rect::from_center_size(center, vec2(30.0, 26.0));
    let resp = ui.interact(r, egui::Id::unique(("control_bar", key)), Sense::click());
    tip(&resp, key);
    if let Some(bg) = active_bg {
        g.rect_filled(r, 6.0, bg);
    } else if resp.hovered() {
        g.rect_filled(r, 6.0, Color32::from_white_alpha(14));
    }
    draw(g, r, icon);
    resp.clicked()
}

/// Appends `text`, drawing the first `dim` characters in the dim LCD colour.
fn lcd_seg(
    job: &mut LayoutJob,
    text: &str,
    dim: usize,
    size: f32,
    color: Color32,
    dim_color: Color32,
) {
    let split = text.char_indices().nth(dim).map_or(text.len(), |(i, _)| i);
    let font = FontId::proportional(size);
    if split > 0 {
        job.append(
            &text[..split],
            0.0,
            TextFormat {
                font_id: font.clone(),
                color: dim_color,
                ..Default::default()
            },
        );
    }
    job.append(
        &text[split..],
        0.0,
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
}

/// "009 1 1 001"-style position with dim leading zeros.
fn position_job(
    bbdt: (u32, u32, u32, u32),
    size: f32,
    color: Color32,
    dim_color: Color32,
) -> LayoutJob {
    let (bar, beat, div, tick) = bbdt;
    let mut job = LayoutJob::default();
    let bar_s = format!("{bar:03}");
    let bar_dim = bar_s.len() - bar.to_string().len();
    lcd_seg(&mut job, &bar_s, bar_dim, size, color, dim_color);
    lcd_seg(
        &mut job,
        &format!("  {beat}  {div}  "),
        0,
        size,
        color,
        dim_color,
    );
    let tick_s = format!("{tick:03}");
    let tick_dim = tick_s.len() - tick.to_string().len();
    lcd_seg(&mut job, &tick_s, tick_dim, size, color, dim_color);
    job
}

/// Pixels of vertical drag per step when editing the time signature.
const SIG_PX_PER_STEP: f32 = 10.0;

/// Adds `delta_px` to the drag in progress and takes out the whole steps it now holds, keeping
/// the remainder for the next frame so slow drags still add up.
fn take_steps(leftover: &mut f32, delta_px: f32, px_per_step: f32) -> i32 {
    *leftover += delta_px;
    let steps = (*leftover / px_per_step).trunc();
    *leftover -= steps * px_per_step;
    steps as i32
}

fn lcd(ui: &Ui, g: &Painter, p: &mut Project, rect: Rect, cpu_load: f32, hd_load: f32) {
    let pal = LcdColors::new(p.recording);
    // BandLab-style: hide the whole LCD box.
    let _ = (pal,);
    let top = rect.top() + 4.0;
    let bot = rect.center().y + 1.0;
    let x0 = rect.left();

    // BandLab-style: hide the position counter visuals (Column 1), keep the right-click menu.
    let smpte = ui
        .interact(
            Rect::from_min_size(pos2(x0 + 4.0, rect.top()), vec2(150.0, bot - rect.top())),
            egui::Id::unique(("control_bar", "smpte")),
            Sense::click(),
        )
        .on_hover_text(tr("Right-click for the SMPTE and synchronization settings"));
    crate::widgets::context_menu(&smpte, |ui| crate::sync_menu::items(ui, p));
    let _ = (top, bot);

    // BandLab-style: hide the left/right locator counters.
    let l = p.bbdt(p.cycle_start);
    let r = p.bbdt(p.cycle_end);
    let _ = (l, r, top, bot);

    // BandLab-style: tempo moved to the bottom bar; hide it here.
    let tempo_rect = Rect::from_min_size(pos2(x0 + 252.0, rect.top()), vec2(84.0, rect.height()));
    let _ = tempo_rect;
    // BandLab-style: hide "Keep Tempo" label.

    // Column 4: time signature / division. Drag the numerator or the denominator up or down,
    // like the tempo.
    let sig_x = x0 + 360.0;
    let half = vec2(24.0, bot - rect.top());
    for (part, left) in [
        (SigPart::Numerator, sig_x - 24.0),
        (SigPart::Denominator, sig_x),
    ] {
        let id = egui::Id::unique(("control_bar", "signature", part as u8));
        let resp = ui
            .interact(
                Rect::from_min_size(pos2(left, rect.top()), half),
                id,
                Sense::drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text(tr("Drag to change the time signature"));
        let mut leftover = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        if resp.drag_started() {
            leftover = 0.0;
        }
        let steps = if resp.dragged() {
            take_steps(&mut leftover, -resp.drag_delta().y, SIG_PX_PER_STEP)
        } else {
            0
        };
        ui.data_mut(|d| d.insert_temp(id, leftover));
        if steps != 0 {
            let bar0 = p.beats_to_bar(p.position_beats) as u32;
            p.step_signature_at(bar0, part, steps);
        }
    }
    // BandLab-style: hide time-signature visuals, keep drag interaction above.

    // BandLab-style: hide MIDI in/out activity (Column 5).

    // BandLab-style: hide CPU and HD meters.
    let _ = (cpu_load, hd_load);

    // BandLab-style: hide the LCD chevron.
    let _ = ();
}

/// Level (0..1) for a peak amplitude: -60 dB at the left end, +6 dB at the right end.
fn meter_frac(peak: f32) -> f32 {
    if peak <= 1e-6 {
        return 0.0;
    }
    ((20.0 * peak.log10() + 60.0) / 66.0).clamp(0.0, 1.0)
}

/// Master volume as in Logic Pro: a dark pill holding two thin stereo meter bars (green, yellow
/// above -6 dB, red above 0 dB) with a translucent round knob sliding over them.
pub(crate) fn master_volume(
    ui: &Ui,
    g: &Painter,
    p: &mut Project,
    rect: Rect,
    peaks: Option<(f32, f32)>,
    id: egui::Id,
) {
    const RAD: f32 = 10.0;
    let travel = (rect.left() + RAD + 1.0, rect.right() - RAD - 1.0);
    let resp = ui.interact(rect.expand2(vec2(4.0, 4.0)), id, Sense::click_and_drag());
    if let Some(pt) = resp.interact_pointer_pos() {
        p.master_vol = ((pt.x - travel.0) / (travel.1 - travel.0)).clamp(0.0, 1.0);
    }

    // Pill with a soft inner edge.
    let r = rect.height() / 2.0;
    g.rect_filled(rect, r, Color32::from_gray(0x2b));
    g.rect_stroke(
        rect,
        r,
        Stroke::new(1.0, Color32::from_gray(0x4c)),
        egui::StrokeKind::Inside,
    );
    g.rect_stroke(
        rect.shrink(1.5),
        r - 1.5,
        Stroke::new(1.0, Color32::from_gray(0x1c)),
        egui::StrokeKind::Inside,
    );

    // Two stereo meter bars.
    let inner = Rect::from_min_max(
        pos2(rect.left() + 9.0, rect.top() + 5.0),
        pos2(rect.right() - 9.0, rect.bottom() - 5.0),
    );
    let bar_h = ((inner.height() - 2.0) / 2.0).floor().max(3.0);
    let green = Color32::from_rgb(0x2f, 0xa8, 0x3c);
    let yellow = Color32::from_rgb(0xb4, 0xa0, 0x20);
    let red = Color32::from_rgb(0xd8, 0x3a, 0x2c);
    let (l, rr) = peaks.unwrap_or((0.0, 0.0));
    for (i, peak) in [l, rr].into_iter().enumerate() {
        let y = inner.top() + i as f32 * (bar_h + 2.0);
        let bar = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), bar_h));
        g.rect_filled(bar, 2.0, Color32::from_gray(0x1d));
        let f = meter_frac(peak);
        for (lo, hi, col) in [
            (0.0f32, 0.82f32, green),
            (0.82, 0.91, yellow),
            (0.91, 1.0, red),
        ] {
            let x1 = bar.left() + bar.width() * lo;
            let x2 = bar.left() + bar.width() * hi.min(f);
            if x2 > x1 {
                let seg = Rect::from_min_max(pos2(x1, bar.top()), pos2(x2, bar.bottom()));
                g.rect_filled(seg, 1.5, col);
                // Light centre line and a darker lower edge give the bar its soft round look.
                let mid = seg.center().y;
                g.line_segment(
                    [pos2(seg.left(), mid), pos2(seg.right(), mid)],
                    Stroke::new(1.0, col.lerp_to_gamma(Color32::WHITE, 0.35)),
                );
                g.line_segment(
                    [
                        pos2(seg.left(), seg.bottom() - 0.5),
                        pos2(seg.right(), seg.bottom() - 0.5),
                    ],
                    Stroke::new(1.0, col.lerp_to_gamma(Color32::BLACK, 0.35)),
                );
            }
        }
    }

    // Translucent glassy knob.
    let c = pos2(
        travel.0 + (travel.1 - travel.0) * p.master_vol,
        rect.center().y,
    );
    g.circle_filled(c + vec2(0.0, 1.0), RAD + 1.0, Color32::from_black_alpha(70));
    g.circle_filled(
        c,
        RAD,
        Color32::from_rgba_unmultiplied(0xd2, 0xd2, 0xd2, 0xc8),
    );
    g.circle_stroke(
        c,
        RAD,
        Stroke::new(1.2, Color32::from_rgba_unmultiplied(0xf2, 0xf2, 0xf2, 0xe6)),
    );
    g.circle_stroke(
        c,
        RAD - 3.5,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x8a, 0x8a, 0x8a, 0x90)),
    );
}

/// Where the Smart Controls / Mixer / Editors buttons start, from the bar's left edge, and how
/// wide they are together (three 30-point buttons).
const PANES_LEFT: f32 = 140.0;
const PANES_WIDTH: f32 = 90.0;
/// The LCD's width, and how far the transport buttons reach to its left (the Rewind button's
/// left edge is 213 points before the LCD).
const LCD_WIDTH: f32 = 555.0;
const TRANSPORT_REACH: f32 = 213.0;
/// The least space between the Editors button and the Rewind button.
const PANES_GAP: f32 = 16.0;

/// What the buttons right of the LCD need: the metronome's right edge is 156 points after it,
/// and the four editor icons start 121 points before the bar's right edge.
const RIGHT_REACH: f32 = 156.0;
const RIGHT_ICONS: f32 = 121.0;

/// The LCD's centre. Usually a little right of the bar's middle; moved right when the Rewind
/// button would crowd the Editors (scissors) button (issue #118), but never so far that the
/// metronome meets the icons on the right. When the bar is too narrow for both, the room that is
/// missing is shared between the two sides.
fn lcd_center_x(bar: Rect) -> f32 {
    let centred = bar.center().x + 20.0;
    let half = LCD_WIDTH / 2.0;
    let least = bar.left() + PANES_LEFT + PANES_WIDTH + PANES_GAP + TRANSPORT_REACH + half;
    let most = bar.right() - RIGHT_ICONS - PANES_GAP - RIGHT_REACH - half;
    if least <= most {
        centred.clamp(least, most)
    } else {
        (least + most) / 2.0
    }
}

pub fn control_bar(
    ui: &mut Ui,
    p: &mut Project,
    s: &mut UiState,
    master_peaks: Option<(f32, f32)>,
) {
    let bar = ui.max_rect();
    let g = ui.painter_at(bar);
    g.rect_filled(bar, 0.0, BAR_BG);
    g.line_segment(
        [bar.left_bottom(), bar.right_bottom()],
        Stroke::new(1.0, Color32::from_gray(0x24)),
    );
    let cy = bar.center().y;

    // BandLab-style bar: view/panes segmented buttons hidden.

    // BandLab-style: hide the whole left group (metronome, bpm, time signature, key).
    let bx = bar.left() + PANES_LEFT + PANES_WIDTH + PANES_GAP + 4.0;
    let _ = bx;

    // Centre: LCD, transport to its left, count-in & co. to its right.
    let lcd_w = LCD_WIDTH;
    let lcd_rect = Rect::from_center_size(pos2(lcd_center_x(bar), cy), vec2(lcd_w, 44.0));
    lcd(ui, &g, p, lcd_rect, s.cpu_load, s.hd_load);

    // BandLab-style: hide all transport buttons (rewind, forward, to-start, play, record, cycle).
    let tx = |dx: f32| pos2(lcd_rect.left() + dx, cy);
    let _ = tx;

    let rx = |dx: f32| pos2(lcd_rect.right() + dx, cy);
    // BandLab-style: hide low-latency, tuner, count-in and the right-hand metronome.
    let _ = rx;

    // BandLab-style: hide master volume slider and right editor icons.
    // (Master volume remains reachable via the mixer; show a read-only dB label later.)
    let _ = (master_peaks,);

    // BandLab-style right group (visual): mastering preset, speaker, knob, dB, 3 icons.
    let blue = Color32::from_rgb(0x2f, 0x93, 0xf5);
    let _ = blue;
    // BandLab-style: hide the mastering-preset block (bars icon + "Masterizando" + "Select Preset >").
    let mp_x = bar.right() - 230.0;
    let _ = mp_x;
    // BandLab-style: hide speaker icon and white circle indicator.
    let sp_x = bar.right() - 150.0;
    let _ = sp_x;
    let kc = pos2(bar.right() - 120.0, cy);
    let _ = kc;
    // BandLab-style: hide the "+0.0 dB" label.
    let _ = ();
    // BandLab-style: hide the three small icons at the end.
    let _ = ();

    // Centered transport group (BandLab-style): play, rewind-to-start, record, loop, time.
    let center_x = bar.center().x;
    let step = 46.0;
    let start = center_x - 2.0 * step;
    // Play.
    let play_r = Rect::from_center_size(pos2(start, cy), vec2(30.0, 26.0));
    let play_icon: IconFn = icon_play;
    let play_bg = p.playing.then_some(PLAY_GREEN);
    if tbutton(
        ui,
        &g,
        play_r.center(),
        "play2",
        play_icon,
        play_bg,
        if p.playing { Color32::WHITE } else { ICON },
    ) {
        p.playing = !p.playing;
    }
    // Rewind to start (|<).
    let rew_r = Rect::from_center_size(pos2(start + step, cy), vec2(30.0, 26.0));
    if tbutton(ui, &g, rew_r.center(), "rew2", icon_to_start, None, ICON) {
        p.position_beats = 0.0;
    }
    // Record (red-orange circle).
    let rec_r2 = Rect::from_center_size(pos2(start + 2.0 * step, cy), vec2(30.0, 26.0));
    g.circle_filled(rec_r2.center(), 7.0, Color32::from_rgb(0xf5, 0x4a, 0x1c));
    if clicked(ui, rec_r2, "rec2") {
        p.recording = !p.recording;
        if p.recording {
            // Make sure there is an audio track to record into.
            if audio_rec::targets(p).is_empty() {
                p.add_track(TrackKind::Audio);
            }
            // Recording also starts playback, so the timeline advances.
            p.playing = true;
        }
    }
    // Loop.
    let loop_r = Rect::from_center_size(pos2(start + 3.0 * step, cy), vec2(30.0, 26.0));
    let cyc_bg = p.cycle.then_some(CYCLE_YELLOW);
    if tbutton(
        ui,
        &g,
        loop_r.center(),
        "cycle2",
        icon_cycle,
        cyc_bg,
        if p.cycle { Color32::WHITE } else { ICON },
    ) {
        p.cycle = !p.cycle;
    }
    // Time display.
    let time_rect = Rect::from_min_size(pos2(start + 4.0 * step, cy - 10.0), vec2(62.0, 20.0));
    // "Bloc / Notas" button to the right of the time display.
    let bloc_rect = Rect::from_min_size(pos2(time_rect.right() + 12.0, cy - 11.0), vec2(96.0, 22.0));
    let secs = p.tempo_map().seconds_at(p.position_beats);
    let mins = (secs / 60.0).floor() as i64;
    let rem = secs - mins as f64 * 60.0;
    let whole = rem.floor() as i64;
    let tenth = ((rem - whole as f64) * 10.0).round() as i64;
    let time_str = format!("{:02}:{:02}.{}", mins, whole, tenth);
    g.text(
        pos2(start + 4.0 * step, cy),
        Align2::LEFT_CENTER,
        time_str,
        FontId::proportional(14.0),
        Color32::WHITE,
    );
    // "Bloc / Notas" button to the right of the time display.
    g.text(
        bloc_rect.center(),
        Align2::CENTER_CENTER,
        "Bloc / Notas",
        FontId::proportional(12.0),
        Color32::WHITE,
    );
    let bloc_resp = ui.interact(bloc_rect, egui::Id::unique(("control_bar", "bloc_notas")), Sense::click());
    g.rect_stroke(bloc_rect, 6.0, Stroke::new(1.2, Color32::from_gray(0x6a)), StrokeKind::Inside);
    if bloc_resp.clicked() {
        s.notes_panel_open = !s.notes_panel_open;
    }

    // Left group (BandLab-style, restored): metronome icon, BPM (draggable), time signature.
    let ts_rect = Rect::from_min_size(pos2(start - 163.0, cy - 11.0), vec2(40.0, 22.0));
    let bpm_rect = Rect::from_min_size(pos2(ts_rect.left() - 72.0, cy - 11.0), vec2(60.0, 22.0));
    let metro_center = pos2(bpm_rect.left() - 24.0, cy);

    // Metronome toggle (icon with stick).
    if tbutton(
        ui,
        &g,
        metro_center,
        "metro2",
        icon_metronome,
        if p.metronome {
            Some(Color32::from_rgb(0xf5, 0xc5, 0x18))
        } else {
            None
        },
        if p.metronome {
            Color32::WHITE
        } else {
            ICON
        },
    ) {
        p.metronome = !p.metronome;
    }

    // Undo/redo arrows beside the metronome.
    let undo_center = pos2(metro_center.x - 34.0, cy);
    let redo_center = pos2(metro_center.x - 68.0, cy);
    if tbutton(
        ui,
        &g,
        undo_center,
        "undo2",
        icon_undo,
        None,
        if s.can_undo { ICON } else { ICON_DIM },
    ) && s.can_undo
    {
        s.undo_cmd = Some(crate::undo::UndoCmd::Undo);
    }
    if tbutton(
        ui,
        &g,
        redo_center,
        "redo2",
        icon_redo,
        None,
        if s.can_redo { ICON } else { ICON_DIM },
    ) && s.can_redo
    {
        s.undo_cmd = Some(crate::undo::UndoCmd::Redo);
    }

    // BPM: "N bpm", draggable vertically to change the tempo, double-click to type.
    let bpm_id = egui::Id::unique(("control_bar", "bpm2"));
    let bpm_resp = ui
        .interact(bpm_rect, bpm_id, Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text("Drag to change the tempo, double-click to type");
    if !s.bpm_editing && bpm_resp.double_clicked() {
        s.bpm_editing = true;
        s.bpm_edit_buf = format!("{:.0}", p.tempo);
    }
    let mut bpm_leftover = ui.data(|d| d.get_temp::<f32>(bpm_id).unwrap_or(0.0));
    if bpm_resp.drag_started() {
        bpm_leftover = 0.0;
    }
    let bpm_steps = if !s.bpm_editing && bpm_resp.dragged() {
        take_steps(&mut bpm_leftover, -bpm_resp.drag_delta().y, 4.0)
    } else {
        0
    };
    ui.data_mut(|d| d.insert_temp(bpm_id, bpm_leftover));
    if bpm_steps != 0 {
        let new_bpm = (p.tempo + bpm_steps as f32).clamp(MIN_BPM, MAX_BPM);
        p.set_tempo_at(0.0, new_bpm);
    }
    g.rect_stroke(bpm_rect, 6.0, Stroke::new(1.2, Color32::from_gray(0x6a)), StrokeKind::Inside);
    g.text(
        bpm_rect.center(),
        Align2::CENTER_CENTER,
        format!("{:.0} bpm", p.tempo),
        FontId::proportional(12.0),
        Color32::WHITE,
    );

    // BPM typing overlay.
    if s.bpm_editing {
        let ctx = ui.ctx().clone();
        let mut commit = false;
        let mut cancel = false;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            cancel = true;
        }
        egui::Area::new(egui::Id::new("bpm_edit_area"))
            .order(egui::Order::Foreground)
            .fixed_pos(bpm_rect.min + vec2(2.0, 2.0))
            .show(&ctx, |ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut s.bpm_edit_buf)
                        .desired_width(bpm_rect.width() - 6.0)
                        .font(FontId::proportional(12.0)),
                );
                if !resp.has_focus() {
                    resp.request_focus();
                }
                if resp.lost_focus() {
                    commit = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    commit = true;
                }
            });
        if cancel {
            s.bpm_editing = false;
            s.bpm_edit_buf.clear();
        } else if commit {
            if let Ok(v) = s.bpm_edit_buf.trim().parse::<f32>() {
                if (20.0..=300.0).contains(&v) {
                    p.set_tempo_at(0.0, v);
                }
            }
            s.bpm_editing = false;
            s.bpm_edit_buf.clear();
        }
    }

    // Time signature: "N/D", click to choose.
    let ts_id = egui::Id::unique(("control_bar", "timesig2"));
    let ts_resp = ui.interact(ts_rect, ts_id, Sense::click());
    g.rect_stroke(ts_rect, 6.0, Stroke::new(1.2, Color32::from_gray(0x6a)), StrokeKind::Inside);
    g.text(
        ts_rect.center(),
        Align2::CENTER_CENTER,
        format!("{}/{}", p.sig.0, p.sig.1),
        FontId::proportional(12.0),
        Color32::WHITE,
    );
    egui::Popup::menu(&ts_resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(80.0);
            for (n, d) in [(2u8, 4u8), (3, 4), (4, 4), (5, 4), (6, 8), (7, 8), (12, 8), (3, 8), (6, 4)] {
                if ui.button(format!("{}/{}", n, d)).clicked() {
                    p.set_signature_from(1, (n, d));
                    ui.close();
                }
            }
        });

    // "Clave" selector button to the LEFT of the transport group.
    // Placed with a clear gap to the left of Play (no overlap).
    let clave_rect = Rect::from_min_size(pos2(start - 111.0, cy - 11.0), vec2(82.0, 22.0));
    let clave_label = if s.key_chosen {
        let key = p.key;
        let (root, mode) = key.split_at(key.len().saturating_sub(3));
        let mode = if mode == "min" { "Menor" } else { "Mayor" };
        format!("{} {}", root, mode)
    } else {
        "Clave".to_string()
    };
    g.text(
        clave_rect.center(),
        Align2::CENTER_CENTER,
        &clave_label,
        FontId::proportional(12.0),
        Color32::WHITE,
    );
    let clave_resp = ui.interact(clave_rect, egui::Id::unique(("control_bar", "clave")), Sense::click());
    g.rect_stroke(clave_rect, 6.0, Stroke::new(1.2, Color32::from_gray(0x6a)), StrokeKind::Inside);
    let mut picked_key = false;
    egui::Popup::menu(&clave_resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
        ui.set_min_width(200.0);
        // mode tabs
        let mut minor: bool = p.key.ends_with("min");
        ui.horizontal(|ui| {
            if ui.selectable_label(!minor, "Mayor").clicked() {
                minor = false;
                if s.key_chosen {
                    let root = &p.key[..p.key.len().saturating_sub(3)];
                    let mut candidates = vec![root.to_string()];
                    match root {
                        "C#" => candidates.push("Db".into()),
                        "D#" => candidates.push("Eb".into()),
                        "F#" => candidates.push("Gb".into()),
                        "G#" => candidates.push("Ab".into()),
                        "A#" => candidates.push("Bb".into()),
                        "Db" => candidates.push("C#".into()),
                        "Eb" => candidates.push("D#".into()),
                        "Gb" => candidates.push("F#".into()),
                        "Ab" => candidates.push("G#".into()),
                        "Bb" => candidates.push("A#".into()),
                        _ => {}
                    }
                    for r in candidates {
                        let keystr = format!("{}maj", r);
                        if let Some((name, _)) = crate::score::KEYS.iter().find(|(k, _)| *k == keystr.as_str()) {
                            p.key = name;
                            break;
                        }
                    }
                }
            }
            if ui.selectable_label(minor, "Menor").clicked() {
                minor = true;
                if s.key_chosen {
                    let root = &p.key[..p.key.len().saturating_sub(3)];
                    let mut candidates = vec![root.to_string()];
                    match root {
                        "C#" => candidates.push("Db".into()),
                        "D#" => candidates.push("Eb".into()),
                        "F#" => candidates.push("Gb".into()),
                        "G#" => candidates.push("Ab".into()),
                        "A#" => candidates.push("Bb".into()),
                        "Db" => candidates.push("C#".into()),
                        "Eb" => candidates.push("D#".into()),
                        "Gb" => candidates.push("F#".into()),
                        "Ab" => candidates.push("G#".into()),
                        "Bb" => candidates.push("A#".into()),
                        _ => {}
                    }
                    for r in candidates {
                        let keystr = format!("{}min", r);
                        if let Some((name, _)) = crate::score::KEYS.iter().find(|(k, _)| *k == keystr.as_str()) {
                            p.key = name;
                            break;
                        }
                    }
                }
            }
        });
        ui.separator();
        // natural notes row
        ui.horizontal(|ui| {
            for note in ["C", "D", "E", "F", "G", "A", "B"] {
                if ui.button(note).clicked() {
                    let keystr = if minor { format!("{}min", note) } else { format!("{}maj", note) };
                    if let Some((name, _)) = crate::score::KEYS.iter().find(|(k, _)| *k == keystr.as_str()) {
                        p.key = name;
                        picked_key = true;
                    }
                    ui.close();
                }
            }
        });
        // black keys row
        ui.horizontal(|ui| {
            for label in ["C#/Db", "D#/Eb", "F#/Gb", "G#/Ab", "A#/Bb"] {
                if ui.button(label).clicked() {
                    let base = label.split('/').next().unwrap();
                    let keystr = if minor { format!("{}min", base) } else { format!("{}maj", base) };
                    let mut chosen = keystr.clone();
                    let exists = crate::score::KEYS.iter().any(|(k, _)| *k == chosen.as_str());
                    if !exists {
                        let flat = label.split('/').nth(1).unwrap_or(base);
                        let alt = if minor { format!("{}min", flat) } else { format!("{}maj", flat) };
                        if crate::score::KEYS.iter().any(|(k, _)| *k == alt.as_str()) {
                            chosen = alt;
                        }
                    }
                    if let Some((name, _)) = crate::score::KEYS.iter().find(|(k, _)| *k == chosen.as_str()) {
                        p.key = name;
                        picked_key = true;
                    }
                    ui.close();
                }
            }
        });
    });
    if picked_key {
        s.key_chosen = true;
    }

    // Floating notes panel ("Bloc / Notas").
    if s.notes_panel_open {
        let ctx = ui.ctx().clone();
        let screen = ctx.viewport_rect();
        let width = (screen.width() / 4.0).max(260.0);
        let height = (screen.height() / 2.0).max(200.0);
        let pos = pos2(screen.right() - width - 20.0, screen.top() + 60.0);
        egui::Area::new(egui::Id::new("notes_panel_area"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(&ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::BLACK)
                    .stroke(Stroke::new(1.0, Color32::from_gray(0x6a)))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.set_min_height(height);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Bloc / Notas").color(Color32::WHITE).strong());
                            if ui.button("Cerrar").clicked() {
                                s.notes_panel_open = false;
                            }
                        });
                        egui::ScrollArea::vertical()
                            .max_height(height - 40.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut p.notes)
                                        .desired_width(width - 16.0),
                                );
                            });
                    });
            });
    }

    // Gray rounded frames around each transport button.
    let gray = Color32::from_gray(0x6a);
    let frame_r = |r: Rect| {
        g.rect_stroke(r, 6.0, Stroke::new(1.2, gray), StrokeKind::Inside);
    };
    frame_r(play_r);
    frame_r(rew_r);
    frame_r(rec_r2);
    frame_r(loop_r);
    frame_r(time_rect);
}

/// Master volume slider: its usual place and width (140 points, 188 from the right edge),
/// moved right of the metronome (which ends at `after`) and narrowed so it never reaches the
/// icons at the right edge. Width 0 = no room at all, leave it out.
fn volume_span(after: f32, right: f32) -> (f32, f32) {
    const WIDTH: f32 = 140.0;
    const MIN_WIDTH: f32 = 60.0;
    let icons_left = right - 120.0;
    let left = (right - 188.0 - WIDTH).max(after + 14.0);
    let width = WIDTH.min(icons_left - 8.0 - left);
    if width < MIN_WIDTH {
        (left, 0.0)
    } else {
        (left, width)
    }
}

/// The largest font, up to `size`, that fits `text` into `max_w` points: an LCD column has a
/// fixed width, and some languages need more room (German, Finnish).
fn fitting_font(g: &Painter, text: &str, size: f32, max_w: f32) -> FontId {
    let w = g
        .layout_no_wrap(text.to_owned(), FontId::proportional(size), LCD_TEXT)
        .size()
        .x;
    FontId::proportional(if w > max_w {
        (size * max_w / w).max(8.0)
    } else {
        size
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_never_covers_the_metronome_or_the_icons() {
        // Wide bar: the usual place and width.
        assert_eq!(volume_span(1200.0, 2000.0), (2000.0 - 328.0, 140.0));
        // Narrow bar: after the metronome, narrowed before the icons.
        let (left, width) = volume_span(1300.0, 1470.0);
        assert!(left >= 1300.0 + 14.0);
        assert!(left + width <= 1470.0 - 120.0 - 8.0 + 1e-3);
        assert!(width >= 60.0 || width == 0.0);
        // No room: left out.
        assert_eq!(volume_span(1400.0, 1470.0).1, 0.0);
    }

    #[test]
    fn slow_drags_add_up_to_whole_steps() {
        let mut left = 0.0;
        let total: i32 = (0..25).map(|_| take_steps(&mut left, 1.0, 10.0)).sum();
        assert_eq!(total, 2);
        assert!((left - 5.0).abs() < 1e-4);

        // Dragging down gives negative steps, and a reversal cancels what was built up.
        let mut left = 0.0;
        assert_eq!(take_steps(&mut left, -25.0, 10.0), -2);
        assert_eq!(take_steps(&mut left, 25.0, 10.0), 2);
        assert!(left.abs() < 1e-4);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    fn bar(w: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(w, 44.0))
    }

    /// The space between the Editors button and Rewind, and between the metronome and the
    /// right-hand icons, with the LCD placed by [`lcd_center_x`].
    fn gaps(w: f32) -> (f32, f32) {
        let c = lcd_center_x(bar(w));
        let rewind_left = c - LCD_WIDTH / 2.0 - TRANSPORT_REACH;
        let metronome_right = c + LCD_WIDTH / 2.0 + RIGHT_REACH;
        (
            rewind_left - (PANES_LEFT + PANES_WIDTH),
            (w - RIGHT_ICONS) - metronome_right,
        )
    }

    #[test]
    fn a_wide_bar_keeps_the_lcd_centred_and_both_gaps_open() {
        for w in [1700.0, 1920.0, 2560.0] {
            let (left, right) = gaps(w);
            assert!(
                left >= PANES_GAP && right >= PANES_GAP,
                "{w}: {left} {right}"
            );
            assert_eq!(lcd_center_x(bar(w)), w / 2.0 + 20.0);
        }
    }

    #[test]
    fn a_bar_that_fits_both_sides_keeps_the_editors_button_clear_of_rewind() {
        for w in (1320..1700).step_by(20) {
            let (left, right) = gaps(w as f32);
            assert!(
                left >= PANES_GAP - 0.01,
                "{w}: Rewind is {left} from the Editors button"
            );
            assert!(
                right >= PANES_GAP - 0.01,
                "{w}: the metronome is {right} from the icons"
            );
        }
    }

    #[test]
    fn a_narrow_bar_is_better_than_before_and_shares_the_squeeze() {
        for w in (1000..1320).step_by(40) {
            let w = w as f32;
            let before =
                (w / 2.0 + 20.0) - LCD_WIDTH / 2.0 - TRANSPORT_REACH - (PANES_LEFT + PANES_WIDTH);
            let (left, right) = gaps(w);
            assert!(left > before, "{w}: {left} is not better than {before}");
            assert!((left - right).abs() < 0.01, "{w}: {left} vs {right}");
        }
    }
}
