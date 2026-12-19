//! Port-only practice state: in-memory `World` savestates, instant stage retry, live overrides, and warps.

use th08_core::enemy::EnemyFlags;
use th08_core::game::Ctx;
use th08_core::types::SceneId;
use th08_core::world::World;
use winit::keyboard::KeyCode;

pub const SAVE_KEY: KeyCode = KeyCode::F2;
pub const LOAD_KEY: KeyCode = KeyCode::F4;
pub const RETRY_KEY: KeyCode = KeyCode::F9;
pub const MENU_KEY: KeyCode = KeyCode::F10;

// Matches `EnemyManager::damage()`'s `d.min(70)` clamp in `th08-core/src/enemy.rs`.
pub const ENEMY_DMG_STEPS: [i32; 4] = [0, 10, 35, 70];

#[derive(Clone, Copy, Debug)]
pub struct StageWarps {
    pub midboss: Option<i32>,
    pub boss: i32,
}

/// Verified v1.00d ECL timeline 0 frames extracted from `th08.dat` (`ecldata1..8.ecl`).
pub fn stage_warps(stage: usize) -> Option<StageWarps> {
    Some(match stage {
        0 => StageWarps {
            midboss: Some(2935),
            boss: 4175,
        },
        1 => StageWarps {
            midboss: None,
            boss: 4870,
        },
        2 => StageWarps {
            midboss: Some(3080),
            boss: 4663,
        },
        3 | 4 => StageWarps {
            midboss: Some(4962),
            boss: 6923,
        },
        5 => StageWarps {
            midboss: Some(4530),
            boss: 7481,
        },
        6 => StageWarps {
            midboss: Some(3400),
            boss: 4022,
        },
        7 => StageWarps {
            midboss: Some(3490),
            boss: 4112,
        },
        8 => StageWarps {
            midboss: Some(5155),
            boss: 9497,
        },
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StageKey {
    stage: usize,
    card: i16,
    spell_practice: bool,
    stages_started: u32,
}

impl StageKey {
    fn of(w: &World) -> Self {
        Self {
            stage: w.game.stage,
            card: w.game.card,
            spell_practice: w.game.spell_practice(),
            stages_started: w.game.stages_started,
        }
    }

    fn same_assets(self, other: Self) -> bool {
        self.stage == other.stage
            && self.card == other.card
            && self.spell_practice == other.spell_practice
    }
}

#[derive(Clone)]
struct Snapshot {
    key: StageKey,
    frame: u32,
    world: Box<World>,
}

#[derive(Default)]
pub struct PracticeState {
    slot: Option<Snapshot>,
    stage_start: Option<Snapshot>,
    pub auto_retry: bool,
}

impl PracticeState {
    pub fn playable(w: &World) -> bool {
        w.game.scene == SceneId::Game
            && w.game.loading == 0
            && w.stage.is_some()
            && !w.game.replay()
    }

    /// Auto-captures the first playable frame of each stage so F9 and warps need no archive reload.
    pub fn observe(&mut self, w: &World) {
        if !Self::playable(w) {
            return;
        }
        let key = StageKey::of(w);
        if self.stage_start.as_ref().is_none_or(|s| s.key != key) {
            self.stage_start = Some(Snapshot {
                key,
                frame: w.game.frame_counter,
                world: Box::new(w.clone()),
            });
        }
    }

    pub fn slot_frame(&self) -> Option<u32> {
        self.slot.as_ref().map(|s| s.frame)
    }

    pub fn has_stage_start(&self) -> bool {
        self.stage_start.is_some()
    }

    /// Saves the current playable stage state into the in-memory slot.
    pub fn save(&mut self, w: &World) -> Result<String, &'static str> {
        if !Self::playable(w) {
            return Err("Savestate: only available during play");
        }
        let key = StageKey::of(w);
        let frame = w.game.frame_counter;
        self.slot = Some(Snapshot {
            key,
            frame,
            world: Box::new(w.clone()),
        });
        Ok(format!(
            "State saved (stage {}, frame {frame})",
            stage_label(key.stage)
        ))
    }

    /// Restores the saved snapshot if it belongs to the currently loaded stage.
    pub fn load(&self, w: &mut World) -> Result<String, &'static str> {
        let Some(snap) = &self.slot else {
            return Err("No savestate saved (press F2)");
        };
        Self::restore(snap, w, "State loaded")
    }

    /// Restores the auto-captured start of the current stage without reloading archives.
    pub fn restart_stage(&self, w: &mut World) -> Result<String, &'static str> {
        let Some(snap) = &self.stage_start else {
            return Err("No stage start snapshot yet");
        };
        Self::restore(snap, w, "Instant retry")
    }

    /// Auto-retry target after losing a life: prefer the saved slot for the same stage, else stage start.
    pub fn retry_after_hit(&self, w: &mut World) -> Result<String, &'static str> {
        if let Some(snap) = &self.slot
            && Self::playable(w)
            && StageKey::of(w).same_assets(snap.key)
        {
            return Self::restore(snap, w, "Auto-retry");
        }
        if let Some(snap) = &self.stage_start {
            return Self::restore(snap, w, "Auto-retry");
        }
        Err("No snapshot for auto-retry")
    }

    fn restore(snap: &Snapshot, w: &mut World, label: &str) -> Result<String, &'static str> {
        if !Self::playable(w) {
            return Err("Restore: only available during play");
        }
        let cur = StageKey::of(w);
        if !cur.same_assets(snap.key) {
            return Err("Savestate is from a different stage");
        }
        *w = (*snap.world).clone();
        w.sound.drain();
        w.panel.set_repaint(2);
        w.game.persist = false;
        Ok(format!(
            "{label} (stage {}, frame {}, no saves)",
            stage_label(snap.key.stage),
            snap.frame
        ))
    }

    /// Restores stage start and headlessly fast-forwards to the stage's midboss or boss timeline frame.
    pub fn warp(&self, ctx: &mut Ctx, to_boss: bool) -> Result<String, &'static str> {
        if !Self::playable(&ctx.w) || ctx.w.game.spell_practice() {
            return Err("Warp: only available in stage play");
        }
        let stage = ctx.w.game.stage;
        let Some(warps) = stage_warps(stage) else {
            return Err("No warp data for this stage");
        };
        let Some(target) = (if to_boss {
            Some(warps.boss)
        } else {
            warps.midboss
        }) else {
            return Err("This stage has no separate midboss");
        };
        let Some(snap) = &self.stage_start else {
            return Err("No stage start snapshot yet");
        };
        let orig_world = Box::new(ctx.w.clone());
        let orig_replay_save = ctx.core.replay_save.take();
        let orig_no_saves = ctx
            .host_as::<super::AppHost>()
            .is_some_and(|h| h.no_score_saves);
        let orig_invuln = ctx.w.player.as_ref().is_some_and(|p| p.debug_invuln);
        let orig_dmg = ctx.w.enemies.as_ref().map_or(0, |e| e.debug_damage);
        Self::restore(snap, &mut ctx.w, "Warp")?;
        disable_saves_and_input(ctx, true);
        if let Some(p) = ctx.w.player.as_deref_mut() {
            p.debug_invuln = true;
        }
        ctx.set_emit(false);
        let max_steps = u32::try_from(target).unwrap_or(0).saturating_add(12_000);
        let mut pre_target_boss = None;
        let mut cleared_midboss = false;
        let mut left_play = false;
        for _ in 0..max_steps {
            let cur = ctx.w.enemies.as_ref().map_or(0, |e| e.clock.cur);
            let boss = ctx.w.enemies.as_ref().and_then(|e| e.bosses[0]);
            if cur < target {
                pre_target_boss = boss;
            } else {
                if to_boss && pre_target_boss.is_some() && boss.is_none() {
                    cleared_midboss = true;
                }
                let stage_boss_live = boss.is_some()
                    && (!to_boss
                        || pre_target_boss.is_none()
                        || cleared_midboss
                        || boss != pre_target_boss);
                if stage_boss_live || cur >= target + 120 {
                    break;
                }
            }
            if let Some(e) = ctx.w.enemies.as_deref_mut() {
                // Melt midbosses/waves when warping past them to the stage boss, never the boss itself.
                e.debug_damage = if to_boss
                    && (cur < target || (pre_target_boss.is_some() && !cleared_midboss))
                {
                    70
                } else {
                    0
                };
            }
            let _ = ctx.calc();
            if !Self::playable(&ctx.w) {
                left_play = true;
                break;
            }
        }
        ctx.set_emit(true);
        if left_play {
            ctx.w = *orig_world;
            ctx.core.replay_save = orig_replay_save;
            if let Some(h) = ctx.host_as::<super::AppHost>() {
                h.no_score_saves = orig_no_saves;
                h.suppress_input = false;
            }
            ctx.w.sound.drain();
            ctx.w.panel.set_repaint(2);
            return Err("Warp interrupted (stage ended or changed)");
        }
        disable_saves_and_input(ctx, false);
        if let Some(p) = ctx.w.player.as_deref_mut() {
            p.debug_invuln = orig_invuln;
        }
        if let Some(e) = ctx.w.enemies.as_deref_mut() {
            e.debug_damage = orig_dmg;
        }
        ctx.w.sound.drain();
        ctx.w.panel.set_repaint(2);
        ctx.w.game.persist = false;
        let kind = if to_boss { "boss" } else { "midboss" };
        let f = ctx.w.enemies.as_ref().map_or(0, |e| e.clock.cur);
        Ok(format!(
            "Warped to Stage {} {kind} (t={f}, no saves)",
            stage_label(stage)
        ))
    }

    /// Drops the active shootable boss's life to 1 and ticks one frame to advance to the next phase.
    pub fn skip_boss_phase(&self, ctx: &mut Ctx) -> Result<String, &'static str> {
        if !Self::playable(&ctx.w) {
            return Err("Skip phase: only available during play");
        }
        let Some(m) = ctx.w.enemies.as_ref() else {
            return Err("No enemy manager active");
        };
        let target = m
            .bosses
            .into_iter()
            .enumerate()
            .find_map(|(boss_idx, slot)| {
                let slot = slot?;
                let e = &m.enemies[slot];
                (e.life > 1
                    && e.has(EnemyFlags::SHOT_HIT)
                    && e.has(EnemyFlags::LOSES_LIFE)
                    && !e.has(EnemyFlags::HIDDEN)
                    && e.has(EnemyFlags::ON_SCREEN))
                .then_some((boss_idx, slot))
            });
        let Some((boss_idx, slot)) = target else {
            return Err("Boss is not shootable right now");
        };
        let orig_world = Box::new(ctx.w.clone());
        let orig_replay_save = ctx.core.replay_save.take();
        let orig_no_saves = ctx
            .host_as::<super::AppHost>()
            .is_some_and(|h| h.no_score_saves);
        let orig_spell = ctx
            .w
            .enemies
            .as_ref()
            .and_then(|m| m.g.spell.as_ref().map(|s| s.id));
        if let Some(m) = ctx.w.enemies.as_deref_mut() {
            m.enemies[slot].life = 1;
            m.debug_damage = 70;
        }
        disable_saves_and_input(ctx, true);
        ctx.set_emit(false);
        let _ = ctx.calc();
        ctx.set_emit(true);
        let advanced = ctx.w.enemies.as_ref().is_none_or(|m| {
            m.g.spell.as_ref().map(|s| s.id) != orig_spell
                || m.bosses[boss_idx] != Some(slot)
                || m.enemies[slot].life > 1
        });
        if !advanced {
            // Roll back the probe frame so a failed skip leaves game state and save eligibility untouched.
            ctx.w = *orig_world;
            ctx.core.replay_save = orig_replay_save;
            if let Some(h) = ctx.host_as::<super::AppHost>() {
                h.no_score_saves = orig_no_saves;
                h.suppress_input = false;
            }
            return Err("Boss did not change phase (invulnerable or in dialogue)");
        }
        if let Some(h) = ctx.host_as::<super::AppHost>() {
            h.suppress_input = false;
        }
        if let Some(m) = ctx.w.enemies.as_deref_mut() {
            m.debug_damage = orig_world.enemies.as_ref().map_or(0, |e| e.debug_damage);
        }
        ctx.w.sound.drain();
        ctx.w.panel.set_repaint(2);
        Ok("Skipped boss phase (no saves)".into())
    }
}

