//! Alien Defense — wave-based tactical shooter featuring 5 original enemy classes
//! (Swarm Scout, Sine Striker, Armored Bastion, Splitter Pod, Boss Carrier),
//! regenerating phase shields, and between-wave weapon upgrade selection.

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome, UiActionButton,
};

const WIDTH: f64 = 640.0;
const HEIGHT: f64 = 480.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnemyKind {
    Scout,
    Striker,
    Bastion,
    Splitter,
    Boss,
}

#[derive(Debug, Clone)]
struct Enemy {
    x: f64,
    y: f64,
    base_y: f64,
    phase: f64,
    hp: i32,
    max_hp: i32,
    kind: EnemyKind,
    fire_cd: f64,
}

#[derive(Debug, Clone, Copy)]
struct Shot {
    x: f64,
    y: f64,
    vy: f64,
    pierce: i32,
    from_enemy: bool,
}

#[derive(Debug, Clone, Copy)]
struct Shield {
    x: f64,
    hp: i32,
}

pub struct AlienDefenseGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    wave: u32,
    px: f64,
    lives: u32,
    score: i64,
    fire_cd: f64,
    twin_shot: bool,
    pierce_level: i32,
    fire_rate_bonus: f64,
    enemies: Vec<Enemy>,
    shots: Vec<Shot>,
    shields: Vec<Shield>,
    fleet_dir: f64,
    elapsed: f64,
    choosing_upgrade: bool,
}

impl AlienDefenseGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            wave: 1,
            px: WIDTH * 0.5,
            lives: 3,
            score: 0,
            fire_cd: 0.0,
            twin_shot: false,
            pierce_level: 1,
            fire_rate_bonus: 1.0,
            enemies: Vec::new(),
            shots: Vec::new(),
            shields: Vec::new(),
            fleet_dir: 1.0,
            elapsed: 0.0,
            choosing_upgrade: false,
        };
        g.reset(seed, false);
        g
    }

    fn reset(&mut self, seed: u64, start: bool) {
        self.rng = Rng::from_seed(seed);
        self.wave = 1;
        self.px = WIDTH * 0.5;
        self.lives = 3;
        self.score = 0;
        self.twin_shot = false;
        self.pierce_level = 1;
        self.fire_rate_bonus = 1.0;
        self.shots.clear();
        self.shields = vec![
            Shield { x: 140.0, hp: 5 },
            Shield { x: 320.0, hp: 5 },
            Shield { x: 500.0, hp: 5 },
        ];
        self.choosing_upgrade = false;
        self.spawn_wave(1);
        self.status = if start {
            GameStatus::Playing
        } else {
            GameStatus::Ready
        };
    }

    fn spawn_wave(&mut self, wave: u32) {
        self.wave = wave;
        self.enemies.clear();
        self.shots.clear();
        self.fleet_dir = 1.0;

        if wave.is_multiple_of(5) {
            self.enemies.push(Enemy {
                x: WIDTH * 0.5,
                y: 88.0,
                base_y: 88.0,
                phase: 0.0,
                hp: 18 + wave as i32 * 2,
                max_hp: 18 + wave as i32 * 2,
                kind: EnemyKind::Boss,
                fire_cd: 1.0,
            });
            for c in 0..4 {
                self.enemies.push(Enemy {
                    x: 110.0 + c as f64 * 140.0,
                    y: 160.0,
                    base_y: 160.0,
                    phase: c as f64,
                    hp: 2,
                    max_hp: 2,
                    kind: EnemyKind::Striker,
                    fire_cd: 1.6,
                });
            }
            return;
        }

        let cols = (6 + (wave as usize / 2)).min(9);
        let rows = (3 + (wave as usize / 3)).min(5);
        for r in 0..rows {
            for c in 0..cols {
                let kind = if r == 0 && wave >= 2 {
                    EnemyKind::Bastion
                } else if r == 1 && (c == 1 || c == cols - 2) && wave >= 2 {
                    EnemyKind::Splitter
                } else if r == 0 || (r == 1 && c % 2 == 0) {
                    EnemyKind::Striker
                } else {
                    EnemyKind::Scout
                };
                let hp = match kind {
                    EnemyKind::Bastion => 3,
                    EnemyKind::Splitter => 2,
                    _ => 1,
                };
                let span_x = (cols - 1) as f64 * 54.0;
                let x = WIDTH * 0.5 - span_x * 0.5 + c as f64 * 54.0;
                let y = 58.0 + r as f64 * 42.0;
                self.enemies.push(Enemy {
                    x,
                    y,
                    base_y: y,
                    phase: (c + r) as f64 * 0.6,
                    hp,
                    max_hp: hp,
                    kind,
                    fire_cd: 1.4 + self.rng.gen_f64() * 3.0,
                });
            }
        }
    }

    fn apply_upgrade(&mut self, id: &str) {
        match id {
            "upg_twin" => self.twin_shot = true,
            "upg_rate" => self.fire_rate_bonus = (self.fire_rate_bonus + 0.28).min(2.4),
            "upg_pierce" => self.pierce_level = (self.pierce_level + 1).min(4),
            "upg_shield" => {
                self.lives = (self.lives + 1).min(5);
                for s in &mut self.shields {
                    s.hp = 5;
                }
            }
            _ => {}
        }
        self.choosing_upgrade = false;
        self.spawn_wave(self.wave + 1);
    }
}

