//! Planejador GOAP (Goal-Oriented Action Planning) determinístico com busca BFS.

use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone)]
pub struct GoapAction {
    pub name: &'static str,
    pub preconditions: &'static [(&'static str, bool)],
    pub effects: &'static [(&'static str, bool)],
    pub cost: u32,
}

#[derive(Debug, Clone, Default)]
pub struct WorldState {
    pub flags: HashMap<&'static str, bool>,
}

impl WorldState {
    pub fn from_needs(energia: f32, estimulo: f32, social: f32, seguranca: f32) -> Self {
        let mut flags = HashMap::new();
        flags.insert("cansado", energia < 0.35);
        flags.insert("energia_alta", energia >= 0.60);
        flags.insert("entediado", estimulo < 0.40);
        flags.insert("social_ok", social >= 0.45);
        flags.insert("seguro", seguranca >= 0.40);
        Self { flags }
    }

    pub fn satisfies(&self, conds: &[(&'static str, bool)]) -> bool {
        conds.iter().all(|(k, v)| self.flags.get(k).copied().unwrap_or(false) == *v)
    }

    pub fn apply(&self, effects: &[(&'static str, bool)]) -> Self {
        let mut next = self.clone();
        for &(k, v) in effects {
            next.flags.insert(k, v);
        }
        next
    }

    fn canonical_key(&self) -> Vec<(&'static str, bool)> {
        let mut pairs: Vec<_> = self.flags.iter().map(|(&k, &v)| (k, v)).collect();
        pairs.sort_by_key(|(k, _)| *k);
        pairs
    }
}

pub struct GoapPlanner {
    actions: Vec<GoapAction>,
}

impl Default for GoapPlanner {
    fn default() -> Self {
        Self::new()
    }
}

impl GoapPlanner {
    pub fn new() -> Self {
        Self {
            actions: vec![
                GoapAction {
                    name: "descansar",
                    preconditions: &[("cansado", true)],
                    effects: &[("cansado", false), ("energia_alta", true)],
                    cost: 1,
                },
                GoapAction {
                    name: "observar",
                    preconditions: &[("seguro", true)],
                    effects: &[("entediado", false)],
                    cost: 1,
                },
                GoapAction {
                    name: "explorar",
                    preconditions: &[("energia_alta", true), ("seguro", true)],
                    effects: &[("entediado", false)],
                    cost: 2,
                },
                GoapAction {
                    name: "conversar",
                    preconditions: &[("seguro", true)],
                    effects: &[("social_ok", true)],
                    cost: 2,
                },
                GoapAction {
                    name: "brincar",
                    preconditions: &[("energia_alta", true), ("seguro", true)],
                    effects: &[("entediado", false), ("social_ok", true)],
                    cost: 2,
                },
            ],
        }
    }

    /// Valida se uma ação específica pode ser executada no estado atual.
    pub fn is_action_valid(&self, action_name: &str, state: &WorldState) -> bool {
        self.actions
            .iter()
            .find(|a| a.name == action_name)
            .is_some_and(|a| state.satisfies(a.preconditions))
    }

    /// Encontra sequência mínima de ações para atingir `goal` (ex.: `("social_ok", true)`).
    pub fn plan(&self, initial: &WorldState, goal: (&'static str, bool)) -> Option<Vec<&'static str>> {
        if initial.satisfies(&[goal]) {
            return Some(Vec::new());
        }

        let mut queue = VecDeque::new();
        let mut visited = HashSet::new();
        visited.insert(initial.canonical_key());
        queue.push_back((initial.clone(), Vec::new()));

        while let Some((state, path)) = queue.pop_front() {
            if path.len() >= 5 {
                continue;
            }
            for action in &self.actions {
                if !state.satisfies(action.preconditions) {
                    continue;
                }
                let next_state = state.apply(action.effects);
                let mut next_path = path.clone();
                next_path.push(action.name);

                if next_state.satisfies(&[goal]) {
                    return Some(next_path);
                }

                let key = next_state.canonical_key();
                if visited.insert(key) {
                    queue.push_back((next_state, next_path));
                }
            }
        }

        None
    }
}