fn disable_saves_and_input(ctx: &mut Ctx, suppress: bool) {
    if suppress {
        ctx.w.game.persist = false;
        ctx.core.replay_save = None;
    }
    if let Some(h) = ctx.host_as::<super::AppHost>() {
        if suppress {
            h.no_score_saves = true;
        }
        h.suppress_input = suppress;
    }
}

pub fn stage_label(stage: usize) -> &'static str {
    match stage {
        0 => "1",
        1 => "2",
        2 => "3",
        3 => "4A",
        4 => "4B",
        5 => "5",
        6 => "6A",
        7 => "6B",
        8 => "Ex",
        _ => "?",
    }
}

pub fn clock_label(clock: i32) -> String {
    let total_min = (23 * 60 + clock.clamp(0, 12) * 30) % (24 * 60);
    let h24 = total_min / 60;
    let m = total_min % 60;
    let (h12, suffix) = match h24 {
        0 => (12, "AM"),
        1..=11 => (h24, "AM"),
        12 => (12, "PM"),
        _ => (h24 - 12, "PM"),
    };
    format!("{h12}:{m:02} {suffix}")
}

pub fn gauge_label(gauge: i16) -> String {
    let pct = (i32::from(gauge) / 100).clamp(-100, 100);
    if pct < 0 {
        format!("{}% Human", -pct)
    } else if pct > 0 {
        format!("{pct}% Youkai")
    } else {
        "0% Neutral".into()
    }
}
