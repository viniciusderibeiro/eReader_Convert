//! Registro das conversões em andamento, para permitir o cancelamento a qualquer momento.

use ereader_core::progress::CancelToken;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct Jobs {
    running: Mutex<HashMap<String, CancelToken>>,
}

impl Jobs {
    pub fn start(&self, id: &str) -> CancelToken {
        let token = CancelToken::new();
        if let Ok(mut map) = self.running.lock() {
            map.insert(id.to_string(), token.clone());
        }
        token
    }

    pub fn finish(&self, id: &str) {
        if let Ok(mut map) = self.running.lock() {
            map.remove(id);
        }
    }

    /// Cancela a tarefa; devolve falso se ela não existe (já terminou).
    pub fn cancel(&self, id: &str) -> bool {
        self.running
            .lock()
            .ok()
            .and_then(|map| map.get(id).map(CancelToken::cancel))
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_reaches_token() {
        let jobs = Jobs::default();
        let t = jobs.start("a");
        assert!(jobs.cancel("a"));
        assert!(t.is_cancelled());
        jobs.finish("a");
        assert!(!jobs.cancel("a"));
    }
}
