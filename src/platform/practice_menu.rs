//! Self-contained F10 Practice overlay rendered via `th08_ui::scene::Scene`.

use super::practice::{
    ENEMY_DMG_STEPS, PracticeState, clock_label, gauge_label, stage_label, stage_warps,
};
use th08_core::world::World;
use th08_ui::scene::{Color, Face, Rect, Round, Scene, Text};
use winit::keyboard::KeyCode;

const BACKDROP: Color = Color::rgba(0, 0, 0, 145);
const PANEL: Color = Color::rgb(23, 12, 13);
const EDGE: Color = Color::rgb(112, 82, 76);
const BAND: Color = Color::rgb(46, 26, 30);
const FOCUS: Color = Color::rgb(78, 46, 62);
const TEXT: Color = Color::rgb(206, 198, 214);
const HI: Color = Color::rgb(252, 252, 252);
const MUTED: Color = Color::rgb(148, 138, 158);
const ACCENT: Color = Color::rgb(218, 182, 232);
const WARN: Color = Color::rgb(242, 188, 188);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    SaveState,
    LoadState,
    InstantRetry,
    Lives,
    Bombs,
    Power,
    Gauge,
    Clock,
    Invuln,
    AutoRetry,
    EnemyDmg,
    WarpMidboss,
    WarpBoss,
    SkipPhase,
}