impl GameEngine for AlienDefenseGame {
    fn metadata_id(&self) -> &'static str {
        "alien-defense"
    }

    fn is_realtime(&self) -> bool {
        true
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if !self.status.is_playing() || self.choosing_upgrade {
            return TickOutcome::clean();
        }
        let dt = dt_seconds.clamp(0.0, 0.05);
        self.elapsed += dt;
        self.fire_cd = (self.fire_cd - dt).max(0.0);
        let mut out = TickOutcome::dirty();

        let pspd = 360.0;
        if input.key_held("ArrowLeft") || input.key_held("a") {
            self.px -= pspd * dt;
        }
        if input.key_held("ArrowRight") || input.key_held("d") {
            self.px += pspd * dt;
        }
        if input.pointer_down
            && let Some((mx, _)) = input.pointer_pos
        {
            self.px += (mx - self.px).clamp(-pspd * dt * 1.6, pspd * dt * 1.6);
        }
        self.px = self.px.clamp(28.0, WIDTH - 28.0);

        if (input.key_held(" ") || input.pointer_down) && self.fire_cd <= 0.0 {
            if self.twin_shot {
                self.shots.push(Shot {
                    x: self.px - 9.0,
                    y: HEIGHT - 48.0,
                    vy: -480.0,
                    pierce: self.pierce_level,
                    from_enemy: false,
                });
                self.shots.push(Shot {
                    x: self.px + 9.0,
                    y: HEIGHT - 48.0,
                    vy: -480.0,
                    pierce: self.pierce_level,
                    from_enemy: false,
                });
            } else {
                self.shots.push(Shot {
                    x: self.px,
                    y: HEIGHT - 48.0,
                    vy: -480.0,
                    pierce: self.pierce_level,
                    from_enemy: false,
                });
            }
            self.fire_cd = 0.28 / self.fire_rate_bonus;
            out.sounds.push(SoundCue::Tick);
        }

        // Enemy formation march
        let diff_mult = match self.difficulty {
            Difficulty::Easy => 0.78,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.24,
            Difficulty::Expert => 1.48,
        };
        let speed = (42.0 + self.wave as f64 * 6.0) * diff_mult;
        let mut hit_edge = false;
        let mut spawns = Vec::new();
        for e in &mut self.enemies {
            e.x += self.fleet_dir * speed * dt;
            if e.kind == EnemyKind::Striker || e.kind == EnemyKind::Boss {
                e.y = e.base_y + (self.elapsed * 2.4 + e.phase).sin() * 14.0;
            }
            if e.x < 32.0 || e.x > WIDTH - 32.0 {
                hit_edge = true;
            }
            e.fire_cd -= dt * diff_mult;
            if e.fire_cd <= 0.0 {
                let bvy = match e.kind {
                    EnemyKind::Boss => 235.0,
                    EnemyKind::Striker => 210.0,
                    _ => 170.0,
                };
                self.shots.push(Shot {
                    x: e.x,
                    y: e.y + 14.0,
                    vy: bvy,
                    pierce: 1,
                    from_enemy: true,
                });
                if e.kind == EnemyKind::Boss {
                    self.shots.push(Shot {
                        x: e.x - 26.0,
                        y: e.y + 14.0,
                        vy: bvy,
                        pierce: 1,
                        from_enemy: true,
                    });
                    self.shots.push(Shot {
                        x: e.x + 26.0,
                        y: e.y + 14.0,
                        vy: bvy,
                        pierce: 1,
                        from_enemy: true,
                    });
                }
                e.fire_cd = if e.kind == EnemyKind::Boss {
                    1.25
                } else {
                    2.6 + self.rng.gen_f64() * 3.5
                };
            }
        }
        if hit_edge {
            self.fleet_dir = -self.fleet_dir;
            for e in &mut self.enemies {
                e.base_y += 14.0;
                e.y += 14.0;
                if e.y > HEIGHT - 84.0 {
                    self.status = GameStatus::Lost {
                        summary: format!("Defense line breached on Wave {}.", self.wave),
                        score: Some(self.score),
                    };
                    return out.with_sound(SoundCue::Defeat);
                }
            }
        }

        // Shots simulation
        for s in &mut self.shots {
            s.y += s.vy * dt;
            if s.y < -10.0 || s.y > HEIGHT + 10.0 {
                s.pierce = 0;
                continue;
            }
            // Shield collision
            for sh in &mut self.shields {
                if sh.hp > 0
                    && s.y >= HEIGHT - 102.0
                    && s.y <= HEIGHT - 86.0
                    && (s.x - sh.x).abs() < 34.0
                {
                    if s.from_enemy {
                        sh.hp -= 1;
                    }
                    s.pierce = 0;
                    break;
                }
            }
            if s.pierce <= 0 {
                continue;
            }
            if s.from_enemy {
                if (s.x - self.px).abs() < 18.0 && (s.y - (HEIGHT - 34.0)).abs() < 14.0 {
                    s.pierce = 0;
                    self.lives = self.lives.saturating_sub(1);
                    if self.lives == 0 {
                        self.status = GameStatus::Lost {
                            summary: format!("Defender destroyed on Wave {}.", self.wave),
                            score: Some(self.score),
                        };
                        return out.with_sound(SoundCue::Defeat);
                    }
                    out.sounds.push(SoundCue::Invalid);
                }
            } else {
                for e in &mut self.enemies {
                    if e.hp <= 0 {
                        continue;
                    }
                    let rad = if e.kind == EnemyKind::Boss {
                        38.0
                    } else {
                        18.0
                    };
                    if (s.x - e.x).abs() < rad && (s.y - e.y).abs() < rad * 0.78 {
                        e.hp -= 1;
                        s.pierce -= 1;
                        if e.hp <= 0 {
                            self.score += match e.kind {
                                EnemyKind::Boss => 600,
                                EnemyKind::Bastion => 120,
                                EnemyKind::Splitter => 90,
                                EnemyKind::Striker => 70,
                                EnemyKind::Scout => 40,
                            };
                            if e.kind == EnemyKind::Splitter {
                                spawns.push(Enemy {
                                    x: e.x - 18.0,
                                    y: e.y + 6.0,
                                    base_y: e.base_y + 6.0,
                                    phase: 0.0,
                                    hp: 1,
                                    max_hp: 1,
                                    kind: EnemyKind::Scout,
                                    fire_cd: 2.2,
                                });
                                spawns.push(Enemy {
                                    x: e.x + 18.0,
                                    y: e.y + 6.0,
                                    base_y: e.base_y + 6.0,
                                    phase: 1.0,
                                    hp: 1,
                                    max_hp: 1,
                                    kind: EnemyKind::Scout,
                                    fire_cd: 2.4,
                                });
                            }
                            out.sounds.push(SoundCue::Capture);
                        } else {
                            out.sounds.push(SoundCue::Bounce);
                        }
                        if s.pierce <= 0 {
                            break;
                        }
                    }
                }
            }
        }
        self.shots.retain(|s| s.pierce > 0);
        self.enemies.retain(|e| e.hp > 0);
        self.enemies.extend(spawns);

        if self.enemies.is_empty() {
            self.score += 200;
            self.choosing_upgrade = true;
            out.sounds.push(SoundCue::Victory);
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
            GameCommand::Custom(s) => {
                if s.starts_with("upg_") && self.choosing_upgrade {
                    self.apply_upgrade(&s);
                }
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#0f1217");
        frame.round_rect(
            8.0,
            8.0,
            WIDTH - 16.0,
            HEIGHT - 16.0,
            6.0,
            Some("#12161d"),
            Some("#252c37"),
            1.5,
        );

        // Phase shields
        for sh in &self.shields {
            if sh.hp > 0 {
                let alpha_col = match sh.hp {
                    5 | 4 => "#2ac084",
                    3 | 2 => "#f6a728",
                    _ => "#e65245",
                };
                frame.round_rect(
                    sh.x - 32.0,
                    HEIGHT - 100.0,
                    64.0,
                    12.0,
                    4.0,
                    Some(alpha_col),
                    Some("#111316"),
                    1.0,
                );
                frame.text(
                    sh.x,
                    HEIGHT - 93.5,
                    sh.hp.to_string(),
                    "#111316",
                    9.5,
                    true,
                    TextAlign::Center,
                );
            }
        }

        // Enemies
        for e in &self.enemies {
            match e.kind {
                EnemyKind::Boss => {
                    frame.round_rect(
                        e.x - 42.0,
                        e.y - 18.0,
                        84.0,
                        36.0,
                        8.0,
                        Some("#e65245"),
                        Some("#ffd1cc"),
                        1.8,
                    );
                    let ratio = (e.hp as f64 / e.max_hp as f64).clamp(0.0, 1.0);
                    frame.fill_rect(e.x - 34.0, e.y - 28.0, 68.0 * ratio, 5.0, "#f6a728");
                }
                EnemyKind::Bastion => {
                    frame.round_rect(
                        e.x - 16.0,
                        e.y - 12.0,
                        32.0,
                        24.0,
                        4.0,
                        Some("#f6a728"),
                        Some("#111316"),
                        1.2,
                    );
                    frame.text(
                        e.x,
                        e.y + 0.5,
                        e.hp.to_string(),
                        "#111316",
                        10.0,
                        true,
                        TextAlign::Center,
                    );
                }
                EnemyKind::Splitter => {
                    frame.commands.push(DrawCmd::Polygon {
                        points: vec![
                            (e.x, e.y - 13.0),
                            (e.x + 15.0, e.y),
                            (e.x, e.y + 13.0),
                            (e.x - 15.0, e.y),
                        ],
                        fill: Some("#3aa9e8".to_string()),
                        stroke: Some("#eef1f4".to_string()),
                        stroke_width: 1.2,
                    });
                }
                EnemyKind::Striker => {
                    frame.commands.push(DrawCmd::Polygon {
                        points: vec![
                            (e.x, e.y + 12.0),
                            (e.x - 13.0, e.y - 10.0),
                            (e.x + 13.0, e.y - 10.0),
                        ],
                        fill: Some("#e65245".to_string()),
                        stroke: None,
                        stroke_width: 0.0,
                    });
                }
                EnemyKind::Scout => {
                    frame.round_rect(
                        e.x - 12.0,
                        e.y - 9.0,
                        24.0,
                        18.0,
                        5.0,
                        Some("#2ac084"),
                        None,
                        0.0,
                    );
                }
            }
        }

        // Shots
        for s in &self.shots {
            frame.round_rect(
                s.x - 2.2,
                s.y - 7.0,
                4.4,
                14.0,
                2.0,
                Some(if s.from_enemy { "#e65245" } else { "#eef1f4" }),
                None,
                0.0,
            );
        }

        // Player Defender
        frame.commands.push(DrawCmd::Polygon {
            points: vec![
                (self.px, HEIGHT - 48.0),
                (self.px + 20.0, HEIGHT - 24.0),
                (self.px - 20.0, HEIGHT - 24.0),
            ],
            fill: Some("#3aa9e8".to_string()),
            stroke: Some("#eef1f4".to_string()),
            stroke_width: 1.5,
        });

        let extra_actions = if self.choosing_upgrade {
            vec![
                UiActionButton {
                    id: "upg_twin".into(),
                    label: "Twin Shot".into(),
                    active: false,
                    disabled: false,
                },
                UiActionButton {
                    id: "upg_rate".into(),
                    label: "+Fire Rate".into(),
                    active: false,
                    disabled: false,
                },
                UiActionButton {
                    id: "upg_pierce".into(),
                    label: "+Pierce".into(),
                    active: false,
                    disabled: false,
                },
                UiActionButton {
                    id: "upg_shield".into(),
                    label: "Repair & +Life".into(),
                    active: false,
                    disabled: false,
                },
            ]
        } else {
            Vec::new()
        };

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Wave".into(),
                    value: self.wave.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Lives".into(),
                    value: self.lives.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Enemies".into(),
                    value: self.enemies.len().to_string(),
                    accent: None,
                },
            ],
            extra_actions,
            status_banner: Some(if self.choosing_upgrade {
                format!(
                    "Wave {} cleared! Choose an upgrade module above to launch Wave {}.",
                    self.wave,
                    self.wave + 1
                )
            } else {
                "Strafe with A/D or drag · Hold Space to fire".into()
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
    fn boss_spawns_every_fifth_wave() {
        let mut g = AlienDefenseGame::new(&GameConfig::default(), 9);
        g.spawn_wave(5);
        assert!(g.enemies.iter().any(|e| e.kind == EnemyKind::Boss));
    }
}
