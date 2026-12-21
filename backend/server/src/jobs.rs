//! Registro das conversões em andamento, para permitir o cancelamento a qualquer momento.

use ereader_core::progress::CancelToken;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

#[derive(Default)]
pub struct Jobs {
    running: Mutex<HashMap<Uuid, CancelToken>>,
}

impl Jobs {
    pub fn start(&self, id: Uuid) -> CancelToken {
        let token = CancelToken::new();
        if let Ok(mut map) = self.running.lock() {
            map.insert(id, token.clone());
        }
        token
    }

    pub fn finish(&self, id: Uuid) {
        if let Ok(mut map) = self.running.lock() {
            map.remove(&id);
        }
    }

    /// Cancela a tarefa; devolve falso se ela não existe (já terminou).
    pub fn cancel(&self, id: Uuid) -> bool {
        self.running
            .lock()
            .ok()
            .and_then(|map| map.get(&id).map(CancelToken::cancel))
            .is_some()
    }

    /// Cancela tudo: usado ao desligar o servidor.
    pub fn cancel_all(&self) {
        if let Ok(map) = self.running.lock() {
            map.values().for_each(CancelToken::cancel);
        }
    }
}

#[cfg(test)]
#[path = "jobs_test.rs"]
mod tests;
