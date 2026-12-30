//! Spring solver and transition timeline primitives for Duskpane.

/// Parameters for a critically damped or softly damped spring transition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
}

impl Default for SpringConfig {
    fn default() -> Self {
        Self {
            stiffness: 340.0,
            damping: 32.0,
            mass: 0.9,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SpringConfig;

    #[test]
    fn default_spring_is_valid() {
        let cfg = SpringConfig::default();
        assert!(cfg.stiffness > 0.0);
        assert!(cfg.damping > 0.0);
        assert!(cfg.mass > 0.0);
    }
}