impl Row {
    const ALL: [Self; 14] = [
        Self::SaveState,
        Self::LoadState,
        Self::InstantRetry,
        Self::Lives,
        Self::Bombs,
        Self::Power,
        Self::Gauge,
        Self::Clock,
        Self::Invuln,
        Self::AutoRetry,
        Self::EnemyDmg,
        Self::WarpMidboss,
        Self::WarpBoss,
        Self::SkipPhase,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PracticeAction {
    Close,
    SaveState,
    LoadState,
    InstantRetry,
    StepLives(i32),
    StepBombs(i32),
    StepPower(i32),
    StepGauge(i16),
    StepClock(i32),
    ToggleInvuln,
    ToggleAutoRetry,
    StepEnemyDmg(i32),
    WarpMidboss,
    WarpBoss,
    SkipPhase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyResult {
    Ignored,
    Moved,
    Action(PracticeAction),
}

#[derive(Default)]
pub struct PracticeMenu {
    cursor_row: usize,
    pub cursor: (f32, f32),
    hits: Vec<(Rect, usize)>,
    last_scale: f32,
    pub status: Option<String>,
}

impl PracticeMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle_key(&mut self, key: KeyCode, shift: bool) -> KeyResult {
        match key {
            KeyCode::ArrowUp | KeyCode::KeyW => {
                self.cursor_row = (self.cursor_row + Row::ALL.len() - 1) % Row::ALL.len();
                KeyResult::Moved
            }
            KeyCode::Tab if shift => {
                self.cursor_row = (self.cursor_row + Row::ALL.len() - 1) % Row::ALL.len();
                KeyResult::Moved
            }
            KeyCode::ArrowDown | KeyCode::KeyS | KeyCode::Tab => {
                self.cursor_row = (self.cursor_row + 1) % Row::ALL.len();
                KeyResult::Moved
            }
            KeyCode::ArrowLeft | KeyCode::KeyA => self
                .step(Row::ALL[self.cursor_row], -1)
                .map_or(KeyResult::Ignored, KeyResult::Action),
            KeyCode::ArrowRight | KeyCode::KeyD => self
                .step(Row::ALL[self.cursor_row], 1)
                .map_or(KeyResult::Ignored, KeyResult::Action),
            KeyCode::KeyZ | KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => self
                .activate(Row::ALL[self.cursor_row])
                .map_or(KeyResult::Ignored, KeyResult::Action),
            KeyCode::Escape | KeyCode::KeyX | KeyCode::Backspace | KeyCode::F10 => {
                KeyResult::Action(PracticeAction::Close)
            }
            _ => KeyResult::Ignored,
        }
    }

    pub fn handle_pad(&mut self, button: usize) -> KeyResult {
        use super::portmenu::Nav;
        match Nav::of_button(button) {
            Some(Nav::Up) => self.handle_key(KeyCode::ArrowUp, false),
            Some(Nav::Down) => self.handle_key(KeyCode::ArrowDown, false),
            Some(Nav::Left) => self.handle_key(KeyCode::ArrowLeft, false),
            Some(Nav::Right) => self.handle_key(KeyCode::ArrowRight, false),
            Some(Nav::Activate) => self.handle_key(KeyCode::Enter, false),
            Some(Nav::Back) => KeyResult::Action(PracticeAction::Close),
            _ => KeyResult::Ignored,
        }
    }

    pub fn handle_click(&mut self, px: f32, py: f32) -> Option<PracticeAction> {
        if self.last_scale <= 0.0 {
            return None;
        }
        let (lx, ly) = (px / self.last_scale, py / self.last_scale);
        let &(_, idx) = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| lx >= r.x && lx < r.x + r.w && ly >= r.y && ly < r.y + r.h)?;
        let &row = Row::ALL.get(idx)?;
        self.cursor_row = idx;
        self.activate(row).or_else(|| self.step(row, 1))
    }

    fn step(&self, row: Row, dir: i32) -> Option<PracticeAction> {
        match row {
            Row::Lives => Some(PracticeAction::StepLives(dir)),
            Row::Bombs => Some(PracticeAction::StepBombs(dir)),
            Row::Power => Some(PracticeAction::StepPower(dir * 8)),
            Row::Gauge => Some(PracticeAction::StepGauge((dir * 2000) as i16)),
            Row::Clock => Some(PracticeAction::StepClock(dir)),
            Row::Invuln => Some(PracticeAction::ToggleInvuln),
            Row::AutoRetry => Some(PracticeAction::ToggleAutoRetry),
            Row::EnemyDmg => Some(PracticeAction::StepEnemyDmg(dir)),
            _ => None,
        }
    }

    fn activate(&self, row: Row) -> Option<PracticeAction> {
        match row {
            Row::SaveState => Some(PracticeAction::SaveState),
            Row::LoadState => Some(PracticeAction::LoadState),
            Row::InstantRetry => Some(PracticeAction::InstantRetry),
            Row::Power => Some(PracticeAction::StepPower(128)),
            Row::Invuln => Some(PracticeAction::ToggleInvuln),
            Row::AutoRetry => Some(PracticeAction::ToggleAutoRetry),
            Row::EnemyDmg => Some(PracticeAction::StepEnemyDmg(1)),
            Row::WarpMidboss => Some(PracticeAction::WarpMidboss),
            Row::WarpBoss => Some(PracticeAction::WarpBoss),
            Row::SkipPhase => Some(PracticeAction::SkipPhase),
            _ => None,
        }
    }

    pub fn build_scene(&mut self, w: &World, pr: &PracticeState, size: (u32, u32)) -> Scene {
        let (pw, ph) = (size.0 as f32, size.1 as f32);
        let scale = ((pw / 640.0).min(ph / 480.0)).max(1.0);
        let (lw, lh) = (pw / scale, ph / scale);
        let mut s = Scene::new(scale);

        s.rect(Rect::new(0.0, 0.0, lw, lh), BACKDROP);

        let panel_w = 430.0_f32.min((lw - 24.0).max(0.0));
        let row_h = 22.0_f32;
        let header_h = 46.0_f32;
        let footer_h = 40.0_f32;
        let panel_h =
            (header_h + Row::ALL.len() as f32 * row_h + footer_h).min((lh - 20.0).max(0.0));
        let px = ((lw - panel_w) * 0.5).floor();
        let py = ((lh - panel_h) * 0.5).floor();
        self.hits.clear();
        self.last_scale = scale;

        s.round(Round {
            rect: Rect::new(px, py, panel_w, panel_h),
            radius: 8.0,
            color: PANEL,
            stroke: None,
        });
        s.round(Round {
            rect: Rect::new(px, py, panel_w, panel_h),
            radius: 8.0,
            color: EDGE,
            stroke: Some(1.0),
        });

        let st_lbl = stage_label(w.game.stage);
        let clock_cur = w.enemies.as_ref().map_or(0, |e| e.clock.cur);
        s.text(Text {
            x: px + 16.0,
            baseline: py + 23.0,
            text: format!("Practice  ·  Stage {st_lbl}  ·  t={clock_cur}"),
            face: Face::Sans,
            size: 16.0,
            color: HI,
            ring: None,
        });
        s.text(Text {
            x: px + 16.0,
            baseline: py + 38.0,
            text: "Any edit, restore, or warp disables score.dat & replay saves".into(),
            face: Face::Sans,
            size: 10.5,
            color: WARN,
            ring: None,
        });

        let warps = stage_warps(w.game.stage);
        let boss_live = w.enemies.as_ref().is_some_and(|e| e.bosses[0].is_some());
        let p = w.player.as_deref();
        let dmg = w.enemies.as_ref().map_or(0, |e| e.debug_damage);

        for (i, &row) in Row::ALL.iter().enumerate() {
            let ry = py + header_h + i as f32 * row_h;
            let rect = Rect::new(px + 10.0, ry + 1.0, panel_w - 20.0, row_h - 2.0);
            let focused = i == self.cursor_row;
            s.rect(rect, if focused { FOCUS } else { BAND });
            self.hits.push((rect, i));

            let (label, value, enabled) =
                row_text(row, p, dmg, pr, warps, boss_live, w.game.spell_practice());
            s.text(Text {
                x: px + 18.0,
                baseline: ry + 15.0,
                text: label.into(),
                face: Face::Sans,
                size: 12.0,
                color: if focused {
                    HI
                } else if enabled {
                    TEXT
                } else {
                    MUTED
                },
                ring: None,
            });
            let val_w = value.chars().count() as f32 * 6.4;
            s.text(Text {
                x: (px + panel_w - 20.0 - val_w).max(px + 200.0),
                baseline: ry + 15.0,
                text: value,
                face: Face::Sans,
                size: 12.0,
                color: if focused {
                    ACCENT
                } else if enabled {
                    TEXT
                } else {
                    MUTED
                },
                ring: None,
            });
        }

        let fy = py + header_h + Row::ALL.len() as f32 * row_h;
        if let Some(msg) = &self.status {
            s.text(Text {
                x: px + 16.0,
                baseline: fy + 16.0,
                text: msg.clone(),
                face: Face::Sans,
                size: 11.0,
                color: ACCENT,
                ring: None,
            });
        }
        s.text(Text {
            x: px + 16.0,
            baseline: fy + 32.0,
            text: "↑↓ Move  ·  ←→ Adjust  ·  Z/Enter Apply  ·  F1 Pause  ·  Esc/F10 Resume".into(),
            face: Face::Sans,
            size: 10.5,
            color: MUTED,
            ring: None,
        });

        s
    }
}

fn row_text(
    row: Row,
    p: Option<&th08_core::player::Player>,
    dmg: i32,
    pr: &PracticeState,
    warps: Option<super::practice::StageWarps>,
    boss_live: bool,
    spell_practice: bool,
) -> (&'static str, String, bool) {
    let playable = p.is_some();
    match row {
        Row::SaveState => (
            "Save state (F2)",
            pr.slot_frame()
                .map_or_else(|| "Empty".into(), |f| format!("f{f}")),
            playable,
        ),
        Row::LoadState => (
            "Load state (F4)",
            pr.slot_frame()
                .map_or_else(|| "—".into(), |f| format!("Jump f{f}")),
            playable && pr.slot_frame().is_some(),
        ),
        Row::InstantRetry => (
            "Instant retry (F9)",
            if pr.has_stage_start() {
                "Stage start".into()
            } else {
                "—".into()
            },
            playable && pr.has_stage_start(),
        ),
        Row::Lives => (
            "Lives",
            p.map_or_else(|| "—".into(), |p| format!("{}", p.stats.lives as i32)),
            playable,
        ),
        Row::Bombs => (
            "Bombs",
            p.map_or_else(|| "—".into(), |p| format!("{}", p.stats.bombs as i32)),
            playable,
        ),
        Row::Power => (
            "Power  (Z = Max)",
            p.map_or_else(|| "—".into(), |p| format!("{}/128", p.stats.power as i32)),
            playable,
        ),
        Row::Gauge => (
            "Human / Youkai gauge",
            p.map_or_else(|| "—".into(), |p| gauge_label(p.stats.gauge)),
            playable,
        ),
        Row::Clock => (
            "Night clock",
            p.map_or_else(|| "—".into(), |p| clock_label(p.stats.clock)),
            playable,
        ),
        Row::Invuln => (
            "Invulnerable",
            if p.is_some_and(|p| p.debug_invuln) {
                "On".into()
            } else {
                "Off".into()
            },
            playable,
        ),
        Row::AutoRetry => (
            "Auto-retry on death",
            if pr.auto_retry {
                "On".into()
            } else {
                "Off".into()
            },
            true,
        ),
        Row::EnemyDmg => (
            "Enemy dmg / frame",
            if dmg <= 0 {
                "Off".into()
            } else {
                format!("{dmg}")
            },
            playable,
        ),
        Row::WarpMidboss => (
            "Warp: Midboss",
            match warps.and_then(|w| w.midboss) {
                Some(t) if !spell_practice => format!("t={t}"),
                _ => "—".into(),
            },
            !spell_practice && warps.and_then(|w| w.midboss).is_some(),
        ),
        Row::WarpBoss => (
            "Warp: Boss",
            match warps {
                Some(w) if !spell_practice => format!("t={}", w.boss),
                _ => "—".into(),
            },
            !spell_practice && warps.is_some(),
        ),
        Row::SkipPhase => (
            "Skip boss phase",
            if boss_live {
                "Next phase".into()
            } else {
                "No boss".into()
            },
            playable && boss_live,
        ),
    }
}

pub fn apply_action(
    act: PracticeAction,
    r: &mut th08_core::game::Ctx,
    pr: &mut PracticeState,
) -> Option<Result<String, &'static str>> {
    match act {
        PracticeAction::Close => None,
        PracticeAction::SaveState => Some(pr.save(&r.w)),
        PracticeAction::LoadState => Some(pr.load(&mut r.w)),
        PracticeAction::InstantRetry => Some(pr.restart_stage(&mut r.w)),
        PracticeAction::StepLives(d) => {
            Some(Ok(step_stat(r, "Lives", d, 8, false, |s| &mut s.lives)))
        }
        PracticeAction::StepBombs(d) => {
            Some(Ok(step_stat(r, "Bombs", d, 8, false, |s| &mut s.bombs)))
        }
        PracticeAction::StepPower(d) => Some(Ok(step_stat(r, "Power", d, 128, d == 128, |s| {
            &mut s.power
        }))),
        PracticeAction::StepGauge(d) => {
            let p = r.w.player.as_deref_mut()?;
            let v = (i32::from(p.stats.gauge) + i32::from(d)).clamp(-10_000, 10_000) as i16;
            p.stats.gauge = v;
            r.w.panel.set_repaint(2);
            Some(Ok(format!("Gauge = {} (no saves)", gauge_label(v))))
        }
        PracticeAction::StepClock(d) => {
            let p = r.w.player.as_deref_mut()?;
            let v = (p.stats.clock + d).clamp(0, 12);
            p.stats.clock = v;
            r.w.panel.set_repaint(2);
            Some(Ok(format!("Clock = {} (no saves)", clock_label(v))))
        }
        PracticeAction::ToggleInvuln => {
            let p = r.w.player.as_deref_mut()?;
            p.debug_invuln = !p.debug_invuln;
            let on = p.debug_invuln;
            Some(Ok(format!(
                "Invulnerable: {} (no saves)",
                if on { "On" } else { "Off" }
            )))
        }
        PracticeAction::ToggleAutoRetry => {
            pr.auto_retry = !pr.auto_retry;
            Some(Ok(format!(
                "Auto-retry on death: {}",
                if pr.auto_retry { "On" } else { "Off" }
            )))
        }
        PracticeAction::StepEnemyDmg(d) => {
            let e = r.w.enemies.as_deref_mut()?;
            let len = ENEMY_DMG_STEPS.len();
            let cur = ENEMY_DMG_STEPS
                .iter()
                .position(|&x| x >= e.debug_damage)
                .unwrap_or(0);
            let next = if d >= 0 {
                (cur + 1) % len
            } else {
                (cur + len - 1) % len
            };
            e.debug_damage = ENEMY_DMG_STEPS[next];
            Some(Ok(format!(
                "Enemy dmg/frame = {} (no saves)",
                e.debug_damage
            )))
        }
        PracticeAction::WarpMidboss => Some(pr.warp(r, false)),
        PracticeAction::WarpBoss => Some(pr.warp(r, true)),
        PracticeAction::SkipPhase => Some(pr.skip_boss_phase(r)),
    }
}

fn step_stat(
    r: &mut th08_core::game::Ctx,
    label: &str,
    delta: i32,
    max: i32,
    set_max: bool,
    field: impl FnOnce(&mut th08_core::player::Stats) -> &mut f32,
) -> String {
    let Some(p) = r.w.player.as_deref_mut() else {
        return format!("{label}: unavailable");
    };
    let slot = field(&mut p.stats);
    let v = if set_max {
        max
    } else {
        (*slot as i32 + delta).clamp(0, max)
    };
    *slot = v as f32;
    r.w.panel.set_repaint(2);
    if max == 128 {
        format!("{label} = {v}/{max} (no saves)")
    } else {
        format!("{label} = {v} (no saves)")
    }
}
