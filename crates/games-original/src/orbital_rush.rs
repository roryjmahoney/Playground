//! Orbital Rush — original concentric 4-ring reflex arcade game.
//! Hop between four orbital tracks around a central star, collect Resonance Nodes
//! and Warp Gates, dodge sweeping Solar Flares and counter-orbiting shards, and
//! trigger Phase Boost for brief invulnerability.

use std::f64::consts::{PI, TAU};

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TickOutcome,
};

const WIDTH: f64 = 520.0;
const HEIGHT: f64 = 520.0;
const CX: f64 = WIDTH * 0.5;
const CY: f64 = HEIGHT * 0.5;
const RADII: [f64; 4] = [70.0, 112.0, 154.0, 196.0];

#[derive(Debug, Clone, Copy)]
struct OrbNode {
    ring: usize,
    angle: f64,
    is_gate: bool,
}

#[derive(Debug, Clone, Copy)]
struct Shard {
    ring: usize,
    angle: f64,
    ang_vel: f64,
}

#[derive(Debug, Clone, Copy)]
struct Flare {
    angle: f64,
    width: f64,
    telegraph: f64, // > 0 = warning telegraph; <= 0 = burning
    life: f64,
}

pub struct OrbitalRushGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    ring: usize,
    visual_r: f64,
    angle: f64,
    speed: f64,
    sector: u32,
    lives: u32,
    score: i64,
    combo: u32,
    combo_timer: f64,
    boost_active: f64,
    boost_cd: f64,
    invuln: f64,
    nodes: Vec<OrbNode>,
    shards: Vec<Shard>,
    flares: Vec<Flare>,
    flare_timer: f64,
    elapsed: f64,
}

impl OrbitalRushGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            ring: 1,
            visual_r: RADII[1],
            angle: 0.0,
            speed: 1.45,
            sector: 1,
            lives: 3,
            score: 0,
            combo: 0,
            combo_timer: 0.0,
            boost_active: 0.0,
            boost_cd: 0.0,
            invuln: 0.0,
            nodes: Vec::new(),
            shards: Vec::new(),
            flares: Vec::new(),
            flare_timer: 3.5,
            elapsed: 0.0,
        };
        g.reset(seed, false);
        g
    }

    fn base_speed(&self) -> f64 {
        match self.difficulty {
            Difficulty::Easy => 1.25,
            Difficulty::Normal => 1.55,
            Difficulty::Hard => 1.85,
            Difficulty::Expert => 2.15,
        }
    }

    fn reset(&mut self, seed: u64, start: bool) {
        self.rng = Rng::from_seed(seed);
        self.ring = 1;
        self.visual_r = RADII[1];
        self.angle = -PI * 0.5;
        self.speed = self.base_speed();
        self.sector = 1;
        self.lives = 3;
        self.score = 0;
        self.combo = 0;
        self.combo_timer = 0.0;
        self.boost_active = 0.0;
        self.boost_cd = 0.0;
        self.invuln = 1.0;
        self.flares.clear();
        self.flare_timer = 4.0;
        self.elapsed = 0.0;
        self.spawn_sector_entities();
        self.status = if start {
            GameStatus::Playing
        } else {
            GameStatus::Ready
        };
    }

    fn spawn_sector_entities(&mut self) {
        self.nodes.clear();
        for i in 0..5 {
            let r = self.rng.gen_range(4);
            let a = self.angle + 0.9 + i as f64 * (TAU / 5.5) + self.rng.gen_f64() * 0.25;
            self.nodes.push(OrbNode {
                ring: r,
                angle: a.rem_euclid(TAU),
                is_gate: false,
            });
        }
        let gate_r = self.rng.gen_range(4);
        self.nodes.push(OrbNode {
            ring: gate_r,
            angle: (self.angle + PI).rem_euclid(TAU),
            is_gate: true,
        });

        self.shards.clear();
        let count = (2 + self.sector as usize).min(7);
        for _ in 0..count {
            let r = self.rng.gen_range(4);
            let a = (self.angle + 1.4 + self.rng.gen_f64() * (TAU - 2.4)).rem_euclid(TAU);
            let v = -(0.55 + self.rng.gen_f64() * 0.6 + self.sector as f64 * 0.08);
            self.shards.push(Shard {
                ring: r,
                angle: a,
                ang_vel: v,
            });
        }
    }

    fn ang_diff(a: f64, b: f64) -> f64 {
        let mut d = (a - b) % TAU;
        if d > PI {
            d -= TAU;
        }
        if d < -PI {
            d += TAU;
        }
        d.abs()
    }

    fn shift_ring(&mut self, delta: i32) {
        let next = (self.ring as i32 + delta).clamp(0, 3) as usize;
        self.ring = next;
    }

    fn trigger_boost(&mut self) -> bool {
        if self.boost_cd <= 0.0 {
            self.boost_active = 0.42;
            self.invuln = self.invuln.max(0.45);
            self.boost_cd = 2.6;
            true
        } else {
            false
        }
    }
}

