//! Declarative state and transition helpers.
//!
//! This fits ETUI's explicit-state model: the host owns the state machine,
//! switches states, and reads animated property values during layout/paint.

use std::collections::HashMap;
use std::time::Duration;

use crate::animation::{Clock, Easing, Transition};

/// A declarative transition spec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransitionSpec {
    pub duration: Duration,
    pub easing: Easing,
}

impl TransitionSpec {
    #[must_use]
    pub fn new(duration: Duration, easing: Easing) -> Self { Self { duration, easing } }
}

impl Default for TransitionSpec {
    fn default() -> Self { Self { duration: Duration::from_millis(200), easing: Easing::Linear } }
}

/// A named state with numeric property values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StateDef {
    pub name: String,
    pub properties: HashMap<String, f32>,
}

impl StateDef {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self { Self { name: name.into(), properties: HashMap::new() } }
    #[must_use]
    pub fn with(mut self, prop: impl Into<String>, value: f32) -> Self { self.properties.insert(prop.into(), value); self }
}

/// Declarative states + transitions for numeric properties.
///
/// The host switches states explicitly; values animate using the configured
/// transition.
#[derive(Clone, Debug)]
pub struct StateMachine {
    states: HashMap<String, HashMap<String, f32>>,
    current: String,
    default_transition: TransitionSpec,
    /// per-property transition overrides: (from,to,prop) not used; simple per-prop/global.
    property_transitions: HashMap<String, TransitionSpec>,
    active: HashMap<String, Transition>,
    values: HashMap<String, f32>,
}

impl StateMachine {
    #[must_use]
    pub fn new(initial_state: impl Into<String>) -> Self {
        let current = initial_state.into();
        Self {
            states: HashMap::new(),
            current,
            default_transition: TransitionSpec::default(),
            property_transitions: HashMap::new(),
            active: HashMap::new(),
            values: HashMap::new(),
        }
    }

    #[must_use]
    pub fn state(mut self, def: StateDef) -> Self {
        self.states.insert(def.name.clone(), def.properties);
        self
    }

    #[must_use]
    pub fn default_transition(mut self, spec: TransitionSpec) -> Self { self.default_transition = spec; self }

    #[must_use]
    pub fn property_transition(mut self, prop: impl Into<String>, spec: TransitionSpec) -> Self {
        self.property_transitions.insert(prop.into(), spec);
        self
    }

    /// Sets initial/current values immediately (no animation).
    pub fn snap_to(&mut self, state: &str) {
        self.current = state.to_owned();
        self.active.clear();
        if let Some(props) = self.states.get(state) {
            for (k, v) in props { self.values.insert(k.clone(), *v); }
        }
    }

    /// Switches to `state`, animating changed properties.
    pub fn set_state(&mut self, clock: &dyn Clock, state: impl Into<String>) {
        let state = state.into();
        if state == self.current { return; }
        self.current = state.clone();
        let Some(props) = self.states.get(&state).cloned() else { return; };
        for (prop, target) in props {
            let from = self.value(clock, &prop);
            let spec = self.property_transitions.get(&prop).copied().unwrap_or(self.default_transition);
            if (from - target).abs() < f32::EPSILON || spec.duration.is_zero() {
                self.values.insert(prop.clone(), target);
                self.active.remove(&prop);
            } else {
                let tr = Transition::new(clock, from, target, spec.duration).with_easing(spec.easing);
                self.active.insert(prop.clone(), tr);
                self.values.insert(prop, target);
            }
        }
    }

    #[must_use]
    pub fn current_state(&self) -> &str { &self.current }

    /// Current animated value for `prop` (or 0.0 if unknown).
    #[must_use]
    pub fn value(&self, clock: &dyn Clock, prop: &str) -> f32 {
        if let Some(tr) = self.active.get(prop) {
            return tr.value(clock);
        }
        self.values.get(prop).copied().unwrap_or(0.0)
    }

    /// Whether any property is still animating.
    #[must_use]
    pub fn is_animating(&self, clock: &dyn Clock) -> bool {
        self.active.values().any(|t| !t.is_done(clock))
    }

    /// Cleans up finished transitions.
    pub fn tick(&mut self, clock: &dyn Clock) {
        let finished: Vec<String> = self.active.iter().filter(|(_, t)| t.is_done(clock)).map(|(k, _)| k.clone()).collect();
        for k in finished {
            if let Some(t) = self.active.remove(&k) {
                self.values.insert(k, t.to());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::ManualClock;

    #[test]
    fn state_machine_animates_properties() {
        let mut clock = ManualClock::new();
        let mut sm = StateMachine::new("idle")
            .default_transition(TransitionSpec::new(Duration::from_millis(100), Easing::Linear))
            .state(StateDef::new("idle").with("opacity", 0.0).with("x", 0.0))
            .state(StateDef::new("active").with("opacity", 1.0).with("x", 10.0));
        sm.snap_to("idle");
        assert_eq!(sm.value(&clock, "opacity"), 0.0);
        sm.set_state(&clock, "active");
        clock.advance(Duration::from_millis(50));
        let v = sm.value(&clock, "opacity");
        assert!(v > 0.0 && v < 1.0);
        clock.advance(Duration::from_millis(60));
        sm.tick(&clock);
        assert!(!sm.is_animating(&clock));
        assert!((sm.value(&clock, "opacity") - 1.0).abs() < 0.001);
        assert!((sm.value(&clock, "x") - 10.0).abs() < 0.001);
    }

    #[test]
    fn state_machine_snap() {
        let clock = ManualClock::new();
        let mut sm = StateMachine::new("a")
            .state(StateDef::new("a").with("v", 1.0))
            .state(StateDef::new("b").with("v", 2.0));
        sm.snap_to("b");
        assert_eq!(sm.value(&clock, "v"), 2.0);
    }
}
