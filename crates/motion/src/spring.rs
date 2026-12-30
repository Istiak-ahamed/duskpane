//! Critically damped and softly damped spring solver.

/// Spring physics parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
}

impl SpringConfig {
    /// Heads-up pill enter spring: subtle glide with zero jarring bounce.
    #[must_use]
    pub const fn heads_up_enter() -> Self {
        Self {
            stiffness: 340.0,
            damping: 32.0,
            mass: 0.9,
        }
    }

    /// Crisp tray menu pop spring.
    #[must_use]
    pub const fn tray_pop() -> Self {
        Self {
            stiffness: 520.0,
            damping: 38.0,
            mass: 0.75,
        }
    }

    /// Smooth ambient warmth / dim transition.
    #[must_use]
    pub const fn warmth_glide() -> Self {
        Self {
            stiffness: 180.0,
            damping: 26.0,
            mass: 1.0,
        }
    }
}

impl Default for SpringConfig {
    fn default() -> Self {
        Self::heads_up_enter()
    }
}

/// Stateful 1D spring integrator with fixed-substep stability (60 Hz to 240 Hz+).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringState {
    pub position: f32,
    pub velocity: f32,
    pub target: f32,
}

impl SpringState {
    #[must_use]
    pub const fn new(initial: f32) -> Self {
        Self {
            position: initial,
            velocity: 0.0,
            target: initial,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn snap_to(&mut self, value: f32) {
        self.position = value;
        self.target = value;
        self.velocity = 0.0;
    }

    /// Advances the spring by `dt_secs` using substepped semi-implicit Euler.
    pub fn step(&mut self, config: SpringConfig, dt_secs: f32) -> f32 {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return self.position;
        }
        let clamped_dt = dt_secs.min(0.1);
        let max_substep = 1.0 / 240.0;
        let steps = ((clamped_dt / max_substep).ceil() as u32).max(1);
        let h = clamped_dt / (steps as f32);
        let inv_mass = 1.0 / config.mass.max(0.01);

        for _ in 0..steps {
            let displacement = self.position - self.target;
            let force = -config.stiffness * displacement - config.damping * self.velocity;
            let accel = force * inv_mass;
            self.velocity += accel * h;
            self.position += self.velocity * h;
        }

        if self.is_settled(1e-4) {
            self.position = self.target;
            self.velocity = 0.0;
        }
        self.position
    }

    #[must_use]
    pub fn is_settled(&self, epsilon: f32) -> bool {
        (self.position - self.target).abs() <= epsilon && self.velocity.abs() <= epsilon * 10.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heads_up_spring_converges_cleanly() {
        let cfg = SpringConfig::heads_up_enter();
        let mut s = SpringState::new(0.0);
        s.set_target(1.0);

        for _ in 0..120 {
            s.step(cfg, 1.0 / 60.0);
        }
        assert!((s.position - 1.0).abs() < 0.002);
        assert!(s.is_settled(0.005));
    }

    #[test]
    fn zero_or_negative_dt_is_noop() {
        let cfg = SpringConfig::default();
        let mut s = SpringState::new(0.25);
        s.set_target(1.0);
        assert!((s.step(cfg, 0.0) - 0.25).abs() < f32::EPSILON);
        assert!((s.step(cfg, -0.5) - 0.25).abs() < f32::EPSILON);
    }
}