impl GameEngine for OrbitalRushGame {
    fn metadata_id(&self) -> &'static str {
        "orbital-rush"
    }
    fn is_realtime(&self) -> bool {
        true
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let dt = dt_seconds.clamp(0.0, 0.05);
        self.elapsed += dt;
        self.invuln = (self.invuln - dt).max(0.0);
        self.boost_active = (self.boost_active - dt).max(0.0);
        self.boost_cd = (self.boost_cd - dt).max(0.0);
        if self.combo_timer > 0.0 {
            self.combo_timer = (self.combo_timer - dt).max(0.0);
            if self.combo_timer == 0.0 {
                self.combo = 0;
            }
        }

        let mut out = TickOutcome::dirty();
        if input.key_pressed("ArrowUp")
            || input.key_pressed("w")
            || input.action_triggered("up")
            || input.swipe == Some(playground_core::CardinalDir::Up)
        {
            self.shift_ring(1);
            out.sounds.push(SoundCue::Tick);
        }
        if input.key_pressed("ArrowDown")
            || input.key_pressed("s")
            || input.action_triggered("down")
            || input.swipe == Some(playground_core::CardinalDir::Down)
        {
            self.shift_ring(-1);
            out.sounds.push(SoundCue::Tick);
        }
        if (input.key_pressed("ArrowRight")
            || input.key_pressed("d")
            || input.key_pressed(" ")
            || input.action_triggered("right"))
            && self.trigger_boost()
        {
            out.sounds.push(SoundCue::PowerUp);
        }

        let brake =
            input.key_held("ArrowLeft") || input.key_held("a") || input.action_triggered("left");
        let spd_mult = if self.boost_active > 0.0 {
            2.15
        } else if brake {
            0.45
        } else {
            1.0
        };
        let cur_spd = (self.base_speed() + self.sector as f64 * 0.1) * spd_mult;
        self.speed = cur_spd;
        self.angle = (self.angle + cur_spd * dt).rem_euclid(TAU);

        let target_r = RADII[self.ring];
        self.visual_r += (target_r - self.visual_r) * (14.0 * dt).min(1.0);

        // Solar flare spawning
        self.flare_timer -= dt;
        if self.flare_timer <= 0.0 {
            self.flares.push(Flare {
                angle: self.rng.gen_f64() * TAU,
                width: 0.24,
                telegraph: 1.15,
                life: 0.65,
            });
            self.flare_timer = (4.6 - self.sector as f64 * 0.25).max(2.1);
        }

        for f in &mut self.flares {
            if f.telegraph > 0.0 {
                f.telegraph -= dt;
            } else {
                f.life -= dt;
                if self.invuln <= 0.0 && Self::ang_diff(self.angle, f.angle) < f.width * 0.55 {
                    self.lives = self.lives.saturating_sub(1);
                    self.invuln = 1.6;
                    self.combo = 0;
                    out.sounds.push(SoundCue::Invalid);
                }
            }
        }
        self.flares.retain(|f| f.life > 0.0);

        // Shards update & hit check
        for sh in &mut self.shards {
            sh.angle = (sh.angle + sh.ang_vel * dt).rem_euclid(TAU);
            if sh.ring == self.ring
                && self.invuln <= 0.0
                && Self::ang_diff(self.angle, sh.angle) < 0.16
            {
                self.lives = self.lives.saturating_sub(1);
                self.invuln = 1.6;
                self.combo = 0;
                out.sounds.push(SoundCue::Invalid);
            }
        }

        if self.lives == 0 {
            self.status = GameStatus::Lost {
                summary: format!("Orbit collapsed in Sector {}.", self.sector),
                score: Some(self.score),
            };
            return out.with_sound(SoundCue::Defeat);
        }

        // Collect Resonance Nodes & Warp Gates
        let mut advance_sector = false;
        let mut collected_idx = Vec::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if n.ring == self.ring && Self::ang_diff(self.angle, n.angle) < 0.18 {
                collected_idx.push(i);
                if n.is_gate {
                    advance_sector = true;
                    self.score += 200;
                    out.sounds.push(SoundCue::Victory);
                } else {
                    self.combo += 1;
                    self.combo_timer = 4.5;
                    self.score += 50 * self.combo as i64;
                    out.sounds.push(SoundCue::Score);
                }
            }
        }
        for i in collected_idx.into_iter().rev() {
            self.nodes.remove(i);
        }
        if advance_sector {
            self.sector += 1;
            self.spawn_sector_entities();
        }
        out
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Start | GameCommand::Resume => {
                if matches!(self.status, GameStatus::Ready | GameStatus::Paused) {
                    self.status = GameStatus::Playing;
                }
                TickOutcome::dirty()
            }
            GameCommand::Pause => {
                if self.status.is_playing() {
                    self.status = GameStatus::Paused;
                }
                TickOutcome::dirty()
            }
            GameCommand::TogglePause => {
                if self.status.is_playing() {
                    self.status = GameStatus::Paused;
                } else if matches!(self.status, GameStatus::Paused) {
                    self.status = GameStatus::Playing;
                }
                TickOutcome::dirty()
            }
            GameCommand::Restart(seed) => {
                self.reset(seed, true);
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                let s = self.rng.next_u64();
                self.reset(s, false);
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#0d1117");

        // Orbital rings
        for (i, &r) in RADII.iter().enumerate() {
            frame.circle(
                CX,
                CY,
                r,
                None,
                Some(if i == self.ring {
                    "rgba(58,169,232,0.48)"
                } else {
                    "rgba(238,241,244,0.12)"
                }),
                if i == self.ring { 2.0 } else { 1.2 },
            );
        }

        // Solar flare telegraph / beam arcs
        for f in &self.flares {
            let col = if f.telegraph > 0.0 {
                "rgba(246,167,40,0.22)"
            } else {
                "rgba(230,82,69,0.52)"
            };
            frame.commands.push(DrawCmd::ArcSector {
                cx: CX,
                cy: CY,
                r: 226.0,
                start_angle: f.angle - f.width * 0.5,
                end_angle: f.angle + f.width * 0.5,
                fill: col.into(),
            });
        }

        // Central star
        frame.circle(CX, CY, 34.0, Some("#f6a728"), Some("#ffe8b6"), 2.0);
        frame.circle(CX, CY, 22.0, Some("#ffd67d"), None, 0.0);

        // Resonance nodes & Warp Gates
        for n in &self.nodes {
            let r = RADII[n.ring];
            let nx = CX + n.angle.cos() * r;
            let ny = CY + n.angle.sin() * r;
            if n.is_gate {
                frame.circle(nx, ny, 14.0, Some("#173d30"), Some("#2ac084"), 3.0);
                frame.circle(nx, ny, 5.5, Some("#2ac084"), None, 0.0);
            } else {
                frame.circle(nx, ny, 7.5, Some("#f6a728"), Some("#fff4da"), 1.3);
            }
        }

        // Counter-orbiting hazard shards
        for sh in &self.shards {
            let r = RADII[sh.ring];
            let sx = CX + sh.angle.cos() * r;
            let sy = CY + sh.angle.sin() * r;
            frame.commands.push(DrawCmd::Polygon {
                points: vec![
                    (sx, sy - 9.0),
                    (sx + 9.0, sy),
                    (sx, sy + 9.0),
                    (sx - 9.0, sy),
                ],
                fill: Some("#e65245".into()),
                stroke: Some("#ffd0cb".into()),
                stroke_width: 1.2,
            });
        }

        // Player orbital craft
        let blink = self.invuln > 0.0 && ((self.elapsed * 14.0) as i32) % 2 == 0;
        if !blink {
            let px = CX + self.angle.cos() * self.visual_r;
            let py = CY + self.angle.sin() * self.visual_r;
            let tx = -self.angle.sin();
            let ty = self.angle.cos();
            let rx = self.angle.cos();
            let ry = self.angle.sin();
            frame.commands.push(DrawCmd::Polygon {
                points: vec![
                    (px + tx * 13.0, py + ty * 13.0),
                    (px - tx * 9.0 + rx * 8.0, py - ty * 9.0 + ry * 8.0),
                    (px - tx * 9.0 - rx * 8.0, py - ty * 9.0 - ry * 8.0),
                ],
                fill: Some(
                    if self.boost_active > 0.0 {
                        "#2ac084"
                    } else {
                        "#3aa9e8"
                    }
                    .into(),
                ),
                stroke: Some("#eef1f4".into()),
                stroke_width: 1.4,
            });
        }

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Sector".into(),
                    value: self.sector.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Lives".into(),
                    value: self.lives.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Boost".into(),
                    value: if self.boost_cd <= 0.0 {
                        "Ready".into()
                    } else {
                        format!("{:.1}s", self.boost_cd)
                    },
                    accent: None,
                },
            ],
            status_banner: Some(if self.combo >= 2 {
                format!("Resonance chain ×{}!", self.combo)
            } else {
                "W/S switch orbits · Space/D phase boost · A retro brake".into()
            }),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_shifting_clamps_to_four_tracks() {
        let mut g = OrbitalRushGame::new(&GameConfig::default(), 3);
        for _ in 0..10 {
            g.shift_ring(1);
        }
        assert_eq!(g.ring, 3);
        for _ in 0..10 {
            g.shift_ring(-1);
        }
        assert_eq!(g.ring, 0);
    }

    #[test]
    fn boost_activates_invulnerability_and_cooldown() {
        let mut g = OrbitalRushGame::new(&GameConfig::default(), 5);
        assert!(g.trigger_boost());
        assert!(g.boost_active > 0.0);
        assert!(g.boost_cd > 0.0);
        assert!(!g.trigger_boost());
    }
}
