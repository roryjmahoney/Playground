//! Pure rendering scene abstraction decoupled from `web-sys` Canvas2D.
//! Every game emits a `SceneFrame` composed of vector primitives, HUD telemetry,
//! and optional Web Audio sound cues.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextBaseline {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorStop {
    pub offset: f64,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DrawCmd {
    FillRect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: String,
    },
    RoundRect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        radius: f64,
        fill: Option<String>,
        stroke: Option<String>,
        stroke_width: f64,
    },
    StrokeRect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: String,
        line_width: f64,
    },
    GradientRect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        vertical: bool,
        stops: Vec<ColorStop>,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        fill: Option<String>,
        stroke: Option<String>,
        stroke_width: f64,
    },
    Ring {
        cx: f64,
        cy: f64,
        r: f64,
        start_angle: f64,
        end_angle: f64,
        color: String,
        line_width: f64,
    },
    ArcSector {
        cx: f64,
        cy: f64,
        r: f64,
        start_angle: f64,
        end_angle: f64,
        fill: String,
    },
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        color: String,
        line_width: f64,
        dashed: bool,
    },
    Polyline {
        points: Vec<(f64, f64)>,
        color: String,
        line_width: f64,
        closed: bool,
    },
    Polygon {
        points: Vec<(f64, f64)>,
        fill: Option<String>,
        stroke: Option<String>,
        stroke_width: f64,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        color: String,
        font_size: f64,
        bold: bool,
        mono: bool,
        align: TextAlign,
        baseline: TextBaseline,
    },
    /// Crisp playing card glyph rendered by the host renderer.
    CardFace {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        rank: u8, // 1..=13
        suit: u8, // 0=Spades, 1=Hearts, 2=Diamonds, 3=Clubs
        selected: bool,
        face_up: bool,
    },
    /// Crisp Staunton-style vector chess piece rendered by the host renderer.
    ChessPiece {
        x: f64,
        y: f64,
        size: f64,
        piece: char, // K Q R B N P k q r b n p
        selected: bool,
    },
    /// Subtle grid line lattice helper.
    GridLines {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        cols: u32,
        rows: u32,
        color: String,
        line_width: f64,
    },
    /// Alpha-blended overlay rectangle (for overlays, flashes, beams).
    GlowLine {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        color: String,
        core_width: f64,
        halo_width: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoundCue {
    Move,
    Capture,
    Score,
    Bounce,
    PowerUp,
    Clear,
    Invalid,
    Victory,
    Defeat,
    Tick,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HudMetric {
    pub label: String,
    pub value: String,
    pub accent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiActionButton {
    pub id: String,
    pub label: String,
    pub active: bool,
    pub disabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HudSnapshot {
    pub metrics: Vec<HudMetric>,
    pub turn_label: Option<String>,
    pub status_banner: Option<String>,
    pub ai_thinking: bool,
    pub can_undo: bool,
    pub extra_actions: Vec<UiActionButton>,
    pub variant_label: Option<String>,
    pub variants: Vec<(String, String)>, // (id, display)
    pub active_variant: Option<String>,
    pub pass_device_prompt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneFrame {
    pub width: f64,
    pub height: f64,
    pub background: String,
    pub commands: Vec<DrawCmd>,
    pub hud: HudSnapshot,
    pub colorblind_hint: bool,
}

impl SceneFrame {
    pub fn new(width: f64, height: f64, background: impl Into<String>) -> Self {
        Self {
            width,
            height,
            background: background.into(),
            commands: Vec::with_capacity(64),
            hud: HudSnapshot::default(),
            colorblind_hint: false,
        }
    }

    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: impl Into<String>) {
        self.commands.push(DrawCmd::FillRect {
            x,
            y,
            w,
            h,
            color: color.into(),
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn round_rect(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        radius: f64,
        fill: Option<&str>,
        stroke: Option<&str>,
        stroke_width: f64,
    ) {
        self.commands.push(DrawCmd::RoundRect {
            x,
            y,
            w,
            h,
            radius,
            fill: fill.map(str::to_string),
            stroke: stroke.map(str::to_string),
            stroke_width,
        });
    }

    pub fn circle(
        &mut self,
        cx: f64,
        cy: f64,
        r: f64,
        fill: Option<&str>,
        stroke: Option<&str>,
        stroke_width: f64,
    ) {
        self.commands.push(DrawCmd::Circle {
            cx,
            cy,
            r,
            fill: fill.map(str::to_string),
            stroke: stroke.map(str::to_string),
            stroke_width,
        });
    }

    pub fn line(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        color: impl Into<String>,
        line_width: f64,
    ) {
        self.commands.push(DrawCmd::Line {
            x1,
            y1,
            x2,
            y2,
            color: color.into(),
            line_width,
            dashed: false,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        x: f64,
        y: f64,
        text: impl Into<String>,
        color: impl Into<String>,
        font_size: f64,
        bold: bool,
        align: TextAlign,
    ) {
        self.commands.push(DrawCmd::Text {
            x,
            y,
            text: text.into(),
            color: color.into(),
            font_size,
            bold,
            mono: false,
            align,
            baseline: TextBaseline::Middle,
        });
    }
}
